use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use reqwest::{Client, StatusCode};
use serde_json::{Value, json};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "opendash-runtime-bind-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct ServerGuard {
    child: Child,
    base_url: String,
    port: u16,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind free port");
    listener.local_addr().expect("local_addr").port()
}

fn server_bin() -> &'static str {
    env!("CARGO_BIN_EXE_opendash")
}

async fn spawn_container_proxy_server(site_root: &Path, origin: &str) -> ServerGuard {
    let port = free_port();
    let origin = origin.replace("{port}", &port.to_string());
    let base_url = format!("http://127.0.0.1:{port}");
    let child = Command::new(server_bin())
        .env("OPENDASH_SITE_ROOT", site_root)
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_BIND_ADDR", "0.0.0.0")
        .env("OPENDASH_PUBLIC_ORIGIN", &origin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn container proxy server");

    let client = Client::new();
    for _ in 0..400 {
        if let Ok(resp) = client
            .get(format!("{base_url}/api/health"))
            .header(reqwest::header::HOST, format!("127.0.0.1:{port}"))
            .send()
            .await
            && resp.status() == StatusCode::OK
        {
            return ServerGuard {
                child,
                base_url,
                port,
            };
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("container-proxy server did not become healthy on {base_url}");
}

#[test]
fn container_bind_fails_closed_before_creating_lock_or_db() {
    let tmp = TempDirGuard::new("fail-closed");
    for (label, bind_addr, origin) in [
        ("missing-origin", "0.0.0.0", None),
        ("remote-http", "0.0.0.0", Some("http://cms.example.com")),
        (
            "evil-localhost-prefix",
            "0.0.0.0",
            Some("http://localhost.evil.com"),
        ),
        ("v6-remote-http", "::", Some("http://cms.example.com")),
        (
            "lan-ip-rejected",
            "192.168.1.50",
            Some("https://cms.example.com"),
        ),
    ] {
        let site_root = tmp.path().join(label);
        let mut cmd = Command::new(server_bin());
        cmd.env("OPENDASH_SITE_ROOT", &site_root)
            .env("OPENDASH_BIND_ADDR", bind_addr)
            .env_remove("OPENDASH_PUBLIC_ORIGIN");
        if let Some(o) = origin {
            cmd.env("OPENDASH_PUBLIC_ORIGIN", o);
        }
        let out = cmd.output().expect("run opendash");
        assert!(
            !out.status.success(),
            "case {label} should have failed closed"
        );
        assert!(
            !site_root.join("runtime").join("site.lock").exists(),
            "case {label} must not create site.lock before config validation"
        );
        assert!(
            !site_root.join("database").join("opendash.sqlite").exists(),
            "case {label} must not create opendash.sqlite before config validation"
        );
    }
}

#[tokio::test]
async fn container_bind_enforces_trusted_origin_and_allows_loopback_health() {
    let tmp = TempDirGuard::new("https-proxy");
    let site_root = tmp.path().join("site");
    fs::create_dir_all(&site_root).expect("create site dir");

    let srv = spawn_container_proxy_server(&site_root, "https://cms.example.com").await;
    let client = Client::new();

    // 1. Loopback GET /api/health with 127.0.0.1:<port> Host succeeds
    let health = client
        .get(format!("{}/api/health", srv.base_url))
        .header(reqwest::header::HOST, format!("127.0.0.1:{}", srv.port))
        .send()
        .await
        .expect("loopback health");
    assert_eq!(health.status(), StatusCode::OK);

    // 2. Spoofed 0.0.0.0 Host rejected
    let bad_zero = client
        .get(format!("{}/api/health", srv.base_url))
        .header(reqwest::header::HOST, format!("0.0.0.0:{}", srv.port))
        .send()
        .await
        .expect("0.0.0.0 host");
    assert_eq!(bad_zero.status(), StatusCode::BAD_REQUEST);

    // 3. Admin/setup with Host: 127.0.0.1:<port> rejected under ContainerProxy
    let spoof_setup = client
        .post(format!("{}/auth/setup", srv.base_url))
        .header(reqwest::header::HOST, format!("127.0.0.1:{}", srv.port))
        .header(
            reqwest::header::ORIGIN,
            format!("http://127.0.0.1:{}", srv.port),
        )
        .json(&json!({ "username": "admin", "password": "admin-password-123" }))
        .send()
        .await
        .expect("spoof setup");
    assert_eq!(spoof_setup.status(), StatusCode::BAD_REQUEST);

    // 4. Spoofed Origin: http://127.0.0.1:<port> with trusted Host rejected with 403
    let spoof_origin = client
        .post(format!("{}/auth/setup", srv.base_url))
        .header(reqwest::header::HOST, "cms.example.com")
        .header(
            reqwest::header::ORIGIN,
            format!("http://127.0.0.1:{}", srv.port),
        )
        .json(&json!({ "username": "admin", "password": "admin-password-123" }))
        .send()
        .await
        .expect("spoof origin");
    assert_eq!(spoof_origin.status(), StatusCode::FORBIDDEN);

    // 5. Legitimate trusted Host + HTTPS Origin succeeds
    let ok_setup = client
        .post(format!("{}/auth/setup", srv.base_url))
        .header(reqwest::header::HOST, "cms.example.com")
        .header(reqwest::header::ORIGIN, "https://cms.example.com")
        .json(&json!({ "username": "admin", "password": "admin-password-123" }))
        .send()
        .await
        .expect("valid setup");
    assert_eq!(ok_setup.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn container_local_localhost_origin_ignores_x_forwarded_proto() {
    let tmp = TempDirGuard::new("local-container");
    let site_root = tmp.path().join("site");
    fs::create_dir_all(&site_root).expect("create site dir");

    let srv = spawn_container_proxy_server(&site_root, "http://localhost:{port}").await;
    let client = Client::new();
    let local_host = format!("localhost:{}", srv.port);
    let local_origin = format!("http://{local_host}");

    let setup = client
        .post(format!("{}/auth/setup", srv.base_url))
        .header(reqwest::header::HOST, &local_host)
        .header(reqwest::header::ORIGIN, &local_origin)
        .json(&json!({ "username": "admin", "password": "admin-password-123" }))
        .send()
        .await
        .expect("setup");
    assert_eq!(setup.status(), StatusCode::CREATED);

    let login = client
        .post(format!("{}/auth/login", srv.base_url))
        .header(reqwest::header::HOST, &local_host)
        .header(reqwest::header::ORIGIN, &local_origin)
        .json(&json!({ "username": "admin", "password": "admin-password-123" }))
        .send()
        .await
        .expect("login");
    assert_eq!(login.status(), StatusCode::OK);
    let set_cookie = login
        .headers()
        .get(reqwest::header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .expect("set-cookie")
        .to_owned();
    assert!(!set_cookie.contains("; Secure"));
    let cookie = set_cookie.split(';').next().unwrap().to_owned();
    let auth_body: Value = login.json().await.unwrap();
    let csrf = auth_body["csrf_token"].as_str().unwrap().to_owned();

    // X-Forwarded-Proto: https must NOT escalate scheme when ContainerProxy uses http://localhost
    let admin_page = client
        .get(format!("{}/admin/", srv.base_url))
        .header(reqwest::header::HOST, &local_host)
        .header("X-Forwarded-Proto", "https")
        .send()
        .await
        .expect("admin page");
    assert_eq!(admin_page.status(), StatusCode::OK);

    // Redirect creation with X-Forwarded-Proto: https resolves origin using http:// (not https://)
    let redir = client
        .post(format!("{}/api/admin/redirects", srv.base_url))
        .header(reqwest::header::HOST, &local_host)
        .header(reqwest::header::ORIGIN, &local_origin)
        .header(reqwest::header::COOKIE, cookie)
        .header("x-csrf-token", csrf)
        .header("X-Forwarded-Proto", "https")
        .json(&json!({ "source_path": "/old", "target_url": "/new", "status_code": 301 }))
        .send()
        .await
        .expect("create redirect");
    assert_eq!(redir.status(), StatusCode::CREATED);
}
