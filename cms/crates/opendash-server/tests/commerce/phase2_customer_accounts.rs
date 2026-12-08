use reqwest::{StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies};

#[tokio::test]
async fn customer_account_idor_saved_addresses_csrf_meta_protection_and_logout() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let p = site
        .create_simple_product(
            "Travel Bottle",
            "travel-bottle",
            "BTL-01",
            90000,
            10,
            vec![],
        )
        .await;
    let vid = p["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // Register two customers and capture their cookies + CSRF tokens.
    let r1 = site
        .public_post(
            "/api/customer/register",
            None,
            json!({ "email": "alice@example.com", "password": "Alice-Pass-2026!", "display_name": "Alice" }),
        )
        .await;
    assert_eq!(r1.status(), StatusCode::CREATED);
    let c1_cookie = extract_cookie_pair(r1.headers(), "od_customer_session").unwrap();
    let c1_csrf = r1.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let r2 = site
        .public_post(
            "/api/customer/register",
            None,
            json!({ "email": "bob@example.com", "password": "Bob-Pass-2026!", "display_name": "Bob" }),
        )
        .await;
    assert_eq!(r2.status(), StatusCode::CREATED);
    let c2_cookie = extract_cookie_pair(r2.headers(), "od_customer_session").unwrap();

    // Alice checks out while logged in.
    let cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let cart_cookie = extract_cookies(cart.headers());
    let chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&format!("{cart_cookie}; {c1_cookie}")),
            json!({
                "idempotency_key": "cust1-ord-01",
                "customer_name": "Alice",
                "customer_phone": "0909888777",
                "customer_email": "alice@example.com",
                "shipping_address": { "address_line1": "12 Le Loi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let alice_order_num = chk.json::<Value>().await.unwrap()["order_number"]
        .as_str()
        .unwrap()
        .to_owned();

    // Alice lists and opens her order; Bob receives 404 (IDOR protection).
    let list_alice = site
        .http
        .get(format!("{}/api/public/commerce/account/orders", site.base))
        .header(header::COOKIE, &c1_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(list_alice.status(), StatusCode::OK);
    let orders_json: Value = list_alice.json().await.unwrap();
    assert_eq!(orders_json["items"][0]["order_number"], alice_order_num);

    let bob_idor = site
        .http
        .get(format!(
            "{}/api/public/commerce/account/orders/{alice_order_num}",
            site.base
        ))
        .header(header::COOKIE, &c2_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(bob_idor.status(), StatusCode::NOT_FOUND);

    // PUT /account/addresses requires Origin + x-customer-csrf and enforces single default.
    let missing_csrf = site
        .http
        .put(format!(
            "{}/api/public/commerce/account/addresses",
            site.base
        ))
        .header("Origin", &site.base)
        .header(header::COOKIE, &c1_cookie)
        .json(&json!({ "addresses": [] }))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_csrf.status(), StatusCode::FORBIDDEN);

    let bad_origin = site
        .http
        .put(format!(
            "{}/api/public/commerce/account/addresses",
            site.base
        ))
        .header("Origin", "https://evil.example")
        .header(header::COOKIE, &c1_cookie)
        .header("x-customer-csrf", &c1_csrf)
        .json(&json!({ "addresses": [] }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_origin.status(), StatusCode::FORBIDDEN);

    let two_defaults = site
        .http
        .put(format!("{}/api/public/commerce/account/addresses", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &c1_cookie)
        .header("x-customer-csrf", &c1_csrf)
        .json(&json!({
            "addresses": [
                { "id": "a1", "label": "Home", "is_default": true, "address": { "recipient_name": "Alice", "phone": "0909888777", "address_line1": "12 Le Loi", "city_or_province": "HCMC", "country_code": "VN" } },
                { "id": "a2", "label": "Work", "is_default": true, "address": { "recipient_name": "Alice", "phone": "0909888777", "address_line1": "99 Pasteur", "city_or_province": "HCMC", "country_code": "VN" } }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(two_defaults.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let save_ok = site
        .http
        .put(format!(
            "{}/api/public/commerce/account/addresses",
            site.base
        ))
        .header("Origin", &site.base)
        .header(header::COOKIE, &c1_cookie)
        .header("x-customer-csrf", &c1_csrf)
        .json(&json!({
            "addresses": [{
                "id": "home",
                "label": "Home",
                "is_default": true,
                "address": {
                    "recipient_name": "Alice Nguyen",
                    "phone": "0909888777",
                    "address_line1": "77 Nguyen Du Prefill",
                    "city_or_province": "HCMC",
                    "country_code": "VN"
                }
            }]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(save_ok.status(), StatusCode::OK);

    // PATCH /api/customer/me rejects commerce_addresses and preserves saved addresses on merge_meta: false.
    let reject_meta = site
        .http
        .patch(format!("{}/api/customer/me", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &c1_cookie)
        .header("x-customer-csrf", &c1_csrf)
        .json(&json!({ "meta": { "commerce_addresses": [] } }))
        .send()
        .await
        .unwrap();
    assert_eq!(reject_meta.status(), StatusCode::BAD_REQUEST);

    let keep_meta = site
        .http
        .patch(format!("{}/api/customer/me", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &c1_cookie)
        .header("x-customer-csrf", &c1_csrf)
        .json(&json!({ "meta": { "favorite_color": "blue" }, "merge_meta": false }))
        .send()
        .await
        .unwrap();
    assert_eq!(keep_meta.status(), StatusCode::OK);

    let addr_after = site
        .http
        .get(format!(
            "{}/api/public/commerce/account/addresses",
            site.base
        ))
        .header(header::COOKIE, &c1_cookie)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(
        addr_after["addresses"][0]["address"]["address_line1"],
        "77 Nguyen Du Prefill"
    );

    // GET /checkout prefills default address; logout clears od_receipt.
    let c2_cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c2_cart_cookie = extract_cookies(c2_cart.headers());
    let chk_html = site
        .http
        .get(format!("{}/checkout", site.base))
        .header(header::COOKIE, format!("{c2_cart_cookie}; {c1_cookie}"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(chk_html.contains("77 Nguyen Du Prefill"), "{chk_html}");

    let logout = site
        .http
        .post(format!("{}/api/customer/logout", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &c1_cookie)
        .header("x-customer-csrf", &c1_csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    let set_cookies: Vec<String> = logout
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    assert!(
        set_cookies
            .iter()
            .any(|s| s.starts_with("od_receipt=") && s.contains("Max-Age=0")),
        "expected od_receipt clearing Set-Cookie, got {set_cookies:?}"
    );
}
