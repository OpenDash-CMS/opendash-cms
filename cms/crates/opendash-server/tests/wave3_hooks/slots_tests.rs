use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::{
    install_folder_plugin,
    mod_helpers::{CommerceSite, extract_cookies},
};

const ALL_16_SLOTS: [&str; 16] = [
    "body_open",
    "header_after",
    "footer_before",
    "entry_before_content",
    "entry_after_content",
    "archive_before_loop",
    "shop_before_loop",
    "shop_after_loop",
    "product_before_summary",
    "product_after_price",
    "product_after_add_to_cart",
    "product_after_summary",
    "cart_before_items",
    "cart_after_totals",
    "checkout_before_submit",
    "order_received_after",
];

fn assert_clean_html(html: &str, route: &str) {
    for leaked in ["OD_HOOK_", "OD_ICON_", "OD_IMG_", "OD_RICHTEXT_"] {
        assert!(!html.contains(leaked), "leaked marker {leaked} on {route}");
    }
}

fn assert_slot_once(html: &str, slot: &str, route: &str) {
    let needle = format!("[w3-slot:{slot}]");
    let count = html.matches(&needle).count();
    assert_eq!(
        count, 1,
        "expected slot `{slot}` once on {route}, got {count}"
    );
}

fn assert_slots_once(html: &str, route: &str, slots: &[&str]) {
    for slot in slots {
        assert_slot_once(html, slot, route);
    }
}

fn assert_no_slot(html: &str, slot: &str, route: &str) {
    let needle = format!("[w3-slot:{slot}]");
    assert!(
        !html.contains(&needle),
        "unexpected slot `{slot}` on {route}"
    );
}

async fn get_html(
    site: &CommerceSite,
    path: &str,
    cookie: Option<&str>,
) -> (StatusCode, header::HeaderMap, String) {
    let mut req = site.http.get(format!("{}{path}", site.base));
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let resp = req.send().await.unwrap();
    let st = resp.status();
    let hdrs = resp.headers().clone();
    let body = resp.text().await.unwrap();
    (st, hdrs, body)
}

async fn publish_entry(site: &CommerceSite, kind: &str, title: &str, slug: &str) {
    let create = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/content-types/{kind}/entries"),
            None,
            Some(json!({ "title": title, "slug": slug, "values": { "body": "<p>Wave 3 editorial body</p>" } })),
        )
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    let cj: Value = create.json().await.unwrap();
    let eid = cj["entry"]["id"]
        .as_i64()
        .or_else(|| cj["id"].as_i64())
        .unwrap();
    let pub_r = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/content-types/{kind}/entries/{eid}/publication"),
            Some("\"v1\""),
            Some(json!({ "status": "published" })),
        )
        .await;
    assert_eq!(pub_r.status(), StatusCode::OK);
}

#[tokio::test]
async fn all_16_convention_slots_cache_isolation_and_zero_leaked_tokens() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    // Enable indexing so /sitemaps/html is served publicly.
    let pub_old: Value = site
        .admin_req(Method::GET, "/api/admin/settings/public", None, None)
        .await
        .json()
        .await
        .unwrap();
    let p_ver = pub_old["version"].as_i64().unwrap();
    let put_pub = site
        .admin_req(
            Method::PUT,
            "/api/admin/settings/public",
            Some(&format!("\"v{p_ver}\"")),
            Some(json!({
                "public_origin": site.base,
                "content_language": pub_old["content_language"],
                "indexing_enabled": true
            })),
        )
        .await;
    assert_eq!(put_pub.status(), StatusCode::OK);

    // Seed category, products, post, and page.
    let cat_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/taxonomy/terms",
            None,
            Some(json!({ "kind": "product_cat", "name": "Apparel", "slug": "apparel", "parent_id": null })),
        )
        .await;
    assert_eq!(cat_resp.status(), StatusCode::CREATED);
    let cat_id = cat_resp.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    let tok = site.product_schema_token().await;
    let create_p = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Wave3 Hoodie",
                "slug": "wave3-hoodie",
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
                        "sku": "W3-HOODIE",
                        "title": "Default",
                        "price_minor": 300_000,
                        "compare_at_minor": 350_000,
                        "track_inventory": true,
                        "stock_qty": 12,
                        "weight_grams": 400,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    assert_eq!(create_p.status(), StatusCode::CREATED);
    let vid = create_p.json::<Value>().await.unwrap()["commerce"]["variants"][0]["id"]
        .as_i64()
        .unwrap();

    publish_entry(&site, "post", "Wave3 Blog Post", "wave3-blog-post").await;
    publish_entry(
        &site,
        "page",
        "Wave3 Editorial Page",
        "wave3-editorial-page",
    )
    .await;

    // Install probe plugin subscribing to filter:render/slot + serving standalone/themed /p/* templates.
    let manifest = serde_json::to_string(&json!({
        "id": "slot-probe",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Slot Probe",
        "entrypoint": "plugin.js",
        "filters": ["filter:render/slot"],
        "routes": [
            { "id": "tpl-standalone", "method": "GET", "path": "/probe", "access": "public", "mount": "scoped" },
            { "id": "tpl-themed", "method": "GET", "path": "/themed", "access": "public", "mount": "scoped" }
        ]
    }))
    .unwrap();
    let slots_json = serde_json::to_string(&ALL_16_SLOTS).unwrap();
    let plugin_js = format!(
        r#"
        const SLOTS = new Set({slots_json});
        od.addFilter("filter:render/slot", (env) => {{
            const p = env && env.payload;
            const s = p && p.slot;
            if (SLOTS.has(s) && p && (!("args" in p) || p.args === null)) {{
                return {{ html: '<div class="w3-slot">[w3-slot:' + s + ']</div>' }};
            }}
            return {{ html: "" }};
        }});
        od.addRoute("tpl-standalone", () => ({{ template: "probe.html", data: {{ label: "StandaloneProbe" }}, layout: "standalone", title: "Probe" }}));
        od.addRoute("tpl-themed", () => ({{ template: "probe.html", data: {{ label: "ThemedProbe" }}, layout: "theme", title: "ThemedProbe" }}));
        "#
    );
    let tpl_html = "<section class=\"probe-wrap\"><h1>{{ data.label }}</h1></section>";
    install_folder_plugin(
        &site,
        "slot-probe",
        "Slot Probe",
        &[
            ("manifest.json", manifest),
            ("plugin.js", plugin_js),
            ("templates/probe.html", tpl_html.to_owned()),
        ],
    )
    .await;

    // 1. Editorial Page, Single Post, Archive, 404 (opendash-starter).
    let (st, _, page_html) = get_html(&site, "/wave3-editorial-page", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&page_html, "/wave3-editorial-page");
    assert_slots_once(
        &page_html,
        "/wave3-editorial-page",
        &[
            "body_open",
            "header_after",
            "footer_before",
            "entry_before_content",
            "entry_after_content",
        ],
    );

    let (st, _, post_html) = get_html(&site, "/wave3-blog-post", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&post_html, "/wave3-blog-post");
    assert_slots_once(
        &post_html,
        "/wave3-blog-post",
        &[
            "body_open",
            "header_after",
            "footer_before",
            "entry_before_content",
            "entry_after_content",
        ],
    );

    let (st, _, arch_html) = get_html(&site, "/", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&arch_html, "/");
    assert_slots_once(
        &arch_html,
        "/",
        &[
            "body_open",
            "header_after",
            "footer_before",
            "archive_before_loop",
        ],
    );

    let (st, _, nf_html) = get_html(&site, "/does-not-exist-404", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_clean_html(&nf_html, "/does-not-exist-404");
    assert_slots_once(
        &nf_html,
        "/does-not-exist-404",
        &["body_open", "header_after", "footer_before"],
    );

    // 2. Storefront routes (/shop, /product-category/apparel, /product/wave3-hoodie) & /shop cache key isolation.
    let (st, _, shop_html) = get_html(&site, "/shop", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&shop_html, "/shop");
    assert!(shop_html.contains("Wave3 Hoodie"));
    assert_slots_once(
        &shop_html,
        "/shop",
        &[
            "body_open",
            "header_after",
            "footer_before",
            "shop_before_loop",
            "shop_after_loop",
        ],
    );
    assert_no_slot(&shop_html, "entry_before_content", "/shop");
    assert_no_slot(&shop_html, "entry_after_content", "/shop");

    // /shop?q=NoSuchMatchXYZ must NOT receive cached unfiltered /shop HTML; ?utm_source is stripped safely.
    let (st, _, miss_html) = get_html(&site, "/shop?q=NoSuchMatchXYZ", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        !miss_html.contains("Wave3 Hoodie"),
        "/shop?q= miss reused unfiltered /shop cache"
    );
    let (st, _, utm_html) = get_html(&site, "/shop?q=Hoodie&utm_source=fb", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(utm_html.contains("Wave3 Hoodie"));

    let (st, _, cat_html) = get_html(&site, "/product-category/apparel", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&cat_html, "/product-category/apparel");
    assert_slots_once(
        &cat_html,
        "/product-category/apparel",
        &[
            "body_open",
            "header_after",
            "footer_before",
            "shop_before_loop",
            "shop_after_loop",
        ],
    );
    assert_no_slot(
        &cat_html,
        "entry_before_content",
        "/product-category/apparel",
    );

    let (st, _, prod_html) = get_html(&site, "/product/wave3-hoodie", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&prod_html, "/product/wave3-hoodie");
    assert_slots_once(
        &prod_html,
        "/product/wave3-hoodie",
        &[
            "body_open",
            "header_after",
            "footer_before",
            "product_before_summary",
            "product_after_price",
            "product_after_add_to_cart",
            "product_after_summary",
        ],
    );

    // 3. Cart, Checkout, Order-Received transaction routes + no-store + zero entry_* emissions.
    let add_r = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(add_r.status(), StatusCode::OK);
    let cart_cookie = extract_cookies(add_r.headers());

    let (st, cart_hdrs, cart_html) = get_html(&site, "/cart", Some(&cart_cookie)).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&cart_html, "/cart");
    let cc = cart_hdrs
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        cc.contains("private") || cc.contains("no-store"),
        "cart cc={cc}"
    );
    for s in [
        "body_open",
        "header_after",
        "footer_before",
        "cart_before_items",
        "cart_after_totals",
    ] {
        assert_slot_once(&cart_html, s, "/cart");
    }
    assert_no_slot(&cart_html, "entry_before_content", "/cart");
    assert_no_slot(&cart_html, "entry_after_content", "/cart");

    let (st, chk_hdrs, chk_html) = get_html(&site, "/checkout", Some(&cart_cookie)).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&chk_html, "/checkout");
    let chk_cc = chk_hdrs
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(chk_cc.contains("no-store"), "checkout cc={chk_cc}");
    for s in [
        "body_open",
        "header_after",
        "footer_before",
        "checkout_before_submit",
    ] {
        assert_slot_once(&chk_html, s, "/checkout");
    }
    assert_no_slot(&chk_html, "entry_before_content", "/checkout");

    let order_r = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&cart_cookie),
            json!({
                "idempotency_key": "w3-slot-ord-01",
                "customer_name": "Tester",
                "customer_phone": "0901234567",
                "customer_email": "slot@example.com",
                "shipping_address": { "address_line1": "1 Le Loi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(order_r.status(), StatusCode::CREATED);
    let receipt_cookie = extract_cookies(order_r.headers());
    let ord_num = order_r.json::<Value>().await.unwrap()["order_number"]
        .as_str()
        .unwrap()
        .to_owned();

    let (st, ord_hdrs, ord_html) = get_html(
        &site,
        &format!("/order-received?order={ord_num}"),
        Some(&receipt_cookie),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&ord_html, "/order-received");
    let ord_cc = ord_hdrs
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ord_cc.contains("no-store"), "order-received cc={ord_cc}");
    for s in [
        "body_open",
        "header_after",
        "footer_before",
        "order_received_after",
    ] {
        assert_slot_once(&ord_html, s, "/order-received");
    }
    assert_no_slot(&ord_html, "entry_before_content", "/order-received");

    // 4. Plugin templates (/p/* standalone + theme) & HTML sitemap: convention slots OFF, zero leaked nonces.
    for ext_path in [
        "/p/slot-probe/probe",
        "/p/slot-probe/themed",
        "/sitemaps/html",
    ] {
        let (st, _, html) = get_html(&site, ext_path, None).await;
        assert_eq!(st, StatusCode::OK, "GET {ext_path} failed");
        assert_clean_html(&html, ext_path);
        assert_no_slot(&html, "body_open", ext_path);
        assert_no_slot(&html, "entry_before_content", ext_path);
    }

    // 5. Switch active theme to opendash-storefront & verify storefront slots stay intact.
    let th_list: Value = site
        .admin_req(Method::GET, "/api/admin/themes", None, None)
        .await
        .json()
        .await
        .unwrap();
    let th_ver = th_list["active"]["selection_version"]
        .as_i64()
        .or_else(|| th_list["selection"]["version"].as_i64())
        .unwrap_or_else(|| panic!("unexpected /api/admin/themes response: {th_list}"));
    let sw = site
        .admin_req(
            Method::PUT,
            "/api/admin/themes/active",
            Some(&format!("\"theme-selection-{th_ver}\"")),
            Some(json!({ "theme_id": "opendash-storefront" })),
        )
        .await;
    let sw_st = sw.status();
    let sw_txt = sw.text().await.unwrap();
    assert_eq!(sw_st, StatusCode::OK, "switch theme failed: {sw_txt}");
    let (st, _, sf_shop) = get_html(&site, "/shop", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_clean_html(&sf_shop, "storefront:/shop");
    for s in [
        "body_open",
        "header_after",
        "footer_before",
        "shop_before_loop",
        "shop_after_loop",
    ] {
        assert_slot_once(&sf_shop, s, "storefront:/shop");
    }
}
