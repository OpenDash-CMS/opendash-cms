#![allow(dead_code)]

use reqwest::{Method, Response, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookies};

pub async fn register_customer(
    site: &CommerceSite,
    name: &str,
    email: &str,
    password: &str,
) -> (String, String, Vec<String>) {
    let resp = site
        .http
        .post(format!("{}/api/customer/register", site.base))
        .header("Origin", &site.base)
        .json(&json!({
            "display_name": name,
            "email": email,
            "password": password,
        }))
        .send()
        .await
        .unwrap();
    let st = resp.status();
    let set_cookies = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect::<Vec<_>>();
    let cookie = extract_cookies(resp.headers());
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "register_customer failed: {txt}");
    let body: Value = serde_json::from_str(&txt).unwrap();
    let csrf = body["csrf_token"].as_str().unwrap().to_owned();
    (cookie, csrf, set_cookies)
}

pub async fn login_customer(
    site: &CommerceSite,
    email: &str,
    password: &str,
) -> (String, String, Vec<String>) {
    let resp = site
        .http
        .post(format!("{}/api/customer/login", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "email": email, "password": password }))
        .send()
        .await
        .unwrap();
    let st = resp.status();
    let set_cookies = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect::<Vec<_>>();
    let cookie = extract_cookies(resp.headers());
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "login_customer failed: {txt}");
    let body: Value = serde_json::from_str(&txt).unwrap();
    let csrf = body["csrf_token"].as_str().unwrap().to_owned();
    (cookie, csrf, set_cookies)
}

pub async fn add_to_cart(
    site: &CommerceSite,
    existing_cookie: Option<&str>,
    variant_id: i64,
    qty: i64,
) -> String {
    let resp = site
        .public_post(
            "/api/public/commerce/cart/items",
            existing_cookie,
            json!({ "variant_id": variant_id, "qty": qty }),
        )
        .await;
    let st = resp.status();
    let next_cookies = extract_cookies(resp.headers());
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "add_to_cart failed: {txt}");
    if next_cookies.is_empty() {
        existing_cookie.unwrap_or("").to_owned()
    } else if let Some(prev) = existing_cookie.filter(|c| !c.is_empty()) {
        format!("{prev}; {next_cookies}")
    } else {
        next_cookies
    }
}

pub async fn checkout_cod(
    site: &CommerceSite,
    cookie: &str,
    idemp: &str,
    name: &str,
    phone: &str,
    email: Option<&str>,
    expected_total_minor: Option<i64>,
) -> Response {
    let mut body = json!({
        "idempotency_key": idemp,
        "customer_name": name,
        "customer_phone": phone,
        "customer_email": email,
        "shipping_address": {
            "recipient_name": name,
            "phone": phone,
            "address_line1": "10 Hai Ba Trung",
            "city_or_province": "Hanoi",
            "country_code": "VN"
        },
        "payment_method": "cod"
    });
    if let Some(exp) = expected_total_minor {
        body["expected_total_minor"] = json!(exp);
    }
    site.public_post("/api/public/commerce/checkout", Some(cookie), body)
        .await
}

pub async fn create_multi_variant_product(
    site: &CommerceSite,
    title: &str,
    slug: &str,
    variant_count: usize,
    base_price_minor: i64,
    stock_qty: i64,
    published: bool,
) -> Value {
    let tok = site.product_schema_token().await;
    let values_vec: Vec<String> = (1..=variant_count).map(|i| format!("V{i}")).collect();
    let variants: Vec<Value> = (1..=variant_count)
        .map(|i| {
            json!({
                "sku": format!("{slug}-sku-{i}"),
                "title": format!("V{i}"),
                "option1": format!("V{i}"),
                "price_minor": base_price_minor + (i as i64 - 1) * 1000,
                "compare_at_minor": base_price_minor + 50000,
                "track_inventory": true,
                "stock_qty": stock_qty,
                "weight_grams": 200,
                "is_default": i == 1,
            })
        })
        .collect();
    let status = if published { "published" } else { "draft" };
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": title,
                "slug": slug,
                "publication_status": status,
                "values": {},
                "commerce": {
                    "product_kind": "variable",
                    "gallery_media_ids": [],
                    "taxable": true,
                    "requires_shipping": true,
                    "weight_grams": 200,
                    "options": [{ "name": "Size", "values": values_vec }],
                    "variants": variants,
                }
            })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(
        st,
        StatusCode::CREATED,
        "create_multi_variant_product failed: {txt}"
    );
    serde_json::from_str(&txt).unwrap()
}

pub async fn create_flash_sale(
    site: &CommerceSite,
    name: &str,
    slug: &str,
    starts_at: &str,
    ends_at: &str,
    status: &str,
    priority: i64,
    items: Value,
) -> Value {
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/flash-sales",
            None,
            Some(json!({
                "name": name,
                "slug": slug,
                "starts_at": starts_at,
                "ends_at": ends_at,
                "status": status,
                "priority": priority,
                "items": items,
            })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "create_flash_sale failed: {txt}");
    serde_json::from_str(&txt).unwrap()
}

pub async fn create_and_publish_wave3_page(site: &CommerceSite, slug: &str) {
    let create = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries",
            None,
            Some(json!({ "title": "Wave 3 Storefront", "slug": slug, "values": {} })),
        )
        .await;
    let ct_st = create.status();
    let ct_txt = create.text().await.unwrap();
    assert_eq!(ct_st, StatusCode::CREATED, "create page failed: {ct_txt}");
    let created: Value = serde_json::from_str(&ct_txt).unwrap();
    let page_id = created["entry"]["id"]
        .as_i64()
        .or_else(|| created["id"].as_i64())
        .unwrap();

    let doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-w3",
            "block_id": "core/section",
            "children": [
                {
                    "id": "wb-1",
                    "block_id": "core/wishlist-badge",
                    "props": { "label": "Saved", "show_icon": true, "open_drawer": true }
                },
                {
                    "id": "pl-w3",
                    "block_id": "core/product-list",
                    "props": {
                        "layout": "grid",
                        "columns": 3,
                        "flash_sale_only": true,
                        "show_wishlist": true,
                        "show_compare": true,
                        "show_quick_view": true,
                        "show_sold_count": true,
                        "show_badges": true
                    }
                }
            ]
        }]
    });
    let put = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/entries/page/{page_id}/builder"),
            Some("\"v1\""),
            Some(doc),
        )
        .await;
    assert_eq!(put.status(), StatusCode::OK);
    let pub_resp = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/content-types/page/entries/{page_id}/publication"),
            Some("\"v2\""),
            Some(json!({ "status": "published" })),
        )
        .await;
    assert_eq!(pub_resp.status(), StatusCode::OK);
}
