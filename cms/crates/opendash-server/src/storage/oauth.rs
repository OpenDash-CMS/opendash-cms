use opendash_core::api_auth::{ApiScope, parse_scopes_json, serialize_scopes};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Acquire, SqlitePool};
use subtle::ConstantTimeEq;

use crate::{
    auth::{AuthUser, Role, generate_random_token, hash_token},
    error::{ApiError, ApiResult},
    storage::api_tokens::LoadedBearerToken,
};

pub const MAX_ACTIVE_OAUTH_CLIENTS: i64 = 64;
const ACCESS_TOKEN_TTL_SECS: i64 = 3600;

#[derive(Debug, Clone, Serialize)]
pub struct OAuthClientRecord {
    pub client_id: String,
    pub client_name: String,
    pub redirect_uris: Vec<String>,
    pub token_endpoint_auth_method: String,
    pub grant_types: Vec<String>,
    pub scopes: Vec<String>,
    pub created_at: String,
    pub revoked_at: Option<String>,
    #[serde(skip_serializing)]
    pub client_secret_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OAuthTokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub scope: String,
}

#[derive(sqlx::FromRow)]
struct ClientRow {
    client_id: String,
    client_name: String,
    redirect_uris_json: String,
    token_endpoint_auth_method: String,
    client_secret_hash: Option<String>,
    grant_types_json: String,
    scopes_json: String,
    created_at: String,
    revoked_at: Option<String>,
}

impl From<ClientRow> for OAuthClientRecord {
    fn from(r: ClientRow) -> Self {
        Self {
            client_id: r.client_id,
            client_name: r.client_name,
            redirect_uris: serde_json::from_str(&r.redirect_uris_json).unwrap_or_default(),
            token_endpoint_auth_method: r.token_endpoint_auth_method,
            grant_types: serde_json::from_str(&r.grant_types_json).unwrap_or_default(),
            scopes: serde_json::from_str(&r.scopes_json).unwrap_or_default(),
            created_at: r.created_at,
            revoked_at: r.revoked_at,
            client_secret_hash: r.client_secret_hash,
        }
    }
}

pub fn base64url_no_pad(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        }
    }
    out
}

pub fn verify_pkce_s256(code_verifier: &str, code_challenge: &str) -> bool {
    if !(43..=128).contains(&code_verifier.len())
        || !code_verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
    {
        return false;
    }
    let digest = Sha256::digest(code_verifier.as_bytes());
    let computed = base64url_no_pad(&digest);
    computed.as_bytes().ct_eq(code_challenge.as_bytes()).into()
}

pub fn verify_client_secret(record: &OAuthClientRecord, presented: Option<&str>) -> bool {
    match record.token_endpoint_auth_method.as_str() {
        "none" => presented.is_none_or(str::is_empty),
        "client_secret_post" | "client_secret_basic" => {
            let Some(expected_hash) = record.client_secret_hash.as_deref() else {
                return false;
            };
            let Some(raw) = presented.filter(|s| !s.is_empty()) else {
                return false;
            };
            let actual_hash = hash_token(raw);
            actual_hash
                .as_bytes()
                .ct_eq(expected_hash.as_bytes())
                .into()
        }
        _ => false,
    }
}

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

    let active_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM oauth_clients WHERE revoked_at IS NULL")
            .fetch_one(&mut *tx)
            .await?;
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

pub async fn create_auth_code(
    db: &SqlitePool,
    code_hash: &str,
    client_id: &str,
    user_id: i64,
    redirect_uri: &str,
    scopes: &[ApiScope],
    code_challenge: &str,
    resource: Option<&str>,
) -> ApiResult<()> {
    let scopes_json = serialize_scopes(scopes);
    let _ = sqlx::query(
        "DELETE FROM oauth_auth_codes
         WHERE expires_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-1 day')",
    )
    .execute(db)
    .await;
    sqlx::query(
        "INSERT INTO oauth_auth_codes (
            code_hash, client_id, user_id, redirect_uri, scopes_json, code_challenge, resource, expires_at
         ) VALUES (
            ?, ?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '+5 minutes')
         )",
    )
    .bind(code_hash)
    .bind(client_id)
    .bind(user_id)
    .bind(redirect_uri)
    .bind(&scopes_json)
    .bind(code_challenge)
    .bind(resource)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn consume_auth_code_and_issue_tokens(
    db: &SqlitePool,
    code_hash: &str,
    client_id: &str,
    redirect_uri: &str,
    code_verifier: &str,
    resource: Option<&str>,
    presented_secret: Option<&str>,
) -> ApiResult<OAuthTokenPair> {
    let mut conn = db.acquire().await?;
    sqlx::raw_sql("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let client = sqlx::query_as::<_, ClientRow>(
        "SELECT client_id, client_name, redirect_uris_json, token_endpoint_auth_method,
                client_secret_hash, grant_types_json, scopes_json, created_at, revoked_at
         FROM oauth_clients WHERE client_id = ? AND revoked_at IS NULL",
    )
    .bind(client_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(OAuthClientRecord::from)
    .ok_or_else(|| ApiError::unauthorized("Invalid or revoked OAuth client."))?;

    if !verify_client_secret(&client, presented_secret) {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::unauthorized(
            "OAuth client authentication failed.",
        ));
    }

    let row = sqlx::query_as::<_, (String, i64, String, String, String, Option<String>, Option<String>, i64)>(
        "SELECT client_id, user_id, redirect_uri, scopes_json, code_challenge, resource, consumed_at,
                CASE WHEN expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now') THEN 1 ELSE 0 END
         FROM oauth_auth_codes WHERE code_hash = ?",
    )
    .bind(code_hash)
    .fetch_optional(&mut *conn)
    .await?;

    let Some((
        code_client_id,
        user_id,
        stored_redirect,
        scopes_json,
        challenge,
        stored_resource,
        consumed_at,
        not_expired,
    )) = row
    else {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::bad_request("Invalid authorization code."));
    };

    if consumed_at.is_some()
        || not_expired == 0
        || code_client_id != client_id
        || stored_redirect != redirect_uri
        || (resource.is_some() && stored_resource.as_deref() != resource)
        || !verify_pkce_s256(code_verifier, &challenge)
    {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::bad_request(
            "The authorization code has been used, expired, or has an invalid PKCE verifier or redirect_uri.",
        ));
    }

    sqlx::query(
        "UPDATE oauth_auth_codes
         SET consumed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE code_hash = ?",
    )
    .bind(code_hash)
    .execute(&mut *conn)
    .await?;

    let scopes = parse_scopes_json(&scopes_json);
    let family_id = format!("fam_{}", &generate_random_token()[..24]);
    let pair = insert_oauth_token_pair(&mut conn, client_id, user_id, &family_id, &scopes, stored_resource.as_deref()).await?;

    sqlx::raw_sql("COMMIT").execute(&mut *conn).await?;
    Ok(pair)
}

pub async fn rotate_refresh_token(
    db: &SqlitePool,
    refresh_hash: &str,
    client_id: &str,
    presented_secret: Option<&str>,
) -> ApiResult<OAuthTokenPair> {
    let mut conn = db.acquire().await?;
    sqlx::raw_sql("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let client = sqlx::query_as::<_, ClientRow>(
        "SELECT client_id, client_name, redirect_uris_json, token_endpoint_auth_method,
                client_secret_hash, grant_types_json, scopes_json, created_at, revoked_at
         FROM oauth_clients WHERE client_id = ? AND revoked_at IS NULL",
    )
    .bind(client_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(OAuthClientRecord::from)
    .ok_or_else(|| ApiError::unauthorized("Invalid or revoked OAuth client."))?;

    if !verify_client_secret(&client, presented_secret) {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::unauthorized(
            "OAuth client authentication failed.",
        ));
    }

    let row = sqlx::query_as::<_, (String, String, i64, String, String, Option<String>, Option<String>, Option<String>, i64)>(
        "SELECT id, client_id, user_id, token_family_id, scopes_json, resource, rotated_at, revoked_at,
                CASE WHEN refresh_expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now') THEN 1 ELSE 0 END
         FROM oauth_tokens WHERE refresh_token_hash = ?",
    )
    .bind(refresh_hash)
    .fetch_optional(&mut *conn)
    .await?;

    let Some((
        token_id,
        tok_client_id,
        user_id,
        family_id,
        scopes_json,
        resource,
        rotated_at,
        revoked_at,
        not_expired,
    )) = row
    else {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::unauthorized("Invalid refresh token."));
    };

    if rotated_at.is_some() {
        sqlx::query(
            "UPDATE oauth_tokens
             SET revoked_at = COALESCE(revoked_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
             WHERE token_family_id = ?",
        )
        .bind(&family_id)
        .execute(&mut *conn)
        .await?;
        sqlx::raw_sql("COMMIT").execute(&mut *conn).await?;
        return Err(ApiError::unauthorized(
            "The refresh token was revoked due to detected reuse.",
        ));
    }

    if revoked_at.is_some() || not_expired == 0 || tok_client_id != client_id {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::unauthorized(
            "The refresh token has expired or been revoked.",
        ));
    }

    sqlx::query(
        "UPDATE oauth_tokens
         SET rotated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?",
    )
    .bind(&token_id)
    .execute(&mut *conn)
    .await?;

    let scopes = parse_scopes_json(&scopes_json);
    let pair = insert_oauth_token_pair(&mut conn, client_id, user_id, &family_id, &scopes, resource.as_deref()).await?;

    sqlx::raw_sql("COMMIT").execute(&mut *conn).await?;
    Ok(pair)
}

async fn insert_oauth_token_pair(conn: &mut sqlx::SqliteConnection, client_id: &str, user_id: i64, family_id: &str, scopes: &[ApiScope], resource: Option<&str>) -> ApiResult<OAuthTokenPair> {
    if let Err(err) = crate::storage::auth_security::ensure_user_mfa_ready_in_conn(&mut *conn, user_id).await {
        let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
        return Err(err);
    }
    let _ = sqlx::query(
        "DELETE FROM oauth_tokens
         WHERE revoked_at IS NOT NULL
           AND refresh_expires_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .execute(&mut *conn)
    .await;

    let id = format!("oat_{}", &generate_random_token()[..24]);
    let access_token = format!("od_oat_{}", generate_random_token());
    let refresh_token = format!("od_ort_{}", generate_random_token());
    let access_hash = hash_token(&access_token);
    let refresh_hash = hash_token(&refresh_token);
    let scopes_json = serialize_scopes(scopes);

    sqlx::query(
        "INSERT INTO oauth_tokens (
            id, client_id, user_id, token_family_id, access_token_hash, refresh_token_hash,
            scopes_json, resource, access_expires_at, refresh_expires_at
         ) VALUES (
            ?, ?, ?, ?, ?, ?, ?, ?,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '+1 hour'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '+30 days')
         )",
    )
    .bind(&id)
    .bind(client_id)
    .bind(user_id)
    .bind(family_id)
    .bind(&access_hash)
    .bind(&refresh_hash)
    .bind(&scopes_json)
    .bind(resource)
    .execute(&mut *conn)
    .await?;

    let scope = scopes
        .iter()
        .map(ApiScope::as_str)
        .collect::<Vec<_>>()
        .join(" ");

    Ok(OAuthTokenPair {
        access_token,
        refresh_token,
        token_type: "Bearer",
        expires_in: ACCESS_TOKEN_TTL_SECS,
        scope,
    })
}

pub async fn revoke_token_by_hash(db: &SqlitePool, token_hash: &str) -> ApiResult<bool> {
    let family_id: Option<String> = sqlx::query_scalar(
        "SELECT token_family_id FROM oauth_tokens
         WHERE access_token_hash = ? OR refresh_token_hash = ?",
    )
    .bind(token_hash)
    .bind(token_hash)
    .fetch_optional(db)
    .await?;

    let Some(family) = family_id else {
        return Ok(false);
    };
    let res = sqlx::query(
        "UPDATE oauth_tokens
         SET revoked_at = COALESCE(revoked_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         WHERE token_family_id = ? AND revoked_at IS NULL",
    )
    .bind(family)
    .execute(db)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn load_active_oauth_access_token(
    db: &SqlitePool,
    token_hash: &str,
) -> Result<Option<LoadedBearerToken>, sqlx::Error> {
    let row = sqlx::query_as::<_, (String, String, String, i64, String, String, Option<String>, i64)>(
        "SELECT t.id, 'od_oat_' || substr(t.id, 5, 8), t.scopes_json, u.id, u.username, u.role, u.email, u.totp_enabled
         FROM oauth_tokens t
         JOIN oauth_clients c ON c.client_id = t.client_id
         JOIN users u ON u.id = t.user_id
         WHERE t.access_token_hash = ?
           AND t.revoked_at IS NULL
           AND c.revoked_at IS NULL
           AND t.access_expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
           AND u.role = 'admin'",
    )
    .bind(token_hash)
    .fetch_optional(db)
    .await?;

    Ok(row.and_then(
        |(token_id, token_prefix, scopes_json, user_id, username, role_str, email, totp_enabled)| {
            Role::from_str(&role_str).map(|role| {
                let scopes = parse_scopes_json(&scopes_json)
                    .into_iter()
                    .filter(|s| *s != ApiScope::LegacyAdmin)
                    .collect();
                LoadedBearerToken {
                    token_id,
                    token_prefix,
                    user: AuthUser {
                        id: user_id,
                        username,
                        role,
                        email,
                        totp_enabled: totp_enabled != 0,
                    },
                    token_hash: token_hash.to_string(),
                    scopes,
                }
            })
        },
    ))
}

pub async fn touch_oauth_token_last_used(db: &SqlitePool, token_id: &str) {
    let _ = sqlx::query(
        "UPDATE oauth_tokens
         SET last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?
           AND (last_used_at IS NULL OR last_used_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-5 minutes'))",
    )
    .bind(token_id)
    .execute(db)
    .await;
}
