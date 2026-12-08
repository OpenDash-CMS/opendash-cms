use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies};

#[tokio::test]
async fn storefront_routes_jsonld_vietqr_cache_discipline_and_studio_blocks() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let img = site.upload_png("ceramic.png").await;
    let p = site
        .create_simple_product(
            "Ceramic Mug",
            "ceramic-mug",
            "MUG-001",
            150000,
            12,
            vec![&img],
        )
        .await;
    let eid = p["entry"]["id"].as_i64().unwrap();
    let vid = p["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // 1. Storefront routes return 200 and expected HTML / JSON-LD.
    let shop = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap();
    let shop_st = shop.status();
    let shop_html = shop.text().await.unwrap();
    assert_eq!(
        shop_st,
        StatusCode::OK,
        "shop returned {shop_st}: {shop_html}"
    );
    assert!(shop_html.contains("Ceramic Mug"));
    assert!(shop_html.contains("/assets/opendash-commerce.js"));

    let prod = site
        .http
        .get(format!("{}/products/ceramic-mug", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(prod.status(), StatusCode::OK);
    let prod_html = prod.text().await.unwrap();
    assert!(prod_html.contains("application/ld+json"));
    assert!(prod_html.contains("\"@type\":\"Product\""));

    // 2. Cart-cookie cache discipline & bank_vietqr inline <svg on /order-received.
    let cart_add = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(cart_add.status(), StatusCode::OK);
    let cart_cookie = extract_cookies(cart_add.headers());

    let chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&cart_cookie),
            json!({
                "idempotency_key": "storefront-qr-001",
                "customer_name": "Mai",
                "customer_phone": "0988777666",
                "shipping_address": { "address_line1": "9 Tran Phu", "city_or_province": "Danang", "country_code": "VN" },
                "payment_method": "bank_vietqr"
            }),
        )
        .await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let receipt_cookie = extract_cookie_pair(chk.headers(), "od_receipt").unwrap();

    let rec = site
        .http
        .get(format!("{}/order-received", site.base))
        .header(header::COOKIE, &receipt_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(rec.status(), StatusCode::OK);
    let cc = rec
        .headers()
        .get(header::CACHE_CONTROL)
        .unwrap()
        .to_str()
        .unwrap()
        .to_ascii_lowercase();
    assert!(
        cc.contains("no-store"),
        "expected no-store on /order-received: {cc}"
    );
    let rec_html = rec.text().await.unwrap();
    assert!(rec_html.contains("<svg"), "expected offline VietQR SVG");
    assert!(
        !rec_html.contains("vietqr.io"),
        "must stay 100% offline without external QR URLs"
    );

    // 3. Mode 2 Studio page embedding all 5 core commerce blocks renders ON and suppresses OFF.
    let page_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries",
            None,
            Some(json!({ "title": "Commerce Blocks Showcase", "slug": "shop-showcase", "values": {} })),
        )
        .await;
    assert_eq!(page_resp.status(), StatusCode::CREATED);
    let page_create: Value = page_resp.json().await.unwrap();
    let page_id = page_create["entry"]["id"]
        .as_i64()
        .or_else(|| page_create["id"].as_i64())
        .unwrap();
    let builder_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-comm",
            "block_id": "core/section",
            "children": [
                { "id": "cb-1", "block_id": "core/cart-badge", "props": { "label": "Bag", "href": "/cart" } },
                { "id": "mc-1", "block_id": "core/mini-cart", "props": { "heading": "Quick Bag", "checkout_label": "Pay Now" } },
                { "id": "pg-1", "block_id": "core/product-grid", "props": { "title": "Featured Goods", "columns": "3", "limit": 6 } },
                { "id": "gal-1", "block_id": "core/product-gallery", "props": { "product_id": eid, "show_thumbnails": true } },
                { "id": "buy-1", "block_id": "core/product-buy-box", "props": { "product_id": eid, "button_label": "Buy Mug", "show_sku": true, "show_stock": true } }
            ]
        }]
    });
    let put_b = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/entries/page/{page_id}/builder"),
            Some("\"v1\""),
            Some(builder_doc),
        )
        .await;
    assert_eq!(put_b.status(), StatusCode::OK);
    let pub_b = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/content-types/page/entries/{page_id}/publication"),
            Some("\"v2\""),
            Some(json!({ "status": "published" })),
        )
        .await;
    assert_eq!(pub_b.status(), StatusCode::OK);

    // Anonymous without od_cart cookie stays public-cacheable; with od_cart cookie marks private, no-store + Vary: Cookie.
    let anon_page = site
        .http
        .get(format!("{}/shop-showcase", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(anon_page.status(), StatusCode::OK);
    let anon_cc = anon_page
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    assert!(
        !anon_cc.contains("private"),
        "request without od_cart should stay cacheable: {anon_cc}"
    );
    let anon_html = anon_page.text().await.unwrap();
    assert!(anon_html.contains("Featured Goods"));
    assert!(anon_html.contains("Ceramic Mug"));
    assert!(anon_html.contains("Buy Mug"));
    assert!(anon_html.contains("Quick Bag"));
    assert!(anon_html.contains("data-od-cart-badge"));

    let with_cart = site
        .http
        .get(format!("{}/shop-showcase", site.base))
        .header(header::COOKIE, "od_cart=fake-visitor-cart-token")
        .send()
        .await
        .unwrap();
    assert_eq!(with_cart.status(), StatusCode::OK);
    let vary = with_cart
        .headers()
        .get(header::VARY)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let cc_priv = with_cart
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        vary.to_ascii_lowercase().contains("cookie"),
        "Vary: Cookie required when cart read: {vary}"
    );
    assert!(
        cc_priv.contains("private") && cc_priv.contains("no-store"),
        "private no-store required when cart cookie present: {cc_priv}"
    );

    // Toggling Commerce OFF suppresses the 5 blocks gracefully on the Studio page.
    site.toggle_commerce(false).await;
    let off_page = site
        .http
        .get(format!("{}/shop-showcase", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(off_page.status(), StatusCode::OK);
    let off_html = off_page.text().await.unwrap();
    assert!(!off_html.contains("Featured Goods"));
    assert!(!off_html.contains("Buy Mug"));
    assert!(!off_html.contains("data-od-cart-badge"));
}
