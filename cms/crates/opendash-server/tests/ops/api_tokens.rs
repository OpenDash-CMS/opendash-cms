use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct ServerGuard {
    child: Child,
    root: PathBuf,
    origin: String,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

async fn start_server(trusted_origin: Option<&str>) -> ServerGuard {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root = std::env::temp_dir().join(format!(
        "opendash-tokens-ops-{}-{port}-{seq}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&raw_root).unwrap();
    let root = fs::canonicalize(&raw_root).unwrap();
    let origin = format!("http://127.0.0.1:{port}");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_opendash"));
    cmd.env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_BIND", format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(to) = trusted_origin {
        cmd.env("OPENDASH_TRUSTED_ORIGIN", to);
    }
    let child = cmd.spawn().unwrap();

    let client = Client::new();
    for _ in 0..80 {
        if let Ok(resp) = client.get(format!("{origin}/health")).send().await {
            if resp.status().is_success() {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    ServerGuard {
        child,
        root,
        origin,
    }
}

#[tokio::test]
async fn bearer_api_tokens_crud_precedence_and_origin_exemption() {
    let srv = start_server(Some("https://cms.example.test")).await;
    let client = Client::builder().cookie_store(false).build().unwrap();

    // 1. Setup initial admin (send Origin matching trusted_origin).
    let setup = client
        .post(format!("{}/auth/setup", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);

    // 2. Login via cookie + CSRF.
    let login = client
        .post(format!("{}/auth/login", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let cookie = login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let login_json: Value = login.json().await.unwrap();
    let csrf = login_json["csrf_token"].as_str().unwrap().to_string();

    // 3. Create API token using cookie + CSRF + Origin.
    let created = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "name": "ci-agent", "expires_days": 7 }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created_json: Value = created.json().await.unwrap();
    let token_id = created_json["id"].as_str().unwrap().to_string();
    let pat = created_json["token"].as_str().unwrap().to_string();
    assert!(pat.starts_with("od_pat_"));

    // 4. List tokens never returns token_hash or plaintext token.
    let list = client
        .get(format!("{}/api/admin/tokens", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(list.status(), StatusCode::OK);
    let list_json: Value = list.json().await.unwrap();
    let item = &list_json["items"][0];
    assert!(item.get("token_hash").is_none());
    assert!(item.get("token").is_none());

    // 5. Bearer-only mutation works WITHOUT Origin and WITHOUT x-csrf-token even under trusted_origin.
    let create_via_bearer = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&json!({ "name": "second-agent" }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_via_bearer.status(), StatusCode::CREATED);

    // 6. Invalid Bearer MUST fail 401 even when accompanied by a valid opendash_session cookie!
    let bad_bearer_with_cookie = client
        .get(format!("{}/api/admin/tokens", srv.origin))
        .header(
            header::AUTHORIZATION,
            format!("Bearer od_pat_{}", "0".repeat(64)),
        )
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(bad_bearer_with_cookie.status(), StatusCode::UNAUTHORIZED);

    // 7. Cookie-only mutation without x-csrf-token is still rejected (403).
    let cookie_no_csrf = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .header(header::COOKIE, &cookie)
        .json(&json!({ "name": "should-fail" }))
        .send()
        .await
        .unwrap();
    assert_eq!(cookie_no_csrf.status(), StatusCode::FORBIDDEN);

    // 8. Revoke token -> subsequent Bearer call returns 401.
    let revoke = client
        .delete(format!("{}/api/admin/tokens/{token_id}", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(revoke.status(), StatusCode::NO_CONTENT);

    let after_revoke = client
        .get(format!("{}/api/admin/tokens", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(after_revoke.status(), StatusCode::UNAUTHORIZED);
}
