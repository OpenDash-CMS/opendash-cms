use opendash_core::commerce::{CommerceSettingsV1, PaymentStatus};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    error::ApiResult,
    routes::public_content::PublicRenderServices,
    storage::commerce::{self as commerce_storage, QuotedShippingRate, ShippingZoneDto},
};

use super::storefront_labels::{
    build_storefront_country_options, enrich_order_json_labels, format_tax_heading, is_vi_locale,
    labels_json_for_locale, localize_payment_label, route_title,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorefrontRoute {
    Shop,
    Cart,
    Checkout,
    OrderReceived,
    OrderLookup,
    Account,
    AccountOrders,
    DownloadClaim,
}

impl StorefrontRoute {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Shop => "shop",
            Self::Cart => "cart",
            Self::Checkout => "checkout",
            Self::OrderReceived => "order-received",
            Self::OrderLookup => "order-lookup",
            Self::Account => "account",
            Self::AccountOrders => "account-orders",
            Self::DownloadClaim => "download-claim",
        }
    }

    pub fn canonical_subpath(self, slugs: &opendash_core::commerce::StorefrontSlugsV1) -> String {
        let role = match self {
            Self::Shop => opendash_core::commerce::StorefrontSlugRole::Shop,
            Self::Cart => opendash_core::commerce::StorefrontSlugRole::Cart,
            Self::Checkout => opendash_core::commerce::StorefrontSlugRole::Checkout,
            Self::OrderReceived => opendash_core::commerce::StorefrontSlugRole::OrderReceived,
            Self::OrderLookup => opendash_core::commerce::StorefrontSlugRole::OrdersLookup,
            Self::Account => opendash_core::commerce::StorefrontSlugRole::Account,
            Self::AccountOrders => opendash_core::commerce::StorefrontSlugRole::AccountOrders,
            Self::DownloadClaim => opendash_core::commerce::StorefrontSlugRole::DownloadsClaim,
        };
        slugs.subpath_for(role)
    }
}

fn match_subpath(
    subpath: &str,
    slugs: &opendash_core::commerce::StorefrontSlugsV1,
) -> Option<StorefrontRoute> {
    use opendash_core::commerce::StorefrontSlugRole as R;
    slugs.match_subpath(subpath).map(|role| match role {
        R::Shop => StorefrontRoute::Shop,
        R::Cart => StorefrontRoute::Cart,
        R::Checkout => StorefrontRoute::Checkout,
        R::OrderReceived => StorefrontRoute::OrderReceived,
        R::OrdersLookup => StorefrontRoute::OrderLookup,
        R::Account => StorefrontRoute::Account,
        R::AccountOrders => StorefrontRoute::AccountOrders,
        R::DownloadsClaim => StorefrontRoute::DownloadClaim,
    })
}

pub async fn resolve_storefront_route(
    db: &SqlitePool,
    lookup_path: &str,
) -> ApiResult<Option<(StorefrontRoute, Option<String>, String)>> {
    let (settings, _) = crate::storage::settings::get_commerce_settings(db).await?;
    let slugs = &settings.slugs;
    if let Some(route) = match_subpath(lookup_path, slugs) {
        return Ok(Some((route, None, route.canonical_subpath(slugs))));
    }
    let trimmed = lookup_path.trim_start_matches('/');
    let Some((first_seg, rest)) = trimmed.split_once('/') else {
        return Ok(None);
    };
    let rest_path = format!("/{rest}");
    let Some(route) = match_subpath(&rest_path, slugs) else {
        return Ok(None);
    };
    let Some(locale) =
        crate::storage::settings::enabled_secondary_locale_for_segment(db, first_seg).await?
    else {
        return Ok(None);
    };
    let canonical = format!("/{locale}{}", route.canonical_subpath(slugs));
    Ok(Some((route, Some(locale), canonical)))
}

pub fn query_param(raw_query: Option<&str>, key: &str) -> Option<String> {
    raw_query.and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
            .filter(|v| !v.trim().is_empty())
    })
}

pub fn query_i64_param(raw_query: Option<&str>, key: &str) -> Option<i64> {
    query_param(raw_query, key).and_then(|s| s.parse::<i64>().ok())
}

pub(crate) fn sha256_hex(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn insert_country_fields(
    map: &mut Map<String, Value>,
    zones: &[ShippingZoneDto],
    default_cc: Option<&str>,
    vi: bool,
) -> String {
    let country_options = build_storefront_country_options(zones, default_cc);
    let selected_country = default_cc
        .filter(|s| !s.is_empty())
        .unwrap_or(country_options.first().map(String::as_str).unwrap_or("VN"))
        .to_owned();
    let country_choices: Vec<Value> = country_options
        .iter()
        .map(|code| {
            json!({
                "code": code,
                "label": opendash_core::commerce::country_display_name(code, vi),
            })
        })
        .collect();
    map.insert("country_options".into(), json!(country_options));
    map.insert("country_choices".into(), Value::Array(country_choices));
    map.insert("selected_country".into(), json!(selected_country));
    selected_country
}

fn payment_methods_json(settings: &CommerceSettingsV1, ids: &[String], vi: bool) -> Vec<Value> {
    ids.iter()
        .map(|id| match id.as_str() {
            "bank_vietqr" => json!({
                "id": "bank_vietqr",
                "label": localize_payment_label("bank_vietqr", &settings.payments.bank_transfer_label, vi),
                "instructions": if !settings.payments.bank_name.is_empty() {
                    format!("{} — {}", settings.payments.bank_name, settings.payments.account_number)
                } else {
                    String::new()
                },
            }),
            _ => json!({
                "id": id,
                "label": if id == "cod" {
                    localize_payment_label("cod", &settings.payments.cod_label, vi)
                } else {
                    id.to_owned()
                },
                "instructions": "",
            }),
        })
        .collect()
}

pub struct StorefrontUrlSet<'a> {
    pub shop_url: &'a str,
    pub cart_url: &'a str,
    pub checkout_url: &'a str,
    pub lookup_url: &'a str,
    pub account_url: &'a str,
    pub account_orders_url: &'a str,
}

#[allow(clippy::too_many_arguments)]
pub async fn build_commerce_route_data(
    state: &AppState,
    route: StorefrontRoute,
    resolved_locale: &str,
    headers: &axum::http::HeaderMap,
    raw_query: Option<&str>,
    services: &PublicRenderServices,
    comm_settings: &CommerceSettingsV1,
    urls: &StorefrontUrlSet<'_>,
) -> ApiResult<(Value, Option<(String, String)>)> {
    let db = &state.db;
    if services.cart_token_hash.is_some() {
        services
            .cart_used
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let cart_view = commerce_storage::load_cart_view_by_token_hash(
        db,
        services.cart_token_hash.as_deref(),
        None,
        None,
    )
    .await?;

    let vi = is_vi_locale(resolved_locale);
    let mut map = Map::new();
    map.insert(
        "page_title".into(),
        json!(route_title(route, resolved_locale)),
    );
    map.insert("shop_url".into(), json!(urls.shop_url));
    map.insert("cart_url".into(), json!(urls.cart_url));
    map.insert("checkout_url".into(), json!(urls.checkout_url));
    map.insert("lookup_url".into(), json!(urls.lookup_url));
    map.insert("account_url".into(), json!(urls.account_url));
    map.insert("account_orders_url".into(), json!(urls.account_orders_url));
    map.insert("cart".into(), serde_json::to_value(&cart_view)?);
    let mut labels_val = labels_json_for_locale(resolved_locale);
    if let Some(obj) = labels_val.as_object_mut() {
        obj.insert(
            "tax".into(),
            Value::String(format_tax_heading(vi, &comm_settings.tax.label)),
        );
    }
    map.insert("labels".into(), labels_val);
    map.insert(
        "currency".into(),
        serde_json::to_value(&comm_settings.currency)?,
    );
    map.insert(
        "currency_json".into(),
        Value::String(serde_json::to_string(&comm_settings.currency)?),
    );

    let mut vietqr_replacement: Option<(String, String)> = None;
    match route {
        StorefrontRoute::Shop => {
            super::storefront_catalog::populate_catalog_context(
                db,
                &mut map,
                resolved_locale,
                raw_query,
                comm_settings,
                urls.shop_url,
                None,
            )
            .await?;
        }
        StorefrontRoute::Cart => {}
        StorefrontRoute::Checkout => {
            let saved_addresses = if let Some(ref cust) = services.current_customer {
                commerce_storage::load_saved_customer_addresses(db, cust.id)
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let default_address = saved_addresses
                .iter()
                .find(|a| a.is_default)
                .or_else(|| saved_addresses.first())
                .cloned();
            let cust_name = services
                .current_customer
                .as_ref()
                .map(|c| c.display_name.as_str())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    default_address
                        .as_ref()
                        .map(|a| a.address.recipient_name.as_str())
                })
                .unwrap_or("");
            let cust_phone = default_address
                .as_ref()
                .map(|a| a.address.phone.as_str())
                .unwrap_or("");
            let zones = commerce_storage::list_shipping_zones(db)
                .await
                .unwrap_or_default();
            let selected_country = insert_country_fields(
                &mut map,
                &zones,
                default_address
                    .as_ref()
                    .map(|a| a.address.country_code.as_str()),
                vi,
            );
            let (rates, mut methods) = if let Some(ctx) =
                commerce_storage::preview_checkout_filter_context(
                    db,
                    services.cart_token_hash.as_deref(),
                    Some(&selected_country),
                    Some(resolved_locale),
                )
                .await?
            {
                let r_val = state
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
                let rates: Vec<QuotedShippingRate> =
                    serde_json::from_value(r_val).unwrap_or(ctx.quoted_rates);
                let m_val = state
                    .hooks
                    .apply_commerce_custom_filter(
                        "filter:commerce/payment_methods",
                        serde_json::to_value(&ctx.base_payment_methods)?,
                        json!({ "country_code": &ctx.country_code }),
                    )
                    .await;
                let mids: Vec<String> =
                    serde_json::from_value(m_val).unwrap_or(ctx.base_payment_methods);
                (rates, mids)
            } else {
                (Vec::new(), Vec::new())
            };
            if !cart_view.requires_shipping {
                methods.sort_by_key(|m| if m == "bank_vietqr" { 0 } else { 1 });
            }
            let initial_shipping_minor = if cart_view.requires_shipping {
                rates.first().map(|r| r.amount_minor.max(0)).unwrap_or(0)
            } else {
                0
            };
            let initial_shipping_formatted = if cart_view.requires_shipping {
                opendash_core::commerce::format_money(
                    initial_shipping_minor,
                    &comm_settings.currency,
                )
            } else if vi {
                "Miễn phí (Sản phẩm số)".to_owned()
            } else {
                "Free (Digital)".to_owned()
            };
            let initial_total_formatted = opendash_core::commerce::format_money(
                cart_view.total_minor.saturating_add(initial_shipping_minor),
                &comm_settings.currency,
            );
            map.insert("shipping_rates".into(), json!(rates));
            map.insert(
                "initial_shipping_formatted".into(),
                json!(initial_shipping_formatted),
            );
            map.insert(
                "initial_total_formatted".into(),
                json!(initial_total_formatted),
            );
            map.insert(
                "payment_methods".into(),
                Value::Array(payment_methods_json(comm_settings, &methods, vi)),
            );
            map.insert("saved_addresses".into(), json!(saved_addresses));
            map.insert("default_address".into(), json!(default_address));
            map.insert("customer_name".into(), json!(cust_name));
            map.insert("customer_phone".into(), json!(cust_phone));
            map.insert(
                "customer_email".into(),
                json!(
                    services
                        .current_customer
                        .as_ref()
                        .map(|c| c.email.as_str())
                        .unwrap_or("")
                ),
            );
        }
        StorefrontRoute::OrderReceived => {
            let req_ord = query_param(raw_query, "order").unwrap_or_default();
            let mut receipt = None;
            if let Some((cookie_ord, cookie_tok)) = commerce_storage::parse_receipt_cookie(headers)
                && (req_ord.is_empty() || req_ord == cookie_ord)
                && let Ok(r) =
                    commerce_storage::lookup_public_order(db, &cookie_ord, Some(&cookie_tok), None)
                        .await
            {
                receipt = Some(r);
            }
            let qr_token = receipt.as_ref().and_then(|r| {
                let payable = matches!(
                    r.payment_status,
                    PaymentStatus::Unpaid | PaymentStatus::Pending
                );
                if payable && let Some(ref svg) = r.vietqr_svg {
                    let tok = format!("__OD_VIETQR_{}__", crate::auth::generate_random_token());
                    vietqr_replacement = Some((tok.clone(), svg.clone()));
                    return Some(tok);
                }
                None
            });
            let mut receipt_val = json!(receipt);
            enrich_order_json_labels(&mut receipt_val, vi);
            map.insert("requested_order".into(), json!(req_ord));
            map.insert("receipt".into(), receipt_val);
            map.insert("vietqr_placeholder".into(), json!(qr_token));
        }
        StorefrontRoute::OrderLookup => {
            let req_ord = query_param(raw_query, "order").unwrap_or_default();
            map.insert("requested_order".into(), json!(req_ord));
        }
        StorefrontRoute::Account => {
            let zones = commerce_storage::list_shipping_zones(db)
                .await
                .unwrap_or_default();
            if let Some(ref cust) = services.current_customer {
                let saved_addresses = commerce_storage::load_saved_customer_addresses(db, cust.id)
                    .await
                    .unwrap_or_default();
                let def_cc = saved_addresses
                    .iter()
                    .find(|a| a.is_default)
                    .or_else(|| saved_addresses.first())
                    .map(|a| a.address.country_code.as_str());
                insert_country_fields(&mut map, &zones, def_cc, vi);
                map.insert(
                    "customer".into(),
                    json!({ "id": cust.id, "email": cust.email, "display_name": cust.display_name }),
                );
                map.insert("saved_addresses".into(), json!(saved_addresses));
            } else {
                insert_country_fields(&mut map, &zones, None, vi);
                map.insert("customer".into(), Value::Null);
                map.insert("saved_addresses".into(), json!([]));
            }
        }
        StorefrontRoute::AccountOrders => {
            if let Some(ref cust) = services.current_customer {
                let orders = commerce_storage::list_customer_orders(db, cust.id).await?;
                let req_ord = query_param(raw_query, "order");
                let selected_order = if let Some(ref on) = req_ord {
                    commerce_storage::get_customer_order_detail(db, cust.id, on)
                        .await
                        .ok()
                } else {
                    None
                };
                let qr_token = selected_order.as_ref().and_then(|d| {
                    let payable = matches!(
                        d.payment_status,
                        PaymentStatus::Unpaid | PaymentStatus::Pending
                    );
                    if payable && let Some(ref svg) = d.vietqr_svg {
                        let tok = format!("__OD_VIETQR_{}__", crate::auth::generate_random_token());
                        vietqr_replacement = Some((tok.clone(), svg.clone()));
                        return Some(tok);
                    }
                    None
                });
                map.insert(
                    "customer".into(),
                    json!({ "id": cust.id, "email": cust.email, "display_name": cust.display_name }),
                );
                let mut orders_val = json!(orders);
                enrich_order_json_labels(&mut orders_val, vi);
                let mut sel_val = json!(selected_order);
                enrich_order_json_labels(&mut sel_val, vi);
                map.insert("orders".into(), orders_val);
                map.insert("selected_order".into(), sel_val);
                map.insert("vietqr_placeholder".into(), json!(qr_token));
            } else {
                map.insert("customer".into(), Value::Null);
                map.insert("orders".into(), json!([]));
                map.insert("selected_order".into(), Value::Null);
                map.insert("vietqr_placeholder".into(), Value::Null);
            }
        }
        StorefrontRoute::DownloadClaim => {
            let grant_id = query_i64_param(raw_query, "grant");
            let token = query_param(raw_query, "token").unwrap_or_default();
            let action_url = grant_id
                .filter(|id| *id > 0)
                .map(|id| format!("/api/public/commerce/downloads/{id}"))
                .unwrap_or_default();
            map.insert(
                "claim".into(),
                json!({ "grant_id": grant_id, "token": token, "action_url": action_url }),
            );
        }
    }

    Ok((Value::Object(map), vietqr_replacement))
}
