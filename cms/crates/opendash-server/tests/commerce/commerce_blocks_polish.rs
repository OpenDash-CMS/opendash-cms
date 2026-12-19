use std::{collections::BTreeSet, fs, path::Path};

use opendash_core::{
    block_schema::{BlockSchema, RegisteredBlockSchema},
    builder::{BuilderContextTarget, BuilderDocument, validate_preview_document},
    icons::lookup_core_icon_paths,
    registry::{RegistryCatalog, ResourceOwner},
};
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::{
    mod_helpers::{CommerceSite, make_test_png},
    wave3_helpers::{add_to_cart, create_flash_sale},
};

#[test]
fn s01_catalog_removes_ghost_blocks_adds_conversion_pack_and_semantic_icons() {
    let blocks_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/builtin_blocks");
    let mut dirs: Vec<String> = fs::read_dir(&blocks_dir)
        .unwrap()
        .filter_map(|e| {
            let p = e.ok()?.path();
            p.is_dir()
                .then(|| p.file_name().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    dirs.sort();
    assert_eq!(
        dirs.len(),
        87,
        "expected 87 core blocks, got {}",
        dirs.len()
    );
    for ghost in "cart-coupon cart-items cart-summary checkout-address checkout-contact checkout-form checkout-submit checkout-summary customer-account customer-addresses customer-downloads customer-orders order-confirmation order-tracking payment-methods shipping-methods".split(' ') {
        assert!(!dirs.iter().any(|d| d == ghost), "ghost block still present: {ghost}");
    }
    for conv in [
        "recently-viewed-products",
        "free-shipping-progress",
        "flash-sale",
    ] {
        assert!(
            dirs.iter().any(|d| d == conv),
            "missing conversion block: {conv}"
        );
    }

    let mut catalog = RegistryCatalog::<RegisteredBlockSchema>::new();
    let commerce_ids: BTreeSet<&str> = "core/product-list core/product-categories core/product-card core/product-buy-box core/product-gallery core/product-reviews core/related-products core/product-search core/product-filters core/product-sort core/product-active-filters core/product-price core/product-stock core/product-rating core/product-variants core/product-quantity core/product-add-to-cart core/product-attributes core/product-field core/cart-badge core/wishlist-badge core/mini-cart core/commerce-condition core/recently-viewed-products core/free-shipping-progress core/flash-sale"
        .split(' ')
        .collect();

    for dir in &dirs {
        let raw = fs::read_to_string(blocks_dir.join(dir).join("block.json")).unwrap();
        let schema: BlockSchema = serde_json::from_str(&raw).unwrap();
        schema.validate("core").unwrap();
        if commerce_ids.contains(schema.id.as_str()) {
            let icon = schema.icon.as_deref().unwrap_or("");
            assert_ne!(
                icon, "plus",
                "commerce block {} kept placeholder plus icon",
                schema.id
            );
            assert!(
                lookup_core_icon_paths(icon).is_some(),
                "commerce block {} icon '{icon}' missing from CORE_ICONS",
                schema.id
            );
        }
        catalog
            .register(
                schema.id.clone(),
                ResourceOwner::Core,
                RegisteredBlockSchema { schema },
            )
            .unwrap();
    }

    let target = BuilderContextTarget::EntryBody {
        content_type: "page".into(),
    };
    let valid_doc: BuilderDocument = serde_json::from_value(json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-valid", "block_id": "core/section",
            "children": [{
                "id": "card-valid", "block_id": "core/product-card",
                "children": [
                    { "id": "card-h1", "block_id": "core/heading", "props": { "level": "h3", "text": "X" } },
                    { "id": "card-t1", "block_id": "core/text", "props": { "content": "<p>Y</p>" } },
                    { "id": "card-d1", "block_id": "core/divider" },
                    { "id": "card-s1", "block_id": "core/spacer" },
                    { "id": "card-i1", "block_id": "core/icon", "props": { "icon": "star" } }
                ]
            }]
        }]
    })).unwrap();
    validate_preview_document(&valid_doc, &catalog, &target, None, false).unwrap();

    let nested_card: BuilderDocument = serde_json::from_value(json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec2", "block_id": "core/section",
            "children": [{
                "id": "card-outer", "block_id": "core/product-card",
                "children": [{ "id": "card-inner", "block_id": "core/product-card" }]
            }]
        }]
    }))
    .unwrap();
    assert!(validate_preview_document(&nested_card, &catalog, &target, None, false).is_err());
}

#[tokio::test]
async fn s02_s03_s04_storefront_ssr_filters_composable_card_conversion_pack_and_shop_cache() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    // Configure flat + free_over_subtotal shipping rates cleanly.
    let zones = site
        .admin_req(
            Method::PUT,
            "/api/admin/commerce/shipping-zones",
            None,
            Some(json!({
                "zones": [{
                    "name": "Vietnam",
                    "countries": ["VN", "*"],
                    "active": true,
                    "rates": [
                        {
                            "label": "Standard",
                            "kind": "flat",
                            "amount_minor": 30000,
                            "min_subtotal_minor": 0,
                            "min_weight_grams": 0,
                            "max_weight_grams": null,
                            "active": true
                        },
                        {
                            "label": "Free Over 500k",
                            "kind": "free_over_subtotal",
                            "amount_minor": 0,
                            "min_subtotal_minor": 500000,
                            "min_weight_grams": 0,
                            "max_weight_grams": null,
                            "active": true
                        }
                    ]
                }]
            })),
        )
        .await;
    assert_eq!(zones.status(), StatusCode::OK);

    let swatch_img = site.upload_png("swatch-red.png").await;
    let hidden_res = site
        .http
        .post(format!("{}/api/admin/media", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "image/png")
        .header("X-File-Name", "swatch-hidden.png")
        .body(make_test_png(220, 40, 40))
        .send()
        .await
        .unwrap();
    assert_eq!(hidden_res.status(), StatusCode::CREATED);
    let hidden_swatch_img = hidden_res.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for attr in [
        json!({
            "code": "color", "kind": "variant", "filterable": true, "expected_version": 0,
            "labels": { "en": "Color", "vi": "Màu sắc" },
            "values": [
                { "code": "red", "labels": { "en": "Red", "vi": "Đỏ" }, "color": "#FF0000", "image_id": swatch_img },
                { "code": "blue", "labels": { "en": "Blue", "vi": "Xanh" }, "color": "#0000FF", "image_id": null }
            ]
        }),
        json!({
            "code": "material", "kind": "product", "filterable": false, "unit": "gsm", "expected_version": 0,
            "labels": { "en": "Material", "vi": "Chất liệu" },
            "values": [{ "code": "cotton", "labels": { "en": "Cotton 220", "vi": "Cotton 220" }, "color": null, "image_id": hidden_swatch_img }]
        }),
    ] {
        assert_eq!(
            site.admin_req(
                Method::PUT,
                "/api/admin/commerce/attributes",
                None,
                Some(attr)
            )
            .await
            .status(),
            StatusCode::OK
        );
    }

    let create_term = |kind: &str, name: &str, slug: &str| {
        let base_site = &site;
        let kind = kind.to_owned();
        let name = name.to_owned();
        let slug = slug.to_owned();
        async move {
            let r = base_site
                .admin_req(
                    Method::POST,
                    "/api/admin/taxonomy/terms",
                    None,
                    Some(json!({ "kind": kind, "name": name, "slug": slug })),
                )
                .await;
            let st = r.status();
            let v: Value = r.json().await.unwrap();
            assert_eq!(st, StatusCode::CREATED, "term {slug}: {v}");
            v["id"].as_i64().unwrap()
        }
    };
    let cat_id = create_term("product_cat", "Tees", "tees").await;
    let brand_id = create_term("product_brand", "Nike", "nike").await;
    let coll_id = create_term("product_collection", "Summer", "summer").await;

    let tok = site.product_schema_token().await;
    let tee = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Polish Tee",
                "slug": "polish-tee",
                "publication_status": "published",
                "term_ids": [cat_id, brand_id, coll_id],
                "values": {},
                "commerce": {
                    "product_kind": "variable",
                    "gallery_media_ids": [],
                    "taxable": false,
                    "requires_shipping": true,
                    "weight_grams": 200,
                    "options": [{ "name": "Color", "values": ["Red", "Blue"] }],
                    "axes": { "1": "color" },
                    "attributes": { "material": ["cotton"] },
                    "variant_attributes": {
                        "POL-RED": { "color": "red" },
                        "POL-BLUE": { "color": "blue" }
                    },
                    "variants": [
                        { "sku": "POL-RED", "title": "Red", "option1": "Red", "price_minor": 200000, "compare_at_minor": 300000, "track_inventory": true, "stock_qty": 20, "weight_grams": 200, "is_default": true },
                        { "sku": "POL-BLUE", "title": "Blue", "option1": "Blue", "price_minor": 250000, "compare_at_minor": null, "track_inventory": true, "stock_qty": 20, "weight_grams": 200, "is_default": false }
                    ]
                }
            })),
        )
        .await;
    assert_eq!(tee.status(), StatusCode::CREATED);
    let tee_json: Value = tee.json().await.unwrap();
    let tee_eid = tee_json["entry"]["id"].as_i64().unwrap();
    let var_red = tee_json["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let var_blue = tee_json["commerce"]["variants"][1]["id"].as_i64().unwrap();

    let cap = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Polish Cap",
                "slug": "polish-cap",
                "publication_status": "published",
                "term_ids": [cat_id],
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "taxable": false,
                    "requires_shipping": true,
                    "weight_grams": 150,
                    "options": [],
                    "variants": [{
                        "sku": "CAP-1",
                        "title": "Default",
                        "price_minor": 120000,
                        "track_inventory": true,
                        "stock_qty": 15,
                        "weight_grams": 150,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    assert_eq!(cap.status(), StatusCode::CREATED);
    let _cap_json: Value = cap.json().await.unwrap();

    create_flash_sale(
        &site,
        "Polish Deal",
        "polish-deal",
        "2025-01-01T00:00:00Z",
        "2030-12-31T23:59:59Z",
        "active",
        10,
        json!([
            { "variant_id": var_red, "sale_price_minor": 180000, "quota_total": 10, "position": 1 },
            { "variant_id": var_blue, "sale_price_minor": 220000, "quota_total": 15, "position": 2 }
        ]),
    )
    .await;

    // 1. Override /shop template with S02 filters/active/sort + S04 free-shipping-progress.
    let doc_snap: Value = site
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
    let shop_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sh-sec",
            "block_id": "core/section",
            "props": { "tag": "section", "content_width": "boxed" },
            "children": [
                { "id": "sh-fs", "block_id": "core/free-shipping-progress", "props": { "threshold_mode": "auto" } },
                { "id": "sh-filters", "block_id": "core/product-filters", "props": { "label": "Refine", "mobile_drawer": true } },
                { "id": "sh-active", "block_id": "core/product-active-filters", "props": { "label": "Active Filters" } },
                { "id": "sh-sort", "block_id": "core/product-sort", "props": { "auto_submit": true } },
                { "id": "sh-grid", "block_id": "core/product-list", "props": { "query_mode": "main_catalog", "limit": 12 } }
            ]
        }]
    });
    let shop_target = json!({ "kind": "archive", "content_type": "product" });
    let cand_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({ "target": shop_target, "document": shop_doc })),
        )
        .await;
    assert_eq!(cand_resp.status(), StatusCode::OK);
    let cand: Value = cand_resp.json().await.unwrap();
    let save_ov = site
        .admin_req(Method::PUT, "/api/admin/template-overrides", None, Some(json!({
            "target": shop_target, "region_key": "main",
            "source_token": doc_snap["source_token"], "candidate_token": cand["candidate_token"], "document": shop_doc
        })))
        .await;
    assert!(
        save_ov.status().is_success(),
        "template override failed: {}",
        save_ov.status()
    );

    // Anonymous /shop?sort=price_asc stays public cacheable and hides active filters cleanly.
    let shop_sort_only = site
        .http
        .get(format!("{}/shop?sort=price_asc", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(shop_sort_only.status(), StatusCode::OK);
    let sort_cc = shop_sort_only
        .headers()
        .get(header::CACHE_CONTROL)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(
        sort_cc.contains("public"),
        "expected public cache when no cart cookie: {sort_cc}"
    );
    let sort_html = shop_sort_only.text().await.unwrap();
    assert!(
        !sort_html.contains("data-od-active-filters"),
        "active filters must hide when only ?sort= is set"
    );
    assert!(sort_html.contains("data-od-auto-submit=\"1\""));
    assert!(sort_html.contains("<noscript>"));
    assert!(sort_html.contains("data-od-free-shipping"));
    assert!(sort_html.contains("500.000"));

    // Filtered /shop shows #FF0000 swatch dot, image swatch, star radios, drawer & humanized SSR chips.
    let filtered_html = site
        .http
        .get(format!(
            "{}/shop?attr.color=red&stars=4&min_price=100000",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(filtered_html.contains("#0000FF"));
    assert!(filtered_html.contains("od-swatch-img"));
    let sw_meta: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/media/{swatch_img}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let sw_readable = format!(
        "/uploads/{}",
        sw_meta["original_relative_path"].as_str().unwrap()
    );
    assert!(
        filtered_html.contains(&sw_readable),
        "missing readable swatch URL {sw_readable}"
    );
    for (path, want) in [
        (sw_readable, StatusCode::OK),
        (format!("/media/{swatch_img}/file"), StatusCode::OK),
        (
            format!("/media/{hidden_swatch_img}/file"),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let got = site
            .http
            .get(format!("{}{path}", site.base))
            .send()
            .await
            .unwrap()
            .status();
        assert_eq!(got, want, "swatch URL status mismatch for {path}");
    }
    assert!(filtered_html.contains("data-od-filter-drawer"));
    assert!(filtered_html.contains("data-od-ssr-chips=\"1\""));
    assert!(filtered_html.contains("Màu sắc: Đỏ") || filtered_html.contains("Color: Red"));

    // With cart cookie (1 x var_red = 180k flash sale price), /shop SSR reflects remaining 320k & private cache!
    let cart_cookie = add_to_cart(&site, None, var_red, 1).await;
    let shop_cart = site
        .http
        .get(format!("{}/shop", site.base))
        .header(header::COOKIE, &cart_cookie)
        .send()
        .await
        .unwrap();
    let cart_cc = shop_cart
        .headers()
        .get(header::CACHE_CONTROL)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(
        cart_cc.contains("private") || cart_cc.contains("no-store"),
        "cart cookie must disable public cache: {cart_cc}"
    );
    let cart_html = shop_cart.text().await.unwrap();
    assert!(
        cart_html.contains("320.000"),
        "expected updated 320.000 remaining on SSR /shop: {cart_html}"
    );

    // 2. Publish showcase page exercising S03 composable card, related slider, multi-taxonomy & S04 conversion pack.
    let page_resp: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries",
            None,
            Some(json!({ "title": "Polish Showcase", "slug": "polish-showcase", "values": {} })),
        )
        .await
        .json()
        .await
        .unwrap();
    let pid = page_resp["entry"]["id"]
        .as_i64()
        .or_else(|| page_resp["id"].as_i64())
        .unwrap();
    let showcase_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sc-sec",
            "block_id": "core/section",
            "children": [
                {
                    "id": "sc-list",
                    "block_id": "core/product-list",
                    "props": { "query_mode": "manual", "include_ids": [tee_eid] },
                    "children": [{
                        "id": "sc-card",
                        "block_id": "core/product-card",
                        "children": [
                            { "id": "card-hd", "block_id": "core/heading", "props": { "level": "h3", "text": "Featured" } },
                            { "id": "card-ico", "block_id": "core/icon", "props": { "icon": "zap" } },
                            { "id": "card-div", "block_id": "core/divider" },
                            { "id": "card-spc", "block_id": "core/spacer" },
                            { "id": "card-ttl", "block_id": "core/product-field", "props": { "source": "title" } },
                            { "id": "card-var", "block_id": "core/product-variants", "props": { "display_style": "pills", "show_swatches": true } },
                            { "id": "card-qty", "block_id": "core/product-quantity" },
                            { "id": "card-prc", "block_id": "core/product-price" },
                            { "id": "card-atr", "block_id": "core/product-attributes" },
                            { "id": "card-cta", "block_id": "core/product-add-to-cart", "props": { "show_buy_now": true, "show_wishlist": true, "show_compare": true, "show_quick_view": true } }
                        ]
                    }]
                },
                { "id": "sc-rel", "block_id": "core/related-products", "props": { "source_mode": "specific", "product_id": tee_eid, "layout": "slider", "limit": 4 } },
                { "id": "sc-brands", "block_id": "core/product-categories", "props": { "taxonomy": "product_brand", "query_mode": "dynamic", "limit": 6 } },
                { "id": "sc-colls", "block_id": "core/product-categories", "props": { "taxonomy": "product_collection", "query_mode": "manual", "include_ids": [coll_id], "limit": 6 } },
                { "id": "sc-rv", "block_id": "core/recently-viewed-products", "props": { "title": "Recently Viewed", "layout": "slider", "limit": 6 } },
                { "id": "sc-fs", "block_id": "core/flash-sale", "props": { "campaign_slug": "polish-deal", "limit": 6, "show_countdown": true, "show_quota_bar": true, "cta_label": "Bad CTA", "cta_url": "javascript:alert(1)" } }
            ]
        }]
    });
    let b_resp = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/entries/page/{pid}/builder"),
            Some("\"v1\""),
            Some(showcase_doc),
        )
        .await;
    let b_st = b_resp.status();
    let b_txt = b_resp.text().await.unwrap();
    assert_eq!(b_st, StatusCode::OK, "showcase builder failed: {b_txt}");
    assert_eq!(
        site.admin_req(
            Method::POST,
            &format!("/api/admin/content-types/page/entries/{pid}/publication"),
            Some("\"v2\""),
            Some(json!({ "status": "published" })),
        )
        .await
        .status(),
        StatusCode::OK
    );

    let sc_html = site
        .http
        .get(format!("{}/polish-showcase", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        sc_html.contains("data-od-node-scope=\"")
            && sc_html.contains("-sc-card\"")
            && sc_html.contains("-card-hd\""),
        "missing card or nested heading node scope"
    );
    assert!(
        sc_html.contains("class=\"sr-only\"") && sc_html.contains("data-od-card-opt-idx=\"0\"")
    );
    assert!(
        sc_html.contains("#FF0000"),
        "missing swatch dot on card variant pill"
    );
    assert!(
        sc_html.contains("data-od-qty-step=\"-1\"") && sc_html.contains("data-od-qty-step=\"1\"")
    );
    assert!(sc_html.contains("type=\"button\"") && sc_html.contains("data-od-buy-now"));
    assert!(sc_html.contains("(gsm)") && sc_html.contains("Cotton 220"));
    assert!(
        sc_html.contains("Polish Cap"),
        "expected related slider product"
    );
    assert!(sc_html.contains("/product-brand/nike") && sc_html.contains("Nike"));
    assert!(sc_html.contains("/product-collection/summer") && sc_html.contains("Summer"));
    assert!(sc_html.contains("data-od-recently-viewed") && sc_html.contains("hidden"));
    assert!(sc_html.contains("data-od-flash-sale-block") && sc_html.contains("0/25"));
    assert!(
        !sc_html.contains("javascript:alert"),
        "unsafe Flash Sale cta_url leaked"
    );
}
