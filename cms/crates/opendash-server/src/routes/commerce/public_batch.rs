use std::time::Duration;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostPath, HostQuery},
    routes::settings::no_store_headers,
    storage::commerce as commerce_storage,
};

use super::rate_limit;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PublicProductDetailQuery {
    pub locale: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PublicProductBatchQuery {
    pub ids: String,
    pub locale: Option<String>,
}

fn check_public_catalog_rate(
    rate_limiter: &super::PublicCatalogRateLimiter,
    connect_info: Option<&Extension<ConnectInfo<std::net::SocketAddr>>>,
) -> ApiResult<()> {
    let ip = rate_limit::peer_ip_key(connect_info);
    if rate_limiter
        .0
        .check_and_record(
            &format!("commerce:public_catalog:{ip}"),
            120,
            Duration::from_secs(60),
        )
        .is_err()
    {
        return Err(ApiError::too_many_requests(
            "rate_limited: Thao tác quá nhanh, vui lòng thử lại sau.",
        ));
    }
    Ok(())
}

pub async fn get_public_product_detail_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<super::PublicCatalogRateLimiter>,
    connect_info: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    HostPath(entry_id): HostPath<i64>,
    HostQuery(query): HostQuery<PublicProductDetailQuery>,
) -> ApiResult<Response> {
    if !crate::storage::settings::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    check_public_catalog_rate(&rate_limiter, connect_info.as_ref())?;
    let Some((product, attributes)) = commerce_storage::load_public_product_detail(
        &state.db,
        entry_id,
        query.locale.as_deref(),
    )
    .await?
    else {
        return Err(ApiError::not_found(
            "product_not_found: Không tìm thấy sản phẩm đang xuất bản.",
        ));
    };
    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({
            "product": product,
            "attributes": attributes,
        })),
    )
        .into_response())
}

pub async fn get_public_products_batch_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<super::PublicCatalogRateLimiter>,
    connect_info: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    HostQuery(query): HostQuery<PublicProductBatchQuery>,
) -> ApiResult<Response> {
    if !crate::storage::settings::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    check_public_catalog_rate(&rate_limiter, connect_info.as_ref())?;
    let ids =
        opendash_core::commerce::parse_batch_product_ids(&query.ids).map_err(ApiError::bad_request)?;
    let items = commerce_storage::load_public_products_batch(
        &state.db,
        &ids,
        query.locale.as_deref(),
    )
    .await?;
    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({ "items": items })),
    )
        .into_response())
}
