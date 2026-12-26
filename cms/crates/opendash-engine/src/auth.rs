pub mod rate_limit;

use std::{
    sync::{Arc, LazyLock},
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use axum::http::{HeaderMap, header};
use opendash_core::{
    api_auth::{ApiScope, scopes_grant},
    runtime_policies::UnfilteredHtmlPolicy,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

use crate::{
    error::{ApiError, ApiResult},
    storage::{
        api_tokens::{load_active_bearer_token, touch_api_token_last_used},
        auth::{delete_session_by_token_hash, load_session_by_token_hash},
        oauth::{load_active_oauth_access_token, touch_oauth_token_last_used},
    },
};

pub const SESSION_COOKIE_NAME: &str = "opendash_session";
pub const SESSION_DURATION_SECS: i64 = 8 * 3600; // 8 hours

const ARGON2_CONCURRENCY_LIMIT: usize = 2;
static ARGON2_SEMAPHORE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(ARGON2_CONCURRENCY_LIMIT)));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Editor,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Editor => "editor",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "admin" => Some(Role::Admin),
            "editor" => Some(Role::Editor),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub email: Option<String>,
    pub totp_enabled: bool,
    #[serde(default)]
    pub hub_mode_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMethod {
    CookieSession,
    BearerToken,
}

#[derive(Debug, Clone)]
pub struct SessionContext {
    pub user: AuthUser,
    pub session_id: String,
    pub mfa_setup_only: bool,
    pub csrf_token: String,
    pub token_hash: String,
    pub auth_method: AuthMethod,
    pub token_id: Option<String>,
    pub token_prefix: Option<String>,
    pub bearer_scopes: Option<Vec<ApiScope>>,
}

#[derive(Deserialize)]
pub struct AuthInput {
    pub username: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct AuthSetupInput {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub user: AuthUser,
    pub csrf_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_instance_id: Option<String>,
    pub unfiltered_html_enabled: bool,
    pub unfiltered_html_policy: UnfilteredHtmlPolicy,
    pub totp_setup_required: bool,
    pub mfa_required: bool,
    #[serde(default)]
    pub hub_mode_enabled: bool,
}

pub fn validate_username(username: &str) -> Result<(), &'static str> {
    if username.len() < 3 || username.len() > 32 {
        return Err("Tên đăng nhập phải từ 3 đến 32 ký tự.");
    }
    let bytes = username.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err("Tên đăng nhập phải bắt đầu bằng chữ cái hoặc chữ số.");
    }
    for &b in bytes {
        if !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return Err("Tên đăng nhập chỉ được chứa chữ cái, số, gạch dưới hoặc gạch ngang.");
        }
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), &'static str> {
    if password.len() < 8 || password.len() > 128 {
        return Err("Mật khẩu phải từ 8 đến 128 ký tự.");
    }
    Ok(())
}

pub(crate) fn hash_password_with_fast_mode(
    password: &str,
    fast: bool,
) -> Result<String, &'static str> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = if cfg!(debug_assertions) && fast {
        let params = Params::new(8, 1, 1, None).map_err(|_| "Không thể băm mật khẩu.")?;
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
    } else {
        Argon2::default()
    };
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| "Không thể băm mật khẩu.")
}

pub fn hash_password(password: &str) -> Result<String, &'static str> {
    hash_password_with_fast_mode(password, crate::config::debug_fast_test_mode())
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    let parsed_hash = match PasswordHash::new(password_hash) {
        Ok(h) => h,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

pub async fn hash_password_blocking(password: String) -> ApiResult<String> {
    let permit = ARGON2_SEMAPHORE
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| ApiError::internal("Không thể điều phối tác vụ băm mật khẩu."))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        hash_password(&password)
    })
    .await
    .map_err(|_| ApiError::internal("Lỗi luồng xử lý mật khẩu."))?
    .map_err(ApiError::bad_request)
}

pub async fn verify_password_blocking(password: String, password_hash: String) -> ApiResult<bool> {
    let permit = ARGON2_SEMAPHORE
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| ApiError::internal("Không thể điều phối tác vụ băm mật khẩu."))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        verify_password(&password, &password_hash)
    })
    .await
    .map_err(|_| ApiError::internal("Lỗi luồng xử lý mật khẩu."))
}

pub fn generate_random_token() -> String {
    use argon2::password_hash::rand_core::RngCore;
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    let result = hasher.finalize();
    result.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn verify_csrf_token(expected: &str, provided: &str) -> bool {
    if expected.len() != provided.len() {
        return false;
    }
    expected.as_bytes().ct_eq(provided.as_bytes()).into()
}

pub fn current_time_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn session_cookie_header_with_secure(token: &str, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_DURATION_SECS}{sec}"
    )
}

pub fn clear_session_cookie_header_with_secure(secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}")
}

pub fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_header.split(';') {
        let (k, v) = part.trim().split_once('=')?;
        if k == SESSION_COOKIE_NAME {
            return Some(v.to_string());
        }
    }
    None
}

pub async fn load_session(
    db: &SqlitePool,
    token: &str,
) -> Result<Option<SessionContext>, sqlx::Error> {
    let token_hash = hash_token(token);
    let now = current_time_secs();
    load_session_by_token_hash(db, &token_hash, now).await
}

pub async fn delete_session(db: &SqlitePool, token_hash: &str) -> Result<(), sqlx::Error> {
    delete_session_by_token_hash(db, token_hash).await
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = raw.strip_prefix("Bearer ")?.trim();
    let hex_part = token
        .strip_prefix("od_pat_")
        .or_else(|| token.strip_prefix("od_oat_"))?;
    if hex_part.len() == 64 && hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(token)
    } else {
        None
    }
}

async fn authenticate_session_or_bearer(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<SessionContext> {
    if headers.contains_key(header::AUTHORIZATION) {
        let token = extract_bearer_token(headers)
            .ok_or_else(|| ApiError::unauthorized("Invalid API token."))?;
        let token_hash = hash_token(token);
        let is_oauth = token.starts_with("od_oat_");
        let loaded = if is_oauth {
            load_active_oauth_access_token(db, &token_hash).await?
        } else {
            load_active_bearer_token(db, &token_hash).await?
        }
        .ok_or_else(|| ApiError::unauthorized("Invalid or expired API token."))?;
        let mut policy_conn = db.acquire().await?;
        let policy =
            crate::storage::auth_security::load_two_factor_policy_in_conn(&mut policy_conn).await?;
        drop(policy_conn);
        if crate::storage::auth_security::policy_requires_2fa(loaded.user.role, policy.policy)
            && !loaded.user.totp_enabled
        {
            return Err(ApiError::forbidden(
                "mfa_setup_required: Tài khoản phải thiết lập xác thực 2 bước (2FA) trước khi sử dụng API token.",
            ));
        }
        if is_oauth {
            touch_oauth_token_last_used(db, &loaded.token_id).await;
        } else {
            touch_api_token_last_used(db, &loaded.token_id).await;
        }
        return Ok(SessionContext {
            user: loaded.user,
            session_id: String::new(),
            mfa_setup_only: false,
            csrf_token: String::new(),
            token_hash: loaded.token_hash,
            auth_method: AuthMethod::BearerToken,
            token_id: Some(loaded.token_id),
            token_prefix: Some(loaded.token_prefix),
            bearer_scopes: Some(loaded.scopes),
        });
    }

    let token =
        extract_session_token(headers).ok_or_else(|| ApiError::unauthorized("Cần đăng nhập."))?;
    let session = load_session(db, &token)
        .await?
        .ok_or_else(|| ApiError::unauthorized("Phiên đăng nhập không hợp lệ hoặc đã hết hạn."))?;
    Ok(session)
}

async fn require_session_inner(
    headers: &HeaderMap,
    db: &SqlitePool,
    allow_mfa_setup: bool,
) -> ApiResult<SessionContext> {
    let session = authenticate_session_or_bearer(headers, db).await?;
    if session.auth_method == AuthMethod::BearerToken {
        return Err(ApiError::forbidden(
            "Scoped API tokens may only be used on /api/v1/* and /mcp.",
        ));
    }
    if session.mfa_setup_only && !allow_mfa_setup {
        return Err(ApiError::forbidden(
            "mfa_setup_required: Tài khoản phải thiết lập xác thực 2 bước (2FA) trước khi sử dụng hệ thống.",
        ));
    }
    Ok(session)
}

pub async fn require_session(headers: &HeaderMap, db: &SqlitePool) -> ApiResult<SessionContext> {
    require_session_inner(headers, db, false).await
}

pub async fn require_session_allow_mfa_setup(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<SessionContext> {
    require_session_inner(headers, db, true).await
}

pub async fn require_session_with_csrf_allow_mfa_setup(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<SessionContext> {
    let session = require_session_inner(headers, db, true).await?;
    require_csrf(headers, &session)?;
    Ok(session)
}

pub fn forbid_bearer_token(session: &SessionContext) -> ApiResult<()> {
    if session.auth_method == AuthMethod::BearerToken {
        return Err(ApiError::forbidden(
            "This operation does not allow API tokens; sign in directly.",
        ));
    }
    Ok(())
}

pub fn require_not_safe_mode_for_bearer(
    session: &SessionContext,
    recovery: &crate::config::RecoveryState,
) -> ApiResult<()> {
    if session.auth_method == AuthMethod::BearerToken && recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "The system is in Safe Mode; writes using API tokens are not allowed.",
        ));
    }
    Ok(())
}

pub async fn require_api_scope(
    headers: &HeaderMap,
    db: &SqlitePool,
    required: ApiScope,
) -> ApiResult<SessionContext> {
    let session = authenticate_session_or_bearer(headers, db).await?;
    if session.mfa_setup_only {
        return Err(ApiError::forbidden(
            "mfa_setup_required: Tài khoản phải thiết lập xác thực 2 bước (2FA) trước khi sử dụng hệ thống.",
        ));
    }
    if session.auth_method == AuthMethod::BearerToken {
        let scopes = session.bearer_scopes.as_deref().unwrap_or(&[]);
        if !scopes_grant(scopes, required) {
            return Err(ApiError::forbidden(
                "The API token lacks the permission scopes required for this operation.",
            ));
        }
    }
    Ok(session)
}

pub async fn require_api_scope_for_mutation(
    headers: &HeaderMap,
    db: &SqlitePool,
    recovery: &crate::config::RecoveryState,
    required: ApiScope,
) -> ApiResult<SessionContext> {
    let session = require_api_scope(headers, db, required).await?;
    require_csrf(headers, &session)?;
    require_not_safe_mode_for_bearer(&session, recovery)?;
    Ok(session)
}

pub async fn require_admin_api_scope(
    headers: &HeaderMap,
    db: &SqlitePool,
    required: ApiScope,
) -> ApiResult<SessionContext> {
    let session = require_api_scope(headers, db, required).await?;
    if session.user.role != Role::Admin {
        return Err(ApiError::forbidden(
            "Chỉ quản trị viên mới có quyền thực hiện thao tác này.",
        ));
    }
    Ok(session)
}

pub async fn require_admin_api_scope_for_mutation(
    headers: &HeaderMap,
    db: &SqlitePool,
    recovery: &crate::config::RecoveryState,
    required: ApiScope,
) -> ApiResult<SessionContext> {
    let session = require_admin_api_scope(headers, db, required).await?;
    require_csrf(headers, &session)?;
    require_not_safe_mode_for_bearer(&session, recovery)?;
    Ok(session)
}

pub fn require_csrf(headers: &HeaderMap, session: &SessionContext) -> ApiResult<()> {
    if session.auth_method == AuthMethod::BearerToken {
        return Ok(());
    }
    let csrf_header = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::forbidden("CSRF token không hợp lệ hoặc bị thiếu."))?;
    if !verify_csrf_token(&session.csrf_token, csrf_header) {
        return Err(ApiError::forbidden(
            "CSRF token không hợp lệ hoặc bị thiếu.",
        ));
    }
    Ok(())
}

pub async fn require_admin(headers: &HeaderMap, db: &SqlitePool) -> ApiResult<SessionContext> {
    let session = require_session(headers, db).await?;
    if session.user.role != Role::Admin {
        return Err(ApiError::forbidden(
            "Chỉ quản trị viên mới có quyền thực hiện thao tác này.",
        ));
    }
    Ok(session)
}

/// Combined session + CSRF guard for authenticated mutations (`Admin` or `Editor`).
pub async fn require_session_with_csrf(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<SessionContext> {
    let session = require_session(headers, db).await?;
    require_csrf(headers, &session)?;
    Ok(session)
}

/// Combined Admin role + CSRF guard for administrative mutations (`Admin` only).
pub async fn require_admin_with_csrf(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<SessionContext> {
    let session = require_admin(headers, db).await?;
    require_csrf(headers, &session)?;
    Ok(session)
}

#[cfg(test)]
mod password_hashing_tests {
    use super::*;

    #[test]
    fn default_mode_always_uses_full_argon2_cost_and_verifies() {
        let hash = hash_password_with_fast_mode("CorrectHorse!1", false).expect("default hash");
        assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(verify_password("CorrectHorse!1", &hash));
        assert!(!verify_password("WrongPassword!1", &hash));
    }

    #[test]
    fn fast_mode_only_applies_to_debug_builds_and_verifies() {
        let hash = hash_password_with_fast_mode("CorrectHorse!1", true).expect("fast hash");
        if cfg!(debug_assertions) {
            assert!(hash.starts_with("$argon2id$v=19$m=8,t=1,p=1$"));
        } else {
            assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        }
        assert!(verify_password("CorrectHorse!1", &hash));
        assert!(!verify_password("WrongPassword!1", &hash));
    }
}
