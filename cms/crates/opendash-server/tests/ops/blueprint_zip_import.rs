use std::{
    fs,
    io::{Cursor, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use zip::{ZipWriter, write::SimpleFileOptions};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct ServerGuard {
    child: Child,
    root: PathBuf,
    origin: String,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn valid_png_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([24, 144, 128, 255]));
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png)
        .unwrap();
    buf
}

fn build_zip(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        for (name, data, mode) in entries {
            let mut opts = SimpleFileOptions::default();
            if let Some(m) = mode {
                opts = opts.unix_permissions(*m);
            }
            writer.start_file(*name, opts).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

fn write_folder_theme(root: &Path, slug: &str) {
    let theme_dir = root.join("themes").join(slug);
    fs::create_dir_all(&theme_dir).unwrap();
    fs::write(
        theme_dir.join("theme.json"),
        serde_json::to_string_pretty(&json!({
            "manifest_version": 1,
            "theme_id": slug,
            "name": slug,
            "version": "1.0.0",
            "design_tokens": { "colors": { "primary": "#111111" } },
            "templates": [
                { "kind": "index", "file": "index.html" },
                { "kind": "page", "file": "page.html" },
                { "kind": "single", "file": "single.html" }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        theme_dir.join("index.html"),
        crate::current_packages::full_template_fixture(
            "<main>{{ od_content() }}</main>",
            false,
            false,
        ),
    )
    .unwrap();
    fs::write(
        theme_dir.join("page.html"),
        crate::current_packages::full_template_fixture(
            "<main>{{ od_content() }}</main>",
            true,
            false,
        ),
    )
    .unwrap();
    fs::write(
        theme_dir.join("single.html"),
        crate::current_packages::full_template_fixture(
            "<main>{{ od_content() }}</main>",
            true,
            false,
        ),
    )
    .unwrap();
}

async fn start_server() -> ServerGuard {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root = std::env::temp_dir().join(format!(
        "opendash-bpzip-ops-{}-{port}-{seq}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&raw_root).unwrap();
    let root = fs::canonicalize(&raw_root).unwrap();
    let origin = format!("http://127.0.0.1:{port}");
    write_folder_theme(&root, "bp-theme");

    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let client = Client::new();
    for _ in 0..400 {
        if let Ok(resp) = client.get(format!("{origin}/api/health")).send().await
            && resp.status().is_success()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    ServerGuard {
        child,
        root,
        origin,
    }
}

async fn setup_admin(client: &Client, origin: &str) -> (String, String) {
    let setup = client
        .post(format!("{origin}/auth/setup"))
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);

    let login = client
        .post(format!("{origin}/auth/login"))
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let cookie = login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    (cookie, csrf)
}

fn count_files(dir: &Path) -> usize {
    if !dir.exists() {
        return 0;
    }
    let mut total = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            total += count_files(&path);
        } else {
            total += 1;
        }
    }
    total
}

fn staging_entries_count(root: &Path) -> usize {
    let staging = root.join("runtime").join("staging");
    if !staging.exists() {
        return 0;
    }
    fs::read_dir(staging).unwrap().count()
}

#[tokio::test]
async fn blueprint_zip_security_gates_unwrapping_and_staging_cleanup() {
    let srv = start_server().await;
    let client = Client::new();
    let (cookie, csrf) = setup_admin(&client, &srv.origin).await;
    let png = valid_png_bytes();

    let valid_bp = serde_json::to_vec(&json!({
        "blueprint_version": 1,
        "site": { "title": "Zip Demo", "content_language": "en" },
        "theme": { "activate": "folder:bp-theme" },
        "media": [{ "key": "hero", "file": "seed-media/hero.png", "title": "Hero", "alt": "Hero" }],
        "entries": [{
            "content_type": "page",
            "slug": "home",
            "title": "Zip Home",
            "status": "published",
            "builder_blocks": [{
                "id": "b-sec",
                "block_id": "core/section",
                "children": [{
                    "id": "b-row",
                    "block_id": "core/row",
                    "children": [{
                        "id": "b-col",
                        "block_id": "core/column",
                        "children": [{
                            "id": "b-img",
                            "block_id": "core/image",
                            "props": { "image": "$media:hero", "alt": "Hero" }
                        }]
                    }]
                }]
            }]
        }, { "content_type": "page", "slug": "news", "title": "News" }],
        "reading": { "home_page_slug": "home", "posts_page_slug": "news" }
    }))
    .unwrap();

    let happy_zip = build_zip(&[
        ("aura-demo/blueprint.json", &valid_bp, None),
        ("aura-demo/seed-media/hero.png", &png, None),
        ("__MACOSX/._blueprint.json", b"appledouble", None),
        ("aura-demo/.DS_Store", b"dsstore", None),
    ]);

    // 1. Auth & CSRF & Content-Type gates
    let unauth = client
        .post(format!("{}/api/admin/blueprint/apply-zip", srv.origin))
        .header(header::CONTENT_TYPE, "application/zip")
        .body(happy_zip.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let no_csrf = client
        .post(format!("{}/api/admin/blueprint/apply-zip", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(happy_zip.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    let bad_ct = client
        .post(format!("{}/api/admin/blueprint/apply-zip", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(happy_zip.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(bad_ct.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // 2. Archive security & structure rejections (400)
    let symlink_zip = build_zip(&[
        ("blueprint.json", &valid_bp, None),
        ("link", b"/etc/passwd", Some(0o120777)),
    ]);
    let traversal_zip = build_zip(&[
        ("blueprint.json", &valid_bp, None),
        ("../escape.png", &png, None),
    ]);
    let dotfile_zip = build_zip(&[
        ("blueprint.json", &valid_bp, None),
        ("seed-media/.secret.png", &png, None),
    ]);
    let svg_zip = build_zip(&[
        ("blueprint.json", &valid_bp, None),
        ("seed-media/logo.svg", b"<svg/>", None),
    ]);
    let multi_root_zip = build_zip(&[
        ("root-a/blueprint.json", &valid_bp, None),
        ("root-b/seed-media/hero.png", &png, None),
    ]);
    let missing_bp_zip = build_zip(&[("seed-media/hero.png", &png, None)]);

    for bad_zip in [
        symlink_zip,
        traversal_zip,
        dotfile_zip,
        svg_zip,
        multi_root_zip,
        missing_bp_zip,
    ] {
        let resp = client
            .post(format!("{}/api/admin/blueprint/apply-zip", srv.origin))
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf)
            .header(header::CONTENT_TYPE, "application/zip")
            .body(bad_zip)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    // 3. Dry-run succeeds with single-root unwrapping & __MACOSX ignored, leaves uploads & staging empty
    let dry = client
        .post(format!(
            "{}/api/admin/blueprint/apply-zip?dry_run=true&mode=create_only",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(happy_zip.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(dry.status(), StatusCode::OK);
    let dry_body: Value = dry.json().await.unwrap();
    assert_eq!(dry_body["dry_run"], true);
    assert_eq!(dry_body["counts"]["media"], 1);
    assert_eq!(count_files(&srv.root.join("uploads")), 0);
    assert_eq!(staging_entries_count(&srv.root), 0);

    // 4. Real apply persists media, renders on /, and cleans staging
    let apply = client
        .post(format!(
            "{}/api/admin/blueprint/apply-zip?dry_run=false&mode=create_only",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(happy_zip.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(apply.status(), StatusCode::OK);
    let apply_body: Value = apply.json().await.unwrap();
    assert_eq!(apply_body["counts"]["media"], 1);
    assert_eq!(apply_body["counts"]["entries"], 2);
    let reading: Value = client
        .get(format!("{}/api/admin/settings/reading", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reading["posts_page_status"], "published");
    assert_ne!(reading["homepage_page_id"], reading["posts_page_id"]);
    let uploads_after_apply = count_files(&srv.root.join("uploads"));
    assert!(uploads_after_apply >= 1);
    assert_eq!(staging_entries_count(&srv.root), 0);

    let home_html = client
        .get(format!("{}/", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        home_html.contains("/uploads/") || home_html.contains("/media/"),
        "home_html missing media URL: {home_html}"
    );

    // 5. Repeat create_only -> 409 conflict without leaking media
    let dup = client
        .post(format!(
            "{}/api/admin/blueprint/apply-zip?dry_run=false&mode=create_only",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(happy_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(dup.status(), StatusCode::CONFLICT);
    assert_eq!(count_files(&srv.root.join("uploads")), uploads_after_apply);
    assert_eq!(staging_entries_count(&srv.root), 0);
}

#[tokio::test]
async fn blueprint_zip_mid_loop_media_failure_and_create_only_rollback_do_not_leak() {
    let srv = start_server().await;
    let client = Client::new();
    let (cookie, csrf) = setup_admin(&client, &srv.origin).await;
    let png = valid_png_bytes();

    // Install & activate a Format-2 managed ZIP theme first.
    let v2_theme_manifest = serde_json::to_vec(&json!({
        "manifest_version": 1,
        "theme_id": "bp-zip-theme",
        "name": "BP Zip V2",
        "version": "2.0.0",
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" }
        ]
    }))
    .unwrap();
    let tpl = crate::current_packages::full_template_fixture(
        "<main>{{ od_content() }}</main>",
        true,
        false,
    );
    let idx = crate::current_packages::full_template_fixture(
        "<main>{{ od_content() }}</main>",
        false,
        false,
    );
    let theme_zip = build_zip(&[
        ("theme.json", &v2_theme_manifest, None),
        ("index.html", idx.as_bytes(), None),
        ("page.html", tpl.as_bytes(), None),
        ("single.html", tpl.as_bytes(), None),
    ]);
    let install = client
        .post(format!("{}/api/admin/themes", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(theme_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(install.status(), StatusCode::CREATED);
    let installed_pkg = install.json::<Value>().await.unwrap()["package_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(installed_pkg, "bp-zip-theme");

    let etag = crate::current_packages::selection_etag(&client, &srv.origin, &cookie).await;
    let act = client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header("if-match", &etag)
        .json(&json!({ "theme_id": "bp-zip-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(act.status(), StatusCode::OK);

    // Seed an existing page so CreateOnly will conflict on slug "existing".
    let bp_seed = serde_json::to_vec(&json!({
        "blueprint_version": 1,
        "entries": [{ "content_type": "page", "slug": "existing", "title": "Existing", "status": "published" }]
    }))
    .unwrap();
    let seed_zip = build_zip(&[("blueprint.json", &bp_seed, None)]);
    let seed_res = client
        .post(format!(
            "{}/api/admin/blueprint/apply-zip?mode=create_only",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(seed_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(seed_res.status(), StatusCode::OK);

    // 1. Mid-loop media failure (good.png followed by corrupt.png) must clean up good.png.
    let bp_bad_media = serde_json::to_vec(&json!({
        "blueprint_version": 1,
        "media": [
            { "key": "good", "file": "seed-media/good.png" },
            { "key": "corrupt", "file": "seed-media/corrupt.png" }
        ],
        "entries": [{ "content_type": "page", "slug": "fresh", "title": "Fresh", "status": "published" }]
    }))
    .unwrap();
    let bad_media_zip = build_zip(&[
        ("blueprint.json", &bp_bad_media, None),
        ("seed-media/good.png", &png, None),
        ("seed-media/corrupt.png", b"not-a-valid-png", None),
    ]);
    let bad_resp = client
        .post(format!("{}/api/admin/blueprint/apply-zip", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(bad_media_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(count_files(&srv.root.join("uploads")), 0);
    assert_eq!(staging_entries_count(&srv.root), 0);

    // 2. CreateOnly conflict with theme switch must preserve active Format-2 selection and leave 0 orphan media.
    let bp_conflict = serde_json::to_vec(&json!({
        "blueprint_version": 1,
        "theme": { "activate": "folder:bp-theme" },
        "media": [{ "key": "img", "file": "seed-media/img.png" }],
        "entries": [{ "content_type": "page", "slug": "existing", "title": "Dup", "status": "published" }]
    }))
    .unwrap();
    let conflict_zip = build_zip(&[
        ("blueprint.json", &bp_conflict, None),
        ("seed-media/img.png", &png, None),
    ]);
    let conflict_resp = client
        .post(format!(
            "{}/api/admin/blueprint/apply-zip?mode=create_only",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(conflict_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(conflict_resp.status(), StatusCode::CONFLICT);
    assert_eq!(count_files(&srv.root.join("uploads")), 0);

    let list_after = client
        .get(format!("{}/api/admin/themes", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(list_after["active"]["theme_id"], "bp-zip-theme");
}
