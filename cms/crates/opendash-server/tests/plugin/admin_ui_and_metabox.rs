//! Package 3 S03 + S04 integration tests: Admin Sidebar pages, safe `/api/p/*`
//! iframe CSP & `__OD_ADMIN__` boundary, RBAC, manifest rejections, and editor metabox lifecycle.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use opendash_core::plugin::PluginManifest;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use support::Site;

async fn create_folder_plugin(site: &Site, slug: &str, name: &str, files: &[(&str, String)]) {
    let created = site
        .api(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let batch_ops: Vec<Value> = files
        .iter()
        .map(|(path, content)| json!({ "path": path, "content": content }))
        .collect();
    let batch = site
        .api(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({ "files": batch_ops })),
        )
        .await;
    let st = batch.status();
    let txt = batch.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "batch write failed for {slug}: {txt}");
    site.json(
        Method::POST,
        &format!("/api/admin/plugins/{slug}/enable"),
        None,
        None,
    )
    .await;
}

#[tokio::test]
async fn p3_admin_pages_csp_boundary_rbac_and_metabox_lifecycle() {
    let site = Site::start().await;

    let manifest = json!({
        "id": "mini-shop",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Mini Shop",
        "entrypoint": "plugin.js",
        "permissions": { "sqlite": ["db"] },
        "declarations": {
            "content_types": [{ "key": "product", "label": "Product" }]
        },
        "routes": [
            { "id": "admin-orders", "method": "GET", "path": "/orders-frame", "access": "admin", "mount": "scoped" },
            { "id": "admin-ui-schema", "method": "GET", "path": "/ui-schema", "access": "session", "mount": "scoped" },
            { "id": "orders-ping", "method": "POST", "path": "/orders-ping", "access": "admin", "mount": "scoped" },
            { "id": "pub-page", "method": "GET", "path": "/pub-frame", "access": "public", "mount": "scoped" },
            { "id": "pricing-read", "method": "GET", "path": "/pricing", "access": "admin", "mount": "scoped", "capabilities": ["db_read"] }
        ],
        "actions": [
            { "id": "save-pricing", "title": "Save Pricing", "required_role": "editor", "capabilities": ["db_read", "db_write", "db_migrate"] },
            { "id": "admin-only-act", "title": "Admin Only", "required_role": "admin", "capabilities": ["db_read", "db_write"] }
        ],
        "admin_extensions": {
            "schema_version": 1,
            "admin_pages": [
                {
                    "local_key": "orders",
                    "title": "Orders Manager",
                    "menu_label": "Orders",
                    "parent_menu": "top_level",
                    "order": 10,
                    "required_role": "admin",
                    "render_mode": "iframe",
                    "route_id": "admin-orders"
                },
                {
                    "local_key": "settings",
                    "title": "Shop Settings",
                    "menu_label": "Settings",
                    "parent_menu": "plugin:orders",
                    "order": 20,
                    "required_role": "editor",
                    "render_mode": "declarative",
                    "route_id": "admin-ui-schema"
                }
            ]
        },
        "editor_panels": [
            {
                "local_key": "product_pricing",
                "title": "Product Pricing",
                "mode": "metabox",
                "save_action_id": "save-pricing",
                "fields": [
                    { "key": "price", "label": "Price", "field_type": "number", "required": true },
                    { "key": "sku", "label": "SKU", "field_type": "text" }
                ],
                "applies_to": ["product"],
                "default_region": "main_primary",
                "allowed_regions": ["main_primary", "sidebar"],
                "default_order": 40,
                "min_view_role": "editor",
                "min_edit_role": "editor"
            }
        ]
    });
    let plugin_js = r#"
        od.addRoute("admin-orders", () => ({
            content_type: "text/html",
            layout: "standalone",
            title: "Orders Frame",
            body: "<div id='orders-box'>Orders Frame Ready</div>"
        }));
        od.addRoute("admin-ui-schema", () => ({
            json: {
                plugin_id: "mini-shop",
                schema_version: 1,
                screens: [{
                    id: "main",
                    title: "Shop Config",
                    nodes: [{ kind: "list", id: "l1", label: "Ready" }]
                }]
            }
        }));
        od.addRoute("orders-ping", () => ({ json: { ok: true, pong: "pong-ok" } }));
        od.addRoute("pub-page", () => ({
            content_type: "text/html",
            layout: "standalone",
            body: "<div id='pub-box'>Public Page</div>"
        }));
        od.addRoute("pricing-read", (env) => {
            const eid = Number(env.payload.query.entry_id || 0);
            const row = od.db.queryOne("SELECT entry_id, price, sku FROM product_pricing WHERE entry_id = ?1", [eid]);
            return { json: { item: row } };
        });
        od.addAction("save-pricing", (env) => {
            const p = env.payload || {};
            const d = p.data || {};
            od.db.exec("CREATE TABLE IF NOT EXISTS product_pricing (entry_id INTEGER PRIMARY KEY, price REAL, sku TEXT)");
            od.db.exec(
                "INSERT OR REPLACE INTO product_pricing (entry_id, price, sku) VALUES (?1, ?2, ?3)",
                [Number(p.entry_id), Number(d.price || 0), String(d.sku || "")]
            );
            return { saved: true };
        });
    "#;

    create_folder_plugin(
        &site,
        "mini-shop",
        "Mini Shop",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", plugin_js.to_owned()),
        ],
    )
    .await;

    // 1. /api/admin/plugin-pages returns registered pages & filters RBAC for editor.
    let pages_admin = site
        .json(Method::GET, "/api/admin/plugin-pages", None, None)
        .await;
    let admin_items = pages_admin["items"].as_array().unwrap();
    assert_eq!(admin_items.len(), 2);
    let orders_page = admin_items
        .iter()
        .find(|p| p["local_key"] == "orders")
        .unwrap();
    assert_eq!(orders_page["route_path"], "/api/p/mini-shop/orders-frame");

    let mk_editor = site
        .api(
            Method::POST,
            "/api/admin/users",
            None,
            Some(json!({
                "username": "editor1",
                "password": "Editor-Pass-2026!",
                "role": "editor"
            })),
        )
        .await;
    assert_eq!(mk_editor.status(), StatusCode::CREATED);
    let ed_login = site
        .http
        .post(format!("{}/auth/login", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "username": "editor1", "password": "Editor-Pass-2026!" }))
        .send()
        .await
        .unwrap();
    let ed_cookie = ed_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let ed_pages: Value = site
        .http
        .get(format!("{}/api/admin/plugin-pages", site.base))
        .header(header::COOKIE, &ed_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ed_items = ed_pages["items"].as_array().unwrap();
    assert_eq!(ed_items.len(), 1);
    assert_eq!(ed_items[0]["local_key"], "settings");

    let ed_ui_ok = site
        .http
        .get(format!(
            "{}/api/admin/plugins/mini-shop/ui-schema?route_id=admin-ui-schema",
            site.base
        ))
        .header(header::COOKIE, &ed_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(ed_ui_ok.status(), StatusCode::OK);

    let ed_ui_forbidden = site
        .http
        .get(format!(
            "{}/api/admin/plugins/mini-shop/ui-schema?route_id=admin-orders",
            site.base
        ))
        .header(header::COOKIE, &ed_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(ed_ui_forbidden.status(), StatusCode::FORBIDDEN);

    // 2. Strict CSP & __OD_ADMIN__ boundary: /api/p/* vs /p/*.
    let frame_resp = site
        .http
        .get(format!("{}/api/p/mini-shop/orders-frame", site.base))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(frame_resp.status(), StatusCode::OK);
    let frame_csp = frame_resp.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    let frame_xfo = frame_resp.headers()["x-frame-options"]
        .to_str()
        .unwrap()
        .to_owned();
    let frame_html = frame_resp.text().await.unwrap();
    assert!(frame_csp.contains("frame-ancestors 'self'"), "{frame_csp}");
    assert_eq!(frame_xfo, "SAMEORIGIN");
    assert!(frame_html.contains("od-csrf-token"), "{frame_html}");
    assert!(frame_html.contains("window.__OD_ADMIN__"), "{frame_html}");

    let pub_resp_default = site
        .http
        .get(format!("{}/p/mini-shop/pub-frame", site.base))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(pub_resp_default.status(), StatusCode::OK);
    assert_eq!(
        pub_resp_default
            .headers()
            .get("x-frame-options")
            .and_then(|v| v.to_str().ok()),
        Some("SAMEORIGIN")
    );
    let pub_html_default = pub_resp_default.text().await.unwrap();
    assert!(
        !pub_html_default.contains("__OD_ADMIN__"),
        "{pub_html_default}"
    );
    assert!(
        !pub_html_default.contains("od-csrf-token"),
        "{pub_html_default}"
    );

    let gen_cur = site
        .json(Method::GET, "/api/admin/settings/general", None, None)
        .await;
    let set_csp = site
        .http
        .put(format!("{}/api/admin/settings/general", site.base))
        .header("Cookie", &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(
            header::IF_MATCH,
            format!("\"v{}\"", gen_cur["version"].as_i64().unwrap()),
        )
        .json(&json!({
            "site_title": gen_cur["site_title"],
            "tagline": gen_cur["tagline"],
            "timezone": gen_cur["timezone"],
            "public_csp_mode": "strict"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(set_csp.status(), StatusCode::OK);

    let pub_resp = site
        .http
        .get(format!("{}/p/mini-shop/pub-frame", site.base))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(pub_resp.status(), StatusCode::OK);
    let pub_csp = pub_resp.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    let pub_html = pub_resp.text().await.unwrap();
    assert!(pub_csp.contains("frame-ancestors 'none'"), "{pub_csp}");
    assert!(!pub_html.contains("__OD_ADMIN__"), "{pub_html}");
    assert!(!pub_html.contains("od-csrf-token"), "{pub_html}");

    // 3. Effective editor config exposes plugin_metabox + save action persists to od.db.
    let ed_cfg = site
        .json(
            Method::GET,
            "/api/admin/content-types/product/effective-editor-config",
            None,
            None,
        )
        .await;
    let mb_panel = ed_cfg["regions"]["main_primary"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["panel"]["panel_id"] == "plugin:mini-shop:product_pricing")
        .expect("metabox panel in main_primary");
    assert_eq!(mb_panel["panel"]["kind"]["kind"], "plugin_metabox");
    assert_eq!(mb_panel["panel"]["kind"]["save_action_id"], "save-pricing");
    assert_eq!(mb_panel["panel"]["kind"]["editable"], true);

    let act = site
        .api(
            Method::POST,
            "/api/admin/plugins/mini-shop/actions/save-pricing",
            None,
            Some(json!({
                "panel_id": "plugin:mini-shop:product_pricing",
                "entry_id": 101,
                "content_type_key": "product",
                "slug": "demo",
                "title": "Demo",
                "values": {},
                "data": { "price": 199, "sku": "SKU-1" }
            })),
        )
        .await;
    assert_eq!(act.status(), StatusCode::OK);
    let stored: Value = site
        .http
        .get(format!(
            "{}/api/p/mini-shop/pricing?entry_id=101",
            site.base
        ))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(stored["item"]["price"], 199.0);
    assert_eq!(stored["item"]["sku"], "SKU-1");

    // 4. Manifest schema >= 3, route & role guardrails reject invalid declarations.
    let invalid_cases = [
        json!({
            "id": "bad1", "version": "1.0.0", "api_version": 1, "manifest_schema": 2, "name": "Bad1",
            "routes": [{ "id": "r1", "method": "GET", "path": "/r1", "access": "admin", "mount": "scoped" }],
            "admin_extensions": { "schema_version": 1, "admin_pages": [{ "local_key": "p1", "title": "P1", "render_mode": "iframe", "route_id": "r1" }] }
        }),
        json!({
            "id": "bad2", "version": "1.0.0", "api_version": 1, "manifest_schema": 2, "name": "Bad2",
            "editor_panels": [{ "local_key": "mb1", "title": "MB", "mode": "metabox", "fields": [{ "key": "k", "label": "K", "field_type": "text" }], "applies_to": ["post"] }]
        }),
        json!({
            "id": "bad3", "version": "1.0.0", "api_version": 1, "manifest_schema": 3, "name": "Bad3",
            "routes": [{ "id": "rroot", "method": "GET", "path": "/shop-root", "access": "public", "mount": "root" }],
            "admin_extensions": { "schema_version": 1, "admin_pages": [{ "local_key": "p1", "title": "P1", "render_mode": "iframe", "route_id": "rroot" }] }
        }),
        json!({
            "id": "bad4", "version": "1.0.0", "api_version": 1, "manifest_schema": 3, "name": "Bad4",
            "actions": [{ "id": "act-adm", "title": "Adm", "required_role": "admin" }],
            "editor_panels": [{ "local_key": "mb1", "title": "MB", "mode": "metabox", "save_action_id": "act-adm", "min_view_role": "editor", "min_edit_role": "editor", "fields": [{ "key": "k", "label": "K", "field_type": "text" }], "applies_to": ["post"] }]
        }),
    ];
    for (idx, bad) in invalid_cases.iter().enumerate() {
        let res = PluginManifest::from_json_with_package_assets(&bad.to_string());
        assert!(
            res.is_err(),
            "invalid case #{idx} unexpectedly accepted: {bad}"
        );
    }
}
