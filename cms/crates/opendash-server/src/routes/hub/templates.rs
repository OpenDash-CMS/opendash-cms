use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};

use super::extract_zip_and_optional_kind;
use crate::{
    app::AppState,
    auth::require_admin_with_csrf,
    error::{ApiError, ApiResult},
    routes::settings::no_store_headers,
};

pub async fn hub_templates_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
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
    let report = opendash_engine::hub::sync_cloud_feed_from_db(&state).await?;
    let _ = opendash_engine::storage::hub::record_hub_activity(
        &state.db,
        &actor,
        "hub_templates_sync",
        Some("cloud_feed"),
        Some(&report.generation),
        None,
        serde_json::to_value(&report).ok(),
    )
    .await;
    Ok((no_store_headers(None), Json(report)).into_response())
}

pub async fn hub_templates_import_zip(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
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
    let (zip_bytes, _) = extract_zip_and_optional_kind(&headers, &body)?;
    let res = opendash_engine::hub::import_cloud_template_zip(&state, &actor, zip_bytes).await?;
    Ok((no_store_headers(None), Json(res)).into_response())
}
