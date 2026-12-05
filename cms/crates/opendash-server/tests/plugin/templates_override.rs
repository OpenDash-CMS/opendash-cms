//! Package 3 S02 integration tests: 3-tier theme-overridable plugin templates,
//! `od.renderTemplate()`, `/api/p/*` standalone-only layout fence, and CPT `PluginFallback`.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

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
async fn p3_plugin_templates_three_tier_override_and_cpt_fallback() {
    let site = Site::start().await;
    site.set_public(true).await;
    let dev_tok = site.token("theme_developer").await;

    let manifest = json!({
        "id": "mini-shop",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Mini Shop",
        "entrypoint": "plugin.js",
        "declarations": {
            "content_types": [{ "key": "product", "label": "Product" }]
        },
        "routes": [
            { "id": "shop-home", "method": "GET", "path": "/shop", "access": "public", "mount": "root" },
            { "id": "shop-direct", "method": "GET", "path": "/shop/direct", "access": "public", "mount": "root" },
            { "id": "shop-traversal", "method": "GET", "path": "/shop/traversal", "access": "public", "mount": "root" },
            { "id": "admin-bad-layout", "method": "GET", "path": "/bad-layout", "access": "admin", "mount": "scoped" }
        ]
    });
    let plugin_js = r#"
        od.addRoute("shop-home", () => ({
            template: "shop-home.html",
            data: { heading: "StoreCatalog" },
            layout: "theme",
            title: "Shop Home"
        }));
        od.addRoute("shop-direct", () => {
            const out = od.renderTemplate("partial-card.html", { title: "WidgetCard" });
            return { json: out };
        });
        od.addRoute("shop-traversal", () => {
            const out = od.renderTemplate("../secret.html", {});
            return { json: out };
        });
        od.addRoute("admin-bad-layout", () => ({
            template: "shop-home.html",
            data: { heading: "AdminCheck" },
            layout: "theme"
        }));
    "#;
    let shop_home_tpl = "<section data-tier=\"plugin-default\"><h2>{{ data.heading }}</h2><span>{{ template_tier }}</span></section>";
    let card_tpl = "<article data-card=\"plugin\">{{ data.title }}</article>";
    let single_product_tpl = "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{ od_head() }}</head><body><main data-fallback=\"plugin-single-product\"><h1>{{ entry.title }}</h1>{{ od_content() }}</main>{{ od_footer() }}</body></html>";

    create_folder_plugin(
        &site,
        "mini-shop",
        "Mini Shop",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", plugin_js.to_owned()),
            ("templates/shop-home.html", shop_home_tpl.to_owned()),
            ("templates/partial-card.html", card_tpl.to_owned()),
            (
                "templates/single-product.html",
                single_product_tpl.to_owned(),
            ),
        ],
    )
    .await;

    // 1. Tier 2: plugin default renders inside active theme layout.
    let r2 = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(r2.status(), StatusCode::OK);
    let b2 = r2.text().await.unwrap();
    assert!(b2.to_ascii_lowercase().contains("<!doctype html"), "{b2}");
    assert!(b2.contains("data-tier=\"plugin-default\""), "{b2}");
    assert!(b2.contains("StoreCatalog"), "{b2}");
    assert!(b2.contains("plugin_default"), "{b2}");

    // 2. Direct od.renderTemplate() + path traversal rejection + /api/p/* layout: "theme" rejection.
    let direct: Value = site
        .http
        .get(format!("{}/shop/direct", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(direct["tier"], "plugin_default");
    assert_eq!(direct["template"], "partial-card.html");
    assert!(direct["html"].as_str().unwrap().contains("WidgetCard"));

    let trav = site
        .http
        .get(format!("{}/shop/traversal", site.base))
        .send()
        .await
        .unwrap();
    assert!(!trav.status().is_success());

    let bad_admin_layout = site
        .http
        .get(format!("{}/api/p/mini-shop/bad-layout", site.base))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(bad_admin_layout.status(), StatusCode::BAD_GATEWAY);

    // 3. Fork starter theme, activate it, and add Tier 1 override at templates/plugins/mini-shop/shop-home.html.
    let fork = site
        .http
        .post(format!("{}/api/v1/themes/opendash-starter/fork", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({ "new_slug": "shop-theme", "name": "Shop Theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(fork.status(), StatusCode::CREATED);

    let themes: Value = site
        .json(Method::GET, "/api/admin/themes", None, None)
        .await;
    let sel_ver = themes["active"]["selection_version"].as_i64().unwrap();
    let act = site
        .http
        .put(format!("{}/api/admin/themes/active", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::IF_MATCH, format!("\"theme-selection-{sel_ver}\""))
        .json(&json!({ "theme_id": "shop-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        act.status(),
        StatusCode::OK,
        "{}",
        act.text().await.unwrap()
    );

    let put_override = site
        .http
        .put(format!(
            "{}/api/admin/themes/shop-theme/files/templates/plugins/mini-shop/shop-home.html",
            site.base
        ))
        .header("Origin", &site.base)
        .header(header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::IF_NONE_MATCH, "*")
        .json(&json!({
            "content": "<section data-tier=\"theme-override\"><h1>THEME: {{ data.heading }}</h1><span>{{ template_tier }}</span></section>"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(put_override.status(), StatusCode::CREATED);
    let override_etag = put_override.json::<Value>().await.unwrap()["etag"]
        .as_str()
        .unwrap()
        .to_owned();

    // Tier 1 theme override takes precedence immediately.
    let r1 = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(r1.contains("data-tier=\"theme-override\""), "{r1}");
    assert!(r1.contains("THEME: StoreCatalog"), "{r1}");
    assert!(r1.contains("theme_override"), "{r1}");

    // 4. Delete theme override -> clean fallback to Tier 2 plugin default.
    let del_override = site
        .http
        .delete(format!(
            "{}/api/admin/themes/shop-theme/files/templates/plugins/mini-shop/shop-home.html",
            site.base
        ))
        .header("Origin", &site.base)
        .header(header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::IF_MATCH, &override_etag)
        .send()
        .await
        .unwrap();
    assert_eq!(del_override.status(), StatusCode::OK);

    let r_fallback = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        r_fallback.contains("data-tier=\"plugin-default\""),
        "{r_fallback}"
    );

    // 5. Plugin-declared CPT TemplateResolution::PluginFallback (`single-product.html`).
    let schema_tok = site.schema("product").await;
    let created = site
        .json(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": schema_tok,
                "title": "Vintage Watch",
                "slug": "vintage-watch",
                "values": {}
            })),
        )
        .await;
    let entry_id = created["entry"]["id"].as_i64().unwrap();
    let ctx = site.context("product", entry_id).await;
    let canonical = ctx["route"]["canonical_path"].as_str().unwrap();
    let cpt_page = site
        .http
        .get(format!("{}{canonical}", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(cpt_page.status(), StatusCode::OK);
    let cpt_html = cpt_page.text().await.unwrap();
    assert!(
        cpt_html.contains("data-fallback=\"plugin-single-product\""),
        "{cpt_html}"
    );
    assert!(cpt_html.contains("Vintage Watch"), "{cpt_html}");
}
