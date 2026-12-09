//! S02: built-in Starter v3 is active on fresh install and self-heals without
//! clobbering a site-owned theme selection or sample/imported content.
use crate::current_packages as current;
use std::{
    fs,
    io::Read,
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

struct Server {
    child: Child,
    origin: String,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

async fn spawn(site_root: &Path) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    assert_ne!(port, 18964, "the pinned live site is never a test target");
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", site_root)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut srv = Server {
        child,
        origin: format!("http://127.0.0.1:{port}"),
    };
    let client = Client::new();
    for _ in 0..600 {
        if let Ok(Some(exit)) = srv.child.try_wait() {
            let mut log = String::new();
            if let Some(stderr) = &mut srv.child.stderr {
                let _ = stderr.read_to_string(&mut log);
            }
            panic!("Starter server exited {exit}: {log}");
        }
        if let Ok(resp) = client
            .get(format!("{}/api/health", srv.origin))
            .send()
            .await
            && resp.status() == StatusCode::OK
        {
            return srv;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    panic!("the native Starter v3 server did not become healthy");
}

async fn login(client: &Client, origin: &str) -> (String, String) {
    let resp = client
        .post(format!("{origin}/auth/login"))
        .json(&json!({"username":"admin","password":"StarterTestPassword123!"}))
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
    let csrf = resp.json::<Value>().await.map(current::normalize).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    (cookie, csrf)
}
async fn get_json(client: &Client, origin: &str, cookie: &str, path: &str) -> Value {
    let resp = client
        .get(format!("{origin}{path}"))
        .header(header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "GET {path}");
    resp.json::<Value>().await.map(current::normalize).unwrap()
}
fn custom_theme_zip() -> Vec<u8> {
    let manifest = br#"{"manifest_version":1,"theme_id":"test-custom-v3","name":"User Custom Theme","version":"1.0.0","templates":[{"kind":"single","file":"single.html"}]}"#;
    let mut bytes = Vec::new();
    {
        let mut writer = ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("theme.json", options).unwrap();
        writer.write_all(manifest).unwrap();
        writer.start_file("single.html", options).unwrap();
        writer
            .write_all(b"<main><article>{{ od_content() }}</article></main>")
            .unwrap();
        writer.finish().unwrap();
    }
    current::current_theme_fixture_zip(bytes)
}

#[tokio::test]
async fn starter_bootstrap_import_repair_and_admin_theme_selection_are_durable() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let local_root = std::env::temp_dir().join(format!(
        "opendash-starter-v3-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&local_root).unwrap();
    let root: PathBuf = fs::canonicalize(&local_root).unwrap(); // macOS /var -> /private/var
    let client = Client::new();
    let srv = spawn(&root).await;
    let init = client
        .post(format!("{}/auth/setup", srv.origin))
        .json(&json!({"username":"admin","password":"StarterTestPassword123!"}))
        .send()
        .await
        .unwrap();
    assert_eq!(init.status(), StatusCode::CREATED);
    let (cookie, csrf) = login(&client, &srv.origin).await;

    let themes = get_json(&client, &srv.origin, &cookie, "/api/admin/themes").await;
    assert_eq!(themes["selection"]["theme_id"], "opendash-starter");
    let initial_version = themes["selection"]["version"].as_i64().unwrap();
    assert!(initial_version >= 1);
    assert_eq!(themes["revisions"].as_array().unwrap().len(), 1);
    assert_eq!(themes["revisions"][0]["version"], "2.0.0");
    // Strict-undefined untrusted template mode must not turn a brand-new site's missing menu
    // assignments or unpublished content into a public HTTP 500.
    let blank_home = client.get(format!("{}/", srv.origin)).send().await.unwrap();
    assert_eq!(blank_home.status(), StatusCode::OK);
    assert!(
        blank_home
            .text()
            .await
            .unwrap()
            .contains("/assets/opendash-tailwind.css")
    );
    let missing_page = client
        .get(format!("{}/starter-no-such-page", srv.origin))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_page.status(), StatusCode::NOT_FOUND);
    let starter_revision = themes["selection"]["revision_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let _starter_digest = themes["revisions"][0]["revision_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    let rev_root = root.join("themes/opendash-starter");
    assert!(!rev_root.join(".complete").exists());
    let manifest: Value =
        serde_json::from_slice(&fs::read(rev_root.join("theme.json")).unwrap()).unwrap();
    assert_eq!(manifest["version"], "2.0.0");
    assert_eq!(manifest["options"].as_array().map_or(0, Vec::len), 0);
    assert_eq!(manifest["templates"].as_array().unwrap().len(), 9);
    assert_eq!(manifest["patterns"].as_array().map_or(0, Vec::len), 0);
    assert_eq!(manifest["parts"].as_object().unwrap().len(), 2);
    assert_eq!(manifest["design_tokens"]["colors"]["primary"], "#1d4ed8");
    assert_eq!(manifest["page_layouts"].as_array().unwrap().len(), 3);
    assert_eq!(manifest["sample"]["pages"].as_array().unwrap().len(), 5);
    assert_eq!(manifest["sample"]["menus"].as_array().unwrap().len(), 2);
    assert_eq!(
        manifest["sample"]["settings"]
            .as_array()
            .map_or(0, Vec::len),
        0
    );
    assert!(!rev_root.join("blocks").exists());
    assert!(!rev_root.join("patterns").exists());
    let stylesheet = client
        .get(format!("{}/assets/opendash-tailwind.css", srv.origin))
        .send()
        .await
        .unwrap();
    assert_eq!(stylesheet.status(), StatusCode::OK);
    assert_eq!(
        stylesheet.headers()[header::CONTENT_TYPE],
        "text/css; charset=utf-8"
    );
    let tw_css = stylesheet.text().await.unwrap();
    for tok in [
        ".od-prose",
        ".od-col-stretch",
        ":only-child",
        "auto-rows-fr",
        "md\\:auto-rows-fr",
        "lg\\:auto-rows-fr",
    ] {
        assert!(tw_css.contains(tok), "missing Tailwind CSS token {tok}");
    }
    assert!(!tw_css.contains(".justify-stretch"));
    let starter_style = fs::read_to_string(rev_root.join("assets/style.css")).unwrap();
    assert!(
        !starter_style.contains(".builder-row") && !starter_style.contains(".builder-column"),
        "opendash-starter style.css must not override .builder-row/.builder-column grid"
    );

    let layouts = get_json(
        &client,
        &srv.origin,
        &cookie,
        "/api/admin/themes/active/layouts",
    )
    .await;
    assert_eq!(layouts["page_layouts"].as_array().unwrap().len(), 3);
    let patterns = get_json(&client, &srv.origin, &cookie, "/api/admin/patterns/library").await;
    assert!(patterns["items"].as_array().unwrap().is_empty());
    let blocks = get_json(&client, &srv.origin, &cookie, "/api/admin/builder/blocks").await;
    let builtin = blocks["items"].as_array().unwrap();
    for id in [
        "core/banner",
        "core/card",
        "core/accordion",
        "core/divider",
        "core/spacer",
        "core/stats",
        "core/testimonial",
        "core/logo-strip",
        "core/feature-list",
        "core/site-brand",
        "core/menu",
    ] {
        assert!(
            builtin
                .iter()
                .any(|block| block["block_id"] == id && block["status"] == "active"),
            "missing active {id}"
        );
    }
    assert!(
        !builtin.iter().any(|block| {
            block["block_id"]
                .as_str()
                .unwrap_or_default()
                .starts_with("opendash-starter/")
        }),
        "starter v2 should not register custom blocks"
    );

    let plan_resp = client
        .post(format!(
            "{}/api/themes/opendash-starter/import/dry-run",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &srv.origin)
        .json(&json!({"groups":["pages","menus","settings"]}))
        .send()
        .await
        .unwrap();
    assert_eq!(plan_resp.status(), StatusCode::OK);
    let plan: Value = plan_resp
        .json::<Value>()
        .await
        .map(current::normalize)
        .unwrap();
    assert_eq!(plan["items"].as_array().unwrap().len(), 7);
    assert!(
        plan["unselected_dependencies"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(plan["revision_id"], starter_revision);
    let outcome = client
        .post(format!(
            "{}/api/themes/opendash-starter/import/execute",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &srv.origin)
        .json(
            &json!({"groups": plan["selected_groups"],"revision_id":plan["revision_id"],
            "plan_digest":plan["plan_digest"],"expected_versions":plan["expected_versions"],
            "acknowledge_public_changes":true,"run_id":"starter-seed-1"}),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(
        outcome.status(),
        StatusCode::OK,
        "sample import: {}",
        outcome.text().await.unwrap_or_default()
    );
    let draft = client
        .get(format!("{}/about", srv.origin))
        .send()
        .await
        .unwrap();
    assert_eq!(
        draft.status(),
        StatusCode::NOT_FOUND,
        "imported sample remains draft"
    );
    let home = client.get(format!("{}/", srv.origin)).send().await.unwrap();
    assert_eq!(home.status(), StatusCode::OK);
    let html = home.text().await.unwrap();
    assert!(html.contains("/assets/opendash-tailwind.css"));
    assert!(!html.contains("/assets/opendash-blocks.js"));

    let mkt_created: Value = client
        .post(format!(
            "{}/api/admin/content-types/page/entries",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &srv.origin)
        .json(&json!({ "title": "Starter Marketing", "slug": "starter-marketing", "values": {} }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .map(current::normalize)
        .unwrap();
    let mkt_id = mkt_created["id"].as_i64().unwrap();
    let mkt_doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "mkt-sec",
            "block_id": "core/section",
            "children": [
                { "id": "mkt-ib", "block_id": "core/card", "props": {}, "children": [{ "id": "mkt-ib-h", "block_id": "core/heading", "props": { "level": "h3", "text": "Tốc độ Rust" } }] },
                { "id": "mkt-tm", "block_id": "core/testimonial", "props": { "quote": "Rất nhanh", "author_name": "An", "rating": 5 } },
                { "id": "mkt-sb", "block_id": "core/stats", "props": { "columns": 3, "items": [{ "value": "100+", "label": "Dự án" }] } },
                { "id": "mkt-ls", "block_id": "core/logo-strip", "props": { "layout": "grid", "columns": 4, "items": [{ "name": "Acme Corp" }] } },
                { "id": "mkt-fl", "block_id": "core/feature-list", "props": { "columns": 2, "items": [{ "title": "An toàn CSP" }] } },
                {
                    "id": "mkt-eq-row",
                    "block_id": "core/row",
                    "props": { "columns": 2, "equal_rows": true },
                    "children": [
                        {
                            "id": "mkt-eq-col",
                            "block_id": "core/column",
                            "props": { "v_align": "stretch" },
                            "children": [
                                { "id": "mkt-eq-card", "block_id": "core/card", "props": {} }
                            ]
                        }
                    ]
                }
            ]
        }]
    });
    let mkt_put = client
        .put(format!(
            "{}/api/admin/entries/page/{mkt_id}/builder",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &srv.origin)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&mkt_doc)
        .send()
        .await
        .unwrap();
    let mkt_put_status = mkt_put.status();
    let mkt_put_body = mkt_put.text().await.unwrap();
    assert_eq!(
        mkt_put_status,
        StatusCode::OK,
        "builder put failed: {mkt_put_body}"
    );
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/content-types/page/entries/{mkt_id}/publication",
                srv.origin
            ))
            .header(header::COOKIE, &cookie)
            .header("X-CSRF-Token", &csrf)
            .header(header::ORIGIN, &srv.origin)
            .header(header::IF_MATCH, "\"v2\"")
            .json(&json!({ "status": "published" }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let mkt_html = client
        .get(format!("{}/starter-marketing", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!mkt_html.contains("/assets/opendash-blocks.js"));
    for tok in [
        "od-block-testimonial",
        "od-star-filled",
        "od-block-stats",
        "od-block-logo-strip",
        "od-block-feature-list",
        "od-row builder-row grid",
        "md:auto-rows-fr",
        "items-stretch",
        "od-col-stretch",
        "od-block-card",
    ] {
        assert!(mkt_html.contains(tok), "missing {tok} in starter page");
    }
    assert!(!mkt_html.contains("justify-stretch"));

    drop(srv);
    // Interrupted or missing marker is repaired using embedded bytes on startup.
    fs::remove_file(rev_root.join("index.html")).unwrap();
    let srv = spawn(&root).await;
    let (cookie, csrf) = login(&client, &srv.origin).await;
    let restored = get_json(&client, &srv.origin, &cookie, "/api/admin/themes").await;
    assert_eq!(restored["selection"]["revision_id"], starter_revision);
    assert_eq!(restored["selection"]["version"], initial_version);
    assert!(
        !rev_root.join("index.html").exists(),
        "fallback must not overwrite a damaged installation"
    );

    let installed = client
        .post(format!("{}/api/admin/themes", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &srv.origin)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(custom_theme_zip())
        .send()
        .await
        .unwrap();
    assert_eq!(installed.status(), StatusCode::CREATED);
    let custom_id = installed
        .json::<Value>()
        .await
        .map(current::normalize)
        .unwrap()["revision_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let active = client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &srv.origin)
        .header(
            header::IF_MATCH,
            current::selection_etag(&client, &srv.origin, &cookie).await,
        )
        .json(&json!({"theme_id": current::theme_id(&(custom_id))}))
        .send()
        .await
        .unwrap();
    assert_eq!(active.status(), StatusCode::OK);
    drop(srv);
    // Missing entire Starter revision must be reconstructed even though a
    // different revision remains active. No user choice or content is reset.
    fs::remove_dir_all(&rev_root).unwrap();
    let srv = spawn(&root).await;
    let (cookie, _) = login(&client, &srv.origin).await;
    let chosen = get_json(&client, &srv.origin, &cookie, "/api/admin/themes").await;
    assert_eq!(chosen["selection"]["revision_id"], custom_id);
    assert_eq!(chosen["selection"]["theme_id"], "test-custom-v3");
    assert_eq!(chosen["selection"]["version"], initial_version + 1);
    assert!(
        !rev_root.exists(),
        "embedded fallback does not overwrite a missing folder"
    );
    drop(srv);
    fs::remove_dir_all(&root).unwrap();
}
