use crate::l10n::host_extractors::HostJson;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{
        self, AuthInput, AuthResponse, AuthUser, hash_password_blocking, require_session,
        require_session_with_csrf, verify_password_blocking,
    },
    error::{ApiError, ApiResult},
    storage::auth as auth_storage,
};

pub async fn auth_setup(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    HostJson(input): HostJson<AuthInput>,
) -> ApiResult<StatusCode> {
    auth::validate_username(&input.username).map_err(ApiError::bad_request)?;
    auth::validate_password(&input.password).map_err(ApiError::bad_request)?;

    let hash = hash_password_blocking(input.password).await?;
    auth_storage::setup_initial_admin(&db, &input.username, &hash).await?;
    Ok(StatusCode::CREATED)
}

pub async fn auth_login(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    runtime_cfg: Option<axum::Extension<crate::config::RuntimeConfigV1>>,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<AuthInput>,
) -> ApiResult<Response> {
    let db = state.db.clone();
    let client_ip = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let invalid_creds = || ApiError::unauthorized("Tên đăng nhập hoặc mật khẩu không chính xác.");
    if input.username.is_empty()
        || input.username.len() > 32
        || input.password.is_empty()
        || input.password.len() > 128
    {
        return Err(invalid_creds());
    }
    let row = auth_storage::find_user_by_username(&db, &input.username).await?;

    let Some((id, username, password_hash, role_str, version)) = row else {
        crate::activity::record_auth_activity(
            &db,
            None,
            &input.username,
            "login_failed",
            StatusCode::UNAUTHORIZED,
            client_ip,
        )
        .await;
        return Err(invalid_creds());
    };
    if !verify_password_blocking(input.password, password_hash).await? {
        crate::activity::record_auth_activity(
            &db,
            Some(id),
            &username,
            "login_failed",
            StatusCode::UNAUTHORIZED,
            client_ip,
        )
        .await;
        return Err(invalid_creds());
    }
    let role = auth::Role::from_str(&role_str).ok_or_else(invalid_creds)?;

    let session_token = auth::generate_random_token();
    let token_hash = auth::hash_token(&session_token);
    let csrf_token = auth::generate_random_token();
    let expires_at = auth::current_time_secs() + auth::SESSION_DURATION_SECS;

    if !auth_storage::insert_session(&db, &token_hash, id, &csrf_token, expires_at, version).await?
    {
        return Err(invalid_creds());
    }

    crate::activity::record_auth_activity(
        &db,
        Some(id),
        &username,
        "login",
        StatusCode::OK,
        client_ip,
    )
    .await;

    let secure_cookie =
        runtime_cfg.is_some_and(|axum::Extension(cfg)| cfg.trusted_origin_is_https());
    let cookie_header = auth::session_cookie_header_with_secure(&session_token, secure_cookie);
    let site_instance_id = auth_storage::compute_site_instance_id(&db).await;
    let html_policy = crate::storage::settings::effective_unfiltered_html_policy(
        &db,
        &state.runtime_config.portable,
        state.recovery.is_safe_mode(),
    )
    .await;
    let body = Json(AuthResponse {
        unfiltered_html_enabled: html_policy.allows_admin_role(role == auth::Role::Admin),
        unfiltered_html_policy: html_policy,
        user: AuthUser { id, username, role },
        csrf_token,
        site_instance_id,
    });

    Ok(([(header::SET_COOKIE, cookie_header)], body).into_response())
}

pub async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AuthResponse>> {
    let session = require_session(&headers, &state.db).await?;
    let site_instance_id = auth_storage::compute_site_instance_id(&state.db).await;
    let html_policy = crate::storage::settings::effective_unfiltered_html_policy(
        &state.db,
        &state.runtime_config.portable,
        state.recovery.is_safe_mode(),
    )
    .await;
    Ok(Json(AuthResponse {
        unfiltered_html_enabled: html_policy
            .allows_admin_role(session.user.role == auth::Role::Admin),
        unfiltered_html_policy: html_policy,
        user: session.user,
        csrf_token: session.csrf_token,
        site_instance_id,
    }))
}

pub async fn auth_logout(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    runtime_cfg: Option<axum::Extension<crate::config::RuntimeConfigV1>>,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_session_with_csrf(&headers, &db).await?;
    if session.auth_method == auth::AuthMethod::BearerToken {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    auth::delete_session(&db, &session.token_hash).await?;
    crate::activity::record_auth_activity(
        &db,
        Some(session.user.id),
        &session.user.username,
        "logout",
        StatusCode::NO_CONTENT,
        None,
    )
    .await;
    let secure_cookie =
        runtime_cfg.is_some_and(|axum::Extension(cfg)| cfg.trusted_origin_is_https());
    let clear_cookie = auth::clear_session_cookie_header_with_secure(secure_cookie);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear_cookie)]).into_response())
}
