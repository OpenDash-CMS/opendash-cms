use axum::{
    Json,
    body::Bytes,
    extract::{State, rejection::JsonRejection},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use opendash_core::hub::{HubPrepareUpdatesInput, HubPublishUpdatesInput, HubRollbackInput};

use crate::{
    app::AppState,
    auth::require_admin_with_csrf,
    error::{ApiError, ApiResult},
    routes::settings::no_store_headers,
};

pub async fn hub_updates_prepare(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let _actor = require_admin_with_csrf(&headers, &state.db).await?;
    let input: HubPrepareUpdatesInput = if body.is_empty() {
        HubPrepareUpdatesInput::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|_| ApiError::bad_request("Invalid JSON for prepare request."))?
    };
    let prepared = opendash_engine::hub::prepare_updates_feed(&state, input.expires_days).await?;
    Ok((no_store_headers(None), Json(prepared)).into_response())
}

pub async fn hub_updates_publish(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<HubPublishUpdatesInput>, JsonRejection>,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Hub Publisher mutations are disabled in Safe Mode.",
        ));
    }
    let Json(input) = payload.map_err(|r| ApiError(r.status(), r.body_text().into()))?;
    let published =
        opendash_engine::hub::publish_signed_updates_feed(&state, &actor, input).await?;
    Ok((no_store_headers(None), Json(published)).into_response())
}

pub async fn hub_updates_rollback(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<HubRollbackInput>, JsonRejection>,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Hub Publisher mutations are disabled in Safe Mode.",
        ));
    }
    let Json(input) = payload.map_err(|r| ApiError(r.status(), r.body_text().into()))?;
    let result = opendash_engine::hub::rollback_feed(&state, &actor, &input.feed).await?;
    Ok((no_store_headers(None), Json(result)).into_response())
}
