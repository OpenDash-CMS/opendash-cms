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
        .get(format!("{}/product/ceramic-mug", site.base))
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
                { "id": "pg-1", "block_id": "core/product-list", "props": { "columns": 3, "limit": 6 } },
                { "id": "gal-1", "block_id": "core/product-gallery", "props": { "source_mode": "specific", "product_id": eid, "show_thumbnails": true } },
                { "id": "buy-1", "block_id": "core/product-buy-box", "props": { "source_mode": "specific", "product_id": eid, "button_label": "Buy Mug", "show_sku": true, "show_stock": true } },
                { "id": "buy-spec", "block_id": "core/product-buy-box", "props": { "source_mode": "specific", "product_id": eid, "surface": "bordered", "button_label": "Specific Buy", "show_sku": false, "show_stock": false } }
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
    assert!(anon_html.contains("Ceramic Mug"));
    assert!(anon_html.contains("Buy Mug"));
    assert!(anon_html.contains("Specific Buy"));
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
    assert!(!off_html.contains("Ceramic Mug"));
    assert!(!off_html.contains("Buy Mug"));
    assert!(!off_html.contains("data-od-cart-badge"));
}

#[tokio::test]
async fn storefront_ui_blocks_public_catalog_and_global_shell() {
    let site = CommerceSite::start().await;

    // 1. Commerce OFF baseline: regular page gets 0 bytes of commerce shell; catalog endpoint is 404.
    let reg_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries",
            None,
            Some(json!({ "title": "Regular Info Page", "slug": "regular-page", "values": {} })),
        )
        .await;
    assert_eq!(reg_resp.status(), StatusCode::CREATED);
    let reg_json: Value = reg_resp.json().await.unwrap();
    let reg_id = reg_json["entry"]["id"]
        .as_i64()
        .or_else(|| reg_json["id"].as_i64())
        .unwrap();
    let reg_pub = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/content-types/page/entries/{reg_id}/publication"),
            Some("\"v1\""),
            Some(json!({ "status": "published" })),
        )
        .await;
    assert_eq!(reg_pub.status(), StatusCode::OK);

    let off_reg = site
        .http
        .get(format!("{}/regular-page", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(off_reg.status(), StatusCode::OK);
    let off_cc = off_reg
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    assert!(!off_cc.contains("private"), "off_cc={off_cc}");
    let off_reg_html = off_reg.text().await.unwrap();
    assert!(!off_reg_html.contains("/assets/opendash-commerce.css"));
    assert!(!off_reg_html.contains("/assets/opendash-commerce.js"));
    assert!(!off_reg_html.contains("id=\"od-commerce-config\""));

    let off_cat_api = site
        .http
        .get(format!("{}/api/public/commerce/products", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(off_cat_api.status(), StatusCode::NOT_FOUND);
    assert!(
        off_cat_api
            .text()
            .await
            .unwrap()
            .contains("commerce_disabled:")
    );

    // 2. Commerce ON: regular page receives global shell while preserving public, no-cache.
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let term_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/taxonomy/terms",
            None,
            Some(json!({ "kind": "product_cat", "name": "Apparel", "slug": "apparel", "parent_id": null })),
        )
        .await;
    assert_eq!(term_resp.status(), StatusCode::CREATED);
    let cat_id = term_resp.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    let tok = site.product_schema_token().await;
    let prod_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Trail Hoodie",
                "slug": "trail-hoodie",
                "publication_status": "published",
                "term_ids": [cat_id],
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "taxable": true,
                    "requires_shipping": true,
                    "weight_grams": 400,
                    "options": [],
                    "variants": [{
                        "sku": "TH-001",
                        "title": "Default",
                        "price_minor": 300000,
                        "compare_at_minor": 400000,
                        "track_inventory": true,
                        "stock_qty": 8,
                        "weight_grams": 400,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    assert_eq!(prod_resp.status(), StatusCode::CREATED);
    let vid = prod_resp.json::<Value>().await.unwrap()["commerce"]["variants"][0]["id"]
        .as_i64()
        .unwrap();

    let on_reg = site
        .http
        .get(format!("{}/regular-page", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(on_reg.status(), StatusCode::OK);
    let on_cc = on_reg
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    assert_eq!(
        on_cc, off_cc,
        "global commerce shell must not downgrade regular page cache: {on_cc}"
    );
    let on_reg_html = on_reg.text().await.unwrap();
    assert!(on_reg_html.contains("/assets/opendash-commerce.css"));
    assert!(on_reg_html.contains("/assets/opendash-commerce.js"));
    assert!(on_reg_html.contains("id=\"od-commerce-config\""));

    for anon_store_path in ["/shop", "/product-category/apparel"] {
        let sr = site
            .http
            .get(format!("{}{anon_store_path}", site.base))
            .send()
            .await
            .unwrap();
        assert_eq!(sr.status(), StatusCode::OK, "anon {anon_store_path}");
        let scc = sr
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        assert!(
            scc.contains("public") && scc.contains("no-cache"),
            "{anon_store_path} cc={scc}"
        );
    }

    for asset_path in [
        "/assets/opendash-commerce.css",
        "/assets/opendash-commerce.js",
    ] {
        let ar = site
            .http
            .get(format!("{}{asset_path}", site.base))
            .send()
            .await
            .unwrap();
        assert_eq!(ar.status(), StatusCode::OK, "asset {asset_path}");
    }

    // 3. Builder page with product-list (grid/row/slider), product-categories, product-search.
    let ui_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries",
            None,
            Some(json!({ "title": "Storefront UI Page", "slug": "storefront-blocks-ui", "values": {} })),
        )
        .await;
    let ui_json: Value = ui_resp.json().await.unwrap();
    let ui_id = ui_json["entry"]["id"]
        .as_i64()
        .or_else(|| ui_json["id"].as_i64())
        .unwrap();
    let ui_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-ui",
            "block_id": "core/section",
            "children": [
                { "id": "cats-1", "block_id": "core/product-categories", "props": { "layout": "cards", "columns": 3, "limit": 6 } },
                { "id": "srch-1", "block_id": "core/product-search", "props": { "placeholder": "Find gear", "show_live_suggestions": true, "show_button": true } },
                { "id": "pl-grid", "block_id": "core/product-list", "props": { "layout": "grid", "columns": 3, "show_quick_add": true, "show_badges": true, "show_category": true } },
                { "id": "pl-row", "block_id": "core/product-list", "props": { "layout": "row", "columns": 4 } },
                { "id": "pl-sld", "block_id": "core/product-list", "props": { "layout": "slider", "columns": 3 } },
                { "id": "pl-wave1", "block_id": "core/product-list", "props": { "layout": "slider", "on_sale_only": true, "autoplay_seconds": 5, "show_dots": true, "taxonomy_filter": { "show_taxonomy_filter": true, "filter_taxonomy": "product_cat" } } },
                { "id": "pg-leg", "block_id": "core/product-list", "props": { "columns": 2, "limit": 4 } }
            ]
        }]
    });
    assert_eq!(
        site.admin_req(
            Method::PUT,
            &format!("/api/admin/entries/page/{ui_id}/builder"),
            Some("\"v1\""),
            Some(ui_doc.clone())
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.admin_req(
            Method::POST,
            &format!("/api/admin/content-types/page/entries/{ui_id}/publication"),
            Some("\"v2\""),
            Some(json!({ "status": "published" }))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let ui_html = site
        .http
        .get(format!("{}/storefront-blocks-ui", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(ui_html.contains("od-product-categories") && ui_html.contains("Apparel"));
    assert!(ui_html.contains("data-od-product-search"));
    assert!(
        ui_html.contains("od-product-row")
            && ui_html.contains("od-product-slider")
            && ui_html.contains("data-od-product-slider")
    );
    assert!(ui_html.contains("-25%") && ui_html.contains("data-od-quick-add"));
    assert!(ui_html.contains("data-autoplay=\"5\"") && ui_html.contains("od-archive-filters"));
    assert!(ui_html.contains("Trail Hoodie"));

    let on_prev = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/entries/page/{ui_id}/builder/preview"),
            None,
            Some(ui_doc.clone()),
        )
        .await;
    assert_eq!(on_prev.status(), StatusCode::OK);
    let on_prev_html = on_prev.json::<Value>().await.unwrap()["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        on_prev_html.contains("/assets/opendash-commerce.css?v="),
        "studio preview missing commerce CSS"
    );
    assert!(
        !on_prev_html.contains("/assets/opendash-commerce.js"),
        "studio preview must stay zero-commerce-JS"
    );

    // 4. Public search JSON endpoint & /shop cart Vary: Cookie discipline.
    let api_ok = site
        .http
        .get(format!(
            "{}/api/public/commerce/products?q=Hoodie&sort=price_asc&utm_source=e2e",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(api_ok.status(), StatusCode::OK);
    let api_cc = api_ok
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    assert!(api_cc.contains("no-store"), "api cache={api_cc}");
    let api_json: Value = api_ok.json().await.unwrap();
    assert_eq!(api_json["shop_url"], "/shop");
    assert_eq!(api_json["items"][0]["slug"], "trail-hoodie");
    assert_eq!(api_json["items"][0]["discount_percent"], 25);

    assert_eq!(
        site.http
            .get(format!(
                "{}/api/public/commerce/products?sort=bogus",
                site.base
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    let long_q = "a".repeat(121);
    assert_eq!(
        site.http
            .get(format!(
                "{}/api/public/commerce/products?q={long_q}",
                site.base
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );

    let add_res = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(add_res.status(), StatusCode::OK);
    let cart_cookie = extract_cookies(add_res.headers());
    let shop_cart = site
        .http
        .get(format!("{}/shop", site.base))
        .header(header::COOKIE, &cart_cookie)
        .send()
        .await
        .unwrap();
    let shop_vary = shop_cart
        .headers()
        .get(header::VARY)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let shop_cc = shop_cart
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    assert!(shop_vary.contains("cookie"), "shop vary={shop_vary}");
    assert!(
        shop_cc.contains("private") && shop_cc.contains("no-store"),
        "shop cc={shop_cc}"
    );

    // 5. Toggling Commerce OFF suppresses all new commerce blocks and strips global shell.
    site.toggle_commerce(false).await;
    let off_ui = site
        .http
        .get(format!("{}/storefront-blocks-ui", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!off_ui.contains("Trail Hoodie"));
    assert!(!off_ui.contains("od-product-categories"));
    assert!(!off_ui.contains("data-od-product-search"));
    assert!(!off_ui.contains("/assets/opendash-commerce.css"));
    assert!(!off_ui.contains("/assets/opendash-commerce.js"));

    let off_prev = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/entries/page/{reg_id}/builder/preview"),
            None,
            Some(json!({ "schema_version": 1, "blocks": [{ "id": "sec-reg", "block_id": "core/section", "children": [] }] })),
        )
        .await;
    assert_eq!(off_prev.status(), StatusCode::OK);
    let off_prev_val = off_prev.json::<Value>().await.unwrap();
    let off_prev_html = off_prev_val["html"].as_str().unwrap();
    assert!(!off_prev_html.contains("/assets/opendash-commerce.css"));
    assert!(!off_prev_html.contains("/assets/opendash-commerce.js"));
}

#[tokio::test]
async fn product_categories_thumbnails_layouts_and_studio_preview() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let img_cat = site.upload_png("cat-thumb.png").await;
    let create_cat = |name: &str, slug: &str, desc: &str, media: Option<&str>| {
        let mut body = json!({
            "kind": "product_cat",
            "name": name,
            "slug": slug,
            "description": desc,
            "parent_id": null
        });
        if let Some(mid) = media {
            body["featured_image_media_id"] = json!(mid);
        }
        site.admin_req(Method::POST, "/api/admin/taxonomy/terms", None, Some(body))
    };

    let c1 = create_cat("Lighting", "lighting", "Warm glow", Some(&img_cat)).await;
    assert_eq!(c1.status(), StatusCode::CREATED);
    let c1_id = c1.json::<Value>().await.unwrap()["id"].as_i64().unwrap();

    let c2 = create_cat("Tables", "tables", "Solid oak", None).await;
    assert_eq!(c2.status(), StatusCode::CREATED);
    let c2_id = c2.json::<Value>().await.unwrap()["id"].as_i64().unwrap();

    let tok = site.product_schema_token().await;
    let prod = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Brass Lamp",
                "slug": "brass-lamp",
                "publication_status": "published",
                "term_ids": [c1_id, c2_id],
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [&img_cat],
                    "taxable": true,
                    "requires_shipping": false,
                    "weight_grams": 200,
                    "options": [],
                    "variants": [{
                        "sku": "BL-1",
                        "title": "Default",
                        "price_minor": 199000,
                        "track_inventory": true,
                        "stock_qty": 5,
                        "weight_grams": 200,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    assert_eq!(prod.status(), StatusCode::CREATED);

    let page_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries",
            None,
            Some(json!({ "title": "Category Layouts", "slug": "cat-layouts", "values": {} })),
        )
        .await;
    assert_eq!(page_resp.status(), StatusCode::CREATED);
    let page_val = page_resp.json::<Value>().await.unwrap();
    let pid = page_val["entry"]["id"]
        .as_i64()
        .or_else(|| page_val["id"].as_i64())
        .unwrap();

    let doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-cats",
            "block_id": "core/section",
            "children": [
                { "id": "cats-grid", "block_id": "core/product-categories", "props": { "title": "Browse Grid", "layout": "grid", "columns": 2, "thumbnail_aspect": "4_3" } },
                { "id": "cats-row", "block_id": "core/product-categories", "props": { "layout": "row", "columns": 4, "card_surface": "flat", "show_description": false } },
                { "id": "cats-slider", "block_id": "core/product-categories", "props": { "title": "Featured Slider", "layout": "slider", "columns": 3, "thumbnail_aspect": "circle", "card_surface": "elevated", "card_align": "center", "loop": true, "autoplay_seconds": 4 } },
                { "id": "cats-pills", "block_id": "core/product-categories", "props": { "layout": "pills", "gap": 24 } },
                { "id": "cats-nothumb", "block_id": "core/product-categories", "props": { "layout": "cards", "show_thumbnail": false } },
                { "id": "cats-empty", "block_id": "core/product-categories", "props": { "layout": "slider", "query_mode": "manual", "include_ids": [], "hide_if_empty": false, "empty_message": "Nothing seeded" } }
            ]
        }]
    });
    assert_eq!(
        site.admin_req(
            Method::PUT,
            &format!("/api/admin/entries/page/{pid}/builder"),
            Some("\"v1\""),
            Some(doc.clone())
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.admin_req(
            Method::POST,
            &format!("/api/admin/content-types/page/entries/{pid}/publication"),
            Some("\"v2\""),
            Some(json!({ "status": "published" }))
        )
        .await
        .status(),
        StatusCode::OK
    );

    let html = site
        .http
        .get(format!("{}/cat-layouts", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let img_meta: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/media/{img_cat}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let expected_src = format!(
        "/uploads/{}",
        img_meta["original_relative_path"].as_str().unwrap()
    );
    assert!(expected_src.contains("cat-thumb-"));
    assert!(html.contains("Browse Grid") && html.contains("aspect-[4/3]"));
    assert!(
        html.contains("od-product-row")
            && html.contains("od-product-slider")
            && html.contains("data-od-slider-prev")
    );
    assert!(
        html.contains("max-w-[160px] aspect-square rounded-full mx-auto")
            && html.contains("shadow-sm")
    );
    assert!(html.contains("od-cat-media-placeholder") && html.contains(&expected_src));
    assert!(html.contains("<div class=\"od-cat-pills flex flex-wrap\" style="));
    assert!(html.contains("Nothing seeded"));

    let media_resp = site
        .http
        .get(format!("{}{expected_src}", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(media_resp.status(), StatusCode::OK);
    let alias_resp = site
        .http
        .get(format!("{}/media/{img_cat}/file", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(alias_resp.status(), StatusCode::OK);

    let draft_img = site.upload_png("draft-secret.png").await;
    let draft_prod = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Draft Ceramic Vase",
                "slug": "draft-ceramic-vase",
                "publication_status": "draft",
                "term_ids": [c1_id],
                "values": { "featured_image": draft_img },
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [&draft_img],
                    "taxable": false,
                    "requires_shipping": false,
                    "weight_grams": 100,
                    "options": [],
                    "variants": [{
                        "sku": "DRV-1",
                        "title": "Default",
                        "price_minor": 99000,
                        "track_inventory": false,
                        "stock_qty": 0,
                        "weight_grams": 100,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    assert_eq!(draft_prod.status(), StatusCode::CREATED);
    let draft_val: Value = draft_prod.json().await.unwrap();
    let draft_pid = draft_val["entry"]["id"]
        .as_i64()
        .or_else(|| draft_val["id"].as_i64())
        .unwrap();

    let prev_resp = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/entries/page/{pid}/builder/preview"),
            None,
            Some(doc),
        )
        .await;
    assert_eq!(prev_resp.status(), StatusCode::OK);
    let prev_html = prev_resp.json::<Value>().await.unwrap()["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(prev_html.contains("/assets/opendash-commerce.css"));
    assert!(
        prev_html.contains("od-product-slider")
            && prev_html.contains(&format!("/api/admin/media/{img_cat}/file"))
    );

    let draft_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "draft-prod-card",
            "block_id": "core/product-gallery",
            "props": { "source_mode": "specific", "product_id": draft_pid }
        }]
    });
    let draft_prev = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/entries/product/{draft_pid}/builder/preview"),
            None,
            Some(draft_doc),
        )
        .await;
    assert_eq!(draft_prev.status(), StatusCode::OK);
    let draft_prev_html = draft_prev.json::<Value>().await.unwrap()["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(draft_prev_html.contains(&format!("/api/admin/media/{draft_img}/file")));
    assert!(!draft_prev_html.contains("draft-secret-"));
}

#[tokio::test]
async fn storefront_shop_and_cart_hydrate_site_logo_and_root_header_menus() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;

    let themes: Value = site
        .admin_req(Method::GET, "/api/admin/themes", None, None)
        .await
        .json()
        .await
        .unwrap();
    let sel_ver = themes["active"]["selection_version"].as_i64().unwrap();
    let act = site
        .admin_req(
            Method::PUT,
            "/api/admin/themes/active",
            Some(&format!("\"theme-selection-{sel_ver}\"")),
            Some(json!({ "theme_id": "opendash-starter" })),
        )
        .await;
    assert_eq!(act.status(), StatusCode::OK);

    let logo_id = site.upload_png("shop-brand-logo.png").await;
    let opts_get = site
        .admin_req(Method::GET, "/api/admin/settings/site-options", None, None)
        .await;
    assert_eq!(opts_get.status(), StatusCode::OK);
    let opts_etag = opts_get
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let opts_put = site
        .admin_req(
            Method::PUT,
            "/api/admin/settings/site-options",
            Some(&opts_etag),
            Some(json!({ "values": { "site_logo": logo_id } })),
        )
        .await;
    assert_eq!(opts_put.status(), StatusCode::OK);

    let menu_created: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/menus",
            None,
            Some(json!({ "menu_key": "nav-shop-header", "title": "Shop Header Nav" })),
        )
        .await
        .json()
        .await
        .unwrap();
    let menu_id = menu_created["menu"]["id"].as_i64().unwrap();
    let menu_ver = menu_created["menu"]["version"].as_i64().unwrap();
    assert_eq!(
        site.admin_req(
            Method::PUT,
            &format!("/api/admin/menus/{menu_id}"),
            Some(&format!("\"v{menu_ver}\"")),
            Some(json!({
                "title": "Shop Header Nav",
                "items": [{
                    "client_key": "m1",
                    "position": 0,
                    "label": "Shop Nav Link",
                    "target_kind": "external",
                    "external_url": "/shop"
                }]
            })),
        )
        .await
        .status(),
        StatusCode::OK
    );

    let hdr_snap: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/studio/template-document?target=part:header",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let hdr_target = json!({ "kind": "part", "part_key": "header" });
    let hdr_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "hdr-sec", "block_id": "core/section",
            "props": { "tag": "header", "content_width": "boxed" },
            "children": [{
                "id": "hdr-row", "block_id": "core/row",
                "props": { "columns": 1, "layout_mode": "equal", "gap": 16 },
                "children": [{
                    "id": "hdr-col", "block_id": "core/column",
                    "props": { "span": 12 },
                    "children": [
                        { "id": "hdr-brand", "block_id": "core/site-brand", "props": { "display_mode": "logo_and_title" } },
                        { "id": "hdr-menu", "block_id": "core/menu", "props": { "source_mode": "menu", "menu_key": "nav-shop-header" } }
                    ]
                }]
            }]
        }]
    });
    let hdr_cand: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({ "target": hdr_target, "document": hdr_doc })),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        site.admin_req(
            Method::PUT,
            "/api/admin/template-overrides",
            None,
            Some(json!({
                "target": hdr_target,
                "source_token": hdr_snap["source_token"],
                "candidate_token": hdr_cand["candidate_token"],
                "document": hdr_doc
            })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );

    for path in ["/shop", "/cart"] {
        let resp = site
            .http
            .get(format!("{}{path}", site.base))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "path={path}");
        let html = resp.text().await.unwrap();
        assert!(
            html.contains("od-brand-logo"),
            "missing logo on {path}: {html}"
        );
        assert!(
            html.contains("Shop Nav Link"),
            "missing nav menu on {path}: {html}"
        );
    }

    let shop_snap: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/studio/template-document?target=archive:type:product",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let shop_target = json!({ "kind": "archive", "content_type": "product" });
    let shop_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sh-sec", "block_id": "core/section",
            "props": { "tag": "section", "content_width": "boxed" },
            "children": [{
                "id": "sh-row", "block_id": "core/row",
                "props": { "columns": 1, "layout_mode": "equal", "gap": 16 },
                "children": [{
                    "id": "sh-col", "block_id": "core/column",
                    "props": { "span": 12 },
                    "children": [
                        { "id": "sh-brand", "block_id": "core/site-brand", "props": { "display_mode": "logo_and_title" } },
                        { "id": "sh-menu", "block_id": "core/menu", "props": { "source_mode": "menu", "menu_key": "nav-shop-header" } },
                        { "id": "sh-list", "block_id": "core/product-list", "props": { "query_mode": "main_catalog", "limit": 6 } }
                    ]
                }]
            }]
        }]
    });
    let shop_cand: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({ "target": shop_target, "document": shop_doc })),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        site.admin_req(
            Method::PUT,
            "/api/admin/template-overrides",
            None,
            Some(json!({
                "target": shop_target,
                "region_key": "main",
                "source_token": shop_snap["source_token"],
                "candidate_token": shop_cand["candidate_token"],
                "document": shop_doc
            })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let shop_ov_html = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        shop_ov_html.contains("od-brand-logo"),
        "missing logo in /shop override"
    );
    assert!(
        shop_ov_html.contains("Shop Nav Link"),
        "missing menu in /shop override"
    );
}

#[tokio::test]
async fn commerce_multi_variant_unequal_price_suppresses_scalar_compare_at_and_keeps_max_discount()
{
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    let tok = site.product_schema_token().await;

    let multi_res = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Multi Jacket",
                "slug": "multi-jacket",
                "publication_status": "published",
                "values": {},
                "commerce": {
                    "product_kind": "variable",
                    "gallery_media_ids": [],
                    "taxable": true,
                    "requires_shipping": true,
                    "weight_grams": 300,
                    "options": [{ "name": "Size", "values": ["S", "L"] }],
                    "variants": [
                        { "sku": "MJ-S", "title": "S", "option1": "S", "price_minor": 200_000, "compare_at_minor": 250_000, "track_inventory": true, "stock_qty": 5, "weight_grams": 300, "is_default": true },
                        { "sku": "MJ-L", "title": "L", "option1": "L", "price_minor": 300_000, "compare_at_minor": null, "track_inventory": true, "stock_qty": 5, "weight_grams": 300, "is_default": false }
                    ]
                }
            })),
        )
        .await;
    assert_eq!(multi_res.status(), StatusCode::CREATED);
    let multi_val: Value = multi_res.json().await.unwrap();
    let multi_eid = multi_val["entry"]["id"].as_i64().unwrap();
    let multi_v1 = multi_val["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let equal_res = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Equal Hoodie",
                "slug": "equal-hoodie",
                "publication_status": "published",
                "values": {},
                "commerce": {
                    "product_kind": "variable",
                    "gallery_media_ids": [],
                    "taxable": true,
                    "requires_shipping": true,
                    "weight_grams": 300,
                    "options": [{ "name": "Color", "values": ["Black", "White"] }],
                    "variants": [
                        { "sku": "EH-B", "title": "Black", "option1": "Black", "price_minor": 200_000, "compare_at_minor": 250_000, "track_inventory": true, "stock_qty": 5, "weight_grams": 300, "is_default": true },
                        { "sku": "EH-W", "title": "White", "option1": "White", "price_minor": 200_000, "compare_at_minor": 300_000, "track_inventory": true, "stock_qty": 5, "weight_grams": 300, "is_default": false }
                    ]
                }
            })),
        )
        .await;
    assert_eq!(equal_res.status(), StatusCode::CREATED);

    let list1: Value = site
        .http
        .get(format!("{}/api/public/commerce/products", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let items1 = list1["items"].as_array().unwrap();
    let mj1 = items1.iter().find(|p| p["slug"] == "multi-jacket").unwrap();
    assert_eq!(mj1["price_min_minor"], json!(200_000));
    assert_eq!(mj1["price_max_minor"], json!(300_000));
    assert!(mj1["compare_at_min_minor"].is_null(), "{mj1}");
    assert!(mj1["compare_at_formatted"].is_null(), "{mj1}");
    assert_eq!(mj1["discount_percent"], json!(20));

    let eh1 = items1.iter().find(|p| p["slug"] == "equal-hoodie").unwrap();
    assert_eq!(eh1["compare_at_min_minor"], json!(250_000));
    assert!(eh1["compare_at_formatted"].is_string(), "{eh1}");
    assert_eq!(eh1["discount_percent"], json!(20));

    let pdp_body: Value = site
        .http
        .get(format!(
            "{}/api/public/commerce/products/{multi_eid}",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pdp = &pdp_body["product"];
    assert!(pdp["compare_at_min_minor"].is_null(), "{pdp}");
    assert!(pdp["compare_at_formatted"].is_null(), "{pdp}");
    assert_eq!(pdp["discount_percent"], json!(20));
    let vars = pdp["variants"].as_array().unwrap();
    assert_eq!(vars[0]["compare_at_minor"], json!(250_000));
    assert!(vars[1]["compare_at_minor"].is_null(), "{}", vars[1]);

    let fs_res = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/flash-sales",
            None,
            Some(json!({
                "name": "Jacket Flash",
                "slug": "jacket-flash",
                "starts_at": "2025-01-01T00:00:00Z",
                "ends_at": "2030-12-31T23:59:59Z",
                "status": "active",
                "priority": 10,
                "items": [{ "variant_id": multi_v1, "sale_price_minor": 150_000, "quota_total": 10 }]
            })),
        )
        .await;
    assert_eq!(fs_res.status(), StatusCode::CREATED);

    let list2: Value = site
        .http
        .get(format!("{}/api/public/commerce/products", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mj2 = list2["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["slug"] == "multi-jacket")
        .unwrap();
    assert_eq!(mj2["price_min_minor"], json!(150_000));
    assert_eq!(mj2["price_max_minor"], json!(300_000));
    assert!(mj2["compare_at_min_minor"].is_null(), "{mj2}");
    assert!(mj2["compare_at_formatted"].is_null(), "{mj2}");
    assert_eq!(mj2["discount_percent"], json!(40));
}
