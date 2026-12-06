use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    auth::{
        self, forbid_bearer_token, require_admin, require_admin_with_csrf,
        require_session_allow_mfa_setup, require_session_with_csrf_allow_mfa_setup,
    },
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostPath,
    routes::users::valid_user_id,
    storage::auth_security::sessions,
};

#[derive(Serialize)]
pub struct ProfileSessionsResponse {
    pub current_session_id: String,
    pub items: Vec<sessions::SessionSummary>,
}

#[derive(Serialize)]
pub struct AdminUserSessionsResponse {
    pub items: Vec<sessions::SessionSummary>,
}

#[derive(Serialize)]
pub struct RevokeSessionsResponse {
    pub revoked_count: u64,
}

pub async fn profile_sessions_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let actor = require_session_allow_mfa_setup(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let items = sessions::list_user_sessions(
        &db,
        actor.user.id,
        Some(&actor.session_id),
        auth::current_time_secs(),
    )
    .await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(ProfileSessionsResponse {
            current_session_id: actor.session_id,
            items,
        }),
    )
        .into_response())
}

pub async fn profile_session_revoke(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(session_id): HostPath<String>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf_allow_mfa_setup(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let removed = sessions::revoke_own_session(&db, actor.user.id, &session_id).await?;
    if !removed {
        return Err(ApiError::not_found("Không tìm thấy phiên đăng nhập."));
    }
    crate::activity::record_session_activity(
        &db,
        &actor,
        "auth",
        "session_revoked",
        Some("session"),
        Some(&session_id),
        None,
        None,
        StatusCode::NO_CONTENT,
        None,
    )
    .await;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}

pub async fn profile_sessions_revoke_others(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf_allow_mfa_setup(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    let revoked_count =
        sessions::revoke_other_sessions(&db, actor.user.id, &actor.session_id).await?;
    crate::activity::record_session_activity(
        &db,
        &actor,
        "auth",
        "sessions_revoked_others",
        Some("user"),
        Some(&actor.user.id.to_string()),
        Some(&actor.user.username),
        None,
        StatusCode::OK,
        Some(serde_json::json!({ "revoked_count": revoked_count })),
    )
    .await;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(RevokeSessionsResponse { revoked_count }),
    )
        .into_response())
}

pub async fn admin_user_sessions_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let items = sessions::list_user_sessions(&db, id, None, auth::current_time_secs()).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(AdminUserSessionsResponse { items }),
    )
        .into_response())
}

pub async fn admin_user_session_revoke(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((id, session_id)): HostPath<(i64, String)>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let removed = sessions::admin_revoke_user_session(&db, &actor, id, &session_id).await?;
    if !removed {
        return Err(ApiError::not_found("Không tìm thấy phiên đăng nhập."));
    }
    crate::activity::record_session_activity(
        &db,
        &actor,
        "auth",
        "admin_session_revoked",
        Some("user"),
        Some(&id.to_string()),
        None,
        None,
        StatusCode::NO_CONTENT,
        Some(serde_json::json!({ "session_id": session_id })),
    )
    .await;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}

pub async fn admin_user_sessions_revoke_all(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    forbid_bearer_token(&actor)?;
    valid_user_id(id)?;
    let revoked_count = sessions::admin_revoke_all_user_sessions(&db, &actor, id).await?;
    crate::activity::record_session_activity(
        &db,
        &actor,
        "auth",
        "admin_sessions_revoked_all",
        Some("user"),
        Some(&id.to_string()),
        None,
        None,
        StatusCode::OK,
        Some(serde_json::json!({ "revoked_count": revoked_count })),
    )
    .await;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(RevokeSessionsResponse { revoked_count }),
    )
        .into_response())
}
