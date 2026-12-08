use axum::{
    Json,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};

use crate::{
    app::AppState,
    auth::{require_admin, require_session},
    error::ApiResult,
    l10n::host_extractors::{HostPath, HostQuery},
    routes::settings::no_store_headers,
    storage::commerce::{
        self as commerce_storage, AdminCommerceCustomersQuery, CommerceOverviewQuery,
    },
};

pub async fn get_commerce_overview_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<CommerceOverviewQuery>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let dto = commerce_storage::get_commerce_overview(&state.db, query.range.as_deref()).await?;
    Ok((no_store_headers(None), Json(dto)).into_response())
}

pub async fn list_commerce_customers_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<AdminCommerceCustomersQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let list = commerce_storage::list_admin_commerce_customers(&state.db, &query).await?;
    Ok((no_store_headers(None), Json(list)).into_response())
}

pub async fn get_commerce_customer_detail_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(customer_id): HostPath<i64>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let detail =
        commerce_storage::get_admin_commerce_customer_detail(&state.db, customer_id).await?;
    Ok((no_store_headers(None), Json(detail)).into_response())
}
