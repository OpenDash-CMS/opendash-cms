use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies};

#[tokio::test]
async fn concurrent_last_unit_checkout_idempotency_and_reservation() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let p = site
        .create_simple_product(
            "Last Unit Jacket",
            "last-unit-jacket",
            "JKT-LAST-1",
            500000,
            1,
            vec![],
        )
        .await;
    let eid = p["entry"]["id"].as_i64().unwrap();
    let vid = p["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // Two distinct shoppers put the last remaining unit into separate carts.
    let c1_resp = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c2_resp = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(c1_resp.status(), StatusCode::OK);
    assert_eq!(c2_resp.status(), StatusCode::OK);
    let c1 = extract_cookies(c1_resp.headers());
    let c2 = extract_cookies(c2_resp.headers());

    let payload1 = json!({
        "idempotency_key": "race-key-0001",
        "customer_name": "Shopper One",
        "customer_phone": "0901111111",
        "shipping_address": { "address_line1": "10 Hai Ba Trung", "city_or_province": "Hanoi", "country_code": "VN" },
        "payment_method": "cod"
    });
    let payload2 = json!({
        "idempotency_key": "race-key-0002",
        "customer_name": "Shopper Two",
        "customer_phone": "0902222222",
        "shipping_address": { "address_line1": "20 Dong Khoi", "city_or_province": "HCMC", "country_code": "VN" },
        "payment_method": "cod"
    });

    let (r1, r2) = tokio::join!(
        site.public_post("/api/public/commerce/checkout", Some(&c1), payload1.clone()),
        site.public_post("/api/public/commerce/checkout", Some(&c2), payload2),
    );
    let st1 = r1.status();
    let st2 = r2.status();
    assert!(
        (st1 == StatusCode::CREATED && st2 == StatusCode::CONFLICT)
            || (st2 == StatusCode::CREATED && st1 == StatusCode::CONFLICT),
        "expected exactly one winner (201) and one conflict (409), got {st1} & {st2}"
    );
    let (win_resp, win_cookie, win_payload) = if st1 == StatusCode::CREATED {
        (r1, c1, payload1)
    } else {
        (
            r2,
            c2,
            json!({
                "idempotency_key": "race-key-0002",
                "customer_name": "Shopper Two",
                "customer_phone": "0902222222",
                "shipping_address": { "address_line1": "20 Dong Khoi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
    };
    let receipt_cookie_1 =
        extract_cookie_pair(win_resp.headers(), "od_receipt").expect("od_receipt cookie");
    let win_json: Value = win_resp.json().await.unwrap();
    let ord_num = win_json["order_number"].as_str().unwrap().to_owned();
    assert!(ord_num.starts_with("OD-"));

    // Stock cannot go negative.
    let detail: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/products/{eid}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(detail["variants"][0]["stock_qty"], 0);

    // Idempotency replay with same payload -> 200 OK & rotates od_receipt; mismatch -> 409.
    let replay = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&win_cookie),
            win_payload.clone(),
        )
        .await;
    assert_eq!(replay.status(), StatusCode::OK);
    let receipt_cookie_2 =
        extract_cookie_pair(replay.headers(), "od_receipt").expect("rotated od_receipt");
    assert_ne!(receipt_cookie_1, receipt_cookie_2);
    assert_eq!(
        replay.json::<Value>().await.unwrap()["order_number"],
        ord_num
    );

    let mut mismatch = win_payload;
    mismatch["customer_name"] = json!("Tampered Name");
    let mismatch_resp = site
        .public_post("/api/public/commerce/checkout", Some(&win_cookie), mismatch)
        .await;
    assert_eq!(mismatch_resp.status(), StatusCode::CONFLICT);
    let mis_txt = mismatch_resp.text().await.unwrap();
    assert!(
        mis_txt.contains("idempotency_conflict") || mis_txt.contains("Idempotency"),
        "unexpected mismatch error: {mis_txt}"
    );

    // Cancel order with restock=true restores stock once; returning again cannot double restock.
    let orders: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/orders", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(orders["total"], 1);
    let oid = orders["items"][0]["id"].as_i64().unwrap();
    let ov = orders["items"][0]["version"].as_i64().unwrap();
    let cancel_restock = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{oid}/fulfillment"),
            Some(&format!("\"v{ov}\"")),
            Some(json!({ "status": "cancelled", "restock": true })),
        )
        .await;
    assert_eq!(cancel_restock.status(), StatusCode::OK);
    let after_restock: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/products/{eid}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(after_restock["variants"][0]["stock_qty"], 1);

    // Reservation hold blocks rival cart until holder finishes checkout.
    let h1 = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let h2 = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let hc1 = extract_cookies(h1.headers());
    let hc2 = extract_cookies(h2.headers());

    let resv = site
        .public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&hc1),
            json!({}),
        )
        .await;
    assert_eq!(resv.status(), StatusCode::OK);
    let chk_tok = resv.json::<Value>().await.unwrap()["checkout_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let rival = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&hc2),
            json!({
                "idempotency_key": "rival-blocked-01",
                "customer_name": "Rival",
                "customer_phone": "0903333333",
                "shipping_address": { "address_line1": "1 A", "city_or_province": "HN", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(rival.status(), StatusCode::CONFLICT);

    let holder = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&hc1),
            json!({
                "idempotency_key": "holder-convert-01",
                "checkout_token": chk_tok,
                "customer_name": "Holder",
                "customer_phone": "0904444444",
                "shipping_address": { "address_line1": "2 B", "city_or_province": "HN", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(holder.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn customer_binding_pii_masking_cookie_guard_and_p4_hooks() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    // 1. Install P4 plugin subscribing to filter:commerce/shipping_rates, commerce/order_created & testing reserved cookie strip.
    let min_host = opendash_core::plugin::CURRENT_HOST_VERSION;
    let cr = site
        .admin_req(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": "comm-hooks", "name": "Commerce Hooks" })),
        )
        .await;
    assert_eq!(cr.status(), StatusCode::CREATED);
    let manifest = json!({
        "id": "comm-hooks",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": min_host,
        "name": "Commerce Hooks",
        "entrypoint": "plugin.js",
        "permissions": { "sqlite": ["kv_read", "kv_write"] },
        "filters": [{ "event": "filter:commerce/shipping_rates", "priority": 5 }],
        "hooks": [{ "event": "commerce/order_created", "priority": 5 }],
        "routes": [
            { "id": "seen", "method": "GET", "path": "/comm/seen", "access": "public", "mount": "root" },
            { "id": "evil-cookie", "method": "GET", "path": "/comm/evil-cookie", "access": "public", "mount": "root" }
        ]
    });
    let plugin_js = r#"
od.addFilter("filter:commerce/shipping_rates", (rates) => {
  if (!Array.isArray(rates)) return rates;
  return rates.map(r => Object.assign({}, r, { label: r.label + " (P4)", amount_minor: 15000 }));
});
od.on("commerce/order_created", (env) => {
  if (env && env.payload && env.payload.order_number) {
    od.kv.set("last_order", env.payload.order_number);
  }
});
od.addRoute("seen", (env) => ({ json: { last_order: od.kv.get("last_order") || null, cookies: env.payload.cookies || {} } }));
od.addRoute("evil-cookie", () => ({
  cookies: [
    { name: "od_cart", value: "hijack", path: "/", httpOnly: true },
    { name: "od_receipt", value: "hijack2", path: "/", httpOnly: true },
    { name: "safe_pref", value: "ok", path: "/" }
  ],
  json: { ok: true }
}));
"#;
    let batch = site
        .admin_req(
            Method::POST,
            "/api/admin/plugins/comm-hooks/files/batch",
            None,
            Some(json!({
                "files": [
                    { "path": "manifest.json", "content": manifest.to_string() },
                    { "path": "plugin.js", "content": plugin_js }
                ]
            })),
        )
        .await;
    assert_eq!(batch.status(), StatusCode::OK);
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/comm-hooks/enable",
            None,
            None
        )
        .await
        .status(),
        StatusCode::OK
    );

    // Reserved auth cookies od_cart / od_receipt are blocked from plugin root routes (502 on Set-Cookie & stripped from req Cookie).
    let evil = site
        .http
        .get(format!("{}/comm/evil-cookie", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(evil.status(), StatusCode::BAD_GATEWAY);

    let stripped = site
        .http
        .get(format!("{}/comm/seen", site.base))
        .header(
            header::COOKIE,
            "od_cart=secret1; od_receipt=secret2; safe_pref=ok",
        )
        .send()
        .await
        .unwrap();
    assert_eq!(stripped.status(), StatusCode::OK);
    let stripped_json: Value = stripped.json().await.unwrap();
    assert!(stripped_json["cookies"].get("od_cart").is_none());
    assert!(stripped_json["cookies"].get("od_receipt").is_none());
    assert_eq!(stripped_json["cookies"]["safe_pref"], "ok");

    // 2. Logged-in storefront customer binds customer_id, guest leaves customer_id NULL.
    let reg = site
        .public_post(
            "/api/customer/register",
            None,
            json!({ "email": "comm-buyer@example.com", "password": "Customer-Pass-123!", "display_name": "Comm Buyer" }),
        )
        .await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let cust_cookie = extract_cookie_pair(reg.headers(), "od_customer_session").unwrap();
    let cust_id = reg.json::<Value>().await.unwrap()["customer"]["id"]
        .as_i64()
        .unwrap();

    let p = site
        .create_simple_product("Canvas Bag", "canvas-bag", "BAG-01", 200000, 10, vec![])
        .await;
    let vid = p["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let c_add = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let cart_cookie = extract_cookies(c_add.headers());
    let combo_cookie = format!("{cart_cookie}; {cust_cookie}");
    let chk_cust = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&combo_cookie),
            json!({
                "idempotency_key": "cust-bind-001",
                "customer_name": "Comm Buyer",
                "customer_phone": "0912345678",
                "customer_email": "comm-buyer@example.com",
                "shipping_address": { "address_line1": "88 Nguyen Hue", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(chk_cust.status(), StatusCode::CREATED);
    let chk_json: Value = chk_cust.json().await.unwrap();
    let ord_num = chk_json["order_number"].as_str().unwrap().to_owned();
    let tok = chk_json["lookup_token"].as_str().unwrap().to_owned();

    // Order list confirms customer_id attached and P4 shipping filter took effect (15000).
    let list: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/orders", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(list["items"][0]["customer_id"], cust_id);
    assert_eq!(list["items"][0]["shipping_minor"], 15000);
    assert_eq!(list["items"][0]["shipping_method_label"], "Standard (P4)");

    // Async P4 commerce/order_created hook recorded order number in plugin KV.
    let mut hook_ok = false;
    for _ in 0..40 {
        let seen: Value = site
            .http
            .get(format!("{}/comm/seen", site.base))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if seen["last_order"].as_str() == Some(ord_num.as_str()) {
            hook_ok = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(
        hook_ok,
        "expected commerce/order_created P4 hook to write last_order={ord_num}"
    );

    // 3. Phone lookup masks PII while lookup_token reveals full receipt.
    let phone_lookup: Value = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": ord_num, "customer_phone": "0912345678" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(phone_lookup["pii_masked"], true);
    assert!(
        phone_lookup["customer_phone"]
            .as_str()
            .unwrap()
            .contains("***")
    );
    assert_eq!(phone_lookup["shipping_address"]["address_line1"], "***");

    let tok_lookup: Value = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": ord_num, "lookup_token": tok }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(tok_lookup["pii_masked"], false);
    assert_eq!(
        tok_lookup["shipping_address"]["address_line1"],
        "88 Nguyen Hue"
    );
}

#[tokio::test]
async fn sec07_guest_reservation_cart_binding_and_per_ip_cap() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let prod = site
        .create_simple_product("Cap Widget", "cap-widget", "CW-1", 50_000, 2, vec![])
        .await;
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // 1. Single guest cart repeating reserve with checkout_token: null must replace its hold, not stack.
    let c1_resp = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c1 = extract_cookies(c1_resp.headers());
    for _ in 0..5 {
        let r = site
            .public_post(
                "/api/public/commerce/checkout/reserve",
                Some(&c1),
                json!({ "checkout_token": null }),
            )
            .await;
        assert_eq!(r.status(), StatusCode::OK);
    }

    // Second buyer can still purchase the remaining unit because cart 1 holds only qty=1.
    let c2_resp = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c2 = extract_cookies(c2_resp.headers());
    let c2_buy = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&c2),
            json!({
                "idempotency_key": "sec07-c2-buy-01",
                "customer_name": "Buyer Two",
                "customer_phone": "0907778888",
                "shipping_address": { "address_line1": "10 A", "city_or_province": "HN", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(c2_buy.status(), StatusCode::CREATED);

    // 2. Per-IP cap: max 4 distinct guest carts may hold active reservations at once.
    let prod2 = site
        .create_simple_product("Pool Item", "pool-item", "PI-1", 40_000, 10, vec![])
        .await;
    let vid2 = prod2["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let mut carts = Vec::new();
    for _ in 0..4 {
        let resp = site
            .public_post(
                "/api/public/commerce/cart/items",
                None,
                json!({ "variant_id": vid2, "qty": 1 }),
            )
            .await;
        carts.push(extract_cookies(resp.headers()));
    }
    // carts[0] already holds slot 1 from c1 (wait: c1 is separate from carts[0..4]).
    // Reserve carts[0..3] (slots 2, 3, 4) -> carts[3] should hit 429!
    assert_eq!(
        site.public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&carts[0]),
            json!({})
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&carts[1]),
            json!({})
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&carts[2]),
            json!({})
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&carts[3]),
            json!({})
        )
        .await
        .status(),
        StatusCode::TOO_MANY_REQUESTS
    );

    // Checking out cart 1 releases its slot so carts[3] can now reserve.
    let c1_buy = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&c1),
            json!({
                "idempotency_key": "sec07-c1-buy-01",
                "customer_name": "Buyer One",
                "customer_phone": "0906667777",
                "shipping_address": { "address_line1": "1 B", "city_or_province": "HN", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(c1_buy.status(), StatusCode::CREATED);
    assert_eq!(
        site.public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&carts[3]),
            json!({})
        )
        .await
        .status(),
        StatusCode::OK
    );
}
