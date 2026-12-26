use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use opendash_core::{
    api_auth::ApiScope,
    hub::{HubFullSyncReport, HubStatusResponse},
};
use serde::Deserialize;

use crate::{
    app::AppState,
    auth::{require_admin_api_scope, require_admin_api_scope_for_mutation},
    routes::{cloud_library::no_store_headers, hub::MAX_HUB_ACTION_JSON_BYTES},
};

use super::{ApiV1Error, record_bearer_audit};

#[derive(Debug, Default, Deserialize)]
struct HubSyncInput {
    #[serde(default)]
    force: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/hub/status", get(get_hub_status))
        .route(
            "/api/v1/hub/sync",
            post(trigger_hub_sync).layer(DefaultBodyLimit::max(MAX_HUB_ACTION_JSON_BYTES)),
        )
}

async fn get_hub_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<(HeaderMap, Json<HubStatusResponse>), ApiV1Error> {
    let actor = require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiV1Error::from(crate::error::ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        )));
    }
    let resp = opendash_engine::hub::get_hub_status(&state).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/hub/status",
        StatusCode::OK,
    )
    .await;
    Ok((no_store_headers(), Json(resp)))
}

async fn trigger_hub_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(HeaderMap, Json<HubFullSyncReport>), ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentPublish,
    )
    .await?;
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiV1Error::from(crate::error::ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        )));
    }
    let input = if body.iter().all(|b| b.is_ascii_whitespace()) {
        HubSyncInput::default()
    } else {
        serde_json::from_slice::<HubSyncInput>(&body)
            .map_err(|e| ApiV1Error::bad_request(format!("Invalid hub sync JSON body: {e}")))?
    };
    let report = opendash_engine::hub::run_full_hub_sync(&state, input.force).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/hub/sync",
        StatusCode::OK,
    )
    .await;
    Ok((no_store_headers(), Json(report)))
}
