use sqlx::SqlitePool;

use super::{
    AUTH_2FA_POLICY_KEY, StoredAuthSecurityPolicy, TwoFactorPolicy, load_two_factor_policy_in_conn,
};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    storage::auth::begin_admin_mutation,
};

pub async fn get_auth_security_policy(db: &SqlitePool) -> ApiResult<StoredAuthSecurityPolicy> {
    let mut conn = db.acquire().await?;
    Ok(load_two_factor_policy_in_conn(&mut conn).await?)
}

pub async fn put_auth_security_policy_cas(
    db: &SqlitePool,
    actor: &SessionContext,
    expected_version: i64,
    next_policy: TwoFactorPolicy,
) -> ApiResult<StoredAuthSecurityPolicy> {
    let mut tx = begin_admin_mutation(db, actor).await?;
    if next_policy != TwoFactorPolicy::Optional {
        let totp_enabled: i64 =
            sqlx::query_scalar("SELECT totp_enabled FROM users WHERE id = ?")
                .bind(actor.user.id)
                .fetch_one(&mut *tx)
                .await?;
        if totp_enabled == 0 {
            return Err(ApiError::conflict(
                "admin_2fa_required_before_policy: Bạn phải bật xác thực 2 bước (2FA) trên tài khoản Admin trước khi áp dụng bắt buộc cho hệ thống.",
            ));
        }
    }

    let current = load_two_factor_policy_in_conn(&mut tx).await?;
    if current.version != expected_version {
        return Err(ApiError::precondition_failed(
            "Chính sách bảo mật đăng nhập đã được cập nhật, hãy tải lại.",
        ));
    }

    let next = StoredAuthSecurityPolicy {
        policy: next_policy,
        version: expected_version + 1,
    };
    let json_val = serde_json::to_string(&next)
        .map_err(|_| ApiError::internal("Không thể lưu chính sách bảo mật 2FA."))?;

    sqlx::query(
        "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
         VALUES (?, ?, datetime('now'))
         ON CONFLICT(option_key) DO UPDATE SET
           value_json = excluded.value_json,
           updated_at = excluded.updated_at",
    )
    .bind(AUTH_2FA_POLICY_KEY)
    .bind(json_val)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(next)
}
