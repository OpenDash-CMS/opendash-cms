use std::{net::SocketAddr, time::Duration};

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::hash_token,
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostJson,
    routes::{contact::ExpectedListenerOrigin, settings::no_store_headers},
    smtp::SmtpService,
    storage::{
        commerce::{
            self as commerce_storage, CART_COOKIE_NAME, CheckoutExecutionOutcome, CheckoutInput,
            QuotedShippingRate, clear_cart_cookie_header, extract_cookie_value,
            receipt_cookie_header,
        },
        customers::resolve_customer_session_from_headers,
    },
};

use super::rate_limit::{CommerceRateLimiter, admit_public_commerce_mutation, peer_ip_key};

const CHECKOUT_RATE_WINDOW: Duration = Duration::from_secs(60);
const CHECKOUT_RATE_MAX: usize = 20;
const LOOKUP_RATE_MAX: usize = 15;
const MAX_GUEST_RESERVATION_CARTS_PER_IP: usize = 4;
const GUEST_RESERVATION_CART_WINDOW: Duration = Duration::from_secs(300);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReserveCheckoutInput {
    #[serde(default)]
    pub checkout_token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderLookupInput {
    pub order_number: String,
    #[serde(default)]
    pub lookup_token: Option<String>,
    #[serde(default)]
    pub customer_phone: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
}

fn is_https(runtime_cfg: Option<&Extension<crate::config::RuntimeConfigV1>>) -> bool {
    runtime_cfg.is_some_and(|Extension(cfg)| cfg.trusted_origin_is_https())
}

async fn resolve_checkout_locale(db: &sqlx::SqlitePool, requested: Option<&str>) -> String {
    let default_locale = crate::storage::settings::get_default_locale_code(db)
        .await
        .unwrap_or_else(|_| "vi".to_owned());
    match requested.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => crate::storage::settings::resolve_requested_locale(db, Some(l))
            .await
            .unwrap_or(default_locale),
        None => default_locale,
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn reserve_checkout_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<ReserveCheckoutInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "checkout_reserve",
        CHECKOUT_RATE_MAX,
        CHECKOUT_RATE_WINDOW,
    )
    .await?;

    let raw_cart = extract_cookie_value(&headers, CART_COOKIE_NAME).ok_or_else(|| {
        ApiError::bad_request("empty_cart: Giỏ hàng trống hoặc chưa được khởi tạo.")
    })?;
    let cart_token_hash = hash_token(&raw_cart);
    let customer_id = resolve_customer_session_from_headers(&state.db, &headers)
        .await
        .map(|s| s.customer.id);
    if customer_id.is_none()
        && rate_limiter
            .check_and_track_guest_reservation_cart(
                &peer_ip_key(connect_info.as_ref()),
                &cart_token_hash,
                MAX_GUEST_RESERVATION_CARTS_PER_IP,
                GUEST_RESERVATION_CART_WINDOW,
            )
            .is_err()
    {
        return Err(ApiError::too_many_requests(
            "rate_limited: Đã vượt giới hạn số giỏ hàng giữ chỗ tạm thời từ cùng địa chỉ mạng.",
        ));
    }
    let dto = commerce_storage::reserve_checkout_stock(
        &state.db,
        &cart_token_hash,
        customer_id,
        input.checkout_token.as_deref(),
    )
    .await?;
    Ok((StatusCode::OK, no_store_headers(None), Json(dto)).into_response())
}

#[allow(clippy::too_many_arguments)]
async fn resolve_checkout_redirect_url(
    state: &AppState,
    listener_origin: &str,
    order_id: i64,
    order_number: &str,
    total_minor: i64,
    currency_code: &str,
    payment_method: &str,
    payment_status: &str,
    default_redirect: &str,
) -> String {
    let listener_ext = Extension(ExpectedListenerOrigin(listener_origin.to_owned()));
    let origin = super::admin_orders::resolve_commerce_public_origin(state, Some(&listener_ext));
    let return_url = if origin.is_empty() {
        default_redirect.to_owned()
    } else {
        format!("{origin}{default_redirect}")
    };
    let filtered = state
        .hooks
        .apply_commerce_custom_filter_with_timeout(
            "filter:commerce/checkout_redirect",
            Value::String(default_redirect.to_owned()),
            json!({
                "order_id": order_id,
                "order_number": order_number,
                "total_minor": total_minor,
                "currency_code": currency_code,
                "payment_method": payment_method,
                "payment_status": payment_status,
                "return_url": return_url,
            }),
            Duration::from_secs(6),
        )
        .await;
    let candidate = filtered
        .as_str()
        .or_else(|| filtered.get("redirect_url").and_then(Value::as_str));
    match candidate.map(opendash_core::commerce::validate_checkout_redirect_url) {
        Some(Ok(valid)) => valid,
        Some(Err(reason)) => {
            eprintln!(
                "[commerce] checkout_redirect filter returned unsafe URL ({reason}) for order {order_number}; falling back to default"
            );
            default_redirect.to_owned()
        }
        None => default_redirect.to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn submit_checkout_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    smtp: Option<Extension<SmtpService>>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<CheckoutInput>,
) -> ApiResult<Response> {
    let lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "checkout_submit",
        CHECKOUT_RATE_MAX,
        CHECKOUT_RATE_WINDOW,
    )
    .await?;

    let cart_token_hash = extract_cookie_value(&headers, CART_COOKIE_NAME).map(|t| hash_token(&t));
    let customer_id = resolve_customer_session_from_headers(&state.db, &headers)
        .await
        .map(|s| s.customer.id);

    let effective_locale = resolve_checkout_locale(&state.db, input.locale.as_deref()).await;

    let (shipping_override, allowed_methods) = if let Some(ctx) =
        commerce_storage::preview_checkout_filter_context(
            &state.db,
            cart_token_hash.as_deref(),
            Some(&input.shipping_address.country_code),
            Some(&effective_locale),
        )
        .await?
    {
        let filtered_rates_val = state
            .hooks
            .apply_commerce_custom_filter(
                "filter:commerce/shipping_rates",
                serde_json::to_value(&ctx.quoted_rates)?,
                json!({
                    "country_code": &ctx.country_code,
                    "subtotal_after_discount_minor": ctx.subtotal_after_discount_minor,
                    "total_weight_grams": ctx.total_weight_grams,
                    "free_shipping_coupon": ctx.free_shipping_coupon,
                    "requires_shipping": ctx.requires_shipping,
                }),
            )
            .await;
        let filtered_rates: Vec<QuotedShippingRate> =
            serde_json::from_value(filtered_rates_val).unwrap_or(ctx.quoted_rates);
        let chosen_override = if !ctx.requires_shipping {
            None
        } else if let Some(rid) = input.shipping_rate_id {
            filtered_rates.into_iter().find(|r| r.rate_id == rid)
        } else if filtered_rates.len() == 1 {
            filtered_rates.into_iter().next()
        } else {
            None
        }
        .map(|rate| commerce_storage::CheckoutShippingOverride {
            rate,
            context_digest: ctx.shipping_context_digest,
        });

        let filtered_pm_val = state
            .hooks
            .apply_commerce_custom_filter(
                "filter:commerce/payment_methods",
                serde_json::to_value(&ctx.base_payment_methods)?,
                json!({ "country_code": &ctx.country_code }),
            )
            .await;
        let methods: Vec<String> =
            serde_json::from_value(filtered_pm_val).unwrap_or(ctx.base_payment_methods);
        (chosen_override, Some(methods))
    } else {
        (None, None)
    };

    let public_origin = super::admin_orders::resolve_commerce_public_origin(
        &state,
        Some(&axum::Extension(ExpectedListenerOrigin(
            listener_origin.clone(),
        ))),
    );
    let outcome = commerce_storage::execute_checkout(
        &state.db,
        cart_token_hash.as_deref(),
        customer_id,
        Some(&effective_locale),
        input,
        shipping_override,
        allowed_methods.as_deref(),
        &public_origin,
    )
    .await?;

    let secure = is_https(runtime_cfg.as_ref());
    let mut resp_headers = no_store_headers(None);
    match outcome {
        CheckoutExecutionOutcome::Created {
            order_id,
            order_number,
            lookup_token,
            redirect_url,
            vietqr_svg,
            email_job,
            hook_payload,
            low_stock_hooks,
            paid_zero_total,
            payment_status,
            payment_method,
            total_minor,
            currency_code,
        } => {
            let final_redirect = if !paid_zero_total {
                resolve_checkout_redirect_url(
                    &state,
                    &listener_origin,
                    order_id,
                    &order_number,
                    total_minor,
                    &currency_code,
                    &payment_method,
                    &payment_status,
                    &redirect_url,
                )
                .await
            } else {
                redirect_url
            };
            if let Ok(v) =
                HeaderValue::from_str(&receipt_cookie_header(&order_number, &lookup_token, secure))
            {
                resp_headers.append(header::SET_COOKIE, v);
            }
            if let Some(ref hash) = cart_token_hash {
                rate_limiter
                    .release_guest_reservation_cart(&peer_ip_key(connect_info.as_ref()), hash);
            }
            if let Ok(v) = HeaderValue::from_str(&clear_cart_cookie_header(secure)) {
                resp_headers.append(header::SET_COOKIE, v);
            }
            if paid_zero_total {
                state.hooks.spawn_commerce_custom_hook(
                    "commerce/order_paid",
                    hook_payload.clone(),
                    lease.clone(),
                );
            }
            for low_stock_payload in low_stock_hooks {
                state.hooks.spawn_commerce_custom_hook(
                    "commerce/low_stock",
                    low_stock_payload,
                    lease.clone(),
                );
            }
            state.hooks.spawn_commerce_custom_hook(
                "commerce/order_created",
                hook_payload,
                lease.clone(),
            );
            if let (Some(job), Some(Extension(smtp_svc))) = (email_job, smtp) {
                smtp_svc.spawn_commerce_order_email(job, lease);
            }
            Ok((
                StatusCode::CREATED,
                resp_headers,
                Json(json!({
                    "order_number": order_number,
                    "lookup_token": lookup_token,
                    "redirect_url": final_redirect,
                    "vietqr_svg": vietqr_svg,
                })),
            )
                .into_response())
        }
        CheckoutExecutionOutcome::Replayed {
            order_id,
            order_number,
            fresh_lookup_token,
            redirect_url,
            vietqr_svg,
            payment_status,
            payment_method,
            total_minor,
            currency_code,
        } => {
            let final_redirect = if matches!(payment_status.as_str(), "unpaid" | "pending") {
                resolve_checkout_redirect_url(
                    &state,
                    &listener_origin,
                    order_id,
                    &order_number,
                    total_minor,
                    &currency_code,
                    &payment_method,
                    &payment_status,
                    &redirect_url,
                )
                .await
            } else {
                redirect_url
            };
            if let Ok(v) = HeaderValue::from_str(&receipt_cookie_header(
                &order_number,
                &fresh_lookup_token,
                secure,
            )) {
                resp_headers.append(header::SET_COOKIE, v);
            }
            Ok((
                StatusCode::OK,
                resp_headers,
                Json(json!({
                    "order_number": order_number,
                    "redirect_url": final_redirect,
                    "vietqr_svg": vietqr_svg,
                })),
            )
                .into_response())
        }
        CheckoutExecutionOutcome::PriceChanged {
            expected_total_minor,
            updated_total_minor,
            updated_total_formatted,
            message,
            cart,
        } => Ok((
            StatusCode::CONFLICT,
            resp_headers,
            Json(json!({
                "code": "price_changed",
                "message": message,
                "expected_total_minor": expected_total_minor,
                "updated_total_minor": updated_total_minor,
                "updated_total_formatted": updated_total_formatted,
                "cart": cart,
            })),
        )
            .into_response()),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn lookup_public_order_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<OrderLookupInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "order_lookup",
        LOOKUP_RATE_MAX,
        CHECKOUT_RATE_WINDOW,
    )
    .await?;

    let peer = super::rate_limit::peer_ip_key(connect_info.as_ref());
    let ord_key = format!("lookup_ord:{peer}:{}", input.order_number.trim());
    if let Err(_retry) = rate_limiter.check_and_record(&ord_key, 10, Duration::from_secs(300)) {
        return Err(ApiError::too_many_requests(
            "rate_limited: Đã vượt quá số lần tra cứu mã đơn hàng này.",
        ));
    }
    let global_ord_key = format!(
        "lookup_ord_global:{}",
        input.order_number.trim().to_ascii_uppercase()
    );
    if let Err(_retry) =
        rate_limiter.check_and_record(&global_ord_key, 30, Duration::from_secs(300))
    {
        return Err(ApiError::too_many_requests(
            "rate_limited: Đã vượt quá số lần tra cứu mã đơn hàng này.",
        ));
    }

    let receipt = commerce_storage::lookup_public_order(
        &state.db,
        &input.order_number,
        input.lookup_token.as_deref(),
        input.customer_phone.as_deref(),
    )
    .await?;
    let resolved_locale = resolve_checkout_locale(&state.db, input.locale.as_deref()).await;
    let vi = opendash_core::commerce::is_vi_locale(&resolved_locale);
    let mut receipt_val = serde_json::to_value(&receipt)?;
    super::storefront_labels::enrich_order_json_labels(&mut receipt_val, vi);
    Ok((StatusCode::OK, no_store_headers(None), Json(receipt_val)).into_response())
}
