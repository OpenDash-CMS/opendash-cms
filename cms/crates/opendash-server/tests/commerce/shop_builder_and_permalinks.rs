use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookies};

async fn switch_theme(site: &CommerceSite, theme_id: &str) {
    let list: Value = site
        .admin_req(Method::GET, "/api/admin/themes", None, None)
        .await
        .json()
        .await
        .unwrap();
    let ver = list["active"]["selection_version"].as_i64().unwrap();
    let res = site
        .admin_req(
            Method::PUT,
            "/api/admin/themes/active",
            Some(&format!("\"theme-selection-{ver}\"")),
            Some(json!({ "theme_id": theme_id })),
        )
        .await;
    let st = res.status();
    let txt = res.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "activate {theme_id} failed: {txt}");
}

async fn create_published_page(
    site: &CommerceSite,
    title: &str,
    slug: &str,
    auto_unique_slug: bool,
) -> ResponseOutcome {
    let cfg: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/content-types/page/effective-editor-config",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let st = cfg["schema_token"].as_str().unwrap();
    let body = json!({
        "expected_schema_token": st,
        "title": title,
        "slug": slug,
        "auto_unique_slug": auto_unique_slug,
        "publication_status": "published",
        "values": { "body": "Commerce permalink test page" }
    });
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/page/entries/composite",
            None,
            Some(body),
        )
        .await;
    let status = resp.status();
    let text = resp.text().await.unwrap();
    ResponseOutcome {
        status,
        body: serde_json::from_str(&text).unwrap_or(Value::String(text)),
    }
}

struct ResponseOutcome {
    status: StatusCode,
    body: Value,
}

async fn save_commerce_permalinks(
    site: &CommerceSite,
    ver: Option<i64>,
    slugs: Value,
) -> (StatusCode, Value) {
    let if_match = ver.map(|v| format!("\"v{v}\""));
    let resp = site
        .admin_req(
            Method::PUT,
            "/api/admin/settings/commerce-permalinks",
            if_match.as_deref(),
            Some(slugs),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    (st, serde_json::from_str(&txt).unwrap_or(Value::String(txt)))
}

#[tokio::test]
async fn storefront_permalinks_cas_collisions_menu_swap_and_checkout() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let snap: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/settings/commerce-permalinks",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let v1 = snap["version"].as_i64().unwrap();
    assert_eq!(snap["slugs"]["shop"], "shop");

    let custom_slugs = json!({
        "shop": "cua-hang",
        "cart": "gio-hang",
        "checkout": "thanh-toan",
        "order_received": "xac-nhan-don",
        "orders_lookup": "tra-cuu-don",
        "account": "tai-khoan",
        "downloads_claim": "tai-ve/nhan"
    });
    // Missing If-Match -> 428, stale -> 412, invalid/duplicate -> 422
    assert_eq!(
        save_commerce_permalinks(&site, None, custom_slugs.clone())
            .await
            .0,
        StatusCode::PRECONDITION_REQUIRED
    );
    assert_eq!(
        save_commerce_permalinks(&site, Some(v1 + 99), custom_slugs.clone())
            .await
            .0,
        StatusCode::PRECONDITION_FAILED
    );
    let dup = json!({
        "shop": "cua-hang", "cart": "cua-hang", "checkout": "thanh-toan",
        "order_received": "xac-nhan-don", "orders_lookup": "tra-cuu-don",
        "account": "tai-khoan", "downloads_claim": "tai-ve/nhan"
    });
    assert_eq!(
        save_commerce_permalinks(&site, Some(v1), dup).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let (st_ok, saved) = save_commerce_permalinks(&site, Some(v1), custom_slugs.clone()).await;
    assert_eq!(st_ok, StatusCode::OK, "save slugs failed: {saved}");
    let v2 = saved["version"].as_i64().unwrap();
    assert_eq!(saved["resolved_urls"]["shop"], "/cua-hang");
    assert_eq!(
        saved["resolved_urls"]["account_orders"],
        "/tai-khoan/orders"
    );

    // General commerce settings update must preserve customized slugs.
    site.configure_vietqr_and_shipping().await;
    let after_gen: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/settings/commerce-permalinks",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(after_gen["slugs"]["shop"], "cua-hang");
    let v_cur = after_gen["version"].as_i64().unwrap();
    assert!(v_cur >= v2);

    // Create menu pointing to /cua-hang and /gio-hang, then atomically swap shop <-> cart.
    let menu_created: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/menus",
            None,
            Some(json!({ "menu_key": "shop_swap_nav", "title": "Shop Swap Nav" })),
        )
        .await
        .json()
        .await
        .unwrap();
    let menu_id = menu_created["menu"]["id"].as_i64().unwrap();
    let menu_v1 = menu_created["menu"]["version"].as_i64().unwrap();
    let menu_upd = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/menus/{menu_id}"),
            Some(&format!("\"v{menu_v1}\"")),
            Some(json!({
                "title": "Shop Swap Nav",
                "items": [
                    { "client_key": "m1", "position": 0, "label": "Shop", "target_kind": "external", "external_url": "/cua-hang" },
                    { "client_key": "m2", "position": 1, "label": "Cart", "target_kind": "external", "external_url": "/gio-hang" }
                ]
            })),
        )
        .await;
    assert_eq!(menu_upd.status(), StatusCode::OK);
    let menu_v2 = menu_upd.json::<Value>().await.unwrap()["menu"]["version"]
        .as_i64()
        .unwrap();

    let swapped = json!({
        "shop": "gio-hang",
        "cart": "cua-hang",
        "checkout": "thanh-toan",
        "order_received": "xac-nhan-don",
        "orders_lookup": "tra-cuu-don",
        "account": "tai-khoan",
        "downloads_claim": "tai-ve/nhan"
    });
    let (st_swap, swap_resp) = save_commerce_permalinks(&site, Some(v_cur), swapped).await;
    assert_eq!(st_swap, StatusCode::OK, "swap failed: {swap_resp}");
    let v_after_swap = swap_resp["version"].as_i64().unwrap();

    let reloaded_menu: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/menus/{menu_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        reloaded_menu["menu"]["version"].as_i64().unwrap(),
        menu_v2 + 1
    );
    let m_items = reloaded_menu["items"].as_array().unwrap();
    assert_eq!(m_items[0]["external_url"], "/gio-hang");
    assert_eq!(m_items[1]["external_url"], "/cua-hang");

    // Bidirectional 409 collisions: redirect create, CSV import, manual entry slug, auto-slug.
    let redir = site
        .admin_req(
            Method::POST,
            "/api/admin/redirects",
            None,
            Some(json!({ "source_path": "/gio-hang", "target_url": "/about", "status_code": 301, "enabled": true })),
        )
        .await;
    assert_eq!(redir.status(), StatusCode::CONFLICT);
    let csv = site
        .admin_req(
            Method::POST,
            "/api/admin/redirects/import",
            None,
            Some(json!({ "csv_text": "source_path,target_url,status_code\n/gio-hang,/about,301\n", "dry_run": false, "conflict_policy": "error" })),
        )
        .await;
    assert_eq!(csv.status(), StatusCode::CONFLICT);
    let manual_pg = create_published_page(&site, "Conflict", "gio-hang", false).await;
    assert_eq!(manual_pg.status, StatusCode::CONFLICT);
    let auto_pg = create_published_page(&site, "Giỏ hàng", "gio-hang", true).await;
    assert_eq!(
        auto_pg.status,
        StatusCode::CREATED,
        "auto_pg body: {}",
        auto_pg.body
    );
    assert_eq!(auto_pg.body["entry"]["slug"], "gio-hang-2");

    // Disable commerce -> create /gio-hang -> toggle_commerce(true) blocks if colliding!
    site.toggle_commerce(false).await;
    let collide_pg = create_published_page(&site, "Takeover", "gio-hang", false).await;
    assert_eq!(collide_pg.status, StatusCode::CREATED);
    let reenable_fail = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/toggle",
            None,
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(reenable_fail.status(), StatusCode::CONFLICT);
    let fix_slug = json!({
        "shop": "gian-hang",
        "cart": "cua-hang",
        "checkout": "thanh-toan",
        "order_received": "xac-nhan-don",
        "orders_lookup": "tra-cuu-don",
        "account": "tai-khoan",
        "downloads_claim": "tai-ve/nhan"
    });
    assert_eq!(
        save_commerce_permalinks(&site, Some(v_after_swap), fix_slug)
            .await
            .0,
        StatusCode::OK
    );
    site.toggle_commerce(true).await;

    // Live public routes + #od-commerce-config + checkout Created & Replayed URL.
    for path in [
        "/gian-hang",
        "/cua-hang",
        "/thanh-toan",
        "/tai-khoan",
        "/tai-khoan/orders",
    ] {
        let res = site
            .http
            .get(format!("{}{path}", site.base))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "GET {path} failed");
    }
    let old_shop = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(old_shop.status(), StatusCode::NOT_FOUND);
    let cart_html = site
        .http
        .get(format!("{}/cua-hang", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(cart_html.contains("/xac-nhan-don"));

    let prod = site
        .create_simple_product("Tea Pot", "tea-pot", "TEA-1", 190000, 5, vec![])
        .await;
    let perm_snap: Value = site
        .admin_req(Method::GET, "/api/admin/settings/permalinks", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert!(
        perm_snap["settings"]["content_type_bases"]
            .get("product")
            .is_none()
    );
    let prod_page = site
        .http
        .get(format!("{}/product/tea-pot", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(prod_page.status(), StatusCode::OK);
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let add = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(add.status(), StatusCode::OK);
    let cookie = extract_cookies(add.headers());
    let payload = json!({
        "idempotency_key": "idem-permalink-chk-1",
        "customer_name": "An",
        "customer_phone": "0912345678",
        "shipping_address": { "address_line1": "1 Le Loi", "city_or_province": "HN", "country_code": "VN" },
        "payment_method": "cod"
    });
    let c1 = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&cookie),
            payload.clone(),
        )
        .await;
    assert_eq!(c1.status(), StatusCode::CREATED);
    let j1: Value = c1.json().await.unwrap();
    assert!(
        j1["redirect_url"]
            .as_str()
            .unwrap()
            .starts_with("/xac-nhan-don?order=")
    );

    let c2 = site
        .public_post("/api/public/commerce/checkout", Some(&cookie), payload)
        .await;
    assert_eq!(c2.status(), StatusCode::OK);
    let j2: Value = c2.json().await.unwrap();
    assert!(
        j2["redirect_url"]
            .as_str()
            .unwrap()
            .starts_with("/xac-nhan-don?order=")
    );
}

#[tokio::test]
async fn builder_shop_template_main_catalog_and_virtual_theme_fallback() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    let target = json!({ "kind": "archive", "content_type": "product" });

    // Target visibility in Studio targets when commerce enabled vs disabled.
    let targets_on: Value = site
        .admin_req(Method::GET, "/api/admin/studio/targets", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert!(
        targets_on["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["canonical_target_key"] == "archive:type:product")
    );

    site.toggle_commerce(false).await;
    let targets_off: Value = site
        .admin_req(Method::GET, "/api/admin/studio/targets", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert!(
        !targets_off["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["canonical_target_key"] == "archive:type:product")
    );
    site.toggle_commerce(true).await;

    // On opendash-starter (no archive-product.html): virtual Shop synthesis in Studio + fallback on public /shop.
    switch_theme(&site, "opendash-starter").await;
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
    assert_eq!(
        doc_snap["editable"], true,
        "virtual Shop must be editable: {doc_snap}"
    );
    assert_eq!(doc_snap["resolved_root_key"], "archive:type:product");

    let stub_preview: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({ "target": target })),
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(
        stub_preview["html"]
            .as_str()
            .unwrap()
            .contains("od-product-card"),
        "expected deterministic preview sample products when store empty"
    );

    let shop_fallback = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!shop_fallback.contains("sf-shop-grid"));

    // Save virtual override with image block -> public renders override + source_media_graph pins image + reset restores fallback.
    let img = site.upload_png("shop-virtual-hero.png").await;
    let override_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "virt-sec",
            "block_id": "core/section",
            "props": { "tag": "section", "content_width": "boxed" },
            "children": [{
                "id": "virt-row",
                "block_id": "core/row",
                "props": { "columns": 1, "layout_mode": "equal", "gap": 16 },
                "children": [{
                    "id": "virt-col",
                    "block_id": "core/column",
                    "props": { "span": 12 },
                    "children": [
                        { "id": "virt-h", "block_id": "core/heading", "props": { "level": "h2", "text": "Virtual Catalog Heading" } },
                        { "id": "virt-img", "block_id": "core/image", "props": { "image": img, "alt": "Shop banner" } },
                        { "id": "virt-grid", "block_id": "core/product-list", "props": { "query_mode": "main_catalog", "limit": 2, "show_pagination": true } }
                    ]
                }]
            }]
        }]
    });
    let cand_res: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({ "target": target, "document": override_doc })),
        )
        .await
        .json()
        .await
        .unwrap();
    let cand_tok = cand_res["candidate_token"]
        .as_str()
        .unwrap_or_else(|| panic!("cand_res missing candidate_token: {cand_res}"))
        .to_owned();
    let src_tok = doc_snap["source_token"]
        .as_str()
        .unwrap_or_else(|| panic!("doc_snap missing source_token: {doc_snap}"))
        .to_owned();
    let save_ov = site
        .admin_req(
            Method::PUT,
            "/api/admin/template-overrides",
            None,
            Some(json!({
                "target": target,
                "region_key": "main",
                "source_token": src_tok,
                "candidate_token": cand_tok,
                "document": override_doc
            })),
        )
        .await;
    assert_eq!(save_ov.status(), StatusCode::CREATED);
    let saved_ov: Value = save_ov.json().await.unwrap();
    let ov_id = saved_ov["id"].as_i64().unwrap();
    let ov_ver = saved_ov["version"].as_i64().unwrap();

    let public_virt = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(public_virt.contains("Shop banner") && public_virt.contains("/uploads/"));
    assert!(public_virt.contains("Virtual Catalog Heading"));

    // Media link in theme_media_links must protect uploaded media from deletion.
    let img_meta = site
        .admin_req(Method::GET, &format!("/api/admin/media/{img}"), None, None)
        .await;
    let img_etag = img_meta
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let del_media = site
        .admin_req(
            Method::DELETE,
            &format!("/api/admin/media/{img}"),
            Some(&img_etag),
            None,
        )
        .await;
    assert_eq!(del_media.status(), StatusCode::CONFLICT);

    let after_save_snap: Value = site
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
    let reset = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/template-overrides/{ov_id}/reset"),
            Some(&format!("\"v{ov_ver}\"")),
            Some(json!({ "source_token": after_save_snap["source_token"] })),
        )
        .await;
    assert_eq!(reset.status(), StatusCode::OK);
    let back_to_fallback = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!back_to_fallback.contains("Virtual Catalog Heading"));

    // Activate opendash-storefront (ships archive-product.html) + test main_catalog filtering, pagination & dynamic independence.
    switch_theme(&site, "opendash-storefront").await;
    site.create_simple_product("Alpha Mug", "alpha-mug", "ALP-1", 100000, 5, vec![])
        .await;
    site.create_simple_product("Beta Lamp", "beta-lamp", "BET-1", 200000, 5, vec![])
        .await;
    site.create_simple_product("Gamma Desk", "gamma-desk", "GAM-1", 300000, 5, vec![])
        .await;

    let sf_shop = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        sf_shop.contains("od-product-search")
            && sf_shop.contains("Alpha Mug")
            && sf_shop.contains("Beta Lamp")
    );
    let sf_q = site
        .http
        .get(format!("{}/shop?q=Alpha", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(sf_q.contains("Alpha Mug") && !sf_q.contains("Beta Lamp"));

    // Save override on opendash-storefront with main_catalog (limit=2) + secondary dynamic list (limit=4).
    let sf_snap: Value = site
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
    let multi_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sf-ov-sec",
            "block_id": "core/section",
            "props": { "tag": "section", "content_width": "boxed" },
            "children": [{
                "id": "sf-ov-row",
                "block_id": "core/row",
                "props": { "columns": 1, "layout_mode": "equal", "gap": 16 },
                "children": [{
                    "id": "sf-ov-col",
                    "block_id": "core/column",
                    "props": { "span": 12 },
                    "children": [
                        { "id": "sf-main", "block_id": "core/product-list", "props": { "query_mode": "main_catalog", "limit": 2, "show_pagination": true } },
                        { "id": "sf-featured", "block_id": "core/product-list", "props": { "query_mode": "dynamic", "limit": 4 } }
                    ]
                }]
            }]
        }]
    });
    let sf_cand: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({ "target": target, "document": multi_doc })),
        )
        .await
        .json()
        .await
        .unwrap();
    let sf_cand_tok = sf_cand["candidate_token"]
        .as_str()
        .unwrap_or_else(|| panic!("sf_cand missing candidate_token: {sf_cand}"));
    let sf_save = site
        .admin_req(
            Method::PUT,
            "/api/admin/template-overrides",
            None,
            Some(json!({
                "target": target,
                "region_key": "main",
                "source_token": sf_snap["source_token"],
                "candidate_token": sf_cand_tok,
                "document": multi_doc
            })),
        )
        .await;
    assert_eq!(sf_save.status(), StatusCode::CREATED);

    let clamped = site
        .http
        .get(format!("{}/shop?on_sale=1&page=99", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(clamped.contains("od-commerce-pagination"));
    assert!(clamped.contains("on_sale=1"));

    let split_q = site
        .http
        .get(format!("{}/shop?q=Alpha", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        split_q.contains("Alpha Mug") && split_q.contains("Beta Lamp"),
        "secondary dynamic list must still render Beta Lamp even when main_catalog is filtered by ?q=Alpha"
    );
}
