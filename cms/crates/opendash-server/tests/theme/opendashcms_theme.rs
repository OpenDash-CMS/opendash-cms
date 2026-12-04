//! Integration tests for opendashcms-theme Theme Format V1 packaging,
//! zero auto-seeding, CPT/taxonomy hydration, theme switch preservation,
//! and strict draft canary isolation.
use crate::current_packages as current;
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn package_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/themes/opendashcms-theme")
}

fn build_theme_zip(root: &Path) -> Vec<u8> {
    fn add_dir(base: &Path, dir: &Path, archive: &mut ZipWriter<std::io::Cursor<&mut Vec<u8>>>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for path in entries {
            let name = path.file_name().unwrap().to_str().unwrap();
            if name == "README.md" || name == ".DS_Store" {
                continue;
            }
            if path.is_dir() {
                add_dir(base, &path, archive);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/");
                archive.start_file(rel, opts).unwrap();
                archive.write_all(&fs::read(&path).unwrap()).unwrap();
            }
        }
    }
    let mut bytes = Vec::new();
    {
        let mut archive = ZipWriter::new(std::io::Cursor::new(&mut bytes));
        add_dir(root, root, &mut archive);
        archive.finish().unwrap();
    }
    bytes
}

struct ServerGuard {
    child: Child,
    site_root: PathBuf,
    origin: String,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.site_root);
    }
}

async fn spawn_isolated() -> ServerGuard {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    assert_ne!(port, 18766, "live-main port must never be targeted");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let site_root = std::env::temp_dir().join(format!(
        "opendashcms-theme-test-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&site_root).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", &site_root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let guard = ServerGuard {
        child,
        site_root,
        origin: format!("http://127.0.0.1:{port}"),
    };
    let client = Client::new();
    for _ in 0..600 {
        if let Ok(resp) = client
            .get(format!("{}/api/health", guard.origin))
            .send()
            .await
            && resp.status() == StatusCode::OK
        {
            return guard;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    panic!("isolated server did not become healthy");
}

async fn login_admin(client: &Client, origin: &str) -> (String, String) {
    let password = "ThemeTestPassword123!";
    let setup = client
        .post(format!("{origin}/auth/setup"))
        .json(&json!({"username": "admin", "password": password}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);
    let resp = client
        .post(format!("{origin}/auth/login"))
        .json(&json!({"username": "admin", "password": password}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = resp.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let body: Value = resp.json().await.unwrap();
    let csrf = body["csrf_token"].as_str().unwrap().to_owned();
    (cookie, csrf)
}

async fn admin_get(client: &Client, origin: &str, cookie: &str, path: &str) -> Value {
    let resp = client
        .get(format!("{origin}{path}"))
        .header(header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "GET {path}");
    resp.json().await.unwrap()
}

#[test]
fn opendashcms_theme_validates_folder_and_zip_without_seed_side_effects() {
    let dir = package_dir();
    let check = |target: &Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_opendash"))
            .arg("--check-theme")
            .arg(target)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "theme check failed for {}: {}",
            target.display(),
            String::from_utf8_lossy(&out.stdout)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };

    let dir_report = check(&dir);
    assert_eq!(dir_report["ok"], true);

    let zip_path = std::env::temp_dir().join(format!(
        "opendashcms-theme-parity-{}.zip",
        std::process::id()
    ));
    fs::write(&zip_path, build_theme_zip(&dir)).unwrap();
    let zip_report = check(&zip_path);
    fs::remove_file(&zip_path).unwrap();
    assert_eq!(dir_report, zip_report);

    let manifest: Value =
        serde_json::from_slice(&fs::read(dir.join("theme.json")).unwrap()).unwrap();
    assert_eq!(manifest["theme_id"], "opendashcms-theme");
    assert!(manifest.get("functions").is_none());
    assert!(manifest.get("sample").is_none());
}

#[tokio::test]
async fn opendashcms_theme_install_activate_preserve_and_draft_isolation() {
    let srv = spawn_isolated().await;
    let client = Client::new();
    let (cookie, csrf) = login_admin(&client, &srv.origin).await;

    let zip_bytes = build_theme_zip(&package_dir());
    let inst = client
        .post(format!("{}/api/admin/themes", srv.origin))
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .body(zip_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(inst.status(), StatusCode::CREATED);
    let pkg: Value = inst.json().await.unwrap();
    assert_eq!(pkg["package_id"], "opendashcms-theme");

    let sel_etag = current::selection_etag(&client, &srv.origin, &cookie).await;
    let act = client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, sel_etag)
        .json(&json!({"theme_id": "opendashcms-theme"}))
        .send()
        .await
        .unwrap();
    assert_eq!(act.status(), StatusCode::OK);

    // Zero auto-seeded entries or custom terms upon theme activation.
    let docs_before = admin_get(
        &client,
        &srv.origin,
        &cookie,
        "/api/admin/content-types/doc/entry-table?limit=50",
    )
    .await;
    assert_eq!(docs_before["status_counts"]["published"], 0);
    assert_eq!(docs_before["status_counts"]["draft"], 0);

    // Create taxonomy terms + published doc + draft canary + showcase item.
    let sec: Value = client
        .post(format!("{}/api/admin/taxonomy/terms", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"kind": "doc_section", "name": "Getting Started", "slug": "getting-started", "locale": "en"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sec_id = sec["id"].as_i64().unwrap();

    let doc_token = admin_get(
        &client,
        &srv.origin,
        &cookie,
        "/api/admin/content-types/doc/entry-table",
    )
    .await["schema_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let pub_doc: Value = client
        .post(format!(
            "{}/api/admin/content-types/doc/entries/composite",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "expected_schema_token": doc_token,
            "locale": "en",
            "title": "Quickstart Guide",
            "slug": "quickstart",
            "publication_status": "draft",
            "term_ids": [sec_id],
            "values": {
                "body": "<h2>Install Binary</h2><p>Launch quickly.</p>",
                "badge": "START HERE",
                "doc_type": "tutorial",
                "reading_time": "4 min read"
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pub_doc_id = pub_doc["entry"]["id"].as_i64().unwrap();
    let pub_doc_ver = pub_doc["entry"]["version"].as_i64().unwrap();

    let pub_resp = client
        .post(format!(
            "{}/api/admin/content-types/doc/entries/{pub_doc_id}/publication",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, format!("\"v{pub_doc_ver}\""))
        .json(&json!({"status": "published"}))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_resp.status(), StatusCode::OK);

    let draft_resp = client
        .post(format!(
            "{}/api/admin/content-types/doc/entries/composite",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "expected_schema_token": doc_token,
            "locale": "en",
            "title": "Hidden Canary Doc",
            "slug": "draft-secret-doc",
            "publication_status": "draft",
            "values": {
                "body": "<p>CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN</p>"
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(draft_resp.status(), StatusCode::CREATED);

    let show_cat: Value = client
        .post(format!("{}/api/admin/taxonomy/terms", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"kind": "showcase_category", "name": "Themes", "slug": "themes", "locale": "en"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let show_cat_id = show_cat["id"].as_i64().unwrap();

    let show_token = admin_get(
        &client,
        &srv.origin,
        &cookie,
        "/api/admin/content-types/showcase_item/entry-table",
    )
    .await["schema_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let show_entry: Value = client
        .post(format!(
            "{}/api/admin/content-types/showcase_item/entries/composite",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "expected_schema_token": show_token,
            "locale": "en",
            "title": "Starter Theme Package",
            "slug": "demo-pkg",
            "publication_status": "draft",
            "term_ids": [show_cat_id],
            "values": {
                "body": "<p>Validated package</p>",
                "package_kind": "theme",
                "runtime_badge": "THEME FORMAT V1"
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let show_id = show_entry["entry"]["id"].as_i64().unwrap();
    let show_ver = show_entry["entry"]["version"].as_i64().unwrap();
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/content-types/showcase_item/entries/{show_id}/publication",
                srv.origin
            ))
            .header(header::COOKIE, &cookie)
            .header(header::ORIGIN, &srv.origin)
            .header("X-CSRF-Token", &csrf)
            .header(header::IF_MATCH, format!("\"v{show_ver}\""))
            .json(&json!({"status": "published"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // Public SSR routes work cleanly without seeding homepage reading settings.
    for path in [
        "/",
        "/docs",
        "/docs/quickstart",
        "/docs-section/getting-started",
        "/showcase",
        "/showcase/demo-pkg",
        "/showcase-type/themes",
    ] {
        let page = client
            .get(format!("{}{path}", srv.origin))
            .send()
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK, "public route {path}");
        let html = page.text().await.unwrap();
        assert!(!html.contains("CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN"));
    }

    // Draft isolation & 404 verification.
    for hidden in ["/docs/draft-secret-doc", "/unknown-url-404-check"] {
        let resp = client
            .get(format!("{}{hidden}", srv.origin))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "route {hidden}");
    }
    let search: Value = client
        .get(format!(
            "{}/api/public/search?s=CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN&limit=10",
            srv.origin
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(search["items"].as_array().unwrap().len(), 0);

    // Switch A -> B -> A and verify content + declarations survive cleanly.
    let etag_starter = current::selection_etag(&client, &srv.origin, &cookie).await;
    assert_eq!(
        client
            .put(format!("{}/api/admin/themes/active", srv.origin))
            .header(header::COOKIE, &cookie)
            .header(header::ORIGIN, &srv.origin)
            .header("X-CSRF-Token", &csrf)
            .header(header::IF_MATCH, etag_starter)
            .json(&json!({"theme_id": "opendash-starter"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let etag_back = current::selection_etag(&client, &srv.origin, &cookie).await;
    assert_eq!(
        client
            .put(format!("{}/api/admin/themes/active", srv.origin))
            .header(header::COOKIE, &cookie)
            .header(header::ORIGIN, &srv.origin)
            .header("X-CSRF-Token", &csrf)
            .header(header::IF_MATCH, etag_back)
            .json(&json!({"theme_id": "opendashcms-theme"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let preserved = client
        .get(format!("{}/docs/quickstart", srv.origin))
        .send()
        .await
        .unwrap();
    assert_eq!(preserved.status(), StatusCode::OK);
    assert!(preserved.text().await.unwrap().contains("Quickstart Guide"));
}
