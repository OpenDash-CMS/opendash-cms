use argon2::password_hash::rand_core::{OsRng, RngCore};
use opendash_core::totp::{
    TOTP_DEFAULT_SKEW_STEPS, TOTP_SECRET_BYTES, encode_base32, normalize_recovery_code, verify_totp,
};
use serde::Serialize;
use sqlx::SqlitePool;

pub use super::totp_challenges::{
    ChallengeVerifiedUser, LOGIN_CHALLENGE_TTL_SECS, create_login_challenge,
    verify_and_consume_login_challenge,
};
use super::{
    TwoFactorPolicy, load_two_factor_policy_in_conn, policy_requires_2fa,
    profile::revoke_all_user_credentials_in_tx,
    totp_challenges::{
        consume_recovery_code_in_tx, generate_recovery_codes_and_hashes,
        insert_recovery_codes_in_tx, is_6_digit_totp,
    },
};
use crate::{
    auth::{Role, SessionContext},
    error::{ApiError, ApiResult},
    secrets::AuthSecretStore,
    storage::auth::{UserSummary, begin_admin_mutation, load_target},
};

#[derive(Debug, Clone, Serialize)]
pub struct TwoFactorStatusData {
    pub enabled: bool,
    pub confirmed_at: Option<String>,
    pub recovery_codes_remaining: usize,
    pub policy: TwoFactorPolicy,
    pub setup_required: bool,
}

pub fn generate_totp_secret_b32() -> String {
    let mut raw = [0u8; TOTP_SECRET_BYTES];
    OsRng.fill_bytes(&mut raw);
    encode_base32(&raw)
}

pub async fn get_two_factor_status(
    db: &SqlitePool,
    user_id: i64,
    role: Role,
) -> ApiResult<TwoFactorStatusData> {
    let mut conn = db.acquire().await?;
    let user_row: Option<(i64, Option<String>)> = sqlx::query_as(
        "SELECT totp_enabled,
                CASE WHEN totp_confirmed_at IS NOT NULL
                     THEN strftime('%Y-%m-%dT%H:%M:%SZ', totp_confirmed_at, 'unixepoch')
                     ELSE NULL END
         FROM users WHERE id = ?",
    )
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((totp_enabled, confirmed_at)) = user_row else {
        return Err(ApiError::not_found("Không tìm thấy tài khoản."));
    };
    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_totp_recovery_codes WHERE user_id = ? AND used_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?;
    let policy = load_two_factor_policy_in_conn(&mut conn).await?;
    let enabled = totp_enabled != 0;
    Ok(TwoFactorStatusData {
        enabled,
        confirmed_at,
        recovery_codes_remaining: remaining.max(0) as usize,
        policy: policy.policy,
        setup_required: policy_requires_2fa(role, policy.policy) && !enabled,
    })
}

pub async fn save_pending_totp_secret_ref(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    user_id: i64,
    pending_ref: &str,
) -> ApiResult<Option<String>> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;
    let row: Option<(i64, Option<String>)> =
        sqlx::query_as("SELECT totp_enabled, totp_pending_secret_ref FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((enabled, prev_pending)) = row else {
        tx.rollback().await?;
        auth_secrets.remove_totp_secret(pending_ref);
        return Err(ApiError::not_found("Không tìm thấy tài khoản."));
    };
    if enabled != 0 {
        tx.rollback().await?;
        auth_secrets.remove_totp_secret(pending_ref);
        return Err(ApiError::conflict(
            "two_factor_already_enabled: Tài khoản đã bật xác thực 2 bước (2FA).",
        ));
    }
    sqlx::query("UPDATE users SET totp_pending_secret_ref = ? WHERE id = ?")
        .bind(pending_ref)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(prev_pending)
}

pub async fn confirm_totp_setup(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    actor: &SessionContext,
    code_raw: &str,
    now_secs: i64,
) -> ApiResult<Vec<String>> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;
    let row: Option<(i64, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT totp_enabled, totp_pending_secret_ref, totp_secret_ref FROM users WHERE id = ?",
    )
    .bind(actor.user.id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((enabled, pending_ref, old_active_ref)) = row else {
        return Err(ApiError::not_found("Không tìm thấy tài khoản."));
    };
    if enabled != 0 {
        return Err(ApiError::conflict(
            "two_factor_already_enabled: Tài khoản đã bật xác thực 2 bước (2FA).",
        ));
    }
    let Some(pending_ref) = pending_ref else {
        return Err(ApiError::conflict(
            "two_factor_not_pending: Chưa khởi tạo bí mật xác thực 2 bước.",
        ));
    };

    let secret = auth_secrets.read_totp_secret(&pending_ref)?;
    let Some(step) = verify_totp(&secret, code_raw, now_secs, None, TOTP_DEFAULT_SKEW_STEPS) else {
        return Err(ApiError::unauthorized(
            "invalid_2fa_code: Mã xác thực 6 số không đúng hoặc đã hết hạn.",
        ));
    };

    let (display_codes, db_rows) = generate_recovery_codes_and_hashes();
    sqlx::query(
        "UPDATE users
         SET totp_enabled = 1,
             totp_secret_ref = ?,
             totp_pending_secret_ref = NULL,
             totp_confirmed_at = ?,
             totp_last_step = ?,
             version = version + 1
         WHERE id = ?",
    )
    .bind(&pending_ref)
    .bind(now_secs)
    .bind(step)
    .bind(actor.user.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE sessions SET mfa_setup_only = 0 WHERE token_hash = ?")
        .bind(&actor.token_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM sessions WHERE user_id = ? AND token_hash != ? AND mfa_setup_only = 1",
    )
    .bind(actor.user.id)
    .bind(&actor.token_hash)
    .execute(&mut *tx)
    .await?;
    insert_recovery_codes_in_tx(&mut tx, actor.user.id, &db_rows, now_secs).await?;
    tx.commit().await?;

    if let Some(old_ref) = old_active_ref
        && old_ref != pending_ref
    {
        auth_secrets.remove_totp_secret(&old_ref);
    }
    Ok(display_codes)
}

pub async fn disable_totp(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    actor: &SessionContext,
    code_raw: &str,
    now_secs: i64,
) -> ApiResult<()> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;
    let policy = load_two_factor_policy_in_conn(&mut tx).await?;
    if policy_requires_2fa(actor.user.role, policy.policy) {
        return Err(ApiError::conflict(
            "policy_requires_2fa: Chính sách bảo mật hiện tại yêu cầu tài khoản này bật 2FA.",
        ));
    }
    let row: Option<(i64, Option<String>, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT totp_enabled, totp_secret_ref, totp_pending_secret_ref, totp_last_step FROM users WHERE id = ?",
    )
    .bind(actor.user.id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((enabled, active_ref, pending_ref, last_step)) = row else {
        return Err(ApiError::not_found("Không tìm thấy tài khoản."));
    };
    if enabled == 0 {
        return Err(ApiError::conflict(
            "two_factor_not_enabled: Tài khoản chưa bật xác thực 2 bước (2FA).",
        ));
    }
    let Some(ref secret_ref) = active_ref else {
        return Err(ApiError::conflict(
            "two_factor_not_enabled: Tài khoản chưa bật xác thực 2 bước (2FA).",
        ));
    };

    let secret = auth_secrets.read_totp_secret(secret_ref)?;
    let mut valid = false;
    if is_6_digit_totp(code_raw) {
        valid = verify_totp(
            &secret,
            code_raw,
            now_secs,
            last_step,
            TOTP_DEFAULT_SKEW_STEPS,
        )
        .is_some();
    } else if let Some(norm) = normalize_recovery_code(code_raw) {
        valid = consume_recovery_code_in_tx(&mut tx, actor.user.id, &norm, now_secs).await?;
    }
    if !valid {
        return Err(ApiError::unauthorized(
            "invalid_2fa_code: Mã xác thực 2 bước hoặc mã khôi phục không đúng.",
        ));
    }

    sqlx::query(
        "UPDATE users
         SET totp_enabled = 0,
             totp_secret_ref = NULL,
             totp_pending_secret_ref = NULL,
             totp_confirmed_at = NULL,
             totp_last_step = NULL,
             version = version + 1
         WHERE id = ?",
    )
    .bind(actor.user.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = ?")
        .bind(actor.user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM auth_login_challenges WHERE user_id = ?")
        .bind(actor.user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    if let Some(r) = active_ref {
        auth_secrets.remove_totp_secret(&r);
    }
    if let Some(r) = pending_ref {
        auth_secrets.remove_totp_secret(&r);
    }
    Ok(())
}

pub async fn regenerate_recovery_codes(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    actor: &SessionContext,
    code_raw: &str,
    now_secs: i64,
) -> ApiResult<Vec<String>> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;
    let row: Option<(i64, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT totp_enabled, totp_secret_ref, totp_last_step FROM users WHERE id = ?",
    )
    .bind(actor.user.id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((enabled, active_ref, last_step)) = row else {
        return Err(ApiError::not_found("Không tìm thấy tài khoản."));
    };
    if enabled == 0 {
        return Err(ApiError::conflict(
            "two_factor_not_enabled: Tài khoản chưa bật xác thực 2 bước (2FA).",
        ));
    }
    let Some(secret_ref) = active_ref else {
        return Err(ApiError::conflict(
            "two_factor_not_enabled: Tài khoản chưa bật xác thực 2 bước (2FA).",
        ));
    };
    let secret = auth_secrets.read_totp_secret(&secret_ref)?;
    let Some(step) = verify_totp(
        &secret,
        code_raw,
        now_secs,
        last_step,
        TOTP_DEFAULT_SKEW_STEPS,
    ) else {
        return Err(ApiError::unauthorized(
            "invalid_2fa_code: Cần mã TOTP 6 số hợp lệ từ ứng dụng xác thực.",
        ));
    };

    let (display_codes, db_rows) = generate_recovery_codes_and_hashes();
    sqlx::query("UPDATE users SET totp_last_step = ? WHERE id = ?")
        .bind(step)
        .bind(actor.user.id)
        .execute(&mut *tx)
        .await?;
    insert_recovery_codes_in_tx(&mut tx, actor.user.id, &db_rows, now_secs).await?;
    tx.commit().await?;
    Ok(display_codes)
}

pub async fn admin_reset_user_2fa(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    actor: &SessionContext,
    target_id: i64,
    expected_version: i64,
) -> ApiResult<UserSummary> {
    if target_id == actor.user.id {
        return Err(ApiError::conflict(
            "cannot_self_reset_2fa: Không thể tự đặt lại 2FA của chính bạn qua màn quản trị.",
        ));
    }
    let mut tx = begin_admin_mutation(db, actor).await?;
    let target = load_target(&mut tx, target_id, expected_version).await?;
    if !target.totp_enabled {
        return Err(ApiError::conflict(
            "two_factor_not_enabled: Tài khoản này chưa bật xác thực 2 bước (2FA).",
        ));
    }
    let refs: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT totp_secret_ref, totp_pending_secret_ref FROM users WHERE id = ?")
            .bind(target_id)
            .fetch_optional(&mut *tx)
            .await?;

    sqlx::query(
        "UPDATE users
         SET totp_enabled = 0,
             totp_secret_ref = NULL,
             totp_pending_secret_ref = NULL,
             totp_confirmed_at = NULL,
             totp_last_step = NULL,
             version = version + 1
         WHERE id = ? AND version = ?",
    )
    .bind(target_id)
    .bind(expected_version)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = ?")
        .bind(target_id)
        .execute(&mut *tx)
        .await?;
    revoke_all_user_credentials_in_tx(&mut tx, target_id).await?;
    tx.commit().await?;

    if let Some((active, pending)) = refs {
        if let Some(r) = active {
            auth_secrets.remove_totp_secret(&r);
        }
        if let Some(r) = pending {
            auth_secrets.remove_totp_secret(&r);
        }
    }
    Ok(UserSummary {
        totp_enabled: false,
        version: expected_version + 1,
        ..target
    })
}
