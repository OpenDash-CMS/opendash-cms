use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookies, make_test_png};

async fn upload_colored_png(site: &CommerceSite, filename: &str, r: u8, g: u8, b: u8) -> String {
    let png = make_test_png(r, g, b);
    let resp = site
        .http
        .post(format!("{}/api/admin/media", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "image/png")
        .header("X-File-Name", filename)
        .body(png)
        .send()
        .await
        .unwrap();
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "upload_colored_png failed: {txt}");
    serde_json::from_str::<Value>(&txt).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn readable_media_url(site: &CommerceSite, id: &str) -> String {
    let meta = site
        .admin_req(Method::GET, &format!("/api/admin/media/{id}"), None, None)
        .await;
    assert_eq!(meta.status(), StatusCode::OK);
    let rel = meta.json::<Value>().await.unwrap()["original_relative_path"]
        .as_str()
        .unwrap()
        .to_owned();
    format!("/uploads/{rel}")
}

async fn create_cat(site: &CommerceSite, name: &str, slug: &str) -> i64 {
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/taxonomy/terms",
            None,
            Some(json!({ "kind": "product_cat", "name": name, "slug": slug, "parent_id": null })),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.json::<Value>().await.unwrap()["id"].as_i64().unwrap()
}

#[allow(clippy::too_many_arguments)]
async fn create_product(
    site: &CommerceSite,
    title: &str,
    slug: &str,
    sku: &str,
    price_minor: i64,
    featured_id: Option<&str>,
    gallery_ids: Vec<&str>,
    term_ids: Vec<i64>,
) -> Value {
    let tok = site.product_schema_token().await;
    let mut values = serde_json::Map::new();
    if let Some(fid) = featured_id {
        values.insert("featured_image".into(), json!(fid));
    }
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": title,
                "slug": slug,
                "publication_status": "published",
                "term_ids": term_ids,
                "values": Value::Object(values),
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": gallery_ids,
                    "taxable": false,
                    "requires_shipping": true,
                    "weight_grams": 200,
                    "options": [],
                    "variants": [{
                        "sku": sku,
                        "title": "Default",
                        "price_minor": price_minor,
                        "track_inventory": true,
                        "stock_qty": 10,
                        "weight_grams": 200,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "create_product {slug}: {txt}");
    serde_json::from_str(&txt).unwrap()
}

#[tokio::test]
async fn media_unification_lookup_parity_shipping_l10n_and_taxonomy_filters() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;

    let cat_id = create_cat(&site, "Apparel", "apparel").await;
    let feat = upload_colored_png(&site, "feat.png", 220, 30, 30).await;
    let gal_a = upload_colored_png(&site, "gal-a.png", 30, 220, 30).await;
    let gal_b = upload_colored_png(&site, "gal-b.png", 30, 30, 220).await;
    let feat_only = upload_colored_png(&site, "feat-only.png", 220, 220, 30).await;
    assert_ne!(feat, gal_a);
    assert_ne!(gal_a, gal_b);
    assert_ne!(feat, feat_only);

    let hero = create_product(
        &site,
        "Hero Hoodie",
        "hero-hoodie",
        "HERO-01",
        250000,
        Some(&feat),
        vec![&gal_a, &feat, &gal_b],
        vec![cat_id],
    )
    .await;
    let hero_vid = hero["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let _feat_only_prod = create_product(
        &site,
        "Featured Only Tee",
        "featured-only-tee",
        "FEAT-01",
        120000,
        Some(&feat_only),
        vec![],
        vec![cat_id],
    )
    .await;

    let hero_eid = hero["entry"]["id"]
        .as_i64()
        .or_else(|| hero["id"].as_i64())
        .unwrap();
    let feat_url = readable_media_url(&site, &feat).await;
    let gal_a_url = readable_media_url(&site, &gal_a).await;
    let feat_only_url = readable_media_url(&site, &feat_only).await;
    assert!(feat_url.starts_with("/uploads/") && feat_url.contains("feat-"));
    assert!(gal_a_url.starts_with("/uploads/") && gal_a_url.contains("gal-a-"));

    // 1. Public API & storefront prioritize featured_image ahead of gallery and protect featured_image from deletion.
    let list: Value = site
        .http
        .get(format!("{}/api/public/commerce/products", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let items = list["items"].as_array().unwrap();
    let hero_item = items.iter().find(|i| i["slug"] == "hero-hoodie").unwrap();
    let feat_only_item = items
        .iter()
        .find(|i| i["slug"] == "featured-only-tee")
        .unwrap();
    assert_eq!(hero_item["thumbnail_url"], feat_url);
    assert_eq!(feat_only_item["thumbnail_url"], feat_only_url);
    assert_eq!(
        site.http
            .get(format!("{}{}", site.base, feat_url))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.http
            .get(format!("{}/media/{feat}/file", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let prod_html = site
        .http
        .get(format!("{}/product/hero-hoodie", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        prod_html.find(&feat_url).unwrap() < prod_html.find(&gal_a_url).unwrap(),
        "featured image must appear before gallery items"
    );

    let meta_hdr = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/media/{feat_only}"),
            None,
            None,
        )
        .await;
    let etag = meta_hdr
        .headers()
        .get(reqwest::header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let del_pinned = site
        .admin_req(
            Method::DELETE,
            &format!("/api/admin/media/{feat_only}"),
            Some(&etag),
            None,
        )
        .await;
    assert_eq!(
        del_pinned.status(),
        StatusCode::CONFLICT,
        "featured_image-only pin must block media deletion"
    );

    // 2. Cart snapshot returns canonical product_url + featured thumbnail first.
    let add_cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": hero_vid, "qty": 1 }),
        )
        .await;
    assert_eq!(add_cart.status(), StatusCode::OK);
    let cart_cookie = extract_cookies(add_cart.headers());
    let cart_json: Value = add_cart.json().await.unwrap();
    assert_eq!(cart_json["items"][0]["product_url"], "/product/hero-hoodie");
    assert_eq!(cart_json["items"][0]["image_media_id"], feat);
    assert_eq!(cart_json["items"][0]["image_url"], feat_url);

    // 3. Default shipping label localizes symmetrically by locale, while custom labels stay verbatim.
    let quote_vi: Value = site
        .public_post(
            "/api/public/commerce/shipping-quote",
            Some(&cart_cookie),
            json!({ "country_code": "VN", "locale": "vi" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(quote_vi["rates"][0]["label"], "Giao hàng tiêu chuẩn");

    // Unregistered locale falls back to the site's active default locale ("vi").
    let quote_unreg: Value = site
        .public_post(
            "/api/public/commerce/shipping-quote",
            Some(&cart_cookie),
            json!({ "country_code": "VN", "locale": "en" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(quote_unreg["rates"][0]["label"], "Giao hàng tiêu chuẩn");

    // Enable multilingual and add "en" so explicit locale="en" localizes the shipping label.
    let loc_get = site
        .admin_req(Method::GET, "/api/admin/locales", None, None)
        .await;
    assert_eq!(loc_get.status(), StatusCode::OK);
    let loc_etag = loc_get
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let ml_on = site
        .admin_req(
            Method::PUT,
            "/api/admin/locales/multilingual",
            Some(&loc_etag),
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(ml_on.status(), StatusCode::OK);
    let ml_etag = ml_on
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let en_add = site
        .admin_req(
            Method::POST,
            "/api/admin/locales",
            Some(&ml_etag),
            Some(json!({ "code": "en", "label": "English", "direction": "ltr" })),
        )
        .await;
    assert_eq!(en_add.status(), StatusCode::CREATED);

    let quote_en: Value = site
        .public_post(
            "/api/public/commerce/shipping-quote",
            Some(&cart_cookie),
            json!({ "country_code": "VN", "locale": "en" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(quote_en["rates"][0]["label"], "Standard shipping");

    let chk_html = site
        .http
        .get(format!("{}/checkout", site.base))
        .header(reqwest::header::COOKIE, &cart_cookie)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(chk_html.contains("Giao hàng tiêu chuẩn"));
    assert!(chk_html.contains("value=\"VN\"") && chk_html.contains("Việt Nam"));

    // 4. Checkout & Order lookup parity (valid phone + token, uniform 404 for miss vs wrong phone).
    let chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&cart_cookie),
            json!({
                "idempotency_key": "ux-media-chk-001",
                "customer_name": "Nguyen Thi Binh",
                "customer_phone": "0912345678",
                "shipping_address": { "address_line1": "1 Le Loi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod",
                "locale": "vi"
            }),
        )
        .await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let chk_json: Value = chk.json().await.unwrap();
    let order_number = chk_json["order_number"].as_str().unwrap().to_owned();
    let lookup_token = chk_json["lookup_token"].as_str().unwrap().to_owned();

    let by_phone = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": &order_number, "customer_phone": "0912345678", "locale": "vi" }),
        )
        .await;
    assert_eq!(by_phone.status(), StatusCode::OK);
    let by_token = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": &order_number, "lookup_token": &lookup_token, "locale": "vi" }),
        )
        .await;
    assert_eq!(by_token.status(), StatusCode::OK);
    let by_token_json: Value = by_token.json().await.unwrap();
    assert_eq!(by_token_json["items"][0]["image_url"], feat_url);

    let miss_ord = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": "OD-9999-999999", "customer_phone": "0912345678" }),
        )
        .await;
    let bad_phone = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": &order_number, "customer_phone": "0999999999" }),
        )
        .await;
    assert_eq!(miss_ord.status(), StatusCode::NOT_FOUND);
    assert_eq!(bad_phone.status(), StatusCode::NOT_FOUND);

    // Custom admin shipping label preserves custom text without translation override.
    let readd = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": hero_vid, "qty": 1 }),
        )
        .await;
    let cart2 = extract_cookies(readd.headers());
    let custom_zone = site
        .admin_req(
            Method::PUT,
            "/api/admin/commerce/shipping-zones",
            None,
            Some(json!({
                "zones": [{
                    "name": "VN",
                    "countries": ["VN", "*"],
                    "active": true,
                    "rates": [{
                        "label": "Express 2h",
                        "kind": "flat",
                        "amount_minor": 45000,
                        "active": true
                    }]
                }]
            })),
        )
        .await;
    assert_eq!(custom_zone.status(), StatusCode::OK);
    let custom_quote: Value = site
        .public_post(
            "/api/public/commerce/shipping-quote",
            Some(&cart2),
            json!({ "country_code": "VN", "locale": "en" }),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(custom_quote["rates"][0]["label"], "Express 2h");

    // 5. Taxonomy blank filter submission & Shop parity.
    let blank_tax = site
        .http
        .get(format!(
            "{}/product-category/apparel?q=&min_price=&max_price=&sort=&stars=",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(blank_tax.status(), StatusCode::OK);
    let blank_html = blank_tax.text().await.unwrap();
    assert!(blank_html.contains("data-od-facets"));
    assert!(blank_html.contains("Hero Hoodie") && blank_html.contains("Featured Only Tee"));

    let filtered_tax = site
        .http
        .get(format!(
            "{}/product-category/apparel?q=Hero&min_price=100000&max_price=500000&sort=price_asc",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(filtered_tax.status(), StatusCode::OK);
    let filtered_html = filtered_tax.text().await.unwrap();
    assert!(filtered_html.contains("Hero Hoodie") && !filtered_html.contains("Featured Only Tee"));

    let bad_range = site
        .http
        .get(format!(
            "{}/product-category/apparel?min_price=500000&max_price=100000",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_range.status(), StatusCode::BAD_REQUEST);

    // 6. Historical order snapshot falls back to /media/<id>/file once product is unpublished.
    let get_hero = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/content-types/product/entries/{hero_eid}"),
            None,
            None,
        )
        .await;
    assert_eq!(get_hero.status(), StatusCode::OK);
    let hero_etag = get_hero
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let unpub = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/content-types/product/entries/{hero_eid}/publication"),
            Some(&hero_etag),
            Some(json!({ "status": "draft" })),
        )
        .await;
    assert_eq!(unpub.status(), StatusCode::OK);

    let after_unpub = site
        .public_post(
            "/api/public/commerce/orders/lookup",
            None,
            json!({ "order_number": &order_number, "lookup_token": &lookup_token, "locale": "vi" }),
        )
        .await;
    assert_eq!(after_unpub.status(), StatusCode::OK);
    let after_unpub_json: Value = after_unpub.json().await.unwrap();
    assert_eq!(
        after_unpub_json["items"][0]["image_url"],
        format!("/media/{feat}/file")
    );
}
