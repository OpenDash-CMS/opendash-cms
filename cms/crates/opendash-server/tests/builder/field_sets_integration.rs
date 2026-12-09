use crate::current_packages as current;
use std::io::Write;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::studio_unified_ast::AdminSession;

fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut zip = ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (path, body) in entries {
            zip.start_file(*path, opts).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    bytes
}

async fn upload_theme_expect_status(app: &AdminSession, zip_bytes: Vec<u8>) -> (StatusCode, String) {
    let res = app
        .auth(Method::POST, "/api/admin/themes")
        .header(reqwest::header::CONTENT_TYPE, "application/zip")
        .body(zip_bytes)
        .send()
        .await
        .unwrap();
    let status = res.status();
    let body = res.text().await.unwrap();
    (status, body)
}

fn showcase_theme_zip() -> Vec<u8> {
    let manifest = json!({
        "manifest_version": 1,
        "theme_id": "fs-showcase",
        "name": "Field Sets Showcase",
        "version": "1.0.0",
        "core_tailwind": true,
        "parts": { "header": "template-part/header.html", "footer": "template-part/footer.html" },
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" }
        ],
        "block_field_sets": {
            "promo_banner": {
                "title": "Promo Banner",
                "fields": [
                    { "type": "text", "key": "eyebrow", "label": "Promo Eyebrow", "max_chars": 80, "default": "Wave 1" },
                    { "use_field_set": "core/cta_button", "flatten": true, "pick": ["link", "variant"], "defaults": { "variant": "primary" } }
                ]
            }
        }
    });
    let hero_schema = json!({
        "schema_version": 1,
        "id": "fs-showcase/hero-cards",
        "title": "Hero Cards",
        "category": "marketing",
        "render": "render.html",
        "fields": [
            { "use_field_set": "core/entry_query", "key": "primary_query", "label": "Primary Query", "defaults": { "limit": 4 } },
            { "use_field_set": "core/entry_query", "key": "secondary_query", "label": "Secondary Query", "omit": ["offset"], "defaults": { "limit": 2 } },
            { "use_field_set": "core/product_query", "key": "product_query", "label": "Product Query", "omit": ["tag_ids"], "defaults": { "on_sale_only": true } },
            { "use_field_set": "core/term_query", "key": "term_query", "label": "Term Query", "pick": ["taxonomy_key", "parent_only", "hide_empty", "limit"], "defaults": { "parent_only": true } },
            { "use_field_set": "fs-showcase/promo_banner", "flatten": true },
            { "use_field_set": "core/box_spacing", "flatten": true },
            { "use_field_set": "core/box_surface", "flatten": true },
            { "type": "text", "key": "custom_note", "label": "Custom Unmatched Banner Note", "default": "Raw Theme Note" }
        ]
    });
    let pruned_schema = json!({
        "schema_version": 1,
        "id": "fs-showcase/pruned-box",
        "title": "Pruned Box",
        "category": "marketing",
        "render": "render.html",
        "fields": [
            { "use_field_set": "core/entry_query", "key": "q", "pick": ["type_key", "limit"], "defaults": { "limit": 3 } }
        ]
    });
    let hero_html = r#"<section class="fs-hero-cards">
  <span class="fs-eyebrow">{{ eyebrow }}</span>
  <span class="fs-note">{{ custom_note }}</span>
  {% set entries = od_query(primary_query) %}
  {% set page_res = od_query_page(secondary_query) %}
  {% set prods = od_products(product_query) %}
  {% set terms = od_terms(term_query) %}
  <ul class="fs-entries">{% for item in entries %}<li>{{ item.title }}</li>{% endfor %}</ul>
  <div class="fs-page" data-total="{{ page_res.total }}">{% for item in page_res.page %}<span>{{ item.title }}</span>{% endfor %}</div>
  <ul class="fs-products">{% for p in prods %}<li>{{ p.title }}|{{ p.price_formatted }}</li>{% endfor %}</ul>
  <ul class="fs-terms">{% for t in terms %}<li>{{ t.name }}</li>{% endfor %}</ul>
</section>"#;
    let pruned_html = r#"<div class="fs-pruned">{% set list = od_query(q) %}{% for e in list %}<span>{{ e.title }}</span>{% endfor %}</div>"#;
    let shell = |inner: &str| {
        format!("<!doctype html><html><head>{{{{ od_head() }}}}</head><body>{{{{ od_part('header') }}}}<main>{inner}</main>{{{{ od_part('footer') }}}}{{{{ od_footer() }}}}</body></html>")
    };
    let manifest_s = manifest.to_string();
    let hero_s = hero_schema.to_string();
    let pruned_s = pruned_schema.to_string();
    let idx_s = shell("<p>Home</p>");
    let page_s = shell("{{ od_content() }}");
    let single_s = shell("<h1>{{ entry.title }}</h1>{{ od_content() }}");
    build_zip(&[
        ("theme.json", &manifest_s),
        ("template-part/header.html", "<header>Hdr</header>"),
        ("template-part/footer.html", "<footer>Ftr</footer>"),
        ("index.html", &idx_s),
        ("page.html", &page_s),
        ("single.html", &single_s),
        ("blocks/hero-cards/block.json", &hero_s),
        ("blocks/hero-cards/render.html", hero_html),
        ("blocks/pruned-box/block.json", &pruned_s),
        ("blocks/pruned-box/render.html", pruned_html),
    ])
}

async fn setup_showcase_theme(app: &AdminSession) {
    let (status, body) = upload_theme_expect_status(app, showcase_theme_zip()).await;
    assert_eq!(status, StatusCode::CREATED, "theme upload failed: {body}");
    let installed = current::normalize(serde_json::from_str::<Value>(&body).unwrap());
    app.activate_theme(installed["revision_id"].as_str().unwrap(), 1).await;
}

async fn set_cms_locale(app: &AdminSession, locale: &str) {
    let cur = app.auth(Method::GET, "/api/admin/settings/general").send().await.unwrap();
    assert_eq!(cur.status(), StatusCode::OK);
    let etag = cur.headers().get(reqwest::header::ETAG).unwrap().to_str().unwrap().to_owned();
    let cur_json: Value = cur.json().await.unwrap();
    let save = app
        .send_json(
            Method::PUT,
            "/api/admin/settings/general",
            Some(&etag),
            Some(&json!({
                "site_title": cur_json["site_title"],
                "tagline": cur_json["tagline"],
                "timezone": cur_json["timezone"],
                "cms_locale": locale
            })),
        )
        .await;
    assert_eq!(save.status(), StatusCode::OK);
}

#[tokio::test]
async fn theme_field_sets_validation_csec_and_l10n_fallback() {
    let app = AdminSession::boot().await;

    // 1. Cycle in theme.json -> block_field_sets is rejected.
    let cycle_manifest = json!({
        "manifest_version": 1, "theme_id": "bad-cycle", "name": "Bad Cycle", "version": "1.0.0",
        "templates": [{ "kind": "index", "file": "index.html" }],
        "block_field_sets": {
            "a": { "fields": [{ "use_field_set": "bad-cycle/b", "flatten": true }] },
            "b": { "fields": [{ "use_field_set": "bad-cycle/a", "flatten": true }] }
        }
    }).to_string();
    let (st_cycle, body_cycle) = upload_theme_expect_status(
        &app,
        build_zip(&[("theme.json", &cycle_manifest), ("index.html", "<main>x</main>")]),
    ).await;
    assert!(st_cycle.is_client_error(), "cycle must fail: {st_cycle} {body_cycle}");

    // 2. Overriding core/* namespace is rejected.
    let core_shadow = json!({
        "manifest_version": 1, "theme_id": "bad-core", "name": "Bad Core", "version": "1.0.0",
        "templates": [{ "kind": "index", "file": "index.html" }],
        "block_field_sets": {
            "core/entry_query": { "fields": [{ "type": "text", "key": "x", "label": "X" }] }
        }
    }).to_string();
    let (st_shadow, body_shadow) = upload_theme_expect_status(
        &app,
        build_zip(&[("theme.json", &core_shadow), ("index.html", "<main>x</main>")]),
    ).await;
    assert!(st_shadow.is_client_error(), "core override must fail: {st_shadow} {body_shadow}");

    // 3. C-SEC rejects non-query-safe group passed into od_products() or unsafe attr access.
    let bad_csec_manifest = json!({
        "manifest_version": 1, "theme_id": "bad-csec", "name": "Bad CSEC", "version": "1.0.0",
        "templates": [{ "kind": "index", "file": "index.html" }]
    }).to_string();
    let bad_csec_block = json!({
        "schema_version": 1, "id": "bad-csec/leak", "title": "Leak", "render": "render.html",
        "fields": [{ "type": "group", "key": "q", "label": "Q", "fields": [{ "type": "richtext", "key": "html", "label": "HTML" }] }]
    }).to_string();
    let (st_csec, body_csec) = upload_theme_expect_status(
        &app,
        build_zip(&[
            ("theme.json", &bad_csec_manifest),
            ("index.html", "<main>x</main>"),
            ("blocks/leak/block.json", &bad_csec_block),
            ("blocks/leak/render.html", "{% set xs = od_products(q) %}{% for x in xs %}{{ x.title }}{% endfor %}"),
        ]),
    ).await;
    assert!(st_csec.is_client_error(), "richtext query arg must fail C-SEC: {st_csec} {body_csec}");

    // 4. Valid theme with core/* + theme.json Field Sets, static condition pruning, and VI fallback provenance.
    setup_showcase_theme(&app).await;
    set_cms_locale(&app, "vi").await;
    let blocks_res = app.auth(Method::GET, "/api/admin/builder/blocks").send().await.unwrap();
    assert_eq!(blocks_res.status(), StatusCode::OK);
    let catalog: Value = blocks_res.json().await.unwrap();
    let hero = catalog["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["block_id"] == "fs-showcase/hero-cards")
        .expect("hero-cards missing from block catalog");
    let labels = hero["display_i18n"]["labels"].as_object().expect("display_i18n.labels missing");
    assert!(
        labels.values().any(|v| v.as_str() == Some("Chỉ hàng đang giảm giá")),
        "expected Vietnamese core fallback for On Sale Only in theme custom block: {labels:#?}"
    );
    assert!(
        !labels.values().any(|v| v.as_str().is_some_and(|s| s != "Custom Unmatched Banner Note" && s.contains("Custom"))),
        "custom theme label must not be overwritten: {labels:#?}"
    );
    let pruned = catalog["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["block_id"] == "fs-showcase/pruned-box")
        .expect("pruned-box missing");
    let q_sub = &pruned["schema"]["fields"][0]["fields"];
    assert_eq!(q_sub.as_array().unwrap().len(), 2);
    assert!(q_sub[0]["conditions"].is_null(), "static condition on omitted query_mode should be pruned: {q_sub}");
}

#[tokio::test]
async fn hydration_aware_query_helpers_on_sale_variants_and_legacy_compat() {
    let app = AdminSession::boot().await;
    setup_showcase_theme(&app).await;
    assert_eq!(
        app.send_json(Method::POST, "/api/admin/commerce/toggle", None, Some(&json!({ "enabled": true }))).await.status(),
        StatusCode::OK
    );

    // Terms: parent & child product_cat + post category.
    let pcat: Value = app.send_json(Method::POST, "/api/admin/taxonomy/terms", None, Some(&json!({
        "kind": "product_cat", "name": "Outerwear", "slug": "outerwear", "parent_id": null
    }))).await.json().await.unwrap();
    let parent_cat_id = pcat["id"].as_i64().unwrap();
    let _child_cat: Value = app.send_json(Method::POST, "/api/admin/taxonomy/terms", None, Some(&json!({
        "kind": "product_cat", "name": "Rain Shells", "slug": "rain-shells", "parent_id": parent_cat_id
    }))).await.json().await.unwrap();
    let story_cat: Value = app.send_json(Method::POST, "/api/admin/taxonomy/terms", None, Some(&json!({
        "kind": "category", "name": "Dispatches", "slug": "dispatches", "parent_id": null
    }))).await.json().await.unwrap();
    let story_cat_id = story_cat["id"].as_i64().unwrap();

    // Products: variable product with second variant on sale + non-sale simple product.
    let tok = app
        .auth(Method::GET, "/api/admin/content-types/product/effective-editor-config")
        .send().await.unwrap().json::<Value>().await.unwrap()["schema_token"]
        .as_str().unwrap().to_owned();
    let sale_prod: Value = app.send_json(Method::POST, "/api/admin/content-types/product/entries/composite", None, Some(&json!({
        "expected_schema_token": tok,
        "title": "Spark Jacket",
        "slug": "spark-jacket",
        "publication_status": "published",
        "term_ids": [parent_cat_id],
        "values": {},
        "commerce": {
            "product_kind": "variable",
            "gallery_media_ids": [],
            "taxable": true,
            "requires_shipping": true,
            "weight_grams": 500,
            "options": [{ "name": "Size", "values": ["M", "L"] }],
            "variants": [
                { "sku": "SPK-M", "option1": "M", "price_minor": 300000, "track_inventory": true, "stock_qty": 4, "is_default": true },
                { "sku": "SPK-L", "option1": "L", "price_minor": 200000, "compare_at_minor": 260000, "track_inventory": true, "stock_qty": 3, "is_default": false }
            ]
        }
    }))).await.json().await.unwrap();
    let sale_id = sale_prod["entry"]["id"].as_i64().unwrap();
    assert!(sale_id > 0);
    let plain_prod: Value = app.send_json(Method::POST, "/api/admin/content-types/product/entries/composite", None, Some(&json!({
        "expected_schema_token": tok,
        "title": "Plain Tee",
        "slug": "plain-tee",
        "publication_status": "published",
        "term_ids": [parent_cat_id],
        "values": {},
        "commerce": {
            "product_kind": "simple",
            "gallery_media_ids": [],
            "taxable": true,
            "requires_shipping": true,
            "weight_grams": 200,
            "options": [],
            "variants": [{ "sku": "PLN-1", "title": "Default", "price_minor": 120000, "track_inventory": true, "stock_qty": 10, "is_default": true }]
        }
    }))).await.json().await.unwrap();
    let plain_id = plain_prod["entry"]["id"].as_i64().unwrap();

    // Posts: Alpha Story (in category), Beta Story, and host Omega Story calling hero-cards.
    let mut create_post = Vec::new();
    for (title, slug, cats) in [
        ("Alpha Story", "alpha-story", vec![story_cat_id]),
        ("Beta Story", "beta-story", vec![]),
    ] {
        let p: Value = app.send_json(Method::POST, "/api/admin/content-types/post/entries", None, Some(&json!({
            "title": title, "slug": slug, "term_ids": cats, "values": {}
        }))).await.json().await.unwrap();
        let pid = p["id"].as_i64().unwrap();
        let ver = p["version"].as_i64().unwrap();
        assert_eq!(
            app.send_json(Method::POST, &format!("/api/admin/content-types/post/entries/{pid}/publication"), Some(&format!("\"v{ver}\"")), Some(&json!({ "status": "published" }))).await.status(),
            StatusCode::OK
        );
        create_post.push(pid);
    }
    let omega_id = app.create_entry("post", "Omega Story", "omega-story").await;
    let omega_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-o", "block_id": "core/section",
            "children": [{
                "id": "hc-1", "block_id": "fs-showcase/hero-cards",
                "props": {
                    "eyebrow": "Launch",
                    "custom_note": "Keep Custom Text",
                    "primary_query": { "query_mode": "dynamic", "type_key": "post", "exclude_current": true, "limit": 6 },
                    "secondary_query": { "query_mode": "manual", "include_ids": [{ "id": create_post[0], "title": "Alpha Story" }] },
                    "product_query": {
                        "query_mode": "dynamic",
                        "category_ids": [{ "id": parent_cat_id, "name": "Outerwear" }],
                        "exclude_ids": [{ "id": plain_id, "title": "Plain Tee" }],
                        "on_sale_only": true
                    },
                    "term_query": { "query_mode": "dynamic", "taxonomy_key": "product_cat", "parent_only": true, "hide_empty": false }
                }
            }]
        }]
    });
    assert_eq!(
        app.send_json(Method::PUT, &format!("/api/admin/entries/post/{omega_id}/builder"), Some("\"v1\""), Some(&omega_doc)).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send_json(Method::POST, &format!("/api/admin/content-types/post/entries/{omega_id}/publication"), Some("\"v2\""), Some(&json!({ "status": "published" }))).await.status(),
        StatusCode::OK
    );

    let omega_html = app.http.get(format!("{}/omega-story", app.site.2)).send().await.unwrap().text().await.unwrap();
    assert!(omega_html.contains("Spark Jacket"), "multi-variant on_sale missing: {omega_html}");
    assert!(!omega_html.contains("Plain Tee"), "non-sale / excluded product leaked: {omega_html}");
    assert!(omega_html.contains("Alpha Story") && omega_html.contains("Beta Story"));
    assert!(!omega_html.contains("<li>Omega Story</li>"), "exclude_current leaked self: {omega_html}");
    assert!(omega_html.contains("data-total=\"1\""));
    assert!(omega_html.contains("<li>Outerwear</li>") && !omega_html.contains("Rain Shells"), "parent_only failed: {omega_html}");

    // Legacy backward compatibility + upgrade_exempt resave on legacy node.
    let leg_id = app.create_entry("page", "Legacy Compat", "legacy-compat").await;
    let leg_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-leg", "block_id": "core/section",
            "children": [
                { "id": "pg-leg", "block_id": "core/product-grid", "props": { "title": "Legacy Alias Grid", "columns": "3", "aspect_ratio": "square", "limit": 4 } },
                { "id": "lst-leg", "block_id": "core/list", "props": { "type_key": "post", "taxonomy_key": "category", "term_id": story_cat_id, "page_size": 2, "show_pagination": false },
                  "children": [{ "id": "li-leg", "block_id": "core/loop-item", "props": { "surface_style": "unstyled" }, "children": [{ "id": "t-leg", "block_id": "core/entry-title", "props": { "tag": "h3" } }] }] }
            ]
        }]
    });
    assert_eq!(
        app.send_json(Method::PUT, &format!("/api/admin/entries/page/{leg_id}/builder"), Some("\"v1\""), Some(&leg_doc)).await.status(),
        StatusCode::OK
    );
    // Re-save updating an unrelated sibling while keeping legacy nodes intact (upgrade_exempt).
    let mut leg_doc_v2 = leg_doc.clone();
    leg_doc_v2["blocks"][0]["children"].as_array_mut().unwrap().push(json!({ "id": "h-add", "block_id": "core/heading", "props": { "level": "h2", "text": "Added Sibling" } }));
    assert_eq!(
        app.send_json(Method::PUT, &format!("/api/admin/entries/page/{leg_id}/builder"), Some("\"v2\""), Some(&leg_doc_v2)).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send_json(Method::POST, &format!("/api/admin/content-types/page/entries/{leg_id}/publication"), Some("\"v3\""), Some(&json!({ "status": "published" }))).await.status(),
        StatusCode::OK
    );
    let leg_html = app.http.get(format!("{}/legacy-compat", app.site.2)).send().await.unwrap().text().await.unwrap();
    assert!(leg_html.contains("Legacy Alias Grid") && leg_html.contains("Alpha Story") && leg_html.contains("Added Sibling"));
    assert!(!leg_html.contains("Beta Story") && !leg_html.contains("builder-list-nav"), "legacy term_id / show_pagination failed: {leg_html}");
}
