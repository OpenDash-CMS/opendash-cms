//! Integration tests for single-binary `/cloud-library/v1/{*rel_path}` feed serving.

use std::{fs, io::Cursor};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

use super::cloud_template_library::{login, sha256_hex, start_site};

fn make_webp_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([24, 140, 220, 255]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::WebP)
        .unwrap();
    out.into_inner()
}

#[tokio::test]
async fn static_feed_serves_from_site_root_with_etag_and_security_guards() {
    let site = start_site(&[("OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK", "1")]).await;
    let client = Client::new();

    // Absent `<site_root>/cloud-library/v1` returns clean 404 on normal user sites.
    let missing = client
        .get(format!("{}/cloud-library/v1/index.json", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    // Populate `<site_root>/cloud-library/v1/` on disk while server is running.
    let feed_dir = site.root.join("cloud-library").join("v1");
    fs::create_dir_all(feed_dir.join("items")).unwrap();
    fs::create_dir_all(feed_dir.join("assets")).unwrap();
    let webp = make_webp_bytes();
    let webp_sha = sha256_hex(&webp);
    fs::write(feed_dir.join("assets").join("hero.webp"), &webp).unwrap();
    fs::write(feed_dir.join("notes.txt"), b"should-not-be-served").unwrap();
    fs::write(feed_dir.join(".secret.json"), b"{}").unwrap();

    #[cfg(unix)]
    {
        let secret = site.root.join("outside-secret.json");
        fs::write(&secret, b"{\"secret\":true}").unwrap();
        std::os::unix::fs::symlink(&secret, feed_dir.join("leak.json")).unwrap();
    }

    let pkg_bytes = serde_json::to_vec(&json!({
        "schema_version": 1,
        "slug": "self-host-hero",
        "title": "Self Hosted Hero",
        "kind": "section",
        "category": "hero",
        "collection": "core",
        "assets": [{
            "key": "hero_img",
            "url": "assets/hero.webp",
            "sha256": webp_sha,
            "mime_type": "image/webp"
        }],
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": "sec-1",
                "block_id": "core/section",
                "props": {},
                "children": [{
                    "id": "row-1",
                    "block_id": "core/row",
                    "props": {},
                    "children": [{
                        "id": "col-1",
                        "block_id": "core/column",
                        "props": {},
                        "children": [
                            {"id": "img-1", "block_id": "core/image", "props": {"image": "$media:hero_img", "alt": "Hero"}}
                        ]
                    }]
                }]
            }]
        }
    }))
    .unwrap();
    fs::write(
        feed_dir.join("items").join("self-host-hero.json"),
        &pkg_bytes,
    )
    .unwrap();

    let index_bytes = serde_json::to_vec(&json!({
        "schema_version": 1,
        "generated_at": "2026-12-06T00:00:00Z",
        "categories": [{"key": "hero", "label": "Hero"}],
        "collections": [{"key": "core", "label": "Core"}],
        "items": [{
            "slug": "self-host-hero",
            "title": "Self Hosted Hero",
            "kind": "section",
            "category": "hero",
            "collection": "core",
            "tags": ["hero"],
            "preview_url": "assets/hero.webp",
            "item_url": "items/self-host-hero.json",
            "block_count": 4,
            "required_blocks": ["core/section", "core/row", "core/column", "core/image"],
            "content_sha256": sha256_hex(&pkg_bytes)
        }]
    }))
    .unwrap();
    fs::write(feed_dir.join("index.json"), &index_bytes).unwrap();

    // 1. Serves index.json with strong ETag + headers, and returns 304 on If-None-Match.
    let ok = client
        .get(format!("{}/cloud-library/v1/index.json", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    assert_eq!(ok.headers()[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(ok.headers()[header::CACHE_CONTROL], "public, max-age=300");
    let etag = ok.headers()[header::ETAG].to_str().unwrap().to_owned();

    let not_mod = client
        .get(format!("{}/cloud-library/v1/index.json", site.base))
        .header(header::IF_NONE_MATCH, &etag)
        .send()
        .await
        .unwrap();
    assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);

    // 2. Blocks disallowed extension, dotfiles, traversal, and symlinks.
    for blocked in [
        "/cloud-library/v1/notes.txt",
        "/cloud-library/v1/.secret.json",
        "/cloud-library/v1/../startup.log",
        "/cloud-library/v1/%2e%2e/startup.log",
        "/cloud-library/v1/leak.json",
    ] {
        let resp = client
            .get(format!("{}{blocked}", site.base))
            .send()
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::NOT_FOUND,
            "expected 404 for {blocked}"
        );
    }

    // 3. Self-hosted CMS pointing OPENDASH_CLOUD_LIBRARY_URL at its own binary feed imports cleanly.
    drop(site);

    let feed_url_base = start_site(&[]).await;
    let feed_dir2 = feed_url_base.root.join("cloud-library").join("v1");
    fs::create_dir_all(feed_dir2.join("items")).unwrap();
    fs::create_dir_all(feed_dir2.join("assets")).unwrap();
    fs::write(feed_dir2.join("assets").join("hero.webp"), &webp).unwrap();
    fs::write(
        feed_dir2.join("items").join("self-host-hero.json"),
        &pkg_bytes,
    )
    .unwrap();
    fs::write(feed_dir2.join("index.json"), &index_bytes).unwrap();

    let consumer = start_site(&[
        (
            "OPENDASH_CLOUD_LIBRARY_URL",
            &format!("{}/cloud-library/v1/", feed_url_base.base),
        ),
        ("OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK", "1"),
    ])
    .await;
    let setup2 = client
        .post(format!("{}/auth/setup", consumer.base))
        .header("Origin", &consumer.base)
        .json(&json!({"username": "admin", "password": "AdminPassword123!"}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup2.status(), StatusCode::CREATED);
    let (c_cookie, c_csrf) = login(&client, &consumer, "admin", "AdminPassword123!").await;

    let imp = client
        .post(format!("{}/api/admin/cloud-library/import", consumer.base))
        .header(header::COOKIE, &c_cookie)
        .header(header::ORIGIN, &consumer.base)
        .header("X-CSRF-Token", &c_csrf)
        .json(&json!({"slug": "self-host-hero", "mode": "save_pattern"}))
        .send()
        .await
        .unwrap();
    assert_eq!(imp.status(), StatusCode::CREATED);
    let imp_body: Value = imp.json().await.unwrap();
    assert_eq!(imp_body["slug"], "self-host-hero");
}
