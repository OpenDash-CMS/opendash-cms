use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

use crate::{
    app::AppState,
    auth::{require_session, require_session_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostQuery},
    routes::settings::{no_store_headers, parse_if_match},
    storage::commerce::{self as commerce_storage, AdjustInventoryInput, InventoryLedgerQuery},
};

fn resolve_cas_version(headers: &HeaderMap, body_expected: Option<i64>) -> ApiResult<i64> {
    if headers.contains_key(axum::http::header::IF_MATCH) {
        let hdr_ver = parse_if_match(headers)?;
        if let Some(body_ver) = body_expected
            && body_ver != hdr_ver
        {
            return Err(ApiError::precondition_failed(
                "Phiên bản tồn kho biến thể không khớp giữa If-Match và body.",
            ));
        }
        return Ok(hdr_ver);
    }
    body_expected.ok_or_else(|| {
        ApiError::precondition_required("Thiếu header If-Match hoặc trường expected_version.")
    })
}

pub async fn list_inventory_ledger_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<InventoryLedgerQuery>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let res = commerce_storage::list_inventory_ledger(&state.db, &query).await?;
    Ok((no_store_headers(None), Json(res)).into_response())
}

pub async fn adjust_inventory_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<AdjustInventoryInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    let expected_version = resolve_cas_version(&headers, input.expected_version)?;
    let res =
        commerce_storage::adjust_variant_stock(&state.db, &actor, expected_version, input).await?;
    if let Some(payload) = res.low_stock_hook.clone() {
        state
            .hooks
            .spawn_commerce_custom_hook("commerce/low_stock", payload, lease);
    }
    Ok((
        StatusCode::OK,
        no_store_headers(Some(res.version)),
        Json(res),
    )
        .into_response())
}
