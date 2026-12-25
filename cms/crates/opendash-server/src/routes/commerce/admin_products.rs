use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::ProductCommerceInput;

use crate::{
    app::AppState,
    auth::{require_session, require_session_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath, HostQuery},
    routes::settings::no_store_headers,
    storage::commerce::{self as commerce_storage, AdminCommerceProductQuery},
};

fn parse_optional_if_match(headers: &HeaderMap) -> ApiResult<Option<i64>> {
    let Some(raw) = headers.get(header::IF_MATCH) else {
        return Ok(None);
    };
    let s = raw
        .to_str()
        .map_err(|_| ApiError::bad_request("If-Match không hợp lệ."))?
        .trim();
    let inner = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(s);
    let num = inner
        .strip_prefix("cv")
        .or_else(|| inner.strip_prefix('v'))
        .unwrap_or(inner)
        .parse::<i64>()
        .map_err(|_| ApiError::bad_request("If-Match sản phẩm không đúng định dạng."))?;
    Ok(Some(num))
}

pub async fn list_commerce_products_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<AdminCommerceProductQuery>,
) -> ApiResult<Response> {
    let _session = require_session(&headers, &state.db).await?;
    let list = commerce_storage::list_admin_commerce_products(&state.db, &query).await?;
    Ok((no_store_headers(None), Json(list)).into_response())
}

pub async fn get_product_commerce_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
) -> ApiResult<Response> {
    let _session = require_session(&headers, &state.db).await?;
    let detail = commerce_storage::get_product_commerce(&state.db, entry_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy dữ liệu thương mại của sản phẩm."))?;
    Ok((no_store_headers(Some(detail.meta.version)), Json(detail)).into_response())
}

pub async fn put_product_commerce_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
    HostJson(input): HostJson<ProductCommerceInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    let if_match = parse_optional_if_match(&headers)?;
    let (detail, low_stock_hooks) = commerce_storage::save_product_commerce_with_hooks(
        &state.db, &actor, entry_id, &input, if_match,
    )
    .await?;
    for payload in low_stock_hooks {
        state
            .hooks
            .spawn_commerce_custom_hook("commerce/low_stock", payload, lease.clone());
    }
    Ok((no_store_headers(Some(detail.meta.version)), Json(detail)).into_response())
}

pub async fn bulk_commerce_products_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<commerce_storage::BulkCommerceProductsInput>,
) -> ApiResult<Response> {
    let actor = crate::auth::require_session_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    let res = commerce_storage::bulk_commerce_products(&state.db, &actor, input).await?;
    Ok((
        axum::http::StatusCode::OK,
        no_store_headers(None),
        Json(res),
    )
        .into_response())
}

pub async fn quick_update_variant_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(variant_id): HostPath<i64>,
    HostJson(input): HostJson<commerce_storage::QuickVariantUpdateInput>,
) -> ApiResult<Response> {
    let actor = crate::auth::require_session_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    let expected_version = if headers.contains_key(axum::http::header::IF_MATCH) {
        let hdr_ver = crate::routes::settings::parse_if_match(&headers)?;
        if let Some(body_ver) = input.expected_version
            && body_ver != hdr_ver
        {
            return Err(ApiError::precondition_failed(
                "Phiên bản biến thể không khớp giữa If-Match và body.",
            ));
        }
        hdr_ver
    } else {
        input.expected_version.ok_or_else(|| {
            ApiError::precondition_required("Thiếu header If-Match hoặc trường expected_version.")
        })?
    };
    let res = commerce_storage::quick_update_variant(
        &state.db,
        &actor,
        variant_id,
        expected_version,
        input,
    )
    .await?;
    if let Some(payload) = res.low_stock_hook.clone() {
        state
            .hooks
            .spawn_commerce_custom_hook("commerce/low_stock", payload, lease);
    }
    Ok((
        axum::http::StatusCode::OK,
        no_store_headers(Some(res.version)),
        Json(res),
    )
        .into_response())
}
