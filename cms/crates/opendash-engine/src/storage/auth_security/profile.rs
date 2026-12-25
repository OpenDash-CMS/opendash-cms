use opendash_core::{content::PatchField, totp::normalize_and_validate_email};
use sqlx::{Sqlite, SqlitePool, Transaction};

use crate::{
    auth::{self, SessionContext},
    error::{ApiError, ApiResult},
    storage::auth::{UserSummary, load_target, mutation_error},
};

pub fn normalize_email_patch(patch: PatchField<String>) -> ApiResult<PatchField<String>> {
    match patch {
        PatchField::Omitted => Ok(PatchField::Omitted),
        PatchField::Clear => Ok(PatchField::Clear),
        PatchField::Set(raw) => {
            if raw.trim().is_empty() {
                Ok(PatchField::Clear)
            } else {
                let clean = normalize_and_validate_email(&raw)
                    .map_err(|_| ApiError::bad_request("Email không hợp lệ."))?;
                Ok(PatchField::Set(clean))
            }
        }
    }
}

pub fn normalize_optional_email(raw: Option<&str>) -> ApiResult<Option<String>> {
    let Some(val) = raw else {
        return Ok(None);
    };
    if val.trim().is_empty() {
        return Ok(None);
    }
    normalize_and_validate_email(val)
        .map(Some)
        .map_err(|_| ApiError::bad_request("Email không hợp lệ."))
}

async fn revoke_user_tokens_and_challenges_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> Result<(), sqlx::Error> {
    for sql in [
        "DELETE FROM admin_api_tokens WHERE user_id = ?",
        "DELETE FROM oauth_tokens WHERE user_id = ?",
        "DELETE FROM oauth_auth_codes WHERE user_id = ?",
        "DELETE FROM password_reset_tokens WHERE user_id = ?",
        "DELETE FROM auth_login_challenges WHERE user_id = ?",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut **tx).await?;
    }
    Ok(())
}

/// Revoke every active credential for `user_id` (sessions, PATs, OAuth, reset/login tokens)
/// while keeping TOTP enrollment & recovery codes intact.
pub async fn revoke_all_user_credentials_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    revoke_user_tokens_and_challenges_in_tx(tx, user_id).await
}

/// Revoke all credentials for `user_id` except the caller's active cookie session (`keep_token_hash`).
pub async fn revoke_other_credentials_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    keep_token_hash: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ? AND token_hash != ?")
        .bind(user_id)
        .bind(keep_token_hash)
        .execute(&mut **tx)
        .await?;
    revoke_user_tokens_and_challenges_in_tx(tx, user_id).await
}

pub async fn update_own_profile(
    db: &SqlitePool,
    actor: &SessionContext,
    expected_version: i64,
    new_username: Option<&str>,
    new_email: PatchField<String>,
    new_password_hash: Option<&str>,
    current_password_verified: bool,
) -> ApiResult<UserSummary> {
    update_own_profile_with_receipt(
        db,
        actor,
        expected_version,
        new_username,
        new_email,
        new_password_hash,
        current_password_verified,
    )
    .await
    .map(|r| r.summary)
}

pub async fn update_own_profile_with_receipt(
    db: &SqlitePool,
    actor: &SessionContext,
    expected_version: i64,
    new_username: Option<&str>,
    new_email: PatchField<String>,
    new_password_hash: Option<&str>,
    current_password_verified: bool,
) -> ApiResult<super::account_admin::UserMutationReceipt> {
    let normalized_email = normalize_email_patch(new_email)?;
    let mut tx = db.begin().await.map_err(mutation_error)?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?;
    let row: Option<i64> = sqlx::query_scalar(
        "SELECT u.id FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ?",
    )
    .bind(&actor.token_hash)
    .bind(auth::current_time_secs())
    .fetch_optional(&mut *tx)
    .await?;
    if row != Some(actor.user.id) {
        return Err(ApiError::unauthorized("Phiên đăng nhập không hợp lệ."));
    }
    let target = load_target(&mut tx, actor.user.id, expected_version).await?;
    let username = new_username.unwrap_or(&target.username);
    let next_email: Option<String> = match normalized_email {
        PatchField::Omitted => target.email.clone(),
        PatchField::Clear => None,
        PatchField::Set(v) => Some(v),
    };
    let email_changed = next_email != target.email;
    if (email_changed || new_password_hash.is_some()) && !current_password_verified {
        return Err(ApiError::forbidden(
            "invalid_current_password: Phải nhập mật khẩu hiện tại khi thay đổi email hoặc mật khẩu.",
        ));
    }
    let mut updated_fields = Vec::new();
    if username != target.username {
        updated_fields.push("username");
    }
    if email_changed {
        updated_fields.push("email");
    }
    if new_password_hash.is_some() {
        updated_fields.push("password");
    }
    if updated_fields.is_empty() {
        tx.commit().await?;
        return Ok(super::account_admin::UserMutationReceipt {
            summary: target,
            updated_fields,
        });
    }

    let updated = if let Some(pw_hash) = new_password_hash {
        sqlx::query(
            "UPDATE users SET username = ?, email = ?, password_hash = ?, version = version + 1
             WHERE id = ? AND version = ?",
        )
        .bind(username)
        .bind(next_email.as_deref())
        .bind(pw_hash)
        .bind(actor.user.id)
        .bind(expected_version)
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?
    } else {
        sqlx::query(
            "UPDATE users SET username = ?, email = ?, version = version + 1
             WHERE id = ? AND version = ?",
        )
        .bind(username)
        .bind(next_email.as_deref())
        .bind(actor.user.id)
        .bind(expected_version)
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?
    };
    if updated.rows_affected() == 0 {
        return Err(ApiError::precondition_failed(
            "Phiên bản tài khoản đã thay đổi. Hãy tải lại trước khi lưu.",
        ));
    }
    if new_password_hash.is_some() {
        revoke_other_credentials_in_tx(&mut tx, actor.user.id, &actor.token_hash)
            .await
            .map_err(mutation_error)?;
    }
    tx.commit().await.map_err(mutation_error)?;
    Ok(super::account_admin::UserMutationReceipt {
        summary: UserSummary {
            id: target.id,
            username: username.to_owned(),
            role: target.role,
            email: next_email,
            totp_enabled: target.totp_enabled,
            created_at: target.created_at,
            version: expected_version + 1,
        },
        updated_fields,
    })
}
