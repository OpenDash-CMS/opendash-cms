use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use crate::{
    app::AppState,
    auth::{
        self, forbid_bearer_token,
        rate_limit::{AUTH_WINDOW, AuthRateLimiter, extract_client_ip, rate_limit_response},
        require_session_allow_mfa_setup, require_session_with_csrf,
        require_session_with_csrf_allow_mfa_setup, verify_password_blocking,
    },
    contact::normalize_peer_ip,
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostJson,
    routes::auth::complete_cookie_session_login,
    secrets::AuthSecretStore,
    storage::{auth as auth_storage, auth_security::totp as totp_store},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login2faInput {
    pub challenge_token: String,
    pub code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoFactorPasswordInput {
    pub current_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoFactorCodeInput {
    pub code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoFactorPasswordCodeInput {
    pub current_password: String,
    pub code: String,
}

#[derive(Serialize)]
pub struct TwoFactorSetupResponse {
    pub secret_base32: String,
    pub otpauth_uri: String,
    pub qr_svg: String,
}

#[derive(Serialize)]
pub struct TwoFactorConfirmResponse {
    pub enabled: bool,
    pub recovery_codes: Vec<String>,
}

#[derive(Serialize)]
pub struct TwoFactorDisableResponse {
    pub enabled: bool,
}

#[derive(Serialize)]
pub struct TwoFactorRecoveryRegenerateResponse {
    pub recovery_codes: Vec<String>,
}

async fn verify_actor_current_password(
    db: &sqlx::SqlitePool,
    user_id: i64,
    current_password: &str,
) -> ApiResult<()> {
    let stored_hash = auth_storage::load_user_password_hash(db, user_id).await?;
    if !verify_password_blocking(current_password.to_owned(), stored_hash).await? {
        return Err(ApiError::forbidden(
            "invalid_current_password: Mật khẩu hiện tại không đúng.",
        ));
    }
    Ok(())
}

pub async fn auth_login_2fa(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    Extension(rate_limiter): Extension<AuthRateLimiter>,
    Extension(auth_secrets): Extension<AuthSecretStore>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<Login2faInput>,
) -> ApiResult<Response> {
    let client_ip = extract_client_ip(&headers, connect_info.as_ref());
    let client_ip_str = client_ip.to_string();
    let ip_bucket = normalize_peer_ip(client_ip);
    if let Err(retry) =
        rate_limiter.check_and_record(&format!("login_2fa:{ip_bucket}"), AUTH_WINDOW, 10)
    {
        return Ok(rate_limit_response(retry));
    }

    let header_ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|raw| opendash_core::hooks::sanitize_plain_text(raw, 256))
        .filter(|s| !s.is_empty());

    let token = input.challenge_token.trim();
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        state.hooks.emit_auth_login_failed(
            None,
            "invalid_2fa",
            Some(&client_ip_str),
            header_ua.as_deref(),
        );
        return Err(ApiError::unauthorized(
            "invalid_2fa_challenge: Phiên xác thực 2 bước không hợp lệ hoặc đã hết hạn.",
        ));
    }
    let challenge_hash = auth::hash_token(token);
    let now_secs = auth::current_time_secs();

    let verified = match crate::storage::auth_security::totp_challenges::verify_and_consume_login_challenge_with_context(
        &state.db,
        &auth_secrets,
        &challenge_hash,
        &input.code,
        now_secs,
    )
    .await
    {
        Ok(user) => user,
        Err(failure) => {
            crate::activity::record_auth_activity(
                &state.db,
                None,
                failure.username.as_deref().unwrap_or("2fa_challenge"),
                "login_2fa_failed",
                StatusCode::UNAUTHORIZED,
                Some(client_ip_str.clone()),
            )
            .await;
            state.hooks.emit_auth_login_failed(
                failure.username.as_deref(),
                "invalid_2fa",
                Some(&client_ip_str),
                header_ua.as_deref(),
            );
            return Err(failure.error);
        }
    };

    rate_limiter.clear_key(&format!(
        "login:{ip_bucket}:{}",
        verified.username.to_ascii_lowercase()
    ));

    let ip_str = verified.ip_address.or(Some(client_ip_str));
    let user_agent = verified.user_agent.or(header_ua);

    complete_cookie_session_login(
        &state,
        runtime_cfg.as_ref(),
        lease,
        verified.id,
        verified.username,
        verified.role,
        verified.version,
        verified.email,
        true,
        ip_str,
        user_agent,
        "login_2fa",
        "totp",
    )
    .await
}

pub async fn profile_2fa_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let actor = require_session_allow_mfa_setup(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    let status =
        totp_store::get_two_factor_status(&state.db, actor.user.id, actor.user.role).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(status)).into_response())
}

pub async fn profile_2fa_setup(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(auth_secrets): Extension<AuthSecretStore>,
    headers: HeaderMap,
    HostJson(input): HostJson<TwoFactorPasswordInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf_allow_mfa_setup(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    verify_actor_current_password(&state.db, actor.user.id, &input.current_password).await?;

    let status =
        totp_store::get_two_factor_status(&state.db, actor.user.id, actor.user.role).await?;
    if status.enabled {
        return Err(ApiError::conflict(
            "two_factor_already_enabled: Tài khoản đã bật xác thực 2 bước (2FA).",
        ));
    }

    let secret_b32 = totp_store::generate_totp_secret_b32();
    let secret_ref = auth_secrets.write_totp_secret(&secret_b32)?;

    let site_title = crate::storage::settings::get_general_for_locale(&state.db, None)
        .await
        .map(|g| g.site_title)
        .unwrap_or_else(|_| "OpenDash".to_owned());
    let otpauth_uri = match opendash_core::totp::build_otpauth_uri(
        &site_title,
        &actor.user.username,
        &secret_b32,
    ) {
        Ok(u) => u,
        Err(_) => {
            auth_secrets.remove_totp_secret(secret_ref.as_str());
            return Err(ApiError::internal("Không thể khởi tạo URI xác thực 2FA."));
        }
    };
    let qr_svg = match opendash_core::totp_qr::render_qr_svg(&otpauth_uri) {
        Ok(svg) => svg,
        Err(_) => {
            auth_secrets.remove_totp_secret(secret_ref.as_str());
            return Err(ApiError::internal("Không thể tạo mã QR xác thực 2FA."));
        }
    };

    let prev_pending = totp_store::save_pending_totp_secret_ref(
        &state.db,
        &auth_secrets,
        actor.user.id,
        secret_ref.as_str(),
    )
    .await?;
    if let Some(prev) = prev_pending
        && prev != secret_ref.as_str()
    {
        auth_secrets.remove_totp_secret(&prev);
    }

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(TwoFactorSetupResponse {
            secret_base32: secret_b32,
            otpauth_uri,
            qr_svg,
        }),
    )
        .into_response())
}

pub async fn profile_2fa_confirm(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(auth_secrets): Extension<AuthSecretStore>,
    headers: HeaderMap,
    HostJson(input): HostJson<TwoFactorCodeInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf_allow_mfa_setup(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    let recovery_codes = totp_store::confirm_totp_setup(
        &state.db,
        &auth_secrets,
        &actor,
        &input.code,
        auth::current_time_secs(),
    )
    .await?;
    crate::activity::record_session_activity(
        &state.db,
        &actor,
        "auth",
        "2fa_enabled",
        Some("user"),
        Some(&actor.user.id.to_string()),
        Some(&actor.user.username),
        None,
        StatusCode::OK,
        None,
    )
    .await;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(TwoFactorConfirmResponse {
            enabled: true,
            recovery_codes,
        }),
    )
        .into_response())
}

pub async fn profile_2fa_disable(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(auth_secrets): Extension<AuthSecretStore>,
    headers: HeaderMap,
    HostJson(input): HostJson<TwoFactorPasswordCodeInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    verify_actor_current_password(&state.db, actor.user.id, &input.current_password).await?;
    totp_store::disable_totp(
        &state.db,
        &auth_secrets,
        &actor,
        &input.code,
        auth::current_time_secs(),
    )
    .await?;
    crate::activity::record_session_activity(
        &state.db,
        &actor,
        "auth",
        "2fa_disabled",
        Some("user"),
        Some(&actor.user.id.to_string()),
        Some(&actor.user.username),
        None,
        StatusCode::OK,
        None,
    )
    .await;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(TwoFactorDisableResponse { enabled: false }),
    )
        .into_response())
}

pub async fn profile_2fa_recovery_regenerate(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(auth_secrets): Extension<AuthSecretStore>,
    headers: HeaderMap,
    HostJson(input): HostJson<TwoFactorPasswordCodeInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    verify_actor_current_password(&state.db, actor.user.id, &input.current_password).await?;
    let recovery_codes = totp_store::regenerate_recovery_codes(
        &state.db,
        &auth_secrets,
        &actor,
        &input.code,
        auth::current_time_secs(),
    )
    .await?;
    crate::activity::record_session_activity(
        &state.db,
        &actor,
        "auth",
        "2fa_recovery_regenerated",
        Some("user"),
        Some(&actor.user.id.to_string()),
        Some(&actor.user.username),
        None,
        StatusCode::OK,
        None,
    )
    .await;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(TwoFactorRecoveryRegenerateResponse { recovery_codes }),
    )
        .into_response())
}
