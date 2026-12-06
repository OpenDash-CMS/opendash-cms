use serde::Serialize;
use sqlx::SqlitePool;

use super::{load_two_factor_policy_in_conn, policy_requires_2fa};
use crate::{
    auth::{Role, SessionContext},
    error::{ApiError, ApiResult},
    storage::auth::begin_admin_mutation,
};

#[derive(Debug, Clone, Serialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: String,
    pub last_seen_at: String,
    pub expires_at: String,
    pub is_current: bool,
    pub mfa_setup_only: bool,
}

type SessionRow = (
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    String,
    i64,
);

fn is_valid_session_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

pub async fn list_user_sessions(
    db: &SqlitePool,
    user_id: i64,
    current_session_id: Option<&str>,
    now_secs: i64,
) -> ApiResult<Vec<SessionSummary>> {
    let mut conn = db.acquire().await?;
    let user_row: Option<(String, i64)> =
        sqlx::query_as("SELECT role, totp_enabled FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((role_str, totp_enabled)) = user_row else {
        return Err(ApiError::not_found("Không tìm thấy người dùng."));
    };
    let role =
        Role::from_str(&role_str).ok_or_else(|| ApiError::internal("Vai trò người dùng không hợp lệ."))?;
    let policy = load_two_factor_policy_in_conn(&mut conn).await?;
    let dynamic_mfa_only = policy_requires_2fa(role, policy.policy) && totp_enabled == 0;

    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT session_id,
                ip_address,
                user_agent,
                strftime('%Y-%m-%dT%H:%M:%SZ', created_at, 'unixepoch') AS created_at,
                strftime('%Y-%m-%dT%H:%M:%SZ', CASE WHEN last_seen_at > 0 THEN last_seen_at ELSE created_at END, 'unixepoch') AS last_seen_at,
                strftime('%Y-%m-%dT%H:%M:%SZ', expires_at, 'unixepoch') AS expires_at,
                mfa_setup_only
         FROM sessions
         WHERE user_id = ? AND expires_at > ?
         ORDER BY last_seen_at DESC, created_at DESC",
    )
    .bind(user_id)
    .bind(now_secs)
    .fetch_all(&mut *conn)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(
                session_id,
                ip_address,
                user_agent,
                created_at,
                last_seen_at,
                expires_at,
                row_mfa_only,
            )| SessionSummary {
                is_current: current_session_id
                    .is_some_and(|cid| !cid.is_empty() && cid == session_id),
                mfa_setup_only: dynamic_mfa_only || row_mfa_only != 0,
                session_id,
                ip_address,
                user_agent,
                created_at,
                last_seen_at,
                expires_at,
            },
        )
        .collect())
}

pub async fn revoke_own_session(
    db: &SqlitePool,
    user_id: i64,
    session_id: &str,
) -> ApiResult<bool> {
    if !is_valid_session_id(session_id) {
        return Ok(false);
    }
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = ? AND session_id = ?")
        .bind(user_id)
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn revoke_other_sessions(
    db: &SqlitePool,
    user_id: i64,
    keep_session_id: &str,
) -> ApiResult<u64> {
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = ? AND session_id != ?")
        .bind(user_id)
        .bind(keep_session_id)
        .execute(db)
        .await?;
    Ok(res.rows_affected())
}

pub async fn admin_revoke_user_session(
    db: &SqlitePool,
    actor: &SessionContext,
    target_user_id: i64,
    session_id: &str,
) -> ApiResult<bool> {
    let mut tx = begin_admin_mutation(db, actor).await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM users WHERE id = ?")
        .bind(target_user_id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Không tìm thấy người dùng."));
    }
    let revoked = if is_valid_session_id(session_id) {
        sqlx::query("DELETE FROM sessions WHERE user_id = ? AND session_id = ?")
            .bind(target_user_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            > 0
    } else {
        false
    };
    tx.commit().await?;
    Ok(revoked)
}

pub async fn admin_revoke_all_user_sessions(
    db: &SqlitePool,
    actor: &SessionContext,
    target_user_id: i64,
) -> ApiResult<u64> {
    let mut tx = begin_admin_mutation(db, actor).await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM users WHERE id = ?")
        .bind(target_user_id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Không tìm thấy người dùng."));
    }
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(target_user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(res.rows_affected())
}
