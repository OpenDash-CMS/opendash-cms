use axum::{
    Json,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};

use crate::{
    app::AppState,
    auth::require_admin,
    error::{ApiError, ApiResult},
    routes::settings::no_store_headers,
};

pub async fn hub_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let _admin = require_admin(&headers, &state.db).await?;
    let status = opendash_engine::hub::get_hub_status(&state).await?;
    Ok((no_store_headers(None), Json(status)).into_response())
}
