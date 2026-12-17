use std::time::Duration;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
    storage::commerce::ProductCatalogQuery,
};

use super::rate_limit;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PublicCatalogQueryParams {
    pub q: Option<String>,
    pub category: Option<String>,
    pub tag: Option<String>,
    pub sort: Option<String>,
    pub in_stock: Option<String>,
    pub on_sale: Option<String>,
    pub flash_sale_only: Option<String>,
    pub locale: Option<String>,
    pub limit: Option<i64>,
}

fn parse_bool_flag(raw: &Option<String>) -> ApiResult<Option<bool>> {
    match clean_opt(raw).as_deref() {
        Some("1") | Some("true") => Ok(Some(true)),
        Some("0") | Some("false") => Ok(Some(false)),
        Some(_) => Err(ApiError::bad_request("Giá trị query không hợp lệ.")),
        None => Ok(None),
    }
}

fn clean_opt(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Serves public read-only catalog search/filter JSON for `core/product-search`.
pub async fn list_public_catalog_products_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<super::PublicCatalogRateLimiter>,
    connect_info: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    axum::extract::RawQuery(raw): axum::extract::RawQuery,
    Query(params): Query<PublicCatalogQueryParams>,
) -> ApiResult<Response> {
    if !crate::storage::settings::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    let ip = rate_limit::peer_ip_key(connect_info.as_ref());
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

    let clean_q = clean_opt(&params.q);
    if clean_q.as_ref().is_some_and(|s| s.chars().count() > 120) {
        return Err(ApiError::bad_request("Giá trị query không hợp lệ."));
    }
    let clean_sort = clean_opt(&params.sort);
    if clean_sort
        .as_deref()
        .is_some_and(|s| !matches!(s, "newest" | "price_asc" | "price_desc" | "best_selling"))
    {
        return Err(ApiError::bad_request("Giá trị query không hợp lệ."));
    }
    let in_stock = parse_bool_flag(&params.in_stock)?;
    let on_sale = parse_bool_flag(&params.on_sale)?;
    let flash_sale_only = parse_bool_flag(&params.flash_sale_only)?;

    let default_locale = crate::storage::settings::get_default_locale_code(&state.db).await?;
    let resolved_locale = match clean_opt(&params.locale).as_deref() {
        Some(l) => crate::storage::settings::resolve_requested_locale(&state.db, Some(l)).await?,
        None => default_locale.clone(),
    };
    let catalog_q = ProductCatalogQuery {
        selection: crate::storage::commerce::attribute_filters::Selection::parse(
            raw.as_deref().unwrap_or_default(),
        )?,
        locale: Some(resolved_locale.clone()),
        category: clean_opt(&params.category),
        tag: clean_opt(&params.tag),
        q: clean_q,
        in_stock,
        on_sale,
        flash_sale_only,
        sort: clean_sort,
        page: Some(1),
        limit: Some(params.limit.unwrap_or(8).clamp(1, 12)),
        ..ProductCatalogQuery::default()
    };
    let page = crate::storage::commerce::query_public_products(&state.db, &catalog_q).await?;
    let (comm_settings, _) = crate::storage::settings::get_commerce_settings(&state.db).await?;
    let prefix = if resolved_locale == default_locale {
        String::new()
    } else {
        format!("/{resolved_locale}")
    };
    let shop_url = comm_settings
        .slugs
        .url_for(&prefix, opendash_core::commerce::StorefrontSlugRole::Shop);
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "items": page.items, "total": page.total, "shop_url": shop_url })),
    )
        .into_response())
}
