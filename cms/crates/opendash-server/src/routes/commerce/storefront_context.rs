use opendash_core::commerce::{CommerceSettingsV1, PaymentStatus};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    error::ApiResult,
    routes::public_content::PublicRenderServices,
    storage::commerce::{self as commerce_storage, ProductCatalogQuery, QuotedShippingRate},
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

    pub fn canonical_subpath(self) -> &'static str {
        match self {
            Self::Shop => "/shop",
            Self::Cart => "/cart",
            Self::Checkout => "/checkout",
            Self::OrderReceived => "/order-received",
            Self::OrderLookup => "/orders/lookup",
            Self::Account => "/account",
            Self::AccountOrders => "/account/orders",
            Self::DownloadClaim => "/downloads/claim",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Shop => "Cửa hàng",
            Self::Cart => "Giỏ hàng",
            Self::Checkout => "Thanh toán",
            Self::OrderReceived => "Xác nhận đơn hàng",
            Self::OrderLookup => "Tra cứu đơn hàng",
            Self::Account => "Tài khoản khách hàng",
            Self::AccountOrders => "Đơn hàng của tôi",
            Self::DownloadClaim => "Tải sản phẩm số",
        }
    }
}

fn match_subpath(subpath: &str) -> Option<StorefrontRoute> {
    match subpath {
        "/shop" => Some(StorefrontRoute::Shop),
        "/cart" => Some(StorefrontRoute::Cart),
        "/checkout" => Some(StorefrontRoute::Checkout),
        "/order-received" => Some(StorefrontRoute::OrderReceived),
        "/orders/lookup" => Some(StorefrontRoute::OrderLookup),
        "/account" => Some(StorefrontRoute::Account),
        "/account/orders" => Some(StorefrontRoute::AccountOrders),
        "/downloads/claim" => Some(StorefrontRoute::DownloadClaim),
        _ => None,
    }
}

pub async fn resolve_storefront_route(
    db: &SqlitePool,
    lookup_path: &str,
) -> ApiResult<Option<(StorefrontRoute, Option<String>, String)>> {
    if let Some(route) = match_subpath(lookup_path) {
        return Ok(Some((route, None, route.canonical_subpath().to_owned())));
    }
    let trimmed = lookup_path.trim_start_matches('/');
    let Some((first_seg, rest)) = trimmed.split_once('/') else {
        return Ok(None);
    };
    let rest_path = format!("/{rest}");
    let Some(route) = match_subpath(&rest_path) else {
        return Ok(None);
    };
    let Some(locale) =
        crate::storage::settings::enabled_secondary_locale_for_segment(db, first_seg).await?
    else {
        return Ok(None);
    };
    let canonical = format!("/{locale}{}", route.canonical_subpath());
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

fn shop_page_url(base: &str, q: &ProductCatalogQuery, page: i64) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    if let Some(ref v) = q.category {
        ser.append_pair("category", v);
    }
    if let Some(ref v) = q.tag {
        ser.append_pair("tag", v);
    }
    if let Some(ref v) = q.q {
        ser.append_pair("q", v);
    }
    if let Some(ref v) = q.sort {
        ser.append_pair("sort", v);
    }
    if page > 1 {
        ser.append_pair("page", &page.to_string());
    }
    let qs = ser.finish();
    if qs.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{qs}")
    }
}

pub(crate) fn labels_json() -> Value {
    let pairs: &[(&str, &str)] = &[
        ("total_prefix", "Tổng sản phẩm:"),
        ("cart", "Giỏ hàng"),
        ("search", "Tìm kiếm"),
        ("search_placeholder", "Tên sản phẩm..."),
        ("category", "Danh mục"),
        ("tag", "Thẻ"),
        ("all", "Tất cả"),
        ("sort", "Sắp xếp"),
        ("sort_newest", "Mới nhất"),
        ("sort_price_asc", "Giá tăng dần"),
        ("sort_price_desc", "Giá giảm dần"),
        ("sort_best", "Bán chạy"),
        ("filter", "Lọc"),
        ("empty_shop", "Chưa có sản phẩm phù hợp."),
        ("in_stock", "Còn hàng"),
        ("out_of_stock", "Hết hàng"),
        ("page_label", "Trang"),
        ("prev", "Trước"),
        ("next", "Sau"),
        ("continue_shopping", "Tiếp tục mua sắm"),
        ("empty_cart", "Giỏ hàng của bạn đang trống."),
        ("remove", "Xóa"),
        ("summary", "Tóm tắt đơn hàng"),
        ("coupon_placeholder", "Mã giảm giá"),
        ("apply", "Áp dụng"),
        ("coupon_active", "Đang áp dụng mã:"),
        ("subtotal", "Tạm tính"),
        ("discount", "Giảm giá"),
        ("tax", "Thuế"),
        ("shipping", "Phí vận chuyển"),
        ("total", "Tổng cộng"),
        ("proceed_checkout", "Tiến hành thanh toán"),
        ("back_to_cart", "Quay lại giỏ hàng"),
        ("customer_info", "Thông tin người nhận"),
        ("full_name", "Họ và tên"),
        ("phone", "Số điện thoại"),
        ("email", "Email"),
        ("shipping_address", "Địa chỉ giao hàng"),
        ("address_line1", "Địa chỉ chi tiết"),
        ("ward_district", "Phường/Xã, Quận/Huyện"),
        ("city_province", "Tỉnh/Thành phố"),
        ("country", "Quốc gia"),
        ("shipping_method", "Phương thức vận chuyển"),
        ("payment_method", "Phương thức thanh toán"),
        ("order_note", "Ghi chú đơn hàng"),
        ("place_order", "Đặt hàng"),
        ("order_number", "Mã đơn hàng"),
        ("payment_status", "Thanh toán"),
        ("fulfillment_status", "Xử lý đơn"),
        ("bank_transfer_heading", "Thông tin chuyển khoản VietQR"),
        ("bank_name", "Ngân hàng"),
        ("account_number", "Số tài khoản"),
        ("account_name", "Chủ tài khoản"),
        ("transfer_note", "Nội dung chuyển khoản"),
        ("order_items", "Sản phẩm đã đặt"),
        ("track_order", "Tra cứu đơn hàng"),
        (
            "receipt_requires_lookup",
            "Đơn hàng đã được ghi nhận hoặc phiên biên nhận đã hết hạn. Vui lòng sử dụng trang tra cứu đơn hàng để xem chi tiết.",
        ),
        ("lookup_token", "Mã tra cứu (tùy chọn)"),
        ("account", "Tài khoản"),
        ("account_orders", "Đơn hàng của tôi"),
        ("sign_in", "Đăng nhập"),
        ("register", "Đăng ký"),
        ("sign_out", "Đăng xuất"),
        ("addresses", "Sổ địa chỉ"),
        ("save_address", "Lưu địa chỉ"),
        ("saved_addresses", "Địa chỉ đã lưu"),
        ("default_address", "Mặc định"),
        ("downloads", "Tệp tải số"),
        ("download_file", "Tải tệp xuống"),
        ("no_orders", "Bạn chưa có đơn hàng nào."),
        ("refunded_amount", "Đã hoàn tiền"),
        ("address_label", "Nhãn địa chỉ"),
    ];
    let mut m = Map::with_capacity(pairs.len());
    for &(k, v) in pairs {
        m.insert(k.to_owned(), Value::String(v.to_owned()));
    }
    Value::Object(m)
}

fn payment_methods_json(settings: &CommerceSettingsV1, ids: &[String]) -> Vec<Value> {
    ids.iter()
        .map(|id| match id.as_str() {
            "bank_vietqr" => json!({
                "id": "bank_vietqr",
                "label": &settings.payments.bank_transfer_label,
                "instructions": if !settings.payments.bank_name.is_empty() {
                    format!("{} — {}", settings.payments.bank_name, settings.payments.account_number)
                } else {
                    String::new()
                },
            }),
            _ => json!({
                "id": id,
                "label": if id == "cod" { &settings.payments.cod_label } else { id },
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
    let cart_view = commerce_storage::load_cart_view_by_token_hash(
        db,
        services.cart_token_hash.as_deref(),
        None,
        None,
    )
    .await?;

    let mut map = Map::new();
    map.insert("page_title".into(), json!(route.title()));
    map.insert("shop_url".into(), json!(urls.shop_url));
    map.insert("cart_url".into(), json!(urls.cart_url));
    map.insert("checkout_url".into(), json!(urls.checkout_url));
    map.insert("lookup_url".into(), json!(urls.lookup_url));
    map.insert("account_url".into(), json!(urls.account_url));
    map.insert("account_orders_url".into(), json!(urls.account_orders_url));
    map.insert("cart".into(), serde_json::to_value(&cart_view)?);
    map.insert("labels".into(), labels_json());
    map.insert(
        "currency".into(),
        serde_json::to_value(&comm_settings.currency)?,
    );

    let mut vietqr_replacement: Option<(String, String)> = None;
    match route {
        StorefrontRoute::Shop => {
            let q = ProductCatalogQuery {
                locale: Some(resolved_locale.to_owned()),
                category: query_param(raw_query, "category"),
                tag: query_param(raw_query, "tag"),
                q: query_param(raw_query, "q"),
                min_price: query_i64_param(raw_query, "min_price"),
                max_price: query_i64_param(raw_query, "max_price"),
                in_stock: query_param(raw_query, "in_stock").map(|v| matches!(v.as_str(), "1" | "true")),
                sort: query_param(raw_query, "sort"),
                page: Some(query_i64_param(raw_query, "page").unwrap_or(1).max(1)),
                limit: Some(12),
            };
            let page = commerce_storage::query_public_products(db, &q).await?;
            let (cats, tags) =
                commerce_storage::list_public_product_filter_terms(db, resolved_locale).await?;
            map.insert("products".into(), json!(page.items));
            map.insert("total".into(), json!(page.total));
            map.insert("page".into(), json!(page.page));
            map.insert("total_pages".into(), json!(page.total_pages));
            map.insert("categories".into(), json!(cats));
            map.insert("tags".into(), json!(tags));
            map.insert(
                "filters".into(),
                json!({
                    "category": q.category.as_deref().unwrap_or(""),
                    "tag": q.tag.as_deref().unwrap_or(""),
                    "q": q.q.as_deref().unwrap_or(""),
                    "sort": q.sort.as_deref().unwrap_or(""),
                }),
            );
            map.insert(
                "prev_url".into(),
                if page.page > 1 {
                    json!(shop_page_url(urls.shop_url, &q, page.page - 1))
                } else {
                    Value::Null
                },
            );
            map.insert(
                "next_url".into(),
                if page.page < page.total_pages {
                    json!(shop_page_url(urls.shop_url, &q, page.page + 1))
                } else {
                    Value::Null
                },
            );
        }
        StorefrontRoute::Cart => {}
        StorefrontRoute::Checkout => {
            let (rates, methods) = if let Some(ctx) =
                commerce_storage::preview_checkout_filter_context(
                    db,
                    services.cart_token_hash.as_deref(),
                    Some("VN"),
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
            map.insert("shipping_rates".into(), json!(rates));
            map.insert(
                "payment_methods".into(),
                Value::Array(payment_methods_json(comm_settings, &methods)),
            );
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
            map.insert("requested_order".into(), json!(req_ord));
            map.insert("receipt".into(), json!(receipt));
            map.insert("vietqr_placeholder".into(), json!(qr_token));
        }
        StorefrontRoute::OrderLookup => {
            let req_ord = query_param(raw_query, "order").unwrap_or_default();
            map.insert("requested_order".into(), json!(req_ord));
        }
        StorefrontRoute::Account => {
            if let Some(ref cust) = services.current_customer {
                let saved_addresses =
                    commerce_storage::load_saved_customer_addresses(db, cust.id)
                        .await
                        .unwrap_or_default();
                map.insert(
                    "customer".into(),
                    json!({ "id": cust.id, "email": cust.email, "display_name": cust.display_name }),
                );
                map.insert("saved_addresses".into(), json!(saved_addresses));
            } else {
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
                        let tok =
                            format!("__OD_VIETQR_{}__", crate::auth::generate_random_token());
                        vietqr_replacement = Some((tok.clone(), svg.clone()));
                        return Some(tok);
                    }
                    None
                });
                map.insert(
                    "customer".into(),
                    json!({ "id": cust.id, "email": cust.email, "display_name": cust.display_name }),
                );
                map.insert("orders".into(), json!(orders));
                map.insert("selected_order".into(), json!(selected_order));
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
