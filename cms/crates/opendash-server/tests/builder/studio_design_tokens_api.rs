use crate::current_packages as current;
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct Site {
    child: Child,
    root: PathBuf,
    base: String,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

async fn start() -> Site {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!(
            "opendash-design-tokens-api-{}-{port}-{seq}-{nanos}",
            std::process::id()
        ));
    fs::create_dir_all(&root).unwrap();
    let stderr = fs::File::create(root.join("server.log")).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr))
        .spawn()
        .unwrap();
    let base = format!("http://127.0.0.1:{port}");
    let http = Client::new();
    for _ in 0..400 {
        if http
            .get(format!("{base}/api/health"))
            .send()
            .await
            .is_ok_and(|res| res.status() == StatusCode::OK)
        {
            return Site { child, root, base };
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let log = fs::read_to_string(root.join("server.log")).unwrap_or_default();
    panic!("design tokens test server not ready at {base}; log: {log}");
}

async fn login(http: &Client, site: &Site, username: &str, password: &str) -> (String, String) {
    let res = http
        .post(format!("{}/auth/login", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "username": username, "password": password }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cookie = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_owned())
        .collect::<Vec<_>>()
        .join("; ");
    let body: Value = res.json().await.unwrap();
    (cookie, body["csrf_token"].as_str().unwrap().to_owned())
}

fn build_tokens_theme_zip(theme_id: &str, primary_hex: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zip = ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let manifest = json!({
            "manifest_version": 1,
            "theme_id": theme_id,
            "name": theme_id,
            "version": "1.0.0",
            "design_tokens": {
                "colors": { "primary": primary_hex, "surface": "#ffffff" }
            },
            "templates": [
                { "kind": "index", "file": "index.html" },
                { "kind": "page", "file": "page.html" }
            ],
            "parts": {
                "header": "header.html",
                "footer": "footer.html"
            }
        });
        zip.start_file("theme.json", opts).unwrap();
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        zip.start_file("header.html", opts).unwrap();
        zip.write_all(b"<header data-theme-header=\"1\">{{ site.title }}</header>")
            .unwrap();
        zip.start_file("footer.html", opts).unwrap();
        zip.write_all(b"<footer data-theme-footer=\"1\">{{ site.tagline }}</footer>")
            .unwrap();
        zip.start_file("index.html", opts).unwrap();
        zip.write_all(
            b"<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{ od_head() }}</head><body>{{ od_part(\"header\") }}<main>{{ od_content() }}</main>{{ od_part(\"footer\") }}{{ od_footer() }}</body></html>",
        )
        .unwrap();
        zip.start_file("page.html", opts).unwrap();
        zip.write_all(
            b"<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{ od_head() }}</head><body>{{ od_part(\"header\") }}<main>{{ od_content() }}</main>{{ od_part(\"footer\") }}{{ od_footer() }}</body></html>",
        )
        .unwrap();
        zip.finish().unwrap();
    }
    current::current_theme_fixture_zip(buf)
}

async fn install_and_activate(http: &Client, site: &Site, cookie: &str, csrf: &str, zip: Vec<u8>) {
    let created = http
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(zip)
        .send()
        .await
        .unwrap();
    let status = created.status();
    let text = created.text().await.unwrap();
    assert_eq!(status, StatusCode::CREATED, "install theme failed: {text}");
    let created_json: Value = serde_json::from_str(&text).unwrap();
    let body = current::normalize(created_json);
    let theme_id = current::theme_id(body["revision_id"].as_str().unwrap());
    let etag = current::selection_etag(http, &site.base, cookie).await;
    let act = http
        .put(format!("{}/api/admin/themes/active", site.base))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", csrf)
        .header(header::IF_MATCH, etag)
        .json(&json!({ "theme_id": theme_id }))
        .send()
        .await
        .unwrap();
    assert_eq!(act.status(), StatusCode::OK);
}

#[tokio::test]
async fn design_tokens_api_preview_cas_and_theme_isolation() {
    let site = start().await;
    let http = Client::new();
    let setup = http
        .post(format!("{}/auth/setup", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);
    let (cookie, csrf) = login(&http, &site, "admin", "AdminPassword123!").await;

    install_and_activate(
        &http,
        &site,
        &cookie,
        &csrf,
        build_tokens_theme_zip("theme-dt-a", "#112233"),
    )
    .await;

    let snap_res = http
        .get(format!("{}/api/admin/settings/design-tokens", site.base))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(snap_res.status(), StatusCode::OK);
    let etag = snap_res
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let snap: Value = snap_res.json().await.unwrap();
    assert_eq!(snap["theme_id"], "theme-dt-a");
    assert_eq!(snap["base_tokens"]["colors"]["primary"], "#112233");

    let stale = http
        .put(format!("{}/api/admin/settings/design-tokens", site.base))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, "\"v999999\"")
        .json(&json!({ "tokens": { "colors": { "primary": "#AB1234" } } }))
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);

    let prev = http
        .post(format!("{}/api/admin/studio/preview", site.base))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "target": { "kind": "index" },
            "transient": { "design_tokens": { "colors": { "primary": "#AB1234" } } }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(prev.status(), StatusCode::OK);
    let prev_body: Value = prev.json().await.unwrap();
    let html = prev_body["html"].as_str().unwrap();
    assert!(html.contains("--od-color-primary:#AB1234"), "{html}");

    let still_clean: Value = http
        .get(format!("{}/api/admin/settings/design-tokens", site.base))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(still_clean["override_tokens"]["colors"].is_null());

    let save = http
        .put(format!("{}/api/admin/settings/design-tokens", site.base))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, etag)
        .json(&json!({ "tokens": { "colors": { "primary": "#AB1234" } } }))
        .send()
        .await
        .unwrap();
    assert_eq!(save.status(), StatusCode::OK);

    install_and_activate(
        &http,
        &site,
        &cookie,
        &csrf,
        build_tokens_theme_zip("theme-dt-b", "#445566"),
    )
    .await;
    let b_snap: Value = http
        .get(format!("{}/api/admin/settings/design-tokens", site.base))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(b_snap["theme_id"], "theme-dt-b");
    assert_eq!(b_snap["effective_tokens"]["colors"]["primary"], "#445566");

    let back_etag = current::selection_etag(&http, &site.base, &cookie).await;
    let react = http
        .put(format!("{}/api/admin/themes/active", site.base))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, back_etag)
        .json(&json!({ "theme_id": "theme-dt-a" }))
        .send()
        .await
        .unwrap();
    assert_eq!(react.status(), StatusCode::OK);
    let a_again: Value = http
        .get(format!("{}/api/admin/settings/design-tokens", site.base))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(a_again["override_tokens"]["colors"]["primary"], "#AB1234");
}
