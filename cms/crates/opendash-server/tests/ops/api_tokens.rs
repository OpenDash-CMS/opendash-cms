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
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(to) = trusted_origin {
        cmd.env("OPENDASH_PUBLIC_ORIGIN", to);
    }
    let child = cmd.spawn().unwrap();

    let client = Client::new();
    for _ in 0..1200 {
        if let Ok(resp) = client.get(format!("{origin}/api/health")).send().await {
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
    let client = Client::new();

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

    // 3. Omitting preset/scopes or passing retired "admin" scope fails closed (400); valid preset succeeds.
    for bad_body in [
        json!({ "name": "ci-agent", "expires_days": 7 }),
        json!({ "name": "legacy-admin", "scopes": ["admin"], "expires_days": 7 }),
    ] {
        let bad = client
            .post(format!("{}/api/admin/tokens", srv.origin))
            .header(header::ORIGIN, "https://cms.example.test")
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf)
            .json(&bad_body)
            .send()
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST, "{bad_body}");
    }
    let created = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "name": "ci-agent", "preset": "full_stack_developer", "expires_days": 7 }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created_json: Value = created.json().await.unwrap();
    let token_id = created_json["id"].as_str().unwrap().to_string();
    let pat = created_json["token"].as_str().unwrap().to_string();
    assert!(pat.starts_with("od_pat_"));

    // 4. Hard Bearer Deny-List: Bearer tokens MUST NOT access /api/admin/tokens, /users, /smtp, or /backups.
    for denied_path in [
        "/api/admin/tokens",
        "/api/admin/tokens/audit-logs",
        "/api/admin/users",
        "/api/admin/settings/smtp",
        "/api/admin/operations/backups",
    ] {
        let resp = client
            .get(format!("{}{denied_path}", srv.origin))
            .header(header::AUTHORIZATION, format!("Bearer {pat}"))
            .send()
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "expected 403 on {denied_path}"
        );
    }

    // 4b. Cookie Admin can list tokens (never returning token_hash or plaintext) and read audit-logs.
    let list = client
        .get(format!("{}/api/admin/tokens", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(list.status(), StatusCode::OK);
    let list_json: Value = list.json().await.unwrap();
    let item = &list_json["items"][0];
    assert!(item.get("token_hash").is_none());
    assert!(item.get("token").is_none());

    let audit = client
        .get(format!("{}/api/admin/tokens/audit-logs", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(audit.status(), StatusCode::OK);

    // 5. All Bearer tokens (even full_stack_developer) are blocked (403) on /api/admin/* routes.
    let diag = client
        .get(format!("{}/api/admin/operations/diagnostics", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(diag.status(), StatusCode::FORBIDDEN);
    let admin_read = client
        .get(format!("{}/api/admin/content-types", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(admin_read.status(), StatusCode::FORBIDDEN);

    let bp_dry_run = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&json!({ "blueprint_version": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(bp_dry_run.status(), StatusCode::FORBIDDEN);

    // 5b. Scoped token (safe_draft_assistant) is rejected (403) on /api/admin/* routes.
    let scoped_created = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "name": "scoped-agent", "preset": "safe_draft_assistant" }))
        .send()
        .await
        .unwrap();
    assert_eq!(scoped_created.status(), StatusCode::CREATED);
    let scoped_json: Value = scoped_created.json().await.unwrap();
    let scoped_pat = scoped_json["token"].as_str().unwrap().to_string();

    let scoped_dash = client
        .get(format!("{}/api/admin/dashboard", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {scoped_pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(scoped_dash.status(), StatusCode::FORBIDDEN);

    let scoped_bp = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {scoped_pat}"))
        .json(&json!({ "blueprint_version": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(scoped_bp.status(), StatusCode::FORBIDDEN);

    // 6. Invalid Bearer MUST fail 401 even when accompanied by a valid opendash_session cookie!
    let bad_bearer_with_cookie = client
        .get(format!("{}/api/admin/operations/diagnostics", srv.origin))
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

    // 8. Revoke token via Cookie+CSRF -> subsequent Bearer call returns 401.
    let revoke = client
        .delete(format!("{}/api/admin/tokens/{token_id}", srv.origin))
        .header(header::ORIGIN, "https://cms.example.test")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(revoke.status(), StatusCode::NO_CONTENT);

    let after_revoke = client
        .get(format!("{}/api/admin/operations/diagnostics", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    assert_eq!(after_revoke.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn full_stack_developer_preset_and_editor_admin_v1_guards() {
    let srv = start_server(None).await;
    let client = Client::new();

    assert_eq!(
        client
            .post(format!("{}/auth/setup", srv.origin))
            .json(&json!({ "username": "admin", "password": "Password123!" }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );

    let login = client
        .post(format!("{}/auth/login", srv.origin))
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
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
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();

    let fs_tok = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "name": "fs-dev", "preset": "full_stack_developer" }))
        .send()
        .await
        .unwrap();
    assert_eq!(fs_tok.status(), StatusCode::CREATED);
    let fs_pat = fs_tok.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    let td_tok = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "name": "theme-dev", "preset": "theme_developer" }))
        .send()
        .await
        .unwrap();
    assert_eq!(td_tok.status(), StatusCode::CREATED);
    let td_pat = td_tok.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    // Scoped full_stack_developer stays blocked on /api/admin/blueprint/apply but works on /api/v1/blueprint/apply.
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/blueprint/apply?dry_run=true",
                srv.origin
            ))
            .header(header::AUTHORIZATION, format!("Bearer {fs_pat}"))
            .json(&json!({ "blueprint_version": 1 }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client
            .post(format!(
                "{}/api/v1/blueprint/apply?dry_run=true",
                srv.origin
            ))
            .header(header::AUTHORIZATION, format!("Bearer {fs_pat}"))
            .json(&json!({ "blueprint_version": 1 }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // ThemeDeveloper lacks schema:write and content:publish on blueprint_apply.
    for denied_bp in [
        json!({ "blueprint_version": 1, "content_types": [{ "key": "kb", "label": "KB" }] }),
        json!({ "blueprint_version": 1, "entries": [{ "content_type": "page", "slug": "p", "title": "P", "status": "published" }] }),
    ] {
        let resp = client
            .post(format!(
                "{}/api/v1/blueprint/apply?dry_run=true",
                srv.origin
            ))
            .header(header::AUTHORIZATION, format!("Bearer {td_pat}"))
            .json(&denied_bp)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    // Create Role::Editor and ensure its cookie cannot call admin-tier /api/v1/blueprint/apply.
    let ed_create = client
        .post(format!("{}/api/admin/users", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(
            &json!({ "username": "editor_v1", "password": "EditorPassword123!", "role": "editor" }),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(ed_create.status(), StatusCode::CREATED);
    let ed_login = client
        .post(format!("{}/auth/login", srv.origin))
        .json(&json!({ "username": "editor_v1", "password": "EditorPassword123!" }))
        .send()
        .await
        .unwrap();
    let ed_cookie = ed_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let ed_csrf = ed_login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    let ed_bp = client
        .post(format!(
            "{}/api/v1/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::COOKIE, &ed_cookie)
        .header("x-csrf-token", &ed_csrf)
        .json(&json!({ "blueprint_version": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_bp.status(), StatusCode::FORBIDDEN);
}
