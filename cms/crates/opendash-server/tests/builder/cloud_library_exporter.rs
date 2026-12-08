//! Integration tests for Studio-to-Cloud Exporter (`opendash-core` + `opendash-engine`
//! + Admin ZIP route + `opendash cloud-library export` CLI + `build-cloud-library.py` parity).

use std::{
    fs,
    io::{Cursor, Read as _},
    path::Path,
    process::Command,
};

use opendash_core::cloud_library::{
    CloudTemplateKind, CloudTemplatePackageRawV1, parse_template_package,
    validate_template_package_assets,
};
use opendash_engine::{
    media::MediaStore,
    storage::{
        cloud_library_export::{
            CloudExportMetaOverrides, CloudExportSourceKind, export_cloud_package_bundle,
        },
        storage_layout::open_read_only,
    },
};
use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use zip::ZipArchive;

use super::cloud_template_library::{login, sha256_hex, start_site};

fn make_image_bytes(format: image::ImageFormat, rgb: [u8; 3]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(6, 6, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, format)
        .unwrap();
    out.into_inner()
}

async fn upload_media(
    client: &Client,
    base: &str,
    cookie: &str,
    csrf: &str,
    mime: &str,
    filename: &str,
    bytes: Vec<u8>,
) -> String {
    let res = client
        .post(format!("{base}/api/admin/media"))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, base)
        .header("X-CSRF-Token", csrf)
        .header(header::CONTENT_TYPE, mime)
        .header("X-File-Name", filename)
        .body(bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    res.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn read_zip_entries(zip_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes)).unwrap();
    let mut out = Vec::with_capacity(archive.len());
    for idx in 0..archive.len() {
        let mut file = archive.by_index(idx).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).unwrap();
        out.push((name, buf));
    }
    out
}

#[tokio::test]
async fn cloud_library_exporter_zip_cli_rbac_and_validation() {
    let site = start_site(&[]).await;
    let client = Client::new();

    let setup = client
        .post(format!("{}/auth/setup", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({"username": "admin", "password": "AdminPassword123!"}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);
    let (admin_cookie, admin_csrf) = login(&client, &site, "admin", "AdminPassword123!").await;

    let ed_create = client
        .post(format!("{}/api/admin/users", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"username": "editor1", "password": "EditorPassword123!", "role": "editor"}))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_create.status(), StatusCode::CREATED);
    let (editor_cookie, _editor_csrf) =
        login(&client, &site, "editor1", "EditorPassword123!").await;

    let png_bytes = make_image_bytes(image::ImageFormat::Png, [18, 120, 210]);
    let webp_bytes = make_image_bytes(image::ImageFormat::WebP, [210, 80, 32]);
    let png_id = upload_media(
        &client,
        &site.base,
        &admin_cookie,
        &admin_csrf,
        "image/png",
        "card.png",
        png_bytes,
    )
    .await;
    let webp_id = upload_media(
        &client,
        &site.base,
        &admin_cookie,
        &admin_csrf,
        "image/webp",
        "bg.webp",
        webp_bytes,
    )
    .await;

    // 1. Pattern with WebP background + PNG image exports valid ZIP with $media placeholders.
    let pat_create = client
        .post(format!("{}/api/admin/patterns", site.base))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({"title": "Hero Export", "slug": "hero-export"}))
        .send()
        .await
        .unwrap();
    assert_eq!(pat_create.status(), StatusCode::CREATED);
    let pat_id = pat_create.json::<Value>().await.unwrap()["id"]
        .as_i64()
        .unwrap();

    let pat_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-1",
            "block_id": "core/section",
            "props": { "bg_image": webp_id },
            "children": [{
                "id": "row-1",
                "block_id": "core/row",
                "children": [{
                    "id": "col-1",
                    "block_id": "core/column",
                    "children": [
                        { "id": "hd-1", "block_id": "core/heading", "props": { "text": "Portable Hero" } },
                        { "id": "img-1", "block_id": "core/image", "props": { "image": png_id, "alt": "Card" } }
                    ]
                }]
            }]
        }]
    });
    let pat_save = client
        .put(format!(
            "{}/api/admin/entries/pattern/{pat_id}/builder",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&pat_doc)
        .send()
        .await
        .unwrap();
    assert_eq!(pat_save.status(), StatusCode::OK);

    let export_pat = client
        .get(format!(
            "{}/api/admin/cloud-library/export/pattern/{pat_id}?category=hero&collection=starter",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(export_pat.status(), StatusCode::OK);
    assert_eq!(
        export_pat.headers()[header::CONTENT_TYPE],
        "application/zip"
    );
    assert_eq!(export_pat.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        export_pat.headers()[header::X_CONTENT_TYPE_OPTIONS],
        "nosniff"
    );
    assert_eq!(
        export_pat.headers()[header::CONTENT_DISPOSITION],
        "attachment; filename=\"hero-export-cloud-package.zip\""
    );

    let pat_zip_entries = read_zip_entries(&export_pat.bytes().await.unwrap());
    assert_eq!(pat_zip_entries.len(), 3);
    assert_eq!(pat_zip_entries[0].0, "items/hero-export.json");
    assert_eq!(pat_zip_entries[1].0, "assets/hero-export-1.webp");
    assert_eq!(pat_zip_entries[2].0, "assets/hero-export-2.png");

    let raw_pkg: CloudTemplatePackageRawV1 = serde_json::from_slice(&pat_zip_entries[0].1).unwrap();
    let parsed_pkg = parse_template_package(raw_pkg, env!("CARGO_PKG_VERSION")).unwrap();
    assert_eq!(parsed_pkg.kind, CloudTemplateKind::Section);
    assert_eq!(parsed_pkg.category, "hero");
    assert_eq!(parsed_pkg.collection.as_deref(), Some("starter"));
    assert_eq!(parsed_pkg.assets.len(), 2);
    assert_eq!(
        parsed_pkg.assets[0].sha256,
        sha256_hex(&pat_zip_entries[1].1)
    );
    assert_eq!(
        parsed_pkg.assets[1].sha256,
        sha256_hex(&pat_zip_entries[2].1)
    );
    assert_eq!(
        parsed_pkg.document.blocks[0].props.get("bg_image").unwrap(),
        &json!("$media:asset_1")
    );
    assert_eq!(
        parsed_pkg.document.blocks[0].children[0].children[0].children[1]
            .props
            .get("image")
            .unwrap(),
        &json!("$media:asset_2")
    );
    validate_template_package_assets(&parsed_pkg, None).unwrap();

    // 2. Builder Page export (kind: "page", including core/list) succeeds, while non-builder Page returns 422.
    let cfg: Value = client
        .get(format!(
            "{}/api/admin/content-types/page/effective-editor-config",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let page_st = cfg["schema_token"].as_str().unwrap().to_owned();

    let editor_page_res = client
        .post(format!(
            "{}/api/admin/content-types/page/entries/composite",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "expected_schema_token": page_st,
            "title": "Plain Editor Page",
            "slug": "plain-editor-page",
            "publication_status": "draft",
            "values": { "body": "Plain prose only" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(editor_page_res.status(), StatusCode::CREATED);
    let editor_page_id = editor_page_res.json::<Value>().await.unwrap()["entry"]["id"]
        .as_i64()
        .unwrap();

    let non_builder_export = client
        .get(format!(
            "{}/api/admin/cloud-library/export/page/{editor_page_id}",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(
        non_builder_export.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let builder_page_res = client
        .post(format!(
            "{}/api/admin/content-types/page/entries/composite",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "expected_schema_token": page_st,
            "title": "Landing Builder Page",
            "slug": "landing-builder-page",
            "publication_status": "draft",
            "values": { "body": "Initial" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(builder_page_res.status(), StatusCode::CREATED);
    let page_json: Value = builder_page_res.json().await.unwrap();
    let page_id = page_json["entry"]["id"].as_i64().unwrap();
    let page_ver = page_json["entry"]["version"].as_i64().unwrap();

    let page_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "psec-1",
            "block_id": "core/section",
            "children": [{
                "id": "prow-1",
                "block_id": "core/row",
                "children": [{
                    "id": "pcol-1",
                    "block_id": "core/column",
                    "children": [
                        { "id": "pimg-1", "block_id": "core/image", "props": { "image": png_id, "alt": "Page hero" } },
                        { "id": "plist-1", "block_id": "core/list", "props": { "type_key": "post", "page_size": 3 } }
                    ]
                }]
            }]
        }]
    });
    let page_save = client
        .put(format!(
            "{}/api/admin/entries/page/{page_id}/builder",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, format!("\"v{page_ver}\""))
        .json(&page_doc)
        .send()
        .await
        .unwrap();
    assert_eq!(page_save.status(), StatusCode::OK);

    let export_page = client
        .get(format!(
            "{}/api/admin/cloud-library/export/page/{page_id}?category=landing",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(export_page.status(), StatusCode::OK);
    let page_zip_entries = read_zip_entries(&export_page.bytes().await.unwrap());
    assert_eq!(page_zip_entries[0].0, "items/landing-builder-page.json");
    assert_eq!(page_zip_entries[1].0, "assets/landing-builder-page-1.png");
    let page_pkg_raw: CloudTemplatePackageRawV1 =
        serde_json::from_slice(&page_zip_entries[0].1).unwrap();
    let page_pkg = parse_template_package(page_pkg_raw, env!("CARGO_PKG_VERSION")).unwrap();
    assert_eq!(page_pkg.kind, CloudTemplateKind::Page);
    assert_eq!(
        page_pkg.document.blocks[0].children[0].children[0].children[0]
            .props
            .get("image")
            .unwrap(),
        &json!("$media:asset_1")
    );

    // 3. Non-portable block (core/pattern-ref) fails with 422; missing entry returns 404.
    let bad_page_res = client
        .post(format!(
            "{}/api/admin/content-types/page/entries/composite",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "expected_schema_token": page_st,
            "title": "Ref Page",
            "slug": "ref-page",
            "publication_status": "draft",
            "values": { "body": "Initial" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_page_res.status(), StatusCode::CREATED);
    let bad_page_json: Value = bad_page_res.json().await.unwrap();
    let bad_page_id = bad_page_json["entry"]["id"].as_i64().unwrap();
    let bad_page_ver = bad_page_json["entry"]["version"].as_i64().unwrap();
    let bad_save = client
        .put(format!(
            "{}/api/admin/entries/page/{bad_page_id}/builder",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, format!("\"v{bad_page_ver}\""))
        .json(&json!({
            "schema_version": 1,
            "blocks": [{
                "id": "rsec-1",
                "block_id": "core/section",
                "children": [{
                    "id": "rrow-1",
                    "block_id": "core/row",
                    "children": [{
                        "id": "rcol-1",
                        "block_id": "core/column",
                        "children": [{
                            "id": "rpat-1",
                            "block_id": "core/pattern-ref",
                            "props": { "pattern_id": pat_id.to_string() }
                        }]
                    }]
                }]
            }]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_save.status(), StatusCode::OK);

    let bad_export = client
        .get(format!(
            "{}/api/admin/cloud-library/export/page/{bad_page_id}",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(bad_export.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let missing_export = client
        .get(format!(
            "{}/api/admin/cloud-library/export/pattern/999999",
            site.base
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(missing_export.status(), StatusCode::NOT_FOUND);

    // 4. Editor gets 403 and anonymous gets 401.
    for target in [
        format!(
            "{}/api/admin/cloud-library/export/pattern/{pat_id}",
            site.base
        ),
        format!(
            "{}/api/admin/cloud-library/export/page/{page_id}",
            site.base
        ),
    ] {
        let ed_res = client
            .get(&target)
            .header(header::COOKIE, &editor_cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(ed_res.status(), StatusCode::FORBIDDEN);

        let anon_res = client.get(&target).send().await.unwrap();
        assert_eq!(anon_res.status(), StatusCode::UNAUTHORIZED);
    }

    // 5. write_to_directory passes build-cloud-library.py contract, and CLI export writes valid ZIP.
    let ro_db = open_read_only(&site.root.join("database").join("opendash.sqlite"))
        .await
        .unwrap();
    let media_store = MediaStore::new(site.root.join("uploads"));
    let bundle = export_cloud_package_bundle(
        &ro_db,
        &media_store,
        CloudExportSourceKind::Pattern,
        "hero-export",
        CloudExportMetaOverrides {
            category: Some("hero".to_owned()),
            collection: Some("starter".to_owned()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let export_dir = site.root.join("exported-cloud-dir");
    bundle.write_to_directory(&export_dir).unwrap();
    assert!(export_dir.join("items").join("hero-export.json").is_file());
    assert!(
        export_dir
            .join("assets")
            .join("hero-export-1.webp")
            .is_file()
    );
    assert!(
        export_dir
            .join("assets")
            .join("hero-export-2.png")
            .is_file()
    );

    let build_script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/build-cloud-library.py");
    if build_script.is_file() {
        let py = Command::new(if cfg!(windows) { "python" } else { "python3" })
            .arg(&build_script)
            .arg("--source-dir")
            .arg(&export_dir)
            .arg("--check")
            .output()
            .unwrap();
        assert!(
            py.status.success(),
            "build-cloud-library.py failed: stdout={} stderr={}",
            String::from_utf8_lossy(&py.stdout),
            String::from_utf8_lossy(&py.stderr)
        );
    }

    let cli_zip_path = site.root.join("cli-page-export.zip");
    let cli_out = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args([
            "--site",
            site.root.to_str().unwrap(),
            "cloud-library",
            "export",
            "--source",
            &format!("page:{page_id}"),
            "--out",
            cli_zip_path.to_str().unwrap(),
            "--category",
            "landing",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        cli_out.status.success(),
        "cli failed: stderr={}",
        String::from_utf8_lossy(&cli_out.stderr)
    );
    let cli_summary: Value = serde_json::from_slice(&cli_out.stdout).unwrap();
    assert_eq!(cli_summary["ok"], true);
    assert_eq!(cli_summary["slug"], "landing-builder-page");
    let cli_zip_bytes = fs::read(&cli_zip_path).unwrap();
    let cli_entries = read_zip_entries(&cli_zip_bytes);
    assert_eq!(cli_entries[0].0, "items/landing-builder-page.json");
    assert_eq!(cli_entries[1].0, "assets/landing-builder-page-1.png");
}
