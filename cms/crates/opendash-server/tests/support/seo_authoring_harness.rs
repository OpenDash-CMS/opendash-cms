#![allow(dead_code)]
use reqwest::{Client, Method, Response, header};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub struct Site {
    pub child: Child,
    pub root: PathBuf,
    pub base: String,
    pub http: Client,
    pub cookie: String,
    pub csrf: String,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}
impl Site {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let root = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "opendash-seo-{}-{}",
                port,
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        fs::create_dir_all(&root).unwrap();
        let log = fs::File::create(root.join("server.log")).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
            .env("OPENDASH_SITE_ROOT", &root)
            .env("OPENDASH_HOST", "127.0.0.1")
            .env("OPENDASH_PORT", port.to_string())
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap();
        let mut site = Self {
            child,
            root,
            base: format!("http://127.0.0.1:{port}"),
            http: Client::new(),
            cookie: String::new(),
            csrf: String::new(),
        };
        let mut ready = false;
        for _ in 0..600 {
            if site
                .http
                .get(format!("{}/api/health", site.base))
                .send()
                .await
                .is_ok_and(|r| r.status().is_success())
            {
                ready = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            ready,
            "server not ready: {}",
            fs::read_to_string(site.root.join("server.log")).unwrap_or_default()
        );
        let setup = site
            .http
            .post(format!("{}/auth/setup", site.base))
            .json(&json!({"username":"admin","password":"SeoTestPassword123!"}))
            .send()
            .await
            .unwrap();
        assert!(
            setup.status().is_success(),
            "setup: {}",
            setup.text().await.unwrap()
        );
        let login = site
            .http
            .post(format!("{}/auth/login", site.base))
            .json(&json!({"username":"admin","password":"SeoTestPassword123!"}))
            .send()
            .await
            .unwrap();
        assert_eq!(login.status(), 200);
        site.cookie = login
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|h| h.to_str().ok())
            .map(|v| v.split(';').next().unwrap().to_owned())
            .collect::<Vec<_>>()
            .join("; ");
        site.csrf = login.json::<Value>().await.unwrap()["csrf_token"]
            .as_str()
            .unwrap()
            .into();
        site
    }
    pub async fn api(
        &self,
        method: Method,
        path: &str,
        version: Option<i64>,
        body: Option<Value>,
    ) -> Response {
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.base))
            .header(header::COOKIE, &self.cookie)
            .header("X-CSRF-Token", &self.csrf)
            .header(header::ORIGIN, &self.base);
        if let Some(version) = version {
            request = request.header(header::IF_MATCH, format!("\"v{version}\""));
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        request.send().await.unwrap()
    }
    pub async fn json(
        &self,
        method: Method,
        path: &str,
        version: Option<i64>,
        body: Option<Value>,
    ) -> Value {
        let response = self.api(method, path, version, body).await;
        let status = response.status();
        let text = response.text().await.unwrap();
        assert!(status.is_success(), "{path}: {status} {text}");
        serde_json::from_str(&text).unwrap()
    }
    pub async fn schema(&self, key: &str) -> String {
        self.json(
            Method::GET,
            &format!("/api/admin/content-types/{key}/effective-editor-config"),
            None,
            None,
        )
        .await["schema_token"]
            .as_str()
            .unwrap()
            .into()
    }
    pub async fn create(&self, key: &str, slug: &str) -> Value {
        self.json(Method::POST,&format!("/api/admin/content-types/{key}/entries/composite"),None,Some(json!({"expected_schema_token":self.schema(key).await,"title":format!("Title {slug}"),"slug":slug,"values":{"body":"<h2>Thiết kế CMS</h2><p>Nội dung SEO tiếng Việt.</p><a href='/'>Home</a>"}}))).await
    }
    pub async fn context(&self, key: &str, id: i64) -> Value {
        self.json(
            Method::GET,
            &format!("/api/admin/content-types/{key}/entries/{id}/seo/context"),
            None,
            None,
        )
        .await
    }
    /// Positive sitemap fixtures wait for the explicitly asynchronous contract.
    /// Privacy-fence tests intentionally read before any such wait.
    pub async fn wait_sitemap_ready(&self) {
        for _ in 0..600 {
            let status = self
                .json(Method::GET, "/api/admin/seo/sitemap/status", None, None)
                .await;
            if status["phase"] == "ready" && status["dirty_count"] == 0 {
                assert_eq!(status["failed_count"], 0, "{status}");
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!(
            "sitemap did not settle: {}",
            fs::read_to_string(self.root.join("server.log")).unwrap_or_default()
        );
    }
    pub async fn set_public(&self, indexing: bool) {
        let old = self
            .json(Method::GET, "/api/admin/settings/public", None, None)
            .await;
        self.json(Method::PUT,"/api/admin/settings/public",Some(old["version"].as_i64().unwrap()),Some(json!({"public_origin":self.base,"content_language":old["content_language"],"indexing_enabled":indexing}))).await;
        self.wait_sitemap_ready().await;
    }
    pub async fn publish(&self, key: &str, id: i64, version: i64) -> Value {
        self.json(
            Method::POST,
            &format!("/api/admin/content-types/{key}/entries/{id}/publication"),
            Some(version),
            Some(json!({"status":"published"})),
        )
        .await
    }
    pub async fn token(&self, preset: &str) -> String {
        self.json(
            Method::POST,
            "/api/admin/tokens",
            None,
            Some(json!({"name":"seo-agent","preset":preset,"expires_days":1})),
        )
        .await["token"]
            .as_str()
            .unwrap()
            .into()
    }
    pub async fn pool(&self) -> sqlx::SqlitePool {
        sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(self.root.join("database/opendash.sqlite")),
        )
        .await
        .unwrap()
    }
}
pub fn profile(
    locale: &str,
    scope: &str,
    key: &str,
    title: Option<&str>,
    include: Option<bool>,
    robots: Value,
) -> Value {
    json!({"scope_kind":scope,"scope_key":key,"locale":locale,"title_template":title,"description_template":null,"include_in_sitemap":include,"robots":robots})
}

pub async fn install_projection(site: &Site, id: i64, seo: Value) {
    let pool = site.pool().await;
    sqlx::query("INSERT OR IGNORE INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES('seo-projection','1.0.0','SEO projection','{}',X'0061736d01000000',1)").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO plugin_entry_projections(entry_id,owner_kind,plugin_id,locale,seo_json) VALUES(?,'plugin','seo-projection','vi',?) ON CONFLICT(entry_id,owner_kind,plugin_id) DO UPDATE SET seo_json=excluded.seo_json")
        .bind(id).bind(serde_json::to_string(&seo).unwrap()).execute(&pool).await.unwrap();
}
