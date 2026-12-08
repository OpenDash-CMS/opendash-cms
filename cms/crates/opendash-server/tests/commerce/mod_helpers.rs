#![allow(dead_code)]

use std::{
    fs,
    io::Cursor,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, Method, Response, StatusCode, header};
use serde_json::{Value, json};

pub struct CommerceSite {
    pub child: Child,
    pub root: PathBuf,
    pub base: String,
    pub http: Client,
    pub cookie: String,
    pub csrf: String,
}

impl Drop for CommerceSite {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub fn extract_cookies(headers: &header::HeaderMap) -> String {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_owned())
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn extract_cookie_pair(headers: &header::HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|raw| {
            let pair = raw.split(';').next()?.trim();
            let (k, _) = pair.split_once('=')?;
            (k.trim() == name).then(|| pair.to_owned())
        })
}

pub fn make_test_png(r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([r, g, b, 255]))
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

impl CommerceSite {
    pub async fn start() -> Self {
        let port = loop {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let p = listener.local_addr().unwrap().port();
            drop(listener);
            if p != 18964 {
                break p;
            }
        };
        let root = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "opendash-commerce-{port}-{}",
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
        for _ in 0..600 {
            if let Ok(r) = site
                .http
                .get(format!("{}/api/health", site.base))
                .send()
                .await
                && r.status() == StatusCode::OK
            {
                site.setup_admin().await;
                return site;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("opendash commerce server failed to start at {}", site.base);
    }

    async fn setup_admin(&mut self) {
        let setup = self
            .http
            .post(format!("{}/auth/setup", self.base))
            .json(&json!({ "username": "admin", "password": "Commerce-Admin-123!" }))
            .send()
            .await
            .unwrap();
        assert_eq!(setup.status(), StatusCode::CREATED);
        let (cookie, csrf) = self.login("admin", "Commerce-Admin-123!").await;
        self.cookie = cookie;
        self.csrf = csrf;
    }

    pub async fn login(&self, username: &str, password: &str) -> (String, String) {
        let resp = self
            .http
            .post(format!("{}/auth/login", self.base))
            .json(&json!({ "username": username, "password": password }))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let cookie = extract_cookies(resp.headers());
        let body: Value = resp.json().await.unwrap();
        (cookie, body["csrf_token"].as_str().unwrap().to_owned())
    }

    pub async fn admin_req(
        &self,
        method: Method,
        path: &str,
        if_match: Option<&str>,
        body: Option<Value>,
    ) -> Response {
        self.actor_req(method, path, &self.cookie, &self.csrf, if_match, body)
            .await
    }

    pub async fn actor_req(
        &self,
        method: Method,
        path: &str,
        cookie: &str,
        csrf: &str,
        if_match: Option<&str>,
        body: Option<Value>,
    ) -> Response {
        let mut req = self
            .http
            .request(method.clone(), format!("{}{path}", self.base))
            .header(header::COOKIE, cookie);
        if method != Method::GET && method != Method::HEAD {
            req = req
                .header("Origin", &self.base)
                .header("X-CSRF-Token", csrf);
        }
        if let Some(em) = if_match {
            req = req.header(header::IF_MATCH, em);
        }
        if let Some(v) = body {
            req = req.json(&v);
        }
        req.send().await.unwrap()
    }

    pub async fn toggle_commerce(&self, enabled: bool) -> Value {
        let resp = self
            .admin_req(
                Method::POST,
                "/api/admin/commerce/toggle",
                None,
                Some(json!({ "enabled": enabled })),
            )
            .await;
        let st = resp.status();
        let txt = resp.text().await.unwrap();
        assert_eq!(
            st,
            StatusCode::OK,
            "toggle_commerce({enabled}) failed: {txt}"
        );
        serde_json::from_str(&txt).unwrap()
    }

    pub async fn configure_vietqr_and_shipping(&self) {
        let snap: Value = self
            .admin_req(Method::GET, "/api/admin/commerce/settings", None, None)
            .await
            .json()
            .await
            .unwrap();
        let ver = snap["version"].as_i64().unwrap();
        let mut settings = snap["settings"].clone();
        settings["currency"] = json!({
            "code": "VND",
            "symbol": "₫",
            "symbol_position": "after",
            "decimal_digits": 0,
            "thousand_sep": ".",
            "decimal_sep": ","
        });
        settings["payments"]["bank_transfer_enabled"] = json!(true);
        settings["payments"]["bank_bin"] = json!("970436");
        settings["payments"]["bank_name"] = json!("Vietcombank");
        settings["payments"]["account_number"] = json!("0123456789");
        settings["payments"]["account_name"] = json!("OPENDASH TEST");
        settings["payments"]["qr_note_prefix"] = json!("OD");

        let save = self
            .admin_req(
                Method::PUT,
                "/api/admin/commerce/settings",
                Some(&format!("\"v{ver}\"")),
                Some(settings),
            )
            .await;
        assert_eq!(save.status(), StatusCode::OK);

        let zones = self
            .admin_req(
                Method::PUT,
                "/api/admin/commerce/shipping-zones",
                None,
                Some(json!({
                    "zones": [{
                        "name": "Vietnam",
                        "countries": ["VN", "*"],
                        "active": true,
                        "rates": [{
                            "label": "Standard",
                            "kind": "flat",
                            "amount_minor": 30000,
                            "min_subtotal_minor": 0,
                            "min_weight_grams": 0,
                            "max_weight_grams": null,
                            "active": true
                        }]
                    }]
                })),
            )
            .await;
        assert_eq!(zones.status(), StatusCode::OK);
    }

    pub async fn upload_png(&self, filename: &str) -> String {
        let png = make_test_png(30, 120, 220);
        let resp = self
            .http
            .post(format!("{}/api/admin/media", self.base))
            .header(header::COOKIE, &self.cookie)
            .header("Origin", &self.base)
            .header("X-CSRF-Token", &self.csrf)
            .header(header::CONTENT_TYPE, "image/png")
            .header("X-File-Name", filename)
            .body(png)
            .send()
            .await
            .unwrap();
        let st = resp.status();
        let txt = resp.text().await.unwrap();
        assert_eq!(st, StatusCode::CREATED, "upload_png failed: {txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        v["id"].as_str().unwrap().to_owned()
    }

    pub async fn product_schema_token(&self) -> String {
        let cfg: Value = self
            .admin_req(
                Method::GET,
                "/api/admin/content-types/product/effective-editor-config",
                None,
                None,
            )
            .await
            .json()
            .await
            .unwrap();
        cfg["schema_token"].as_str().unwrap().to_owned()
    }

    pub async fn create_simple_product(
        &self,
        title: &str,
        slug: &str,
        sku: &str,
        price_minor: i64,
        stock_qty: i64,
        gallery_ids: Vec<&str>,
    ) -> Value {
        let tok = self.product_schema_token().await;
        let resp = self
            .admin_req(
                Method::POST,
                "/api/admin/content-types/product/entries/composite",
                None,
                Some(json!({
                    "expected_schema_token": tok,
                    "title": title,
                    "slug": slug,
                    "publication_status": "published",
                    "values": {},
                    "commerce": {
                        "product_kind": "simple",
                        "gallery_media_ids": gallery_ids,
                        "taxable": true,
                        "requires_shipping": true,
                        "weight_grams": 250,
                        "options": [],
                        "variants": [{
                            "sku": sku,
                            "title": "Default",
                            "price_minor": price_minor,
                            "compare_at_minor": price_minor + 50000,
                            "track_inventory": true,
                            "stock_qty": stock_qty,
                            "weight_grams": 250,
                            "is_default": true
                        }]
                    }
                })),
            )
            .await;
        let st = resp.status();
        let txt = resp.text().await.unwrap();
        assert_eq!(
            st,
            StatusCode::CREATED,
            "create_simple_product failed: {txt}"
        );
        serde_json::from_str(&txt).unwrap()
    }

    pub async fn public_post(&self, path: &str, cookie: Option<&str>, body: Value) -> Response {
        let mut req = self
            .http
            .post(format!("{}{path}", self.base))
            .header("Origin", &self.base);
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        req.json(&body).send().await.unwrap()
    }
}
