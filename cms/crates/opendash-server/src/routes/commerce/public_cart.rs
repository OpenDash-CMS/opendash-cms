use std::{net::SocketAddr, time::Duration};

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    auth::hash_token,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath},
    routes::{contact::ExpectedListenerOrigin, settings::no_store_headers},
    storage::{
        commerce::{
            self as commerce_storage, CART_COOKIE_NAME, cart_cookie_header, extract_cookie_value,
        },
        customers::resolve_customer_session_from_headers,
        settings as settings_storage,
    },
};

use super::rate_limit::{CommerceRateLimiter, admit_public_commerce_mutation};

const CART_RATE_WINDOW: Duration = Duration::from_secs(60);
const CART_RATE_MAX: usize = 60;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddCartItemInput {
    pub variant_id: i64,
    pub qty: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateCartItemInput {
    pub qty: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplyCouponInput {
    #[serde(default)]
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShippingQuoteInput {
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
}

fn is_https(runtime_cfg: Option<&Extension<crate::config::RuntimeConfigV1>>) -> bool {
    runtime_cfg.is_some_and(|Extension(cfg)| cfg.trusted_origin_is_https())
}

pub async fn get_cart_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    if !settings_storage::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    let token_hash = extract_cookie_value(&headers, CART_COOKIE_NAME).map(|t| hash_token(&t));
    let view = commerce_storage::load_cart_view_by_token_hash(
        &state.db,
        token_hash.as_deref(),
        None,
        None,
    )
    .await?;
    Ok((StatusCode::OK, no_store_headers(None), Json(view)).into_response())
}

#[allow(clippy::too_many_arguments)]
pub struct CartSubmission(AddCartItemInput, bool);
impl<S: Send + Sync> axum::extract::FromRequest<S> for CartSubmission {
    type Rejection = Response;
    async fn from_request(
        request: axum::extract::Request,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        if request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .is_some_and(|ct| ct.split(';').next() == Some("application/x-www-form-urlencoded"))
        {
            let axum::Form(data) = axum::Form::<AddCartItemInput>::from_request(request, state)
                .await
                .map_err(IntoResponse::into_response)?;
            Ok(Self(data, true))
        } else {
            let HostJson(data) = HostJson::<AddCartItemInput>::from_request(request, state).await?;
            Ok(Self(data, false))
        }
    }
}

pub async fn add_cart_item_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    CartSubmission(input, native_form): CartSubmission,
) -> ApiResult<Response> {
    let lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "cart_add",
        CART_RATE_MAX,
        CART_RATE_WINDOW,
    )
    .await?;

    let raw_token = extract_cookie_value(&headers, CART_COOKIE_NAME);
    let customer_id = resolve_customer_session_from_headers(&state.db, &headers)
        .await
        .map(|s| s.customer.id);
    let _lease = if state.hooks.has_commerce_cart_validation_subscribers().await {
        if !(1..=999).contains(&input.qty) {
            return Err(ApiError::unprocessable(
                "Số lượng sản phẩm thêm vào giỏ phải từ 1..=999.",
            ));
        }
        let (ctx_opt, proposed_qty, locale) = commerce_storage::load_cart_validation_context(
            &state.db,
            raw_token.as_deref(),
            customer_id,
            input.variant_id,
            input.qty,
            true,
        )
        .await?;
        if proposed_qty > 999 {
            return Err(ApiError::unprocessable(
                "Tổng số lượng cho mỗi biến thể trong giỏ tối đa 999.",
            ));
        }
        if let Some(ctx) = ctx_opt {
            drop(lease);
            state
                .hooks
                .apply_commerce_cart_validation_filter(ctx, &locale)
                .await?;
            state.coordinator.admit_mutation().map_err(|_| {
                ApiError::service_unavailable("Máy chủ đang bận xử lý giao dịch khác.")
            })?
        } else {
            lease
        }
    } else {
        lease
    };
    let (issued_token, view) = commerce_storage::upsert_cart_item(
        &state.db,
        raw_token.as_deref(),
        customer_id,
        input.variant_id,
        input.qty,
        true,
    )
    .await?;

    let mut resp_headers = no_store_headers(None);
    if let Some(tok) = issued_token
        && let Ok(val) =
            HeaderValue::from_str(&cart_cookie_header(&tok, is_https(runtime_cfg.as_ref())))
    {
        resp_headers.append(header::SET_COOKIE, val);
    }
    if native_form {
        let mut prefix = String::new();
        if let Some(referer_path) = headers
            .get(header::REFERER)
            .and_then(|v| v.to_str().ok())
            .and_then(|raw| url::Url::parse(raw).ok())
            .map(|u| u.path().to_owned())
        {
            let first = referer_path
                .trim_start_matches('/')
                .split('/')
                .next()
                .unwrap_or("");
            if !first.is_empty()
                && crate::storage::settings::enabled_secondary_locale_for_segment(&state.db, first)
                    .await?
                    .is_some()
            {
                prefix = format!("/{first}");
            }
        }
        let (comm_settings, _) = crate::storage::settings::get_commerce_settings(&state.db).await?;
        let cart_url = comm_settings
            .slugs
            .url_for(&prefix, opendash_core::commerce::StorefrontSlugRole::Cart);
        return Ok((resp_headers, axum::response::Redirect::to(&cart_url)).into_response());
    }
    Ok((StatusCode::OK, resp_headers, Json(view)).into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_cart_item_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostPath(variant_id): HostPath<i64>,
    HostJson(input): HostJson<UpdateCartItemInput>,
) -> ApiResult<Response> {
    let lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "cart_patch",
        CART_RATE_MAX,
        CART_RATE_WINDOW,
    )
    .await?;

    let raw_token = extract_cookie_value(&headers, CART_COOKIE_NAME);
    let customer_id = resolve_customer_session_from_headers(&state.db, &headers)
        .await
        .map(|s| s.customer.id);
    let _lease = if input.qty > 0 && state.hooks.has_commerce_cart_validation_subscribers().await {
        if input.qty > 999 {
            return Err(ApiError::unprocessable(
                "Tổng số lượng cho mỗi biến thể trong giỏ tối đa 999.",
            ));
        }
        let (ctx_opt, _, locale) = commerce_storage::load_cart_validation_context(
            &state.db,
            raw_token.as_deref(),
            customer_id,
            variant_id,
            input.qty,
            false,
        )
        .await?;
        if let Some(ctx) = ctx_opt {
            drop(lease);
            state
                .hooks
                .apply_commerce_cart_validation_filter(ctx, &locale)
                .await?;
            state.coordinator.admit_mutation().map_err(|_| {
                ApiError::service_unavailable("Máy chủ đang bận xử lý giao dịch khác.")
            })?
        } else {
            lease
        }
    } else {
        lease
    };
    let (issued_token, view) = commerce_storage::upsert_cart_item(
        &state.db,
        raw_token.as_deref(),
        customer_id,
        variant_id,
        input.qty,
        false,
    )
    .await?;

    let mut resp_headers = no_store_headers(None);
    if let Some(tok) = issued_token
        && let Ok(val) =
            HeaderValue::from_str(&cart_cookie_header(&tok, is_https(runtime_cfg.as_ref())))
    {
        resp_headers.append(header::SET_COOKIE, val);
    }
    Ok((StatusCode::OK, resp_headers, Json(view)).into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn remove_cart_item_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostPath(variant_id): HostPath<i64>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "cart_delete",
        CART_RATE_MAX,
        CART_RATE_WINDOW,
    )
    .await?;

    let view = if let Some(raw_token) = extract_cookie_value(&headers, CART_COOKIE_NAME) {
        commerce_storage::remove_cart_item(&state.db, &hash_token(&raw_token), variant_id).await?
    } else {
        commerce_storage::load_cart_view_by_token_hash(&state.db, None, None, None).await?
    };
    Ok((StatusCode::OK, no_store_headers(None), Json(view)).into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn apply_cart_coupon_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<ApplyCouponInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "cart_coupon",
        30,
        CART_RATE_WINDOW,
    )
    .await?;

    let raw_token = extract_cookie_value(&headers, CART_COOKIE_NAME).ok_or_else(|| {
        ApiError::unprocessable("invalid_coupon: Không tìm thấy giỏ hàng để áp mã giảm giá.")
    })?;
    let view = commerce_storage::apply_or_clear_cart_coupon(
        &state.db,
        &hash_token(&raw_token),
        input.code.as_deref(),
    )
    .await?;
    Ok((StatusCode::OK, no_store_headers(None), Json(view)).into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn quote_shipping_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<ShippingQuoteInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "shipping_quote",
        CART_RATE_MAX,
        CART_RATE_WINDOW,
    )
    .await?;

    let token_hash = extract_cookie_value(&headers, CART_COOKIE_NAME).map(|t| hash_token(&t));
    let effective_locale = settings_storage::resolve_requested_locale(
        &state.db,
        input
            .locale
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .await
    .ok();
    let quote_ctx = commerce_storage::quote_cart_shipping(
        &state.db,
        token_hash.as_deref(),
        input.country_code.as_deref(),
        effective_locale.as_deref(),
    )
    .await?;

    let filtered_val = state
        .hooks
        .apply_commerce_custom_filter(
            "filter:commerce/shipping_rates",
            serde_json::to_value(&quote_ctx.rates)?,
            json!({
                "country_code": &quote_ctx.country_code,
                "subtotal_after_discount_minor": quote_ctx.subtotal_after_discount_minor,
                "total_weight_grams": quote_ctx.total_weight_grams,
                "free_shipping_coupon": quote_ctx.free_shipping_coupon,
                "requires_shipping": quote_ctx.requires_shipping,
            }),
        )
        .await;
    let rates: Vec<commerce_storage::QuotedShippingRate> =
        serde_json::from_value(filtered_val).unwrap_or(quote_ctx.rates);

    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({
            "requires_shipping": quote_ctx.requires_shipping,
            "country_code": quote_ctx.country_code,
            "rates": rates,
        })),
    )
        .into_response())
}
