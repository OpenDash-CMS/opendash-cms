use crate::current_packages as current;
use std::io::Write;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use super::studio_unified_ast::AdminSession;

async fn install_v3_theme(app: &AdminSession) {
    let manifest = json!({
        "manifest_version": 1,
        "theme_id": "v3-blocks-tests",
        "name": "V3 Blocks Tests",
        "version": "1.0.0",
        "parts": { "header": "template-part/header.html", "footer": "template-part/footer.html" },
        "core_tailwind": true,
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "content_type": "product", "file": "single-product.html" },
            { "kind": "archive", "content_type": "product", "file": "archive-product.html" },
            { "kind": "taxonomy", "file": "taxonomy.html" }
        ]
    });
    let entries = vec![
        ("theme.json", manifest.to_string()),
        (
            "template-part/header.html",
            "<header>Hdr</header>".to_owned(),
        ),
        (
            "template-part/footer.html",
            "<footer>Ftr</footer>".to_owned(),
        ),
        (
            "index.html",
            current::full_template_fixture("<main></main>", false, true),
        ),
        (
            "page.html",
            current::full_template_fixture("<main>{{ od_content() }}</main>", true, true),
        ),
        (
            "single-product.html",
            current::full_template_fixture("<main>{{ od_content() }}</main>", true, true),
        ),
        (
            "archive-product.html",
            current::full_template_fixture("<main></main>", false, true),
        ),
        (
            "taxonomy.html",
            current::full_template_fixture("<main></main>", false, true),
        ),
    ];
    let mut bytes = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (path, source) in entries {
            writer
                .start_file(path, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(source.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    let res = app
        .auth(Method::POST, "/api/admin/themes")
        .header(reqwest::header::CONTENT_TYPE, "application/zip")
        .body(bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let installed = current::normalize(res.json::<Value>().await.unwrap());
    app.activate_theme(installed["revision_id"].as_str().unwrap(), 1)
        .await;
}

fn archive_filter_doc(all_url: &str) -> Value {
    json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-1", "block_id": "core/section",
            "children": [{
                "id": "row-1", "block_id": "core/row",
                "children": [{
                    "id": "col-1", "block_id": "core/column",
                    "children": [{
                        "id": "al-1", "block_id": "core/archive-loop",
                        "props": {
                            "show_taxonomy_filter": true,
                            "filter_taxonomy": "category",
                            "filter_all_label": "All Care",
                            "filter_all_url": all_url,
                            "filter_hide_empty": true
                        },
                        "children": [{
                            "id": "li-1", "block_id": "core/loop-item",
                            "children": [
                                { "id": "et-1", "block_id": "core/entry-title", "props": { "tag": "h2" } },
                                {
                                    "id": "ef-1", "block_id": "core/entry-field",
                                    "props": {
                                        "field_key": "price",
                                        "label_mode": "hide",
                                        "display_format": "badge",
                                        "badge_tone_map": "1200:success",
                                        "prefix": "$",
                                        "suffix": "/visit",
                                        "fallback": "Custom quote"
                                    }
                                }
                            ]
                        }]
                    }]
                }]
            }]
        }]
    })
}

#[tokio::test]
async fn v3_archive_filters_entry_field_format_and_studio_preview_e2e() {
    let app = AdminSession::boot().await;

    let ct_res = app
        .send_json(
            Method::POST,
            "/api/admin/content-types",
            None,
            Some(&json!({
                "key": "product",
                "label": "Products",
                "singular_label": "Product",
                "description": "Catalog items",
                "rewrite_base": "san-pham",
                "settings": {
                    "public": true,
                    "has_archive": true,
                    "publication": "draft_publish",
                    "supports": ["editor", "featured_image", "excerpt"]
                }
            })),
        )
        .await;
    let ct_status = ct_res.status();
    let ct_body = ct_res.text().await.unwrap();
    assert_eq!(
        ct_status,
        StatusCode::CREATED,
        "ct create failed: {ct_body}"
    );
    install_v3_theme(&app).await;
    let ct_ver = serde_json::from_str::<Value>(&ct_body).unwrap()["version"]
        .as_i64()
        .unwrap_or(1);
    assert_eq!(
        app.send_json(
            Method::PUT,
            "/api/admin/taxonomy/eligibility/product",
            Some(&format!("\"v{ct_ver}\"")),
            Some(&json!({ "taxonomies": ["category"], "expected_version": ct_ver })),
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        app.send_json(
            Method::POST,
            "/api/admin/content-field-groups",
            None,
            Some(&json!({
                "local_key": "v3_prod_fg",
                "title": "Product Fields",
                "location": [[{ "param": "content_type", "op": "eq", "value": "product" }]],
                "fields": [{ "key": "price", "label": "Price", "type": "text" }]
            })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );

    let mut term_ids = Vec::new();
    for (slug, name) in [
        ("featured", "Featured"),
        ("standard", "Standard"),
        ("unused", "Unused"),
    ] {
        let tr = app
            .send_json(
                Method::POST,
                "/api/admin/taxonomy/terms",
                None,
                Some(&json!({ "kind": "category", "slug": slug, "name": name, "locale": "vi" })),
            )
            .await;
        assert_eq!(tr.status(), StatusCode::CREATED);
        term_ids.push(tr.json::<Value>().await.unwrap()["id"].as_i64().unwrap());
    }

    for (title, slug, tid, price) in [
        ("Implant Care", "implant-care", term_ids[0], Some("1200")),
        ("Basic Clean", "basic-clean", term_ids[1], None),
    ] {
        let mut vals = json!({});
        if let Some(p) = price {
            vals["price"] = json!(p);
        }
        let cr = app
            .send_json(
                Method::POST,
                "/api/admin/content-types/product/entries",
                None,
                Some(&json!({ "title": title, "slug": slug, "values": vals, "term_ids": [tid] })),
            )
            .await;
        assert_eq!(cr.status(), StatusCode::CREATED);
        let cj: Value = cr.json().await.unwrap();
        let eid = cj["id"].as_i64().unwrap();
        let ever = cj["version"].as_i64().unwrap();
        let pr = app
            .send_json(
                Method::POST,
                &format!("/api/admin/content-types/product/entries/{eid}/publication"),
                Some(&format!("\"v{ever}\"")),
                Some(&json!({ "status": "published" })),
            )
            .await;
        assert_eq!(pr.status(), StatusCode::OK);
    }

    for (target, doc) in [
        (
            json!({ "kind": "archive", "content_type": "product" }),
            archive_filter_doc(""),
        ),
        (
            json!({ "kind": "taxonomy" }),
            archive_filter_doc("/san-pham"),
        ),
    ] {
        let save = app
            .send_json(
                Method::PUT,
                "/api/admin/template-overrides",
                None,
                Some(&json!({ "target": target, "document": doc })),
            )
            .await;
        let save_status = save.status();
        let save_body = save.text().await.unwrap();
        assert!(
            matches!(save_status, StatusCode::OK | StatusCode::CREATED),
            "override save failed ({save_status}): {save_body}"
        );
    }

    let arch_html = app
        .http
        .get(format!("{}/san-pham", app.site.2))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(arch_html.contains("od-archive-filters"), "{arch_html}");
    assert!(arch_html.contains("All Care"));
    assert!(arch_html.contains("href=\"/category/featured\""));
    assert!(arch_html.contains("href=\"/category/standard\""));
    assert!(!arch_html.contains("href=\"/category/unused\""));
    assert!(arch_html.contains("bg-emerald-500/10"));
    assert!(arch_html.contains("$1200/visit"));
    assert!(arch_html.contains("<span class=\"text-od-muted\">Custom quote</span>"));

    let tax_html = app
        .http
        .get(format!("{}/category/featured", app.site.2))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        tax_html.contains("href=\"/san-pham\" class=\"od-filter-pill"),
        "{tax_html}"
    );
    assert!(tax_html.contains("aria-current=\"page\">Featured</a>"));

    let prev_res = app
        .send_json(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(&json!({ "target": { "kind": "archive", "content_type": "product" }, "document": Value::Null, "preview_annotations": false })),
        )
        .await;
    assert_eq!(prev_res.status(), StatusCode::OK);
    let prev_html = prev_res.json::<Value>().await.unwrap()["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(prev_html.contains("od-archive-filters"), "{prev_html}");
    assert!(
        prev_html.contains("#preview-term-featured") || prev_html.contains("/category/featured"),
        "{prev_html}"
    );
}
