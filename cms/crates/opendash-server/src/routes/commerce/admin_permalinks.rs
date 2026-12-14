use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::StorefrontSlugsV1;

use crate::{
    app::AppState,
    auth::{forbid_bearer_token, require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostJson,
    routes::settings::{no_store_headers, parse_if_match},
    storage::{permalinks::PermalinkPutError, settings as settings_storage},
};

pub async fn get_commerce_permalinks_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let snapshot = settings_storage::get_commerce_permalinks(&state.db).await?;
    Ok((no_store_headers(Some(snapshot.version)), Json(snapshot)).into_response())
}

pub async fn put_commerce_permalinks_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<StorefrontSlugsV1>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; không thể lưu đường dẫn Commerce.",
        ));
    }
    let expected = parse_if_match(&headers)?;
    match settings_storage::save_commerce_permalinks(&state.db, &actor, expected, input).await {
        Ok(saved) => Ok((no_store_headers(Some(saved.version)), Json(saved)).into_response()),
        Err(PermalinkPutError::Conflicts(payload)) => Ok((
            StatusCode::CONFLICT,
            [(header::CACHE_CONTROL, "no-store")],
            Json(payload),
        )
            .into_response()),
        Err(PermalinkPutError::Api(err)) => Err(err),
    }
}
