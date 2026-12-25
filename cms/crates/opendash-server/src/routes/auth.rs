use std::{net::SocketAddr, sync::LazyLock};

use crate::l10n::host_extractors::HostJson;
use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::admin_ui_slots::AuthGuardDecision;
use opendash_core::hooks::sanitize_plain_text;

use crate::{
    app::AppState,
    auth::{
        self, AuthInput, AuthResponse, AuthSetupInput, AuthUser, hash_password,
        hash_password_blocking,
        rate_limit::{AUTH_WINDOW, AuthRateLimiter, extract_client_ip, rate_limit_response},
        require_session_allow_mfa_setup, require_session_with_csrf_allow_mfa_setup,
        verify_password_blocking,
    },
    contact::normalize_peer_ip,
    error::{ApiError, ApiResult},
    storage::{
        auth as auth_storage,
        auth_security::{
            load_two_factor_policy_in_conn, policy_requires_2fa, profile::normalize_optional_email,
        },
    },
};

static DUMMY_AUTH_TIMING_HASH: LazyLock<String> = LazyLock::new(|| {
    hash_password("opendash-dummy-auth-timing-guard-v1")
        .unwrap_or_else(|_| "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into())
});

pub async fn auth_setup(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    HostJson(input): HostJson<AuthSetupInput>,
) -> ApiResult<StatusCode> {
    auth::validate_username(&input.username).map_err(ApiError::bad_request)?;
    auth::validate_password(&input.password).map_err(ApiError::bad_request)?;
    let email = normalize_optional_email(input.email.as_deref())?;

    let hash = hash_password_blocking(input.password).await?;
    let user_id = auth_storage::setup_initial_admin_with_email(
        &state.db,
        &input.username,
        &hash,
        email.as_deref(),
    )
    .await?;
    let summary = auth_storage::UserSummary {
        id: user_id,
        username: input.username,
        role: auth::Role::Admin,
        email,
        totp_enabled: false,
        version: 1,
        created_at: String::new(),
    };
    state.hooks.emit_user_after_create(lease, &summary, None);
    Ok(StatusCode::CREATED)
}

pub async fn auth_login(
    runtime_cfg: Option<axum::Extension<crate::config::RuntimeConfigV1>>,
    Extension(rate_limiter): Extension<AuthRateLimiter>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<AuthInput>,
) -> ApiResult<Response> {
    let db = state.db.clone();
    let client_ip = extract_client_ip(&headers, connect_info.as_ref());
    let ip_bucket = normalize_peer_ip(client_ip);
    let ip_key = format!("login_ip:{ip_bucket}");
    if let Err(retry) = rate_limiter.check_and_record(&ip_key, AUTH_WINDOW, 25) {
        return Ok(rate_limit_response(retry));
    }
    let user_key = format!(
        "login:{ip_bucket}:{}",
        input.username.trim().to_ascii_lowercase()
    );
    if let Err(retry) = rate_limiter.check_only(&user_key, AUTH_WINDOW, 10) {
        return Ok(rate_limit_response(retry));
    }

    let client_ip_str = Some(client_ip.to_string());
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|raw| sanitize_plain_text(raw, 256))
        .filter(|s| !s.is_empty());
    let invalid_creds = || ApiError::unauthorized("Tên đăng nhập hoặc mật khẩu không chính xác.");
    if input.username.is_empty()
        || input.username.len() > 32
        || input.password.is_empty()
        || input.password.len() > 128
    {
        return Err(invalid_creds());
    }
    let row = auth_storage::find_user_for_login(&db, &input.username).await?;

    let Some(record) = row else {
        let _ = verify_password_blocking(input.password, DUMMY_AUTH_TIMING_HASH.clone()).await;
        rate_limiter.record_hit(&user_key, AUTH_WINDOW);
        if let Ok(_lease) = state.coordinator.admit_mutation() {
            crate::activity::record_auth_activity(
                &db,
                None,
                &input.username,
                "login_failed",
                StatusCode::UNAUTHORIZED,
                client_ip_str.clone(),
            )
            .await;
        }
        state.hooks.emit_auth_login_failed(
            Some(input.username.trim()),
            "invalid_credentials",
            client_ip_str.as_deref(),
            user_agent.as_deref(),
        );
        return Err(invalid_creds());
    };
    if !verify_password_blocking(input.password, record.password_hash).await? {
        rate_limiter.record_hit(&user_key, AUTH_WINDOW);
        if let Ok(_lease) = state.coordinator.admit_mutation() {
            crate::activity::record_auth_activity(
                &db,
                Some(record.id),
                &record.username,
                "login_failed",
                StatusCode::UNAUTHORIZED,
                client_ip_str.clone(),
            )
            .await;
        }
        state.hooks.emit_auth_login_failed(
            Some(&record.username),
            "invalid_credentials",
            client_ip_str.as_deref(),
            user_agent.as_deref(),
        );
        return Err(invalid_creds());
    }
    let Some(role) = auth::Role::from_str(&record.role) else {
        state.hooks.emit_auth_login_failed(
            Some(&record.username),
            "invalid_credentials",
            client_ip_str.as_deref(),
            user_agent.as_deref(),
        );
        return Err(invalid_creds());
    };

    if !state.recovery.is_safe_mode()
        && let AuthGuardDecision::Reject { code, message } = state
            .hooks
            .dispatch_auth_before_login(
                record.id,
                &record.username,
                role.as_str(),
                record.totp_enabled,
                client_ip_str.as_deref(),
                user_agent.as_deref(),
            )
            .await
    {
        if let Ok(_lease) = state.coordinator.admit_mutation() {
            crate::activity::record_auth_activity(
                &db,
                Some(record.id),
                &record.username,
                "login_failed",
                StatusCode::FORBIDDEN,
                client_ip_str.clone(),
            )
            .await;
        }
        state.hooks.emit_auth_login_failed(
            Some(&record.username),
            "rejected_by_filter",
            client_ip_str.as_deref(),
            user_agent.as_deref(),
        );
        return Err(ApiError::forbidden(format!("{code}: {message}")));
    }

    let lease = state.coordinator.admit_mutation()?;
    rate_limiter.clear_key(&user_key);

    if record.totp_enabled {
        let challenge_token = auth::generate_random_token();
        let challenge_hash = auth::hash_token(&challenge_token);
        crate::storage::auth_security::totp::create_login_challenge(
            &db,
            record.id,
            record.version,
            &challenge_hash,
            client_ip_str.as_deref(),
            user_agent.as_deref(),
            auth::current_time_secs(),
        )
        .await?;
        drop(lease);
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Json(serde_json::json!({
                "mfa_required": true,
                "challenge_token": challenge_token,
                "expires_in_secs": crate::storage::auth_security::totp::LOGIN_CHALLENGE_TTL_SECS,
            })),
        )
            .into_response());
    }

    complete_cookie_session_login(
        &state,
        runtime_cfg.as_ref(),
        lease,
        record.id,
        record.username,
        role,
        record.version,
        record.email,
        record.totp_enabled,
        client_ip_str,
        user_agent,
        "login",
        "password",
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn complete_cookie_session_login(
    state: &AppState,
    runtime_cfg: Option<&axum::Extension<crate::config::RuntimeConfigV1>>,
    lease: crate::operations::MutationLease,
    user_id: i64,
    username: String,
    role: auth::Role,
    version: i64,
    email: Option<String>,
    totp_enabled: bool,
    client_ip_str: Option<String>,
    user_agent: Option<String>,
    activity_action: &str,
    method: &'static str,
) -> ApiResult<Response> {
    let db = &state.db;
    let mut policy_conn = db.acquire().await?;
    let policy = load_two_factor_policy_in_conn(&mut policy_conn).await?;
    drop(policy_conn);
    let totp_setup_required = policy_requires_2fa(role, policy.policy) && !totp_enabled;

    let session_token = auth::generate_random_token();
    let token_hash = auth::hash_token(&session_token);
    let csrf_token = auth::generate_random_token();
    let expires_at = auth::current_time_secs() + auth::SESSION_DURATION_SECS;

    if auth_storage::insert_session_with_meta(
        db,
        &token_hash,
        user_id,
        &csrf_token,
        expires_at,
        version,
        client_ip_str.as_deref(),
        user_agent.as_deref(),
        totp_setup_required,
    )
    .await?
    .is_none()
    {
        return Err(ApiError::unauthorized(
            "Tên đăng nhập hoặc mật khẩu không chính xác.",
        ));
    }

    crate::activity::record_auth_activity(
        db,
        Some(user_id),
        &username,
        activity_action,
        StatusCode::OK,
        client_ip_str.clone(),
    )
    .await;

    state.hooks.emit_auth_after_login(
        lease,
        user_id,
        &username,
        role.as_str(),
        totp_enabled,
        totp_setup_required,
        method,
        client_ip_str.as_deref(),
        user_agent.as_deref(),
    );

    let secure_cookie =
        runtime_cfg.is_some_and(|axum::Extension(cfg)| cfg.trusted_origin_is_https());
    let cookie_header = auth::session_cookie_header_with_secure(&session_token, secure_cookie);
    let site_instance_id = auth_storage::compute_site_instance_id(db).await;
    let html_policy = crate::storage::settings::effective_unfiltered_html_policy(
        db,
        &state.runtime_config.portable,
        state.recovery.is_safe_mode(),
    )
    .await;
    let hub_mode_enabled = opendash_engine::hub::is_hub_mode_enabled(state)
        .await
        .unwrap_or(false);
    let body = Json(AuthResponse {
        unfiltered_html_enabled: html_policy.allows_admin_role(role == auth::Role::Admin),
        unfiltered_html_policy: html_policy,
        user: AuthUser {
            id: user_id,
            username,
            role,
            email,
            totp_enabled,
            hub_mode_enabled,
        },
        csrf_token,
        site_instance_id,
        totp_setup_required,
        mfa_required: false,
        hub_mode_enabled,
    });

    Ok((
        [
            (header::SET_COOKIE, cookie_header),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        body,
    )
        .into_response())
}

pub async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AuthResponse>> {
    let session = require_session_allow_mfa_setup(&headers, &state.db).await?;
    let site_instance_id = auth_storage::compute_site_instance_id(&state.db).await;
    let html_policy = crate::storage::settings::effective_unfiltered_html_policy(
        &state.db,
        &state.runtime_config.portable,
        state.recovery.is_safe_mode(),
    )
    .await;
    let hub_mode_enabled = opendash_engine::hub::is_hub_mode_enabled(&state)
        .await
        .unwrap_or(false);
    let mut user = session.user;
    user.hub_mode_enabled = hub_mode_enabled;
    Ok(Json(AuthResponse {
        unfiltered_html_enabled: html_policy.allows_admin_role(user.role == auth::Role::Admin),
        unfiltered_html_policy: html_policy,
        totp_setup_required: session.mfa_setup_only,
        mfa_required: false,
        hub_mode_enabled,
        user,
        csrf_token: session.csrf_token,
        site_instance_id,
    }))
}

pub async fn auth_logout(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    runtime_cfg: Option<axum::Extension<crate::config::RuntimeConfigV1>>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_session_with_csrf_allow_mfa_setup(&headers, &state.db).await?;
    if session.auth_method == auth::AuthMethod::BearerToken {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    auth::delete_session(&state.db, &session.token_hash).await?;
    crate::activity::record_auth_activity(
        &state.db,
        Some(session.user.id),
        &session.user.username,
        "logout",
        StatusCode::NO_CONTENT,
        None,
    )
    .await;
    state.hooks.emit_auth_after_logout(
        lease,
        session.user.id,
        &session.user.username,
        session.user.role.as_str(),
    );
    let secure_cookie =
        runtime_cfg.is_some_and(|axum::Extension(cfg)| cfg.trusted_origin_is_https());
    let clear_cookie = auth::clear_session_cookie_header_with_secure(secure_cookie);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear_cookie)]).into_response())
}
