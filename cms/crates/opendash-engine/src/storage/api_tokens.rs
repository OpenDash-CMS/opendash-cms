use opendash_core::api_auth::{ApiScope, parse_scopes_json};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    auth::{AuthUser, Role},
    error::{ApiError, ApiResult},
};

pub const MAX_ACTIVE_TOKENS_PER_USER: i64 = 32;

#[derive(Debug, Clone, Serialize)]
pub struct AdminApiTokenSummary {
    pub id: String,
    pub user_id: i64,
    pub username: String,
    pub name: String,
    pub token_prefix: String,
    pub scopes: Vec<String>,
    pub last_used_at: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct LoadedBearerToken {
    pub token_id: String,
    pub token_prefix: String,
    pub user: AuthUser,
    pub token_hash: String,
    pub scopes: Vec<ApiScope>,
}

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: String,
    user_id: i64,
    username: String,
    name: String,
    token_prefix: String,
    scopes_json: String,
    last_used_at: Option<String>,
    expires_at: Option<String>,
    revoked_at: Option<String>,
    created_at: String,
}

impl From<TokenRow> for AdminApiTokenSummary {
    fn from(row: TokenRow) -> Self {
        let scopes = serde_json::from_str::<Vec<String>>(&row.scopes_json)
            .unwrap_or_else(|_| vec!["admin".to_string()]);
        Self {
            id: row.id,
            user_id: row.user_id,
            username: row.username,
            name: row.name,
            token_prefix: row.token_prefix,
            scopes,
            last_used_at: row.last_used_at,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
            created_at: row.created_at,
        }
    }
}

pub async fn list_api_tokens(db: &SqlitePool) -> ApiResult<Vec<AdminApiTokenSummary>> {
    let rows = sqlx::query_as::<_, TokenRow>(
        "SELECT t.id, t.user_id, u.username, t.name, t.token_prefix, t.scopes_json,
                t.last_used_at, t.expires_at, t.revoked_at, t.created_at
         FROM admin_api_tokens t
         JOIN users u ON u.id = t.user_id
         ORDER BY t.created_at DESC, t.id DESC",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn count_active_tokens_for_user(db: &SqlitePool, user_id: i64) -> ApiResult<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM admin_api_tokens
         WHERE user_id = ?
           AND revoked_at IS NULL
           AND (expires_at IS NULL OR expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    Ok(count)
}

pub async fn create_api_token(
    db: &SqlitePool,
    id: &str,
    user_id: i64,
    name: &str,
    token_prefix: &str,
    token_hash: &str,
    scopes_json: &str,
    expires_days: Option<i64>,
) -> ApiResult<AdminApiTokenSummary> {
    let expires_expr = expires_days.map(|d| format!("+{d} days"));
    sqlx::query(
        "INSERT INTO admin_api_tokens (id, user_id, name, token_prefix, token_hash, scopes_json, expires_at)
         VALUES (
             ?, ?, ?, ?, ?, ?,
             CASE WHEN ? IS NOT NULL THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?) ELSE NULL END
         )",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(token_prefix)
    .bind(token_hash)
    .bind(scopes_json)
    .bind(expires_expr.as_deref())
    .bind(expires_expr.as_deref())
    .execute(db)
    .await?;

    let row = sqlx::query_as::<_, TokenRow>(
        "SELECT t.id, t.user_id, u.username, t.name, t.token_prefix, t.scopes_json,
                t.last_used_at, t.expires_at, t.revoked_at, t.created_at
         FROM admin_api_tokens t
         JOIN users u ON u.id = t.user_id
         WHERE t.id = ?",
    )
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(row.into())
}

pub async fn revoke_api_token(db: &SqlitePool, id: &str) -> ApiResult<bool> {
    let res = sqlx::query(
        "UPDATE admin_api_tokens
         SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ? AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn load_active_bearer_token<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Sqlite>,
    token_hash: &str,
) -> Result<Option<LoadedBearerToken>, sqlx::Error> {
    let row = sqlx::query_as::<_, (String, String, String, i64, String, String, Option<String>, i64)>(
        "SELECT t.id, t.token_prefix, t.scopes_json, u.id, u.username, u.role, u.email, u.totp_enabled
         FROM admin_api_tokens t
         JOIN users u ON u.id = t.user_id
         WHERE t.token_hash = ?
           AND t.revoked_at IS NULL
           AND (t.expires_at IS NULL OR t.expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
           AND u.role = 'admin'",
    )
    .bind(token_hash)
    .fetch_optional(db)
    .await?;

    Ok(row.and_then(
        |(
            token_id,
            token_prefix,
            scopes_json,
            user_id,
            username,
            role_str,
            email,
            totp_enabled,
        )| {
            Role::from_str(&role_str).map(|role| LoadedBearerToken {
                token_id,
                token_prefix,
                user: AuthUser {
                    id: user_id,
                    username,
                    role,
                    email,
                    totp_enabled: totp_enabled != 0,
                    hub_mode_enabled: false,
                },
                token_hash: token_hash.to_string(),
                scopes: parse_scopes_json(&scopes_json),
            })
        },
    ))
}

pub async fn touch_api_token_last_used(db: &SqlitePool, token_id: &str) {
    let _ = sqlx::query(
        "UPDATE admin_api_tokens
         SET last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?
           AND (last_used_at IS NULL OR last_used_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-5 minutes'))",
    )
    .bind(token_id)
    .execute(db)
    .await;
}

pub async fn find_admin_user_for_token_cli(
    db: &SqlitePool,
    username: Option<&str>,
) -> ApiResult<(i64, String)> {
    let row = match username {
        Some(name) => {
            sqlx::query_as::<_, (i64, String)>(
                "SELECT id, username FROM users WHERE username = ? AND role = 'admin'",
            )
            .bind(name)
            .fetch_optional(db)
            .await?
        }
        None => {
            sqlx::query_as::<_, (i64, String)>(
                "SELECT id, username FROM users WHERE role = 'admin' ORDER BY id ASC LIMIT 1",
            )
            .fetch_optional(db)
            .await?
        }
    };
    row.ok_or_else(|| {
        ApiError::not_found("No administrator (admin) account was found for issuing an API token.")
    })
}
