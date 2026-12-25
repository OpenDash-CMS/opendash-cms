use sqlx::SqlitePool;

use super::profile::revoke_all_user_credentials_in_tx;
use crate::error::ApiResult;

pub const RESET_TOKEN_TTL_SECS: i64 = 30 * 60;
pub const MAX_ACTIVE_RESET_TOKENS_PER_USER: i64 = 3;

#[derive(Debug, Clone)]
pub struct ResetCandidate {
    pub user_id: i64,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone)]
pub struct ConsumedResetUser {
    pub user_id: i64,
    pub username: String,
    pub role: String,
    pub email: Option<String>,
}

pub async fn find_user_for_password_reset(
    db: &SqlitePool,
    identifier: &str,
) -> Result<Option<ResetCandidate>, sqlx::Error> {
    let trimmed = identifier.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let lower = trimmed.to_ascii_lowercase();
    let row: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT id, username, email
         FROM users
         WHERE (username = ? OR (email IS NOT NULL AND lower(email) = ?))
           AND email IS NOT NULL
           AND email != ''
         ORDER BY CASE WHEN username = ? THEN 0 ELSE 1 END
         LIMIT 1",
    )
    .bind(trimmed)
    .bind(&lower)
    .bind(trimmed)
    .fetch_optional(db)
    .await?;

    Ok(row.map(|(user_id, username, email)| ResetCandidate {
        user_id,
        username,
        email,
    }))
}

pub async fn issue_reset_token(
    db: &SqlitePool,
    user_id: i64,
    token_hash: &str,
    requested_ip: Option<&str>,
    now_secs: i64,
) -> ApiResult<bool> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;

    let prune_cutoff = now_secs - 86_400;
    sqlx::query(
        "DELETE FROM password_reset_tokens
         WHERE expires_at <= ? OR (used_at IS NOT NULL AND used_at <= ?)",
    )
    .bind(prune_cutoff)
    .bind(prune_cutoff)
    .execute(&mut *tx)
    .await?;

    let active_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM password_reset_tokens
         WHERE user_id = ? AND used_at IS NULL AND expires_at > ?",
    )
    .bind(user_id)
    .bind(now_secs)
    .fetch_one(&mut *tx)
    .await?;

    if active_count >= MAX_ACTIVE_RESET_TOKENS_PER_USER {
        tx.commit().await?;
        return Ok(false);
    }

    let expires_at = now_secs + RESET_TOKEN_TTL_SECS;
    sqlx::query(
        "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at, requested_ip, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .bind(requested_ip)
    .bind(now_secs)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}

pub async fn is_reset_token_currently_valid(
    db: &SqlitePool,
    token_hash: &str,
    now_secs: i64,
) -> ApiResult<bool> {
    let row: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM password_reset_tokens
         WHERE token_hash = ? AND used_at IS NULL AND expires_at > ?
         LIMIT 1",
    )
    .bind(token_hash)
    .bind(now_secs)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn consume_reset_token_and_update_password(
    db: &SqlitePool,
    token_hash: &str,
    password_hash: &str,
    now_secs: i64,
) -> ApiResult<Option<ConsumedResetUser>> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;

    let user_id: Option<i64> = sqlx::query_scalar(
        "UPDATE password_reset_tokens
         SET used_at = ?
         WHERE token_hash = ? AND used_at IS NULL AND expires_at > ?
         RETURNING user_id",
    )
    .bind(now_secs)
    .bind(token_hash)
    .bind(now_secs)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(user_id) = user_id else {
        tx.rollback().await?;
        return Ok(None);
    };

    let user_row: Option<(String, String, Option<String>)> =
        sqlx::query_as("SELECT username, role, email FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((username, role, email)) = user_row else {
        tx.rollback().await?;
        return Ok(None);
    };

    sqlx::query("UPDATE users SET password_hash = ?, version = version + 1 WHERE id = ?")
        .bind(password_hash)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    revoke_all_user_credentials_in_tx(&mut tx, user_id).await?;
    tx.commit().await?;

    Ok(Some(ConsumedResetUser {
        user_id,
        username,
        role,
        email,
    }))
}

/// Removes an unused reset token so failed email delivery does not burn the per-user quota.
pub async fn delete_unused_reset_token(db: &SqlitePool, token_hash: &str) {
    let _ =
        sqlx::query("DELETE FROM password_reset_tokens WHERE token_hash = ? AND used_at IS NULL")
            .bind(token_hash)
            .execute(db)
            .await;
}
