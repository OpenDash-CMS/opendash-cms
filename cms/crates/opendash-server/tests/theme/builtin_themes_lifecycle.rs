//! CUJ lifecycle checks for dual embedded built-in themes (`opendash-starter`
//! and `opendash-storefront`).
use crate::current_packages as current;
use std::{
    fs,
    io::Read,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, Response, StatusCode, header};
use serde_json::{Value, json};

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "opendash-builtin-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
    origin: String,
    client: Client,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    async fn get(&self, path: &str, cookie: Option<&str>) -> Response {
        let mut req = self.client.get(format!("{}{path}", self.origin));
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        req.send().await.unwrap()
    }
    async fn get_json(&self, path: &str, cookie: &str) -> Value {
        let resp = self.get(path, Some(cookie)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        resp.json::<Value>().await.unwrap()
    }
}

async fn spawn(site_root: &Path) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", site_root)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let client = Client::new();
    let origin = format!("http://127.0.0.1:{port}");
    for _ in 0..600 {
        if let Ok(Some(exit)) = child.try_wait() {
            let mut log = String::new();
            if let Some(stderr) = &mut child.stderr {
                let _ = stderr.read_to_string(&mut log);
            }
            panic!("server exited early ({exit}): {log}");
        }
        if client
            .get(format!("{origin}/api/health"))
            .send()
            .await
            .is_ok_and(|r| r.status() == StatusCode::OK)
        {
            return Server {
                child,
                origin,
                client,
            };
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    panic!("server did not become healthy at {origin}");
}

async fn setup_and_login(srv: &Server) -> (String, String) {
    let setup = srv
        .client
        .post(format!("{}/auth/setup", srv.origin))
        .json(&json!({"username":"admin","password":"BuiltinTestPassword123!"}))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);
    login(srv).await
}

async fn login(srv: &Server) -> (String, String) {
    let resp = srv
        .client
        .post(format!("{}/auth/login", srv.origin))
        .json(&json!({"username":"admin","password":"BuiltinTestPassword123!"}))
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
    let csrf = resp.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    (cookie, csrf)
}

async fn bearer_token(srv: &Server, cookie: &str, csrf: &str, preset: &str) -> String {
    let resp = srv
        .client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", csrf)
        .json(&json!({"name":"builtin-test","preset":preset,"expires_days":1}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn find_item<'a>(themes: &'a Value, id: &str) -> Option<&'a Value> {
    themes["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["package_id"] == id)
}

fn copy_dir_filtered(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if path.is_dir() {
            copy_dir_filtered(&path, &dst.join(name));
        } else if name != "README.md" && name != ".DS_Store" && !name.ends_with(".mo") {
            fs::copy(&path, dst.join(name)).unwrap();
        }
    }
}

fn replace_text_recursive(val: &mut Value, from: &str, to: &str) -> bool {
    match val {
        Value::String(s) if s.contains(from) => {
            *s = s.replace(from, to);
            true
        }
        Value::Array(items) => items
            .iter_mut()
            .any(|item| replace_text_recursive(item, from, to)),
        Value::Object(map) => map.iter_mut().fold(false, |acc, (_, v)| {
            replace_text_recursive(v, from, to) | acc
        }),
        _ => false,
    }
}

#[tokio::test]
async fn cold_boot_seeding_zero_demo_entries_and_fork_guards() {
    let root = TempDir::new("cold");
    let srv = spawn(&root.0).await;
    let (cookie, csrf) = setup_and_login(&srv).await;
    let dev_tok = bearer_token(&srv, &cookie, &csrf, "theme_developer").await;

    for ct in ["post", "page"] {
        let list = srv
            .get_json(&format!("/api/admin/content-types/{ct}/entries"), &cookie)
            .await;
        assert_eq!(list["items"].as_array().unwrap().len(), 0);
    }

    let themes = srv.get_json("/api/admin/themes", &cookie).await;
    assert_eq!(themes["storage_format"], 2);
    assert_eq!(themes["items"].as_array().unwrap().len(), 2);
    assert_eq!(themes["active"]["theme_id"], "opendash-starter");
    let sel_ver = themes["active"]["selection_version"].as_i64().unwrap();

    let starter = find_item(&themes, "opendash-starter").unwrap();
    assert_eq!(starter["version"], "3.0.0");
    assert_eq!(starter["source_origin"], "builtin");
    assert_eq!(starter["availability"], "ready");

    let storefront = find_item(&themes, "opendash-storefront").unwrap();
    assert_eq!(storefront["version"], "1.1.0");
    assert_eq!(storefront["source_origin"], "builtin");
    assert_eq!(storefront["availability"], "ready");

    let home = srv.get("/", None).await;
    assert_eq!(home.status(), StatusCode::OK);
    let home_html = home.text().await.unwrap();
    assert!(!home_html.contains("prefers-color-scheme") && !home_html.contains("od-theme"));
    assert_eq!(
        srv.get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .status(),
        StatusCode::OK
    );

    let del_v1 = srv
        .client
        .delete(format!("{}/api/v1/themes/opendash-starter", srv.origin))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(del_v1.status(), StatusCode::CONFLICT);

    let starter_gen = starter["install_generation"].as_i64().unwrap();
    let starter_key = starter["id_key"].as_str().unwrap();
    let del_admin = srv
        .client
        .delete(format!(
            "{}/api/admin/themes/package/{starter_key}",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, format!("\"pkg-{starter_gen}\""))
        .header("x-theme-selection-version", sel_ver.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(del_admin.status(), StatusCode::CONFLICT);

    for slug in ["opendash-starter", "opendash-storefront"] {
        let collide = srv
            .client
            .post(format!("{}/api/v1/themes", srv.origin))
            .bearer_auth(&dev_tok)
            .json(&json!({"slug": slug, "name": "Collision"}))
            .send()
            .await
            .unwrap();
        assert_eq!(collide.status(), StatusCode::CONFLICT);
    }

    for (src, dst) in [
        ("opendash-starter", "starter-fork"),
        ("opendash-storefront", "storefront-fork"),
    ] {
        let fork = srv
            .client
            .post(format!("{}/api/v1/themes/{src}/fork", srv.origin))
            .bearer_auth(&dev_tok)
            .json(&json!({"new_slug": dst, "name": format!("Fork {dst}")}))
            .send()
            .await
            .unwrap();
        assert_eq!(fork.status(), StatusCode::CREATED);
    }
    assert_eq!(
        srv.get_json("/api/admin/themes", &cookie).await["items"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[tokio::test]
async fn editor_edits_flip_source_origin_to_folder_and_persist_disk_pkg() {
    let root = TempDir::new("edits");
    let srv = spawn(&root.0).await;
    let (cookie, csrf) = setup_and_login(&srv).await;

    for (id, marker) in [
        ("opendash-starter", "/* custom-starter-css */"),
        ("opendash-storefront", "/* custom-storefront-css */"),
    ] {
        let css_path = root.0.join(format!("themes/{id}/assets/style.css"));
        let mut css = fs::read_to_string(&css_path).unwrap();
        css.push_str(&format!("\n{marker}\n"));
        let put = srv
            .client
            .put(format!(
                "{}/api/admin/themes/{id}/files/assets/style.css",
                srv.origin
            ))
            .header(header::COOKIE, &cookie)
            .header(header::ORIGIN, &srv.origin)
            .header("X-CSRF-Token", &csrf)
            .json(&json!({"content": css}))
            .send()
            .await
            .unwrap();
        assert_eq!(put.status(), StatusCode::OK);
    }

    let edited = srv.get_json("/api/admin/themes", &cookie).await;
    assert_eq!(
        find_item(&edited, "opendash-starter").unwrap()["source_origin"],
        "folder"
    );
    assert_eq!(
        find_item(&edited, "opendash-storefront").unwrap()["source_origin"],
        "folder"
    );

    drop(srv);
    let srv = spawn(&root.0).await;
    let (cookie, _) = login(&srv).await;
    let restarted = srv.get_json("/api/admin/themes", &cookie).await;
    assert_eq!(
        find_item(&restarted, "opendash-starter").unwrap()["source_origin"],
        "folder"
    );
    assert_eq!(
        find_item(&restarted, "opendash-storefront").unwrap()["source_origin"],
        "folder"
    );
    assert!(
        srv.get("/theme/assets/assets/style.css", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("/* custom-starter-css */")
    );
    assert!(
        srv.get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("/* custom-storefront-css */")
    );
}

#[tokio::test]
async fn storefront_explicit_uninstall_stays_removed_and_returns_404() {
    let root = TempDir::new("uninstall");
    let srv = spawn(&root.0).await;
    let (cookie, csrf) = setup_and_login(&srv).await;
    let dev_tok = bearer_token(&srv, &cookie, &csrf, "theme_developer").await;

    assert_eq!(
        srv.get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .status(),
        StatusCode::OK
    );
    let del = srv
        .client
        .delete(format!("{}/api/v1/themes/opendash-storefront", srv.origin))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(del.status(), StatusCode::OK);
    assert!(!root.0.join("themes/opendash-storefront").exists());
    assert_eq!(
        srv.get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );

    drop(srv);
    let srv = spawn(&root.0).await;
    let (cookie, _) = login(&srv).await;
    assert!(!root.0.join("themes/opendash-storefront").exists());
    let themes = srv.get_json("/api/admin/themes", &cookie).await;
    assert!(
        !themes["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["package_id"] == "opendash-storefront" && p["availability"] == "ready")
    );
    assert_eq!(
        srv.get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn orphan_adoption_and_commerce_off_storefront_studio_preview_save() {
    let bad_root = TempDir::new("bad-orphan");
    let bad_sf = bad_root.0.join("themes/opendash-storefront");
    fs::create_dir_all(&bad_sf).unwrap();
    fs::write(bad_sf.join("theme.json"), br#"{"theme_id":"wrong-id"}"#).unwrap();
    let srv_bad = spawn(&bad_root.0).await;
    let (cookie_bad, _) = setup_and_login(&srv_bad).await;
    let themes_bad = srv_bad.get_json("/api/admin/themes", &cookie_bad).await;
    assert_eq!(themes_bad["active"]["theme_id"], "opendash-starter");
    assert!(find_item(&themes_bad, "opendash-storefront").is_none());
    assert_eq!(
        srv_bad
            .get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    drop(srv_bad);

    let root = TempDir::new("good-orphan");
    let sf_src =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/builtin_themes/opendash-storefront");
    let sf_dst = root.0.join("themes/opendash-storefront");
    copy_dir_filtered(&sf_src, &sf_dst);
    let sf_css = sf_dst.join("assets/style.css");
    fs::write(
        &sf_css,
        format!(
            "{}\n/* orphan-storefront-marker */\n",
            fs::read_to_string(&sf_css).unwrap()
        ),
    )
    .unwrap();
    fs::write(
        root.0.join("themes/opendash-starter"),
        b"corrupted-not-a-dir",
    )
    .unwrap();

    let srv = spawn(&root.0).await;
    let (cookie, csrf) = setup_and_login(&srv).await;
    let themes = srv.get_json("/api/admin/themes", &cookie).await;
    assert_eq!(
        find_item(&themes, "opendash-starter").unwrap()["source_origin"],
        "builtin"
    );
    assert_eq!(
        find_item(&themes, "opendash-storefront").unwrap()["source_origin"],
        "folder"
    );
    assert!(
        srv.get("/theme/package/opendash-storefront/assets/style.css", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("/* orphan-storefront-marker */")
    );

    let etag = current::selection_etag(&srv.client, &srv.origin, &cookie).await;
    let act = srv
        .client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, etag)
        .json(&json!({"theme_id": "opendash-storefront"}))
        .send()
        .await
        .unwrap();
    assert_eq!(act.status(), StatusCode::OK);
    assert!(
        srv.get("/", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("OpenDash Store")
    );

    let tpl = current::template_document(&srv.client, &srv.origin, &cookie, "template:index").await;
    let mut edited_doc = tpl["document"].clone();
    assert!(replace_text_recursive(
        &mut edited_doc,
        "OpenDash Store",
        "OpenDash Studio Edited"
    ));

    let preview = srv
        .client
        .post(format!("{}/api/admin/studio/preview", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"target": tpl["target"], "document": edited_doc}))
        .send()
        .await
        .unwrap();
    assert_eq!(preview.status(), StatusCode::OK);
    let preview_json: Value = preview.json().await.unwrap();
    let cand_tok = preview_json["candidate_token"].as_str().unwrap().to_owned();
    assert!(
        preview_json["html"]
            .as_str()
            .unwrap()
            .contains("OpenDash Studio Edited")
    );

    let save = srv
        .client
        .put(format!("{}/api/admin/template-overrides", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "target": tpl["target"], "source_token": tpl["source_token"],
            "region_key": tpl["region_key"], "candidate_token": cand_tok, "document": edited_doc
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(save.status(), StatusCode::CREATED);
    assert!(
        srv.get("/", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("OpenDash Studio Edited")
    );

    let tpl2 =
        current::template_document(&srv.client, &srv.origin, &cookie, "template:index").await;
    let mut bad_doc = tpl2["document"].clone();
    bad_doc["blocks"].as_array_mut().unwrap().push(json!({
        "id": "new-inactive-sec", "block_id": "core/section",
        "children": [{ "id": "new-inactive-row", "block_id": "core/row",
            "children": [{ "id": "new-inactive-col", "block_id": "core/column",
                "children": [{ "id": "new-inactive-pl", "block_id": "core/product-list", "props": { "layout": "grid", "columns": 4 } }]
            }]
        }]
    }));
    let bad_save = srv
        .client
        .put(format!("{}/api/admin/template-overrides", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({
            "target": tpl2["target"], "source_token": tpl2["source_token"],
            "region_key": tpl2["region_key"], "document": bad_doc
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_save.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        bad_save.json::<Value>().await.unwrap()["code"],
        "template_layout_invalid"
    );
}
