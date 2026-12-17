use crate::current_packages as current;
#[path = "../support/seo_authoring_harness.rs"]
mod support;

use std::io::{Cursor, Write as _};

use reqwest::{StatusCode, header};
use serde_json::{Value, json};
use support::*;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = ZipWriter::new(Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in entries {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    current::current_theme_fixture_zip(buf)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn zip_theme_omitted_and_partial_assets_activate_and_reject_missing_declared() {
    let site = Site::start().await;

    let manifest_omitted_assets = serde_json::to_vec(&json!({
        "manifest_version": 1,
        "theme_id": "auto-assets-zip",
        "name": "Auto Assets Zip",
        "version": "1.0.0",
        "styles": [{ "handle": "main", "src": "assets/site.css" }],
        "menus": ["header"]
    }))
    .unwrap();
    let index_html = br#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><main><img src="{{ theme_assets['assets/logo.png'] }}" alt="Logo"><!-- od:layout {"key":"main"} --><!-- /od:layout --></main>{{ od_footer() }}</body></html>"#;
    let block_json = br#"{"schema_version":1,"id":"auto-assets-zip/hero","title":"Hero","category":"content","render":"render.html","fields":[]}"#;
    let block_html = br#"<section data-hero="ok"><img src="{{ theme_assets['assets/logo.png'] }}" alt="Hero"></section>"#;
    let png_1x1: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    let zip_ok = build_zip(&[
        ("theme.json", &manifest_omitted_assets),
        ("index.html", index_html),
        ("assets/site.css", b"body { background: #fafafa; }"),
        ("assets/extra.css", b".hero { padding: 8px; }"),
        ("assets/logo.png", png_1x1),
        ("blocks/hero/block.json", block_json),
        ("blocks/hero/render.html", block_html),
    ]);

    let install_resp = site
        .http
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("x-csrf-token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .header("content-type", "application/zip")
        .body(zip_ok)
        .send()
        .await
        .unwrap();
    let st = install_resp.status();
    let txt = install_resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "install zip failed: {txt}");

    let sel_etag = current::selection_etag(&site.http, &site.base, &site.cookie).await;
    let act_resp = site
        .http
        .put(format!("{}/api/admin/themes/active", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("x-csrf-token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .header(header::IF_MATCH, sel_etag)
        .json(&json!({ "theme_id": "auto-assets-zip" }))
        .send()
        .await
        .unwrap();
    let act_st = act_resp.status();
    let act_txt = act_resp.text().await.unwrap();
    assert_eq!(act_st, StatusCode::OK, "activate failed: {act_txt}");

    let home = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(home.status(), StatusCode::OK);
    let html = home.text().await.unwrap();
    assert!(
        html.contains("/themes/auto-assets-zip/assets/site.css"),
        "missing auto-discovered stylesheet in {html}"
    );
    assert!(
        html.contains("logo.png"),
        "missing auto-discovered logo in {html}"
    );

    let css_resp = site
        .http
        .get(format!(
            "{}/themes/auto-assets-zip/assets/site.css",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(css_resp.status(), StatusCode::OK);
    let list: Value = site
        .json(reqwest::Method::GET, "/api/admin/themes", None, None)
        .await;
    let item = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["package_id"] == "auto-assets-zip")
        .unwrap();
    assert_eq!(item["name"], "Auto Assets Zip");

    // Partial explicit assets[] still discovers sibling assets/* and passes block policy.
    let manifest_partial_assets = serde_json::to_vec(&json!({
        "manifest_version": 1,
        "theme_id": "partial-assets-zip",
        "name": "Partial Assets Zip",
        "version": "1.0.0",
        "assets": ["assets/site.css"],
        "styles": [{ "handle": "main", "src": "assets/site.css" }]
    }))
    .unwrap();
    let partial_block_json = br#"{"schema_version":1,"id":"partial-assets-zip/hero","title":"Hero","category":"content","render":"render.html","fields":[]}"#;
    let zip_partial = build_zip(&[
        ("theme.json", &manifest_partial_assets),
        ("index.html", index_html),
        ("assets/site.css", b"body { color: #222; }"),
        ("assets/extra.css", b".x { color: #333; }"),
        ("assets/logo.png", png_1x1),
        ("blocks/hero/block.json", partial_block_json),
        ("blocks/hero/render.html", block_html),
    ]);
    let partial_resp = site
        .http
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("x-csrf-token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .header("content-type", "application/zip")
        .body(zip_partial)
        .send()
        .await
        .unwrap();
    assert_eq!(partial_resp.status(), StatusCode::CREATED);
    let sel_etag2 = current::selection_etag(&site.http, &site.base, &site.cookie).await;
    let act2 = site
        .http
        .put(format!("{}/api/admin/themes/active", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("x-csrf-token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .header(header::IF_MATCH, sel_etag2)
        .json(&json!({ "theme_id": "partial-assets-zip" }))
        .send()
        .await
        .unwrap();
    assert_eq!(act2.status(), StatusCode::OK);
    let home2 = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(home2.status(), StatusCode::OK);
    let html2 = home2.text().await.unwrap();
    assert!(
        html2.contains("logo.png"),
        "missing partial-discovery logo in {html2}"
    );

    // Missing declared explicit asset in theme.json must fail cleanly.
    let manifest_missing = serde_json::to_vec(&json!({
        "manifest_version": 1,
        "theme_id": "missing-decl-zip",
        "name": "Missing Declared Asset",
        "version": "1.0.0",
        "assets": ["assets/does-not-exist.css"]
    }))
    .unwrap();
    let zip_missing = build_zip(&[
        ("theme.json", &manifest_missing),
        ("index.html", index_html),
        ("assets/site.css", b"body {}"),
    ]);
    let bad_resp = site
        .http
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("x-csrf-token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .header("content-type", "application/zip")
        .body(zip_missing)
        .send()
        .await
        .unwrap();
    assert!(
        bad_resp.status().is_client_error(),
        "expected 4xx, got {}",
        bad_resp.status()
    );
}
