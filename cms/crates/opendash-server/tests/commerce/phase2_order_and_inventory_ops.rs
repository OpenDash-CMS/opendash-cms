use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookies};

#[tokio::test]
async fn cumulative_refunds_restock_inventory_quick_edit_order_ops_and_overview() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let prod = site
        .create_simple_product("Desk Lamp", "desk-lamp", "LMP-01", 100000, 10, vec![])
        .await;
    let eid = prod["entry"]["id"].as_i64().unwrap();
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let mut v_ver = prod["commerce"]["variants"][0]["version"].as_i64().unwrap();

    // Quick variant update + inventory adjust enforce CAS without bumping content_entries.version.
    let no_cas = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/variants/{vid}/quick"),
            None,
            Some(json!({ "price_minor": 110000 })),
        )
        .await;
    assert_eq!(no_cas.status(), StatusCode::PRECONDITION_REQUIRED);

    let stale_cas = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/variants/{vid}/quick"),
            Some("\"v999\""),
            Some(json!({ "price_minor": 110000 })),
        )
        .await;
    assert_eq!(stale_cas.status(), StatusCode::PRECONDITION_FAILED);

    let quick_ok = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/variants/{vid}/quick"),
            Some(&format!("\"v{v_ver}\"")),
            Some(json!({ "price_minor": 100000, "stock_qty": 12 })),
        )
        .await;
    assert_eq!(quick_ok.status(), StatusCode::OK);
    v_ver = quick_ok.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    let adj_ok = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/inventory/adjust",
            Some(&format!("\"v{v_ver}\"")),
            Some(json!({ "variant_id": vid, "delta_qty": 3, "note": "Counted bin" })),
        )
        .await;
    assert_eq!(adj_ok.status(), StatusCode::OK);
    let adj_json: Value = adj_ok.json().await.unwrap();
    assert_eq!(adj_json["stock_qty"], 15);

    let entry_after: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/content-types/product/entries/{eid}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(entry_after["version"], prod["entry"]["version"]);

    // Checkout qty 3 (100000 * 3 + 30000 shipping = 330000) -> stock drops 15 -> 12.
    let cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 3 }),
        )
        .await;
    let c_cookie = extract_cookies(cart.headers());
    let chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&c_cookie),
            json!({
                "idempotency_key": "ops-ord-001",
                "customer_name": "Minh",
                "customer_phone": "0903000111",
                "customer_email": "minh@example.com",
                "shipping_address": { "address_line1": "20 Ly Tu Trong", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let chk_json: Value = chk.json().await.unwrap();
    let order_num = chk_json["order_number"].as_str().unwrap().to_owned();
    let order_list: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={order_num}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let order_id = order_list["items"][0]["id"].as_i64().unwrap();
    let item_id = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{order_id}"),
            None,
            None,
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["items"][0]["id"]
        .as_i64()
        .unwrap();

    // Mark Paid + save internal note (must stay hidden on print output).
    let paid = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/payment"),
            Some("\"v1\""),
            Some(json!({ "action": "mark_paid" })),
        )
        .await;
    assert_eq!(paid.status(), StatusCode::OK);
    let mut ord_ver = paid.json::<Value>().await.unwrap()["order"]["version"]
        .as_i64()
        .unwrap();

    let note_resp = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/note"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({ "internal_note": "TOP_SECRET_STAFF_ONLY", "message": "Verified" })),
        )
        .await;
    assert_eq!(note_resp.status(), StatusCode::OK);
    ord_ver = note_resp.json::<Value>().await.unwrap()["order"]["version"]
        .as_i64()
        .unwrap();

    // Shipping edit + resend email + CSP print HTML.
    let ship = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/orders/{order_id}/shipping"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({
                "customer_name": "Minh Tran",
                "customer_phone": "0903000111",
                "customer_email": "minh@example.com",
                "shipping_address": { "address_line1": "22 Ly Tu Trong", "city_or_province": "HCMC", "country_code": "VN" },
                "tracking_number": "GHN-777",
                "tracking_url": "https://track.example.com/GHN-777"
            })),
        )
        .await;
    assert_eq!(ship.status(), StatusCode::OK);
    ord_ver = ship.json::<Value>().await.unwrap()["order"]["version"]
        .as_i64()
        .unwrap();

    let resend = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/resend-email"),
            None,
            Some(json!({ "kind": "confirmation" })),
        )
        .await;
    assert_eq!(resend.status(), StatusCode::OK);

    let print = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{order_id}/print?kind=invoice"),
            None,
            None,
        )
        .await;
    assert_eq!(print.status(), StatusCode::OK);
    let csp = print
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(csp.contains("script-src 'none'"), "{csp}");
    let print_html = print.text().await.unwrap();
    assert!(print_html.contains("GHN-777"));
    assert!(!print_html.contains("TOP_SECRET_STAFF_ONLY"));

    // Cumulative partial refund #1 (100000 + restock 1 -> stock 12 -> 13).
    let ref1 = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/payment"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({
                "action": "mark_refunded",
                "amount_minor": 100000,
                "note": "Partial damage",
                "restock_items": [{ "order_item_id": item_id, "qty": 1 }]
            })),
        )
        .await;
    assert_eq!(ref1.status(), StatusCode::OK);
    let ref1_json: Value = ref1.json().await.unwrap();
    assert_eq!(ref1_json["order"]["payment_status"], "partially_refunded");
    assert_eq!(ref1_json["refunded_minor"], 100000);
    assert_eq!(ref1_json["items"][0]["restocked_qty"], 1);
    ord_ver = ref1_json["order"]["version"].as_i64().unwrap();

    // Overview net revenue reflects paid - refunded (330000 - 100000 = 230000).
    let overview: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/commerce/overview?range=30d",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(overview["net_revenue_minor"], 230000);

    // Over-refund rejected; final refund completes; cancel restocks only remainder 2.
    let over_ref = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/payment"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({ "action": "mark_refunded", "amount_minor": 230001 })),
        )
        .await;
    assert_eq!(over_ref.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let ref2 = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/payment"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({ "action": "mark_refunded", "amount_minor": 230000 })),
        )
        .await;
    assert_eq!(ref2.status(), StatusCode::OK);
    let ref2_json: Value = ref2.json().await.unwrap();
    assert_eq!(ref2_json["order"]["payment_status"], "refunded");
    assert_eq!(ref2_json["refunded_minor"], 330000);
    ord_ver = ref2_json["order"]["version"].as_i64().unwrap();

    let cancel = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order_id}/fulfillment"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({ "status": "cancelled", "restock": true })),
        )
        .await;
    assert_eq!(cancel.status(), StatusCode::OK);
    let ledger: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/inventory/ledger?variant_id={vid}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ledger["variants"][0]["stock_qty"], 15);
}
