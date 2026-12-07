//! Integration tests for opendashcms-theme Theme Format V1 packaging,
//! zero auto-seeding, CPT/taxonomy hydration, theme switch preservation,
//! and strict draft canary isolation.
use crate::current_packages as current;
use std::{
    fs,
    io::{Read, Write},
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
    let raw_root = std::env::temp_dir().join(format!(
        "opendashcms-theme-test-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&raw_root).unwrap();
    let site_root = fs::canonicalize(&raw_root).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env(
            "OPENDASH_DB_PATH",
            site_root.join("database/opendash.sqlite"),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut guard = ServerGuard {
        child,
        site_root,
        origin: format!("http://127.0.0.1:{port}"),
    };
    let client = Client::new();
    for _ in 0..600 {
        if let Ok(Some(status)) = guard.child.try_wait() {
            let mut msg = String::new();
            if let Some(stderr) = &mut guard.child.stderr {
                let _ = stderr.read_to_string(&mut msg);
            }
            panic!("isolated server exited early ({status}): {msg}");
        }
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

struct AdminSession<'a> {
    client: &'a Client,
    origin: &'a str,
    cookie: String,
    csrf: String,
}

impl<'a> AdminSession<'a> {
    async fn bootstrap(client: &'a Client, origin: &'a str) -> Self {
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
        Self {
            client,
            origin,
            cookie,
            csrf,
        }
    }

    async fn get(&self, path: &str) -> Value {
        let resp = self
            .client
            .get(format!("{}{path}", self.origin))
            .header(header::COOKIE, &self.cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "GET {path}");
        resp.json().await.unwrap()
    }

    async fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        etag: Option<&str>,
        body: Option<Value>,
    ) -> reqwest::Response {
        let mut req = self
            .client
            .request(method, format!("{}{path}", self.origin))
            .header(header::COOKIE, &self.cookie)
            .header(header::ORIGIN, self.origin)
            .header("X-CSRF-Token", &self.csrf);
        if let Some(tag) = etag {
            req = req.header(header::IF_MATCH, tag);
        }
        if let Some(payload) = body {
            req = req.json(&payload);
        }
        req.send().await.unwrap()
    }

    async fn json_expect(
        &self,
        method: reqwest::Method,
        path: &str,
        etag: Option<&str>,
        body: Option<Value>,
        expected: StatusCode,
    ) -> Value {
        let resp = self.send(method, path, etag, body).await;
        let status = resp.status();
        let text = resp.text().await.unwrap();
        assert_eq!(status, expected, "{path} unexpected status: {text}");
        if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap()
        }
    }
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
    let admin = AdminSession::bootstrap(&client, &srv.origin).await;

    let zip_bytes = build_theme_zip(&package_dir());
    let inst = client
        .post(format!("{}/api/admin/themes", srv.origin))
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::COOKIE, &admin.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &admin.csrf)
        .body(zip_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(inst.status(), StatusCode::CREATED);
    let pkg: Value = inst.json().await.unwrap();
    assert_eq!(pkg["package_id"], "opendashcms-theme");

    let sel_etag = current::selection_etag(&client, &srv.origin, &admin.cookie).await;
    admin
        .json_expect(
            reqwest::Method::PUT,
            "/api/admin/themes/active",
            Some(&sel_etag),
            Some(json!({"theme_id": "opendashcms-theme"})),
            StatusCode::OK,
        )
        .await;

    // Zero auto-seeded entries or custom terms upon theme activation.
    let docs_before = admin
        .get("/api/admin/content-types/doc/entry-table?limit=50")
        .await;
    assert_eq!(docs_before["status_counts"]["published"], 0);
    assert_eq!(docs_before["status_counts"]["draft"], 0);

    // Ensure English ("en") is the active default locale (fresh DB boots with "vi" & multilingual=false).
    ensure_english_default_locale(&admin).await;

    // Create taxonomy terms + published doc + draft canary + Hub CPTs (cloud_template, theme_package, plugin_package, core_release).
    let sec = admin.json_expect(reqwest::Method::POST, "/api/admin/taxonomy/terms", None, Some(json!({"kind": "doc_section", "name": "Getting Started", "slug": "getting-started", "locale": "en"})), StatusCode::CREATED).await;
    let sec_id = sec["id"].as_i64().unwrap();
    let doc_token = admin.get("/api/admin/content-types/doc/entry-table").await["schema_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let pub_doc = admin.json_expect(reqwest::Method::POST, "/api/admin/content-types/doc/entries/composite", None, Some(json!({"expected_schema_token": doc_token, "locale": "en", "title": "Quickstart Guide", "slug": "quickstart", "publication_status": "draft", "term_ids": [sec_id], "values": {"body": "<h2>Install Binary</h2><p>Launch quickly.</p>", "badge": "START HERE", "doc_type": "tutorial", "reading_time": "4 min read"}})), StatusCode::CREATED).await;
    let pub_doc_id = pub_doc["entry"]["id"].as_i64().unwrap();
    let pub_doc_ver = pub_doc["entry"]["version"].as_i64().unwrap();
    admin
        .json_expect(
            reqwest::Method::POST,
            &format!("/api/admin/content-types/doc/entries/{pub_doc_id}/publication"),
            Some(&format!("\"v{pub_doc_ver}\"")),
            Some(json!({"status": "published"})),
            StatusCode::OK,
        )
        .await;
    admin.json_expect(reqwest::Method::POST, "/api/admin/content-types/doc/entries/composite", None, Some(json!({"expected_schema_token": doc_token, "locale": "en", "title": "Hidden Canary Doc", "slug": "draft-secret-doc", "publication_status": "draft", "values": {"body": "<p>CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN</p>"}})), StatusCode::CREATED).await;

    let theme_cat = admin.json_expect(reqwest::Method::POST, "/api/admin/taxonomy/terms", None, Some(json!({"kind": "theme_category", "name": "Official", "slug": "official", "locale": "en"})), StatusCode::CREATED).await;
    let theme_cat_id = theme_cat["id"].as_i64().unwrap();
    let theme_token = admin
        .get("/api/admin/content-types/theme_package/entry-table")
        .await["schema_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let theme_entry = admin.json_expect(reqwest::Method::POST, "/api/admin/content-types/theme_package/entries/composite", None, Some(json!({"expected_schema_token": theme_token, "locale": "en", "title": "Starter Theme Package", "slug": "demo-theme", "publication_status": "draft", "term_ids": [theme_cat_id], "values": {"body": "<p>Validated Theme Format V1 package</p>", "package_id": "demo-theme", "latest_version": "1.0.0", "security_advisory": false}})), StatusCode::CREATED).await;
    let theme_id = theme_entry["entry"]["id"].as_i64().unwrap();
    let theme_ver = theme_entry["entry"]["version"].as_i64().unwrap();
    admin
        .json_expect(
            reqwest::Method::POST,
            &format!("/api/admin/content-types/theme_package/entries/{theme_id}/publication"),
            Some(&format!("\"v{theme_ver}\"")),
            Some(json!({"status": "published"})),
            StatusCode::OK,
        )
        .await;

    let rel_token = admin
        .get("/api/admin/content-types/core_release/entry-table")
        .await["schema_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let rel_entry = admin
        .json_expect(
            reqwest::Method::POST,
            "/api/admin/content-types/core_release/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": rel_token,
                "locale": "en",
                "title": "OpenDash CMS 0.2.0",
                "slug": "opendash-0-2-0",
                "publication_status": "draft",
                "values": {
                    "body": "<p>Hub CPT Publisher release</p>",
                    "release_version": "0.2.0",
                    "security_advisory": false,
                    "release_url": "https://github.com/thientran2359/opendash-cms/releases/tag/v0.2.0"
                }
            })),
            StatusCode::CREATED,
        )
        .await;
    let rel_id = rel_entry["entry"]["id"].as_i64().unwrap();
    let rel_ver = rel_entry["entry"]["version"].as_i64().unwrap();
    admin
        .json_expect(
            reqwest::Method::POST,
            &format!("/api/admin/content-types/core_release/entries/{rel_id}/publication"),
            Some(&format!("\"v{rel_ver}\"")),
            Some(json!({"status": "published"})),
            StatusCode::OK,
        )
        .await;

    // Public SSR routes work cleanly without seeding homepage reading settings.
    for path in [
        "/",
        "/docs",
        "/docs/quickstart",
        "/docs-section/getting-started",
        "/templates",
        "/theme-catalog",
        "/theme-catalog/demo-theme",
        "/theme-category/official",
        "/plugins",
        "/releases",
        "/releases/opendash-0-2-0",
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
    let etag_starter = current::selection_etag(&client, &srv.origin, &admin.cookie).await;
    admin
        .json_expect(
            reqwest::Method::PUT,
            "/api/admin/themes/active",
            Some(&etag_starter),
            Some(json!({"theme_id": "opendash-starter"})),
            StatusCode::OK,
        )
        .await;
    let etag_back = current::selection_etag(&client, &srv.origin, &admin.cookie).await;
    admin
        .json_expect(
            reqwest::Method::PUT,
            "/api/admin/themes/active",
            Some(&etag_back),
            Some(json!({"theme_id": "opendashcms-theme"})),
            StatusCode::OK,
        )
        .await;
    let preserved = client
        .get(format!("{}/docs/quickstart", srv.origin))
        .send()
        .await
        .unwrap();
    assert_eq!(preserved.status(), StatusCode::OK);
    assert!(preserved.text().await.unwrap().contains("Quickstart Guide"));
}

async fn ensure_english_default_locale(admin: &AdminSession<'_>) {
    let mut locs = admin.get("/api/admin/locales").await;
    let ver = |v: &Value| format!("\"v{}\"", v["version"].as_i64().unwrap());
    if locs["multilingual_enabled"] != json!(true) {
        locs = admin
            .json_expect(
                reqwest::Method::PUT,
                "/api/admin/locales/multilingual",
                Some(&ver(&locs)),
                Some(json!({"enabled": true})),
                StatusCode::OK,
            )
            .await;
    }
    if !locs["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "en")
    {
        admin
            .json_expect(
                reqwest::Method::POST,
                "/api/admin/locales",
                Some(&ver(&locs)),
                Some(json!({"code": "en", "label": "English"})),
                StatusCode::CREATED,
            )
            .await;
        locs = admin.get("/api/admin/locales").await;
    }
    if locs["default_code"] != "en" {
        admin
            .json_expect(
                reqwest::Method::POST,
                "/api/admin/locales/en/set-default",
                Some(&ver(&locs)),
                Some(json!({})),
                StatusCode::OK,
            )
            .await;
        locs = admin.get("/api/admin/locales").await;
    }
    if locs["default_code"] == "en"
        && locs["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "vi")
    {
        admin
            .json_expect(
                reqwest::Method::DELETE,
                "/api/admin/locales/vi",
                Some(&ver(&locs)),
                None,
                StatusCode::OK,
            )
            .await;
        locs = admin.get("/api/admin/locales").await;
    }
    if locs["multilingual_enabled"] == json!(true) {
        admin
            .json_expect(
                reqwest::Method::PUT,
                "/api/admin/locales/multilingual",
                Some(&ver(&locs)),
                Some(json!({"enabled": false})),
                StatusCode::OK,
            )
            .await;
    }
}
