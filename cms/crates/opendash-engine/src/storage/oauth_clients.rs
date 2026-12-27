use sqlx::{Acquire, SqlitePool};

use super::oauth::{ClientRow, MAX_ACTIVE_OAUTH_CLIENTS, OAuthClientRecord};
use crate::error::{ApiError, ApiResult};

pub async fn register_oauth_client(
    db: &SqlitePool,
    client_id: &str,
    client_name: &str,
    redirect_uris: &[String],
    token_endpoint_auth_method: &str,
    client_secret_hash: Option<&str>,
    grant_types: &[String],
    scopes: &[String],
    created_by_ip: Option<&str>,
) -> ApiResult<OAuthClientRecord> {
    let mut conn = db.acquire().await?;
    let mut tx = conn.begin().await?;
    sqlx::raw_sql("BEGIN IMMEDIATE")
        .execute(&mut *tx)
        .await
        .ok();

    let mut active_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM oauth_clients WHERE revoked_at IS NULL")
            .fetch_one(&mut *tx)
            .await?;
    if active_count >= MAX_ACTIVE_OAUTH_CLIENTS {
        let now_iso = jiff::Timestamp::now().to_string();
        sqlx::query(
            "UPDATE oauth_clients
             SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE revoked_at IS NULL
               AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-24 hours')
               AND NOT EXISTS (
                   SELECT 1 FROM oauth_tokens t WHERE t.client_id = oauth_clients.client_id
               )
               AND NOT EXISTS (
                   SELECT 1 FROM oauth_auth_codes c
                   WHERE c.client_id = oauth_clients.client_id AND c.expires_at > ?
               )",
        )
        .bind(&now_iso)
        .execute(&mut *tx)
        .await?;
        active_count =
            sqlx::query_scalar("SELECT COUNT(*) FROM oauth_clients WHERE revoked_at IS NULL")
                .fetch_one(&mut *tx)
                .await?;
    }
    if active_count >= MAX_ACTIVE_OAUTH_CLIENTS {
        return Err(ApiError::too_many_requests(
            "Active OAuth client limit (64) reached; revoke an older application first.",
        ));
    }

    let redirect_uris_json = serde_json::to_string(redirect_uris)
        .map_err(|e| ApiError::internal(format!("JSON error: {e}")))?;
    let grant_types_json = serde_json::to_string(grant_types)
        .map_err(|e| ApiError::internal(format!("JSON error: {e}")))?;
    let scopes_json = serde_json::to_string(scopes)
        .map_err(|e| ApiError::internal(format!("JSON error: {e}")))?;

    sqlx::query(
        "INSERT INTO oauth_clients (
            client_id, client_name, redirect_uris_json, token_endpoint_auth_method,
            client_secret_hash, grant_types_json, scopes_json, created_by_ip
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(client_id)
    .bind(client_name)
    .bind(&redirect_uris_json)
    .bind(token_endpoint_auth_method)
    .bind(client_secret_hash)
    .bind(&grant_types_json)
    .bind(&scopes_json)
    .bind(created_by_ip)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, ClientRow>(
        "SELECT client_id, client_name, redirect_uris_json, token_endpoint_auth_method,
                client_secret_hash, grant_types_json, scopes_json, created_at, revoked_at
         FROM oauth_clients WHERE client_id = ?",
    )
    .bind(client_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row.into())
}

pub async fn find_active_oauth_client(
    db: &SqlitePool,
    client_id: &str,
) -> ApiResult<Option<OAuthClientRecord>> {
    let row = sqlx::query_as::<_, ClientRow>(
        "SELECT client_id, client_name, redirect_uris_json, token_endpoint_auth_method,
                client_secret_hash, grant_types_json, scopes_json, created_at, revoked_at
         FROM oauth_clients
         WHERE client_id = ? AND revoked_at IS NULL",
    )
    .bind(client_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(Into::into))
}

pub async fn list_oauth_clients(db: &SqlitePool) -> ApiResult<Vec<OAuthClientRecord>> {
    let rows = sqlx::query_as::<_, ClientRow>(
        "SELECT client_id, client_name, redirect_uris_json, token_endpoint_auth_method,
                client_secret_hash, grant_types_json, scopes_json, created_at, revoked_at
         FROM oauth_clients
         ORDER BY created_at DESC, client_id DESC",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn revoke_oauth_client(db: &SqlitePool, client_id: &str) -> ApiResult<bool> {
    let mut tx = db.begin().await?;
    let res = sqlx::query(
        "UPDATE oauth_clients
         SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE client_id = ? AND revoked_at IS NULL",
    )
    .bind(client_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE oauth_tokens
         SET revoked_at = COALESCE(revoked_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         WHERE client_id = ?",
    )
    .bind(client_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(res.rows_affected() > 0)
}
