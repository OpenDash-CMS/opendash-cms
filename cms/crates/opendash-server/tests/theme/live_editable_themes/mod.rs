//! Integration tests for Spec A: Root Auto-Discovery, Live-Editable Folder Themes,
//! Complete ADR-0020 Trusted Theme Engine, Admin Theme Code Editor API, Reload CLI,
//! Backup/Restore, and `--dev-theme` asset headers.

mod editor_and_live;
mod recovery_and_dev;

pub(super) use crate::current_packages as current;
use std::{
    fs,
    io::Cursor,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use image::{DynamicImage, ImageFormat};
use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let path = root.join(format!("{prefix}_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) struct ServerHandle {
    child: Child,
    pub(super) url: String,
    log_path: PathBuf,
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

pub(super) fn tiny_png() -> Vec<u8> {
    let img = DynamicImage::new_rgb8(4, 4);
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).unwrap();
    buf.into_inner()
}

pub(super) async fn spawn_server(site_root: &Path, extra_args: &[&str]) -> ServerHandle {
    fs::create_dir_all(site_root).unwrap();
    let port = free_port();
    let url = format!("http://127.0.0.1:{port}");
    let log_path = site_root.join(format!("server_{port}.log"));
    let stderr = fs::File::create(&log_path).unwrap();
    let exe = env!("CARGO_BIN_EXE_opendash");
    let child = Command::new(exe)
        .args(extra_args)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", site_root)
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr))
        .spawn()
        .expect("spawn opendash server");

    let handle = ServerHandle {
        child,
        url: url.clone(),
        log_path,
    };
    let client = Client::new();
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        if let Ok(resp) = client.get(format!("{url}/api/health")).send().await
            && resp.status().is_success()
        {
            return handle;
        }
        if Instant::now() >= deadline {
            let log = fs::read_to_string(&handle.log_path).unwrap_or_default();
            panic!("server failed to become ready on {port}: {log}");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub(super) async fn login(client: &Client, base: &str) -> (String, String) {
    let resp = client
        .post(format!("{base}/auth/login"))
        .header("Origin", base)
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_owned())
        .collect::<Vec<_>>()
        .join("; ");
    let body: Value = resp.json().await.unwrap();
    (cookie, body["csrf_token"].as_str().unwrap().to_owned())
}

pub(super) async fn setup_and_login(client: &Client, base: &str) -> (String, String) {
    let res = client
        .post(format!("{base}/auth/setup"))
        .header("Origin", base)
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    login(client, base).await
}

pub(super) async fn wait_job_terminal(
    client: &Client,
    base: &str,
    cookie: &str,
    job_id: &str,
) -> Value {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let resp = client
            .get(format!("{base}/api/admin/operations/jobs/{job_id}"))
            .header(header::COOKIE, cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let job: Value = resp.json().await.unwrap();
        let state = job["state"].as_str().unwrap_or("");
        if matches!(state, "succeeded" | "failed" | "cancelled" | "interrupted") {
            return job;
        }
        assert!(Instant::now() < deadline, "job {job_id} timed out: {job}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub(super) fn full_doc_html(
    head_extra: &str,
    body_attrs: &str,
    before_main: &str,
    main_extra: &str,
    entry_blocks: bool,
) -> String {
    let blocks = if entry_blocks {
        "<!-- od:core/section {\"id\":\"section-layout-content\",\"props\":{\"tag\":\"section\",\"content_width\":\"full\"},\"meta\":{\"class_name\":\"od-route-section\",\"name\":\"Layout Content\"}} -->\n<!-- od:core/row {\"id\":\"row-layout-content-row\",\"props\":{\"columns\":1,\"gap\":0},\"meta\":{\"class_name\":\"od-template-row\"}} -->\n<!-- od:core/column {\"id\":\"column-layout-content-column\",\"props\":{\"span\":12}} -->\n<!-- od:core/entry-content {\"id\":\"element-entry-content\",\"props\":{\"prose_style\":\"none\"},\"meta\":{\"class_name\":\"od-route-content\"}} /-->\n<!-- /od:core/column -->\n<!-- /od:core/row -->\n<!-- /od:core/section -->\n"
    } else {
        ""
    };
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n{head_extra}\n{{{{ od_head() }}}}\n</head>\n<body{body_attrs}>\n{before_main}<main>{main_extra}<!-- od:layout {{\"key\":\"main\"}} -->\n{blocks}<!-- /od:layout --></main>\n{{{{ od_footer() }}}}\n</body>\n</html>\n"
    )
}

pub(super) fn write_auto_theme(dir: &Path, theme_id: &str, name: &str) {
    for sub in [
        "template-part",
        "page-layouts",
        "partials",
        "patterns",
        "assets",
        "blocks/hero",
        "node_modules/pkg",
    ] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    // Minimal 4-field manifest: relies 100% on root auto-discovery.
    let manifest = json!({
        "manifest_version": 1,
        "theme_id": theme_id,
        "name": name,
        "version": "1.0.0"
    });
    fs::write(dir.join("theme.json"), format!("{manifest}\n")).unwrap();
    fs::write(
        dir.join("index.html"),
        full_doc_html(
            "<link rel=\"stylesheet\" href=\"{{ theme_assets['assets/site.css'] }}\">",
            " style=\"background-image:url('{{ '' }}')\"",
            "{{ od_part('header') }}\n{% include 'partials/badge.html' %}\n",
            "",
            false,
        ),
    )
    .unwrap();
    fs::write(
        dir.join("page-about.html"),
        full_doc_html("", "", "", "<div data-page=\"about\">About</div>", true),
    )
    .unwrap();
    fs::write(
        dir.join("template-part/header.html"),
        "<header data-part=\"hdr\">{{ site.title }}</header>\n",
    )
    .unwrap();
    fs::write(
        dir.join("page-layouts/landing.html"),
        full_doc_html(
            "",
            "",
            "",
            "<div data-layout=\"landing\">Landing</div>",
            true,
        ),
    )
    .unwrap();
    fs::write(
        dir.join("partials/badge.html"),
        "<span data-partial=\"v1\">badge-v1</span>\n",
    )
    .unwrap();
    fs::write(
        dir.join("patterns/hero.json"),
        json!({
            "schema_version": 1,
            "title": "Hero Pattern",
            "category": "hero",
            "blocks": [{
                "id": "p-sec",
                "block_id": "core/section",
                "children": [{
                    "id": "p-row",
                    "block_id": "core/row",
                    "children": [{
                        "id": "p-col",
                        "block_id": "core/column",
                        "children": [{
                            "id": "p-hd",
                            "block_id": "core/heading",
                            "props": { "level": "h2", "text": "Pattern Heading" }
                        }]
                    }]
                }]
            }]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        dir.join("assets/site.css"),
        "html { scroll-behavior: smooth; }\nbody { color: #111; }\n",
    )
    .unwrap();
    fs::write(dir.join("assets/logo.png"), tiny_png()).unwrap();
    fs::write(
        dir.join("blocks/hero/block.json"),
        json!({
            "schema_version": 1,
            "id": format!("{theme_id}/hero"),
            "title": "Hero Block",
            "category": "content",
            "render": "render.html",
            "fields": [{ "key": "heading", "type": "text", "label": "Heading" }]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        dir.join("blocks/hero/render.html"),
        "<section class=\"hero\" data-block=\"v1\"><h3>{{ heading }}</h3></section>\n",
    )
    .unwrap();
    // Ignored dev files must not break validation or enter backups/listing.
    fs::write(dir.join("node_modules/pkg/index.js"), "not valid {{{{").unwrap();
    fs::write(dir.join(".DS_Store"), [0_u8, 1, 2, 255]).unwrap();
}
