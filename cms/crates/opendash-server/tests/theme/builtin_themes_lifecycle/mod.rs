//! CUJ lifecycle checks for dual embedded built-in themes (`opendash-starter`
//! and `opendash-storefront`).
pub(super) use crate::current_packages as current;
use std::{
    fs,
    io::Read,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub(super) use reqwest::{Client, Response, StatusCode, header};
pub(super) use serde_json::{Value, json};

mod orphan_and_studio;

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) struct TempDir(pub(super) PathBuf);
impl TempDir {
    pub(super) fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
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

pub(super) struct Server {
    child: Child,
    pub(super) origin: String,
    pub(super) client: Client,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    pub(super) async fn get(&self, path: &str, cookie: Option<&str>) -> Response {
        let mut req = self.client.get(format!("{}{path}", self.origin));
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        req.send().await.unwrap()
    }
    pub(super) async fn get_json(&self, path: &str, cookie: &str) -> Value {
        let resp = self.get(path, Some(cookie)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        resp.json::<Value>().await.unwrap()
    }
    pub(super) async fn admin_json_req(
        &self,
        method: reqwest::Method,
        path: &str,
        cookie: &str,
        csrf: &str,
        if_match: Option<&str>,
        body: Value,
    ) -> Response {
        let mut req = self
            .client
            .request(method, format!("{}{path}", self.origin))
            .header(header::COOKIE, cookie)
            .header(header::ORIGIN, &self.origin)
            .header("X-CSRF-Token", csrf);
        if let Some(tag) = if_match {
            req = req.header(header::IF_MATCH, tag);
        }
        req.json(&body).send().await.unwrap()
    }
    async fn bearer_post(&self, path: &str, token: &str, body: Value) -> Response {
        self.client
            .post(format!("{}{path}", self.origin))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .unwrap()
    }
}

pub(super) async fn spawn(site_root: &Path) -> Server {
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

pub(super) async fn setup_and_login(srv: &Server) -> (String, String) {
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

pub(super) async fn login(srv: &Server) -> (String, String) {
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
        .admin_json_req(
            reqwest::Method::POST,
            "/api/admin/tokens",
            cookie,
            csrf,
            None,
            json!({"name":"builtin-test","preset":preset,"expires_days":1}),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub(super) fn find_item<'a>(themes: &'a Value, id: &str) -> Option<&'a Value> {
    themes["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["package_id"] == id)
}

pub(super) fn sf_pkg_css() -> String {
    format!(
        "/theme/package/{}/assets/style.css",
        opendash_core::package_storage::id_key("opendash-storefront")
    )
}

pub(super) fn copy_dir_filtered(src: &Path, dst: &Path) {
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

pub(super) fn replace_text_recursive(val: &mut Value, from: &str, to: &str) -> bool {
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
        assert_eq!(list.as_array().unwrap().len(), 0);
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
    assert!(!home_html.contains("prefers-color-scheme") && !home_html.contains("data-theme"));
    let starter_js = srv
        .get("/themes/opendash-starter/assets/starter.mjs", None)
        .await
        .text()
        .await
        .unwrap();
    assert!(
        !starter_js.contains("prefers-color-scheme")
            && !starter_js.contains("matchMedia")
            && !starter_js.contains("od-theme")
    );
    assert_eq!(srv.get(&sf_pkg_css(), None).await.status(), StatusCode::OK);

    let del_v1 = srv
        .client
        .delete(format!("{}/api/v1/themes/opendash-starter", srv.origin))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(del_v1.status(), StatusCode::FORBIDDEN);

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
        assert_eq!(
            srv.bearer_post(
                "/api/v1/themes",
                &dev_tok,
                json!({"slug": slug, "name": "Collision"})
            )
            .await
            .status(),
            StatusCode::BAD_REQUEST
        );
    }

    for (src, dst) in [
        ("opendash-starter", "starter-fork"),
        ("opendash-storefront", "storefront-fork"),
    ] {
        let fork = srv
            .bearer_post(
                &format!("/api/v1/themes/{src}/fork"),
                &dev_tok,
                json!({"new_slug": dst, "name": format!("Fork {dst}")}),
            )
            .await;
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
        let rel = format!("/api/admin/themes/{id}/files/assets/style.css");
        let cur = srv.get(&rel, Some(&cookie)).await;
        assert_eq!(cur.status(), StatusCode::OK);
        let etag = cur.headers()[header::ETAG].to_str().unwrap().to_owned();
        let css_path = root.0.join(format!("themes/{id}/assets/style.css"));
        let mut css = fs::read_to_string(&css_path).unwrap();
        css.push_str(&format!("\n{marker}\n"));
        let put = srv
            .admin_json_req(
                reqwest::Method::PUT,
                &rel,
                &cookie,
                &csrf,
                Some(&etag),
                json!({"content": css}),
            )
            .await;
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
        srv.get("/themes/opendash-starter/assets/style.css", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("/* custom-starter-css */")
    );
    assert!(
        srv.get(&sf_pkg_css(), None)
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

    assert_eq!(srv.get(&sf_pkg_css(), None).await.status(), StatusCode::OK);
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
        srv.get(&sf_pkg_css(), None).await.status(),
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
        srv.get(&sf_pkg_css(), None).await.status(),
        StatusCode::NOT_FOUND
    );
}
