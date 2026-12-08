use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::CommerceCsvImportRequest;

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostJson,
    routes::settings::no_store_headers,
    storage::commerce as commerce_storage,
};

fn csv_download_response(filename: &str, body: String) -> ApiResult<Response> {
    let disp = format!("attachment; filename=\"{filename}\"");
    let mut resp = (StatusCode::OK, body).into_response();
    let hdrs = resp.headers_mut();
    hdrs.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    hdrs.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disp).map_err(|_| ApiError::internal("Header CSV không hợp lệ."))?,
    );
    hdrs.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    hdrs.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(resp)
}

pub async fn export_products_csv_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let csv = commerce_storage::export_products_csv(&state.db).await?;
    csv_download_response("opendash-products.csv", csv)
}

pub async fn export_orders_csv_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let csv = commerce_storage::export_orders_csv(&state.db).await?;
    csv_download_response("opendash-orders.csv", csv)
}

pub async fn import_products_csv_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(req): HostJson<CommerceCsvImportRequest>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    let report = commerce_storage::import_products_csv(&state.db, &actor, req).await?;
    Ok((StatusCode::OK, no_store_headers(None), Json(report)).into_response())
}
