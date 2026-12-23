use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    routes::settings::no_store_headers,
};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use opendash_engine::hub::{is_hub_mode_enabled, publish_v2};
async fn check(state: &AppState) -> ApiResult<()> {
    if !is_hub_mode_enabled(state).await? {
        return Err(ApiError::not_found("Hub Publisher is not enabled"));
    }
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable("Hub publisher paused"));
    }
    Ok(())
}
pub async fn prepare(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    check(&state).await?;
    require_admin_with_csrf(&headers, &state.db).await?;
    let input = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("Invalid V2 preparation request"))?;
    Ok((
        no_store_headers(None),
        Json(publish_v2::prepare(&state, input).await?),
    )
        .into_response())
}
pub async fn publish(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    check(&state).await?;
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    let input = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("Invalid V2 publication request"))?;
    Ok((
        no_store_headers(None),
        Json(publish_v2::publish(&state, &actor, input).await?),
    )
        .into_response())
}
pub async fn status(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if !is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found("Hub Publisher is not enabled"));
    }
    require_admin(&headers, &state.db).await?;
    Ok((
        no_store_headers(None),
        Json(publish_v2::status(&state).await?),
    )
        .into_response())
}
