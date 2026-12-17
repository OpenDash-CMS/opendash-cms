use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::FlashSaleInput;
use serde_json::json;

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath},
    routes::settings::no_store_headers,
    storage::commerce as commerce_storage,
};

use super::admin_orders::{ensure_not_safe_mode, resolve_cas_version};

pub async fn list_flash_sales_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let items = commerce_storage::list_flash_sales(&state.db).await?;
    Ok((no_store_headers(None), Json(json!({ "items": items }))).into_response())
}

pub async fn get_flash_sale_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let detail = commerce_storage::get_flash_sale(&state.db, id)
        .await?
        .ok_or_else(|| {
            ApiError::not_found("flash_sale_not_found: Không tìm thấy chiến dịch Flash Sale.")
        })?;
    Ok((no_store_headers(Some(detail.version)), Json(detail)).into_response())
}

pub async fn create_flash_sale_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<FlashSaleInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let detail = commerce_storage::create_flash_sale(&state.db, &actor, input).await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((
        StatusCode::CREATED,
        no_store_headers(Some(detail.version)),
        Json(detail),
    )
        .into_response())
}

pub async fn update_flash_sale_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<FlashSaleInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = resolve_cas_version(&headers, input.expected_version)?;
    let detail =
        commerce_storage::update_flash_sale(&state.db, &actor, id, expected_version, input).await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((
        StatusCode::OK,
        no_store_headers(Some(detail.version)),
        Json(detail),
    )
        .into_response())
}

pub async fn delete_flash_sale_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    commerce_storage::delete_flash_sale(&state.db, &actor, id).await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((StatusCode::NO_CONTENT, no_store_headers(None)).into_response())
}
