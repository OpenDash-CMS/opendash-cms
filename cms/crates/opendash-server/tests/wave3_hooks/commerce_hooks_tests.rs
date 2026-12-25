use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::{
    install_folder_plugin,
    mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies},
    poll_plugin_events,
};

#[tokio::test]
async fn order_refunded_low_stock_four_paths_and_review_events() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let rev_cfg: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/settings", None, None)
        .await
        .json()
        .await
        .unwrap();
    let cfg_ver = rev_cfg["version"].as_i64().unwrap();
    let mut settings = rev_cfg["settings"].clone();
    settings["reviews"]["enabled"] = json!(true);
    settings["reviews"]["require_verified_purchase"] = json!(false);
    settings["reviews"]["auto_approve_verified"] = json!(true);
    let save_cfg = site
        .admin_req(
            Method::PUT,
            "/api/admin/commerce/settings",
            Some(&format!("\"v{cfg_ver}\"")),
            Some(settings),
        )
        .await;
    assert_eq!(save_cfg.status(), StatusCode::OK);

    let manifest = serde_json::to_string(&json!({
        "id": "comm-events",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": "0.7.1",
        "name": "Commerce Event Recorder",
        "entrypoint": "plugin.js",
        "permissions": { "sqlite": ["kv_read", "kv_write"] },
        "hooks": [
            "commerce/order_refunded",
            "commerce/low_stock",
            "commerce/review_submitted",
            "commerce/review_approved"
        ],
        "actions": [{ "id": "list-events", "title": "List Events", "required_role": "admin", "capabilities": ["kv_read", "kv_list"] }]
    }))
    .unwrap();
    let js = r#"
        const rec = (name) => (env) => {
            od.kv.set("ev_" + env.correlation_id, { hook: name, payload: env.payload });
        };
        od.on("commerce/order_refunded", rec("commerce/order_refunded"));
        od.on("commerce/low_stock", rec("commerce/low_stock"));
        od.on("commerce/review_submitted", rec("commerce/review_submitted"));
        od.on("commerce/review_approved", rec("commerce/review_approved"));
        od.addAction("list-events", () => {
            const items = od.kv.list("ev_", 100).items || [];
            return { events: items.map((it) => it.value) };
        });
    "#;
    install_folder_plugin(
        &site,
        "comm-events",
        "Commerce Event Recorder",
        &[("manifest.json", manifest), ("plugin.js", js.to_owned())],
    )
    .await;

    // Seed product with stock=8 and initial low-stock product (stock=2 must NOT emit low_stock).
    let _seed_low = site
        .create_simple_product("Initial Low", "initial-low", "INIT-LOW", 50_000, 2, vec![])
        .await;
    let prod = site
        .create_simple_product("Limited Mug", "limited-mug", "LMUG-1", 100_000, 8, vec![])
        .await;
    let eid = prod["entry"]["id"].as_i64().unwrap();
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // Path 1: Checkout 4 units (8 -> 4, reason="checkout", crossed_threshold=true).
    let c1 = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 4 }),
        )
        .await;
    let c_cookie = extract_cookies(c1.headers());
    let chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&c_cookie),
            json!({
                "idempotency_key": "w3-ev-chk-01",
                "customer_name": "Buyer",
                "customer_phone": "0908880111",
                "customer_email": "buyer-secret@example.com",
                "shipping_address": { "address_line1": "88 Le Loi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let receipt_cookie = extract_cookie_pair(chk.headers(), "od_receipt").unwrap();
    let chk_j: Value = chk.json().await.unwrap();
    let ord_num = chk_j["order_number"].as_str().unwrap().to_owned();
    let ord_tok = chk_j["lookup_token"].as_str().unwrap().to_owned();

    // Refresh variant version after checkout decremented stock_qty and bumped version.
    let comm_after_chk: Value = site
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
    let mut v_ver = comm_after_chk["variants"][0]["version"].as_i64().unwrap();

    // Restock +2 (4 -> 6) must NOT emit low_stock.
    let inc = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/inventory/adjust",
            Some(&format!("\"v{v_ver}\"")),
            Some(json!({ "variant_id": vid, "delta_qty": 2 })),
        )
        .await;
    assert_eq!(inc.status(), StatusCode::OK);
    v_ver = inc.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    // Path 2: Adjust Inventory delta -3 (6 -> 3, reason="admin_adjustment", crossed_threshold=true).
    let dec = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/inventory/adjust",
            Some(&format!("\"v{v_ver}\"")),
            Some(json!({ "variant_id": vid, "delta_qty": -3 })),
        )
        .await;
    assert_eq!(dec.status(), StatusCode::OK);
    v_ver = dec.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    // Path 3: Quick update variant (3 -> 2, reason="quick_update", crossed_threshold=false).
    let q_upd = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/variants/{vid}/quick"),
            Some(&format!("\"v{v_ver}\"")),
            Some(json!({ "stock_qty": 2 })),
        )
        .await;
    assert_eq!(q_upd.status(), StatusCode::OK);
    let _ = q_upd.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    // Refresh meta version before product_save since quick_update/adjust bump meta.version.
    let comm_before_save: Value = site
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
    let meta_ver = comm_before_save["meta"]["version"].as_i64().unwrap();

    // Path 4: Product commerce save (2 -> 0, reason="product_save", out_of_stock=true).
    let p_save = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/commerce/products/{eid}"),
            Some(&format!("\"v{meta_ver}\"")),
            Some(json!({
                "product_kind": "simple", "gallery_media_ids": [], "taxable": true, "requires_shipping": true, "weight_grams": 250,
                "options": [],
                "variants": [{ "id": vid, "sku": "LMUG-1", "title": "Default", "price_minor": 100_000, "compare_at_minor": 150_000, "track_inventory": true, "stock_qty": 0, "weight_grams": 250, "is_default": true }]
            })),
        )
        .await;
    assert_eq!(p_save.status(), StatusCode::OK);

    // Partial refund then full refund (order_refunded without PII).
    let ord_list: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={ord_num}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let ord_id = ord_list["items"][0]["id"].as_i64().unwrap();
    let ord_detail: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{ord_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let item_id = ord_detail["items"][0]["id"].as_i64().unwrap();
    let paid = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{ord_id}/payment"),
            Some("\"v1\""),
            Some(json!({ "action": "mark_paid" })),
        )
        .await;
    assert_eq!(paid.status(), StatusCode::OK);
    let ov = paid.json::<Value>().await.unwrap()["order"]["version"]
        .as_i64()
        .unwrap();

    // Submit verified-purchase review while order is Paid (before full refund), triggering both review_submitted and review_approved (auto_approved: true).
    let v_rev = site
        .public_post(
            &format!("/api/public/commerce/products/{eid}/reviews"),
            Some(&receipt_cookie),
            json!({ "rating": 5, "author_name": "Verified Buyer", "author_email": "buyer-pii@example.com", "title": "Perfect", "body": "Fast shipping.", "order_number": ord_num, "lookup_token": ord_tok }),
        )
        .await;
    assert_eq!(v_rev.status(), StatusCode::CREATED);

    let ref1 = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{ord_id}/payment"),
            Some(&format!("\"v{ov}\"")),
            Some(json!({ "action": "mark_refunded", "amount_minor": 100_000, "note": "Damaged cup", "restock_items": [{ "order_item_id": item_id, "qty": 1 }] })),
        )
        .await;
    assert_eq!(ref1.status(), StatusCode::OK);
    let ov2 = ref1.json::<Value>().await.unwrap()["order"]["version"]
        .as_i64()
        .unwrap();
    let ref2 = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{ord_id}/payment"),
            Some(&format!("\"v{ov2}\"")),
            Some(json!({ "action": "mark_refunded" })),
        )
        .await;
    assert_eq!(ref2.status(), StatusCode::OK);

    // Guest unverified review: pending -> manual approve -> admin_reply edit (must NOT re-emit review_approved).
    let g_rev = site
        .public_post(
            &format!("/api/public/commerce/products/{eid}/reviews"),
            None,
            json!({ "rating": 4, "author_name": "Guest", "author_email": "guest-pii@example.com", "title": "Good", "body": "Nice finish." }),
        )
        .await;
    assert_eq!(g_rev.status(), StatusCode::CREATED);
    let g_id = g_rev.json::<Value>().await.unwrap()["review"]["id"]
        .as_i64()
        .unwrap();

    let app_r = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/reviews/{g_id}"),
            Some("\"v1\""),
            Some(json!({ "status": "approved" })),
        )
        .await;
    assert_eq!(app_r.status(), StatusCode::OK);
    let rep_r = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/reviews/{g_id}"),
            Some("\"v2\""),
            Some(json!({ "admin_reply": "Thanks!" })),
        )
        .await;
    assert_eq!(rep_r.status(), StatusCode::OK);

    let events = poll_plugin_events(&site, "comm-events", "list-events", 10).await;
    let lows = expect_hook(&site, &events, "commerce/low_stock", 4).await;
    assert!(
        lows.iter().all(|p| p["variant_id"] == vid),
        "unexpected low_stock: {lows:?}"
    );
    assert!(lows.iter().any(|p| p["reason"] == "checkout"
        && p["previous_stock"] == 8
        && p["stock_qty"] == 4
        && p["crossed_threshold"] == true
        && p["out_of_stock"] == false));
    assert!(lows.iter().any(|p| p["reason"] == "admin_adjustment"
        && p["previous_stock"] == 6
        && p["stock_qty"] == 3
        && p["crossed_threshold"] == true));
    assert!(lows.iter().any(|p| p["reason"] == "quick_update"
        && p["previous_stock"] == 3
        && p["stock_qty"] == 2
        && p["crossed_threshold"] == false));
    assert!(lows.iter().any(|p| p["reason"] == "product_save"
        && p["previous_stock"] == 2
        && p["stock_qty"] == 0
        && p["out_of_stock"] == true));

    let refunds = expect_hook(&site, &events, "commerce/order_refunded", 2).await;
    assert!(refunds.iter().any(|p| p["refunded_amount_minor"] == 100_000
        && p["cumulative_refunded_minor"] == 100_000
        && p["is_full_refund"] == false
        && p["restocked"] == true
        && p["note"] == "Damaged cup"));
    assert!(refunds.iter().any(|p| p["is_full_refund"] == true
        && p["cumulative_refunded_minor"] == p["total_minor"]
        && p["restocked"] == false));
    for r in &refunds {
        assert!(
            r.get("customer_email").is_none()
                && r.get("customer_phone").is_none()
                && r.get("shipping_address").is_none()
        );
    }

    let sub_revs = expect_hook(&site, &events, "commerce/review_submitted", 2).await;
    assert!(sub_revs.iter().all(|p| p.get("author_email").is_none()));
    assert!(sub_revs.iter().any(|p| p["review_id"] == g_id
        && p["status"] == "pending"
        && p["auto_approved"] == false));
    assert!(sub_revs.iter().any(|p| p["status"] == "approved"
        && p["auto_approved"] == true
        && p["verified_purchase"] == true));

    let app_revs = expect_hook(&site, &events, "commerce/review_approved", 2).await;
    assert!(app_revs.iter().all(|p| p.get("author_email").is_none()));
    assert!(
        app_revs
            .iter()
            .any(|p| p["review_id"] == g_id && p["auto_approved"] == false)
    );
    assert!(
        app_revs
            .iter()
            .any(|p| p["review_id"] != g_id && p["auto_approved"] == true)
    );

    let logs = fetch_comm_logs(&site).await;
    let err_logs: Vec<&Value> = logs["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|it| it["level"] == "error")
        .collect();
    assert!(
        err_logs.is_empty(),
        "unexpected comm-events error logs: {err_logs:?}"
    );
}

async fn fetch_comm_logs(site: &CommerceSite) -> Value {
    site.admin_req(
        Method::GET,
        "/api/admin/plugins/comm-events/logs?limit=100",
        None,
        None,
    )
    .await
    .json()
    .await
    .unwrap()
}

async fn expect_hook(
    site: &CommerceSite,
    events: &[Value],
    hook: &str,
    expected: usize,
) -> Vec<Value> {
    let items: Vec<Value> = events
        .iter()
        .filter(|e| e["hook"] == hook)
        .map(|e| e["payload"].clone())
        .collect();
    if items.len() != expected {
        let logs = fetch_comm_logs(site).await;
        panic!(
            "expected {expected} {hook}, got {}; events={events:?}; logs={logs}",
            items.len()
        );
    }
    items
}
