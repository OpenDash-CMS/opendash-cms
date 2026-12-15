use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header, redirect::Policy};
use serde_json::{Value, json};
use sqlx::{
    Connection,
    sqlite::{SqliteConnectOptions, SqliteConnection},
};

struct TestServer {
    child: Child,
    site_root: PathBuf,
    base_url: String,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.site_root);
    }
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().unwrap().port()
}

async fn start_server_at(site_root: PathBuf) -> TestServer {
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn opendash");
    let base_url = format!("http://127.0.0.1:{port}");
    let client = Client::new();
    for _ in 0..800 {
        if let Ok(Some(status)) = child.try_wait() {
            panic!("opendash exited early with {status}");
        }
        if let Ok(resp) = client.get(format!("{base_url}/api/health")).send().await
            && resp.status().is_success()
        {
            return TestServer {
                child,
                site_root,
                base_url,
            };
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server did not become healthy");
}

async fn spawn_server() -> TestServer {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let site_root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("opendash-contact-sheets-{nanos}"));
    fs::create_dir_all(&site_root).unwrap();
    start_server_at(site_root).await
}

fn extract_cookies(headers: &header::HeaderMap) -> String {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_string())
        .collect::<Vec<_>>()
        .join("; ")
}

async fn login_user(
    client: &Client,
    base_url: &str,
    username: &str,
    password: &str,
) -> (String, String) {
    let resp = client
        .post(format!("{base_url}/auth/login"))
        .json(&json!({ "username": username, "password": password }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = extract_cookies(resp.headers());
    let csrf = resp.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    (cookie, csrf)
}

async fn setup_admin_and_editor(
    client: &Client,
    base_url: &str,
) -> ((String, String), (String, String)) {
    let setup = client
        .post(format!("{base_url}/auth/setup"))
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert!(setup.status().is_success());
    let admin = login_user(client, base_url, "admin", "AdminPassword123!").await;
    let ed_resp = client
        .post(format!("{base_url}/api/admin/users"))
        .header(header::COOKIE, &admin.0)
        .header("X-CSRF-Token", &admin.1)
        .json(&json!({
            "username": "editor1",
            "password": "EditorPassword123!",
            "role": "editor"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_resp.status(), StatusCode::CREATED);
    let editor = login_user(client, base_url, "editor1", "EditorPassword123!").await;
    (admin, editor)
}

const SAMPLE_WEBHOOK: &str = "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec";

#[tokio::test]
async fn sheet_config_auth_cas_validation_secret_cleanup_and_inbox_guards() {
    let srv = spawn_server().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let ((admin_cookie, admin_csrf), (ed_cookie, _ed_csrf)) =
        setup_admin_and_editor(&client, &srv.base_url).await;

    // Create a contact form for sheet configuration tests.
    let form_res = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "leads",
            "title": "Leads",
            "schema": {
                "version": 1,
                "reply_to_field": "email",
                "fields": [
                    { "key": "name", "label": "Full name", "kind": "text", "required": true },
                    { "key": "email", "label": "Email", "kind": "email", "required": true }
                ]
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(form_res.status(), StatusCode::CREATED);
    let form_json: Value = form_res.json().await.unwrap();
    let form_id = form_json["id"].as_i64().unwrap();
    let form_ver = form_json["version"].as_i64().unwrap();

    // 1. Auth, RBAC, CSRF, & Bearer PAT guards.
    assert_eq!(
        client
            .get(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .get(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &ed_cookie)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let tok_res = client
        .post(format!("{}/api/admin/tokens", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({ "name": "pat-test", "preset": "full_stack_developer", "expires_days": 7 }))
        .send()
        .await
        .unwrap();
    assert!(tok_res.status().is_success());
    let pat = tok_res.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        client
            .get(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::AUTHORIZATION, format!("Bearer {pat}"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );

    // Missing CSRF -> 403
    assert_eq!(
        client
            .put(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&json!({
                "enabled": false,
                "webhook_url": "",
                "sheet_name": "",
                "secret_update": { "mode": "keep" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );

    // 2. Nonexistent form -> 404 without writing secret blobs; initial GET -> v0.
    let missing_put = client
        .put(format!(
            "{}/api/admin/contact/forms/999999/sheet",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, "\"v0\"")
        .json(&json!({
            "enabled": true,
            "webhook_url": SAMPLE_WEBHOOK,
            "sheet_name": "Tab1",
            "secret_update": { "mode": "replace", "value": "sec_123" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_put.status(), StatusCode::NOT_FOUND);
    let secrets_dir = srv.site_root.join("database/secrets/smtp");
    let count_secrets = || {
        fs::read_dir(&secrets_dir)
            .map(|rd| rd.flatten().count())
            .unwrap_or(0)
    };
    assert_eq!(count_secrets(), 0);

    let init_get = client
        .get(format!(
            "{}/api/admin/contact/forms/{form_id}/sheet",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(init_get.status(), StatusCode::OK);
    assert_eq!(init_get.headers().get(header::ETAG).unwrap(), "\"v0\"");
    let init_json: Value = init_get.json().await.unwrap();
    assert_eq!(init_json["version"], 0);
    assert_eq!(init_json["has_secret"], false);

    // Stale CAS ("v1" before creation) -> 409; invalid URL/tab/empty enabled -> 400
    assert_eq!(
        client
            .put(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v1\"")
            .json(&json!({
                "enabled": false,
                "webhook_url": SAMPLE_WEBHOOK,
                "sheet_name": "",
                "secret_update": { "mode": "keep" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    for bad_body in [
        json!({ "enabled": true, "webhook_url": "", "sheet_name": "", "secret_update": { "mode": "keep" } }),
        json!({ "enabled": false, "webhook_url": "https://evil.example.com/hook", "sheet_name": "", "secret_update": { "mode": "keep" } }),
        json!({ "enabled": false, "webhook_url": SAMPLE_WEBHOOK, "sheet_name": "Bad/Tab", "secret_update": { "mode": "keep" } }),
    ] {
        let r = client
            .put(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&bad_body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    }
    assert_eq!(count_secrets(), 0);

    // 3. Create v0 -> v1 with secret -> rotates cleanly on v1 -> v2 -> clear on v2 -> v3.
    let save1 = client
        .put(format!(
            "{}/api/admin/contact/forms/{form_id}/sheet",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, "\"v0\"")
        .json(&json!({
            "enabled": true,
            "webhook_url": SAMPLE_WEBHOOK,
            "sheet_name": "Leads",
            "secret_update": { "mode": "replace", "value": "top_secret_alpha" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(save1.status(), StatusCode::OK);
    let body1: Value = save1.json().await.unwrap();
    assert_eq!(body1["version"], 1);
    assert_eq!(body1["enabled"], true);
    assert_eq!(body1["has_secret"], true);
    assert!(body1.get("secret_ref").is_none());
    assert!(!body1.to_string().contains("top_secret_alpha"));
    assert_eq!(count_secrets(), 1);

    // Replace secret & turn off -> v2, old unused blob cleaned up
    let save2 = client
        .put(format!(
            "{}/api/admin/contact/forms/{form_id}/sheet",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({
            "enabled": false,
            "webhook_url": SAMPLE_WEBHOOK,
            "sheet_name": "Leads2",
            "secret_update": { "mode": "replace", "value": "top_secret_beta" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(save2.status(), StatusCode::OK);
    assert_eq!(save2.json::<Value>().await.unwrap()["version"], 2);
    assert_eq!(count_secrets(), 1);

    // Delete empty-submissions form -> secret cleaned up from disk
    let disposable_form: Value = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "disposable",
            "title": "Disposable",
            "schema": { "version": 1, "fields": [{ "key": "name", "label": "Name", "kind": "text", "required": true }] }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let d_id = disposable_form["id"].as_i64().unwrap();
    let d_ver = disposable_form["version"].as_i64().unwrap();
    assert_eq!(
        client
            .put(format!(
                "{}/api/admin/contact/forms/{d_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&json!({
                "enabled": false,
                "webhook_url": SAMPLE_WEBHOOK,
                "sheet_name": "",
                "secret_update": { "mode": "replace", "value": "disposable_secret" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(count_secrets(), 2);
    assert_eq!(
        client
            .delete(format!("{}/api/admin/contact/forms/{d_id}", srv.base_url))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, format!("\"v{d_ver}\""))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(count_secrets(), 1);

    // 4. Clear webhook_url on main form (v2 -> v3) -> /sheet/test rejects 400.
    assert_eq!(
        client
            .put(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v2\"")
            .json(&json!({
                "enabled": false,
                "webhook_url": "",
                "sheet_name": "",
                "secret_update": { "mode": "clear" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(count_secrets(), 0);
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet/test",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );

    // 5. Public submit while sheet disabled persists with sheet_sync_state='disabled'; empty webhook blocks sync-sheet with 400 (0 attempts wasted).
    let nonce = "a".repeat(64);
    let sub_resp = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "form_version={form_ver}&nonce={nonce}&name=Alice&email=alice@example.com"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(sub_resp.status(), StatusCode::SEE_OTHER);

    let list_json: Vec<Value> = client
        .get(format!("{}/api/admin/contact/submissions", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list_json.len(), 1);
    assert_eq!(list_json[0]["sheet_sync_state"], "disabled");
    let sub_id = list_json[0]["id"].as_i64().unwrap();

    let det_json: Value = client
        .get(format!(
            "{}/api/admin/contact/submissions/{sub_id}",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(det_json["sheet_sync_state"], "disabled");
    assert_eq!(
        det_json["sheet_delivery_attempts"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/contact/submissions/{sub_id}/sync-sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );

    // 6. Stop server, seed SQLite 'unknown' + 'sending' states to verify ack_dup_risk, deletion guard, & startup recovery.
    let site_root = srv.site_root.clone();
    let db_path = site_root.join("database/opendash.sqlite");
    let mut srv = srv;
    let _ = srv.child.kill();
    let _ = srv.child.wait();

    {
        let mut conn =
            SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&db_path))
                .await
                .unwrap();
        sqlx::query(
            "INSERT INTO contact_form_sheet_configs (form_id, enabled, webhook_url, sheet_name, version)
             VALUES (?1, 0, ?2, '', 4)
             ON CONFLICT(form_id) DO UPDATE SET webhook_url = excluded.webhook_url, version = 4",
        )
        .bind(form_id)
        .bind(SAMPLE_WEBHOOK)
        .execute(&mut conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO contact_sheet_delivery_attempts
                (submission_id, attempt_number, state, version, diagnostic_code, transport_snapshot_json)
             VALUES (?1, 1, 'unknown', 2, 'timeout', '{\"webhook_url\":\"https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec\",\"sheet_name\":\"\"}')",
        )
        .bind(sub_id)
        .execute(&mut conn)
        .await
        .unwrap();
        sqlx::query("UPDATE contact_submissions SET sheet_sync_state = 'unknown' WHERE id = ?1")
            .bind(sub_id)
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
    }

    let mut srv2 = start_server_at(site_root.clone()).await;
    let (cookie2, csrf2) = login_user(&client, &srv2.base_url, "admin", "AdminPassword123!").await;

    // Retrying 'unknown' without acknowledge_duplicate_risk=true -> 409 Conflict
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/contact/submissions/{sub_id}/sync-sheet",
                srv2.base_url
            ))
            .header(header::COOKIE, &cookie2)
            .header("X-CSRF-Token", &csrf2)
            .header(header::IF_MATCH, "\"v2\"")
            .json(&json!({ "acknowledge_duplicate_risk": false }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );

    // Seed 'sending' -> blocks DELETE & bulk delete with 409, and startup recovery cleans it up to 'unknown'
    let _ = srv2.child.kill();
    let _ = srv2.child.wait();
    {
        let mut conn =
            SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&db_path))
                .await
                .unwrap();
        sqlx::query(
            "UPDATE contact_sheet_delivery_attempts SET state = 'sending' WHERE submission_id = ?1",
        )
        .bind(sub_id)
        .execute(&mut conn)
        .await
        .unwrap();
        sqlx::query("UPDATE contact_submissions SET sheet_sync_state = 'sending' WHERE id = ?1")
            .bind(sub_id)
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
    }

    // Restarting server recovers inflight 'sending' -> 'unknown' ('interrupted_on_startup') automatically
    let srv3 = start_server_at(site_root.clone()).await;
    let (cookie3, _) = login_user(&client, &srv3.base_url, "admin", "AdminPassword123!").await;
    let det3: Value = client
        .get(format!(
            "{}/api/admin/contact/submissions/{sub_id}",
            srv3.base_url
        ))
        .header(header::COOKIE, &cookie3)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(det3["sheet_sync_state"], "unknown");
    assert_eq!(
        det3["sheet_delivery_attempts"][0]["diagnostic_code"],
        "interrupted_on_startup"
    );
    drop(srv3);
    // Keep drop clean: srv was already killed, update site_root guard avoids double remove failure.
    std::mem::forget(srv);
    std::mem::forget(srv2);
    let _ = fs::remove_dir_all(&site_root);
}

#[tokio::test]
async fn safe_mode_blocks_manual_sheet_test_and_sync_with_503() {
    let srv = spawn_server().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let ((admin_cookie, admin_csrf), _) = setup_admin_and_editor(&client, &srv.base_url).await;

    let form: Value = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "safe-mode-leads",
            "title": "Safe Mode Leads",
            "schema": {
                "version": 1,
                "fields": [{ "key": "name", "label": "Name", "kind": "text", "required": true }]
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let form_id = form["id"].as_i64().unwrap();
    let form_ver = form["version"].as_i64().unwrap();

    assert_eq!(
        client
            .put(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&json!({
                "enabled": false,
                "webhook_url": SAMPLE_WEBHOOK,
                "sheet_name": "",
                "secret_update": { "mode": "keep" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        client
            .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
            .header(header::ORIGIN, &srv.base_url)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(format!(
                "form_version={form_ver}&nonce={}&name=Sam",
                "c".repeat(64)
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::SEE_OTHER
    );
    let subs: Vec<Value> = client
        .get(format!("{}/api/admin/contact/submissions", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sub_id = subs[0]["id"].as_i64().unwrap();

    // Restart with recovery_safe_mode=true in config/site.json.
    let site_root = srv.site_root.clone();
    let mut srv = srv;
    let _ = srv.child.kill();
    let _ = srv.child.wait();

    let cfg_dir = site_root.join("config");
    fs::create_dir_all(&cfg_dir).unwrap();
    let cfg_path = cfg_dir.join("site.json");
    let mut cfg_val = if let Ok(raw_cfg) = fs::read_to_string(&cfg_path) {
        serde_json::from_str::<Value>(&raw_cfg).unwrap()
    } else {
        json!({
            "version": 1,
            "listen_ip": "127.0.0.1",
            "port": free_port(),
            "trusted_public_origin": null,
            "log_level": "info",
            "recovery_safe_mode": false
        })
    };
    cfg_val["recovery_safe_mode"] = Value::Bool(true);
    fs::write(&cfg_path, serde_json::to_vec_pretty(&cfg_val).unwrap()).unwrap();

    let srv_safe = start_server_at(site_root.clone()).await;
    let (cookie_s, csrf_s) =
        login_user(&client, &srv_safe.base_url, "admin", "AdminPassword123!").await;
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet/test",
                srv_safe.base_url
            ))
            .header(header::COOKIE, &cookie_s)
            .header("X-CSRF-Token", &csrf_s)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/contact/submissions/{sub_id}/sync-sheet",
                srv_safe.base_url
            ))
            .header(header::COOKIE, &cookie_s)
            .header("X-CSRF-Token", &csrf_s)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    drop(srv_safe);
    std::mem::forget(srv);
    let _ = fs::remove_dir_all(&site_root);
}
