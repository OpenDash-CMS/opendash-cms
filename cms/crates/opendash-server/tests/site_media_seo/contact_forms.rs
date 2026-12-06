use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, header, redirect::Policy};
use serde_json::{Value, json};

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

async fn spawn_server() -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let site_root = std::env::temp_dir().join(format!("opendash-m7-s05-t01-{nanos}"));
    fs::create_dir_all(&site_root).unwrap();

    let bin = env!("CARGO_BIN_EXE_opendash");
    let child = Command::new(bin)
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn opendash server");

    let base_url = format!("http://127.0.0.1:{port}");
    let client = Client::new();
    for _ in 0..600 {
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
    panic!("server did not become healthy at {base_url}");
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

    let login = client
        .post(format!("{base_url}/auth/login"))
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let admin_cookie = extract_cookies(login.headers());
    let admin_csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let ed = client
        .post(format!("{base_url}/api/admin/users"))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "username": "editor1",
            "password": "EditorPassword123!",
            "role": "editor"
        }))
        .send()
        .await
        .unwrap();
    assert!(ed.status().is_success());

    let ed_login = client
        .post(format!("{base_url}/auth/login"))
        .json(&json!({ "username": "editor1", "password": "EditorPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_login.status(), 200);
    let ed_cookie = extract_cookies(ed_login.headers());
    let ed_csrf = ed_login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    ((admin_cookie, admin_csrf), (ed_cookie, ed_csrf))
}

fn hex_nonce(seed: u8) -> String {
    format!("{:02x}", seed).repeat(32)
}

#[tokio::test]
async fn contact_form_schema_submission_dedup_origin_and_rate_limits() {
    let srv = spawn_server().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let ((admin_cookie, admin_csrf), (ed_cookie, ed_csrf)) =
        setup_admin_and_editor(&client, &srv.base_url).await;

    // 1. RBAC & CSRF checks
    assert_eq!(
        client
            .get(format!("{}/api/admin/contact/forms", srv.base_url))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        client
            .get(format!("{}/api/admin/contact/forms", srv.base_url))
            .header(header::COOKIE, &ed_cookie)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        client
            .post(format!("{}/api/admin/contact/forms", srv.base_url))
            .header(header::COOKIE, &admin_cookie)
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    let _ = ed_csrf;

    // 2. Schema validation limits (reserved key, >20 fields, bad reply_to_field)
    let bad_reserved = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "bad-form",
            "title": "Bad",
            "schema": {
                "version": 1,
                "fields": [{ "key": "nonce", "label": "Nonce", "kind": "text", "required": true }]
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_reserved.status(), 422);

    let too_many_fields: Vec<Value> = (1..=21)
        .map(|i| json!({ "key": format!("f_{i}"), "label": format!("F{i}"), "kind": "text", "required": false }))
        .collect();
    let bad_count = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "too-many",
            "title": "Too many",
            "schema": { "version": 1, "fields": too_many_fields }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_count.status(), 422);

    // 3. Create valid form
    let create_resp = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "lien-he",
            "title": "Lien he",
            "schema": {
                "version": 1,
                "reply_to_field": "email",
                "fields": [
                    { "key": "name", "label": "Ho ten", "kind": "text", "required": true },
                    { "key": "email", "label": "Email", "kind": "email", "required": true },
                    { "key": "topic", "label": "Chu de", "kind": "select", "required": false, "options": ["Sales", "Support"] },
                    { "key": "message", "label": "Noi dung", "kind": "textarea", "required": true },
                    { "key": "agree", "label": "Dong y", "kind": "checkbox", "required": true },
                    { "key": "newsletter", "label": "Nhan tin", "kind": "checkbox", "required": false }
                ]
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_resp.status(), 201);
    let form_json: Value = create_resp.json().await.unwrap();
    let form_id = form_json["id"].as_i64().unwrap();
    let form_ver = form_json["version"].as_i64().unwrap();

    // 4. Strict Origin & Content-Type checks
    let no_origin = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!("form_version={form_ver}&nonce={}", hex_nonce(1)))
        .send()
        .await
        .unwrap();
    assert_eq!(no_origin.status(), 403);

    let null_origin = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, "null")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!("form_version={form_ver}&nonce={}", hex_nonce(1)))
        .send()
        .await
        .unwrap();
    assert_eq!(null_origin.status(), 403);

    let foreign_origin = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, "https://evil.example")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!("form_version={form_ver}&nonce={}", hex_nonce(1)))
        .send()
        .await
        .unwrap();
    assert_eq!(foreign_origin.status(), 403);

    let bad_ct = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/json")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_ct.status(), 415);

    // 5. Validation & stale version checks (these also count in rate limit; use different form or stay <=5/min)
    // Wait: let's test stale version & validation first, then check rate limit on a 2nd form so we stay clean!
    let stale_ver = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "form_version={}&nonce={}&name=A&email=a@example.com&message=Hi&agree=true",
            form_ver + 9,
            hex_nonce(2)
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(stale_ver.status(), 409);

    let bad_checkbox = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "form_version={form_ver}&nonce={}&name=A&email=a@example.com&message=Hi&agree=yes",
            hex_nonce(3)
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_checkbox.status(), 422);

    // 6. Valid submission + dedup + differing payload 409 + honeypot
    let valid_body = format!(
        "form_version={form_ver}&nonce={}&name=Nguyen+Van+A&email=user@example.com&topic=Sales&message=Dong+1%0D%0ADong+2&agree=true",
        hex_nonce(4)
    );
    let ok_submit = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(valid_body.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(ok_submit.status(), 303);
    assert_eq!(
        ok_submit.headers().get(header::LOCATION).unwrap(),
        "/api/public/contact/received"
    );

    let received_page = client
        .get(format!("{}/api/public/contact/received", srv.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(received_page.status(), 200);
    assert_eq!(
        received_page.headers().get("x-robots-tag").unwrap(),
        "noindex"
    );

    // Duplicate same nonce + same payload -> 303 without duplicating row
    let dup_same = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(valid_body)
        .send()
        .await
        .unwrap();
    assert_eq!(dup_same.status(), 303);

    // Same nonce + different payload -> 409
    let dup_diff = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "form_version={form_ver}&nonce={}&name=Other&email=user@example.com&message=Hi&agree=true",
            hex_nonce(4)
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(dup_diff.status(), 409);

    // Verify only 1 submission persisted
    let subs: Value = client
        .get(format!(
            "{}/api/admin/contact/submissions?form_id={form_id}",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(subs.as_array().unwrap().len(), 1);
    let sub_id = subs[0]["id"].as_i64().unwrap();

    let detail: Value = client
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
    assert_eq!(detail["values"]["message"], "Dong 1\nDong 2");
    assert_eq!(detail["values"]["newsletter"], false);
    assert_eq!(detail["reply_to_email"], "user@example.com");

    // 7. Edit form schema -> old submission retains original schema snapshot; form delete -> 409
    let upd_form = client
        .put(format!(
            "{}/api/admin/contact/forms/{form_id}",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, format!("\"v{form_ver}\""))
        .json(&json!({
            "slug": "lien-he",
            "title": "Lien he moi",
            "status": "active",
            "schema": {
                "version": 1,
                "fields": [
                    { "key": "name", "label": "Ten moi", "kind": "text", "required": true }
                ]
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(upd_form.status(), 200);
    let new_ver = upd_form.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    let detail_after: Value = client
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
    assert_eq!(
        detail_after["schema_snapshot"]["fields"][0]["label"],
        "Ho ten"
    );

    let del_blocked = client
        .delete(format!(
            "{}/api/admin/contact/forms/{form_id}",
            srv.base_url
        ))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .header(header::IF_MATCH, format!("\"v{new_ver}\""))
        .send()
        .await
        .unwrap();
    assert_eq!(del_blocked.status(), 409);

    // 8. Rate limit test on a 2nd form (5/min, 6th -> 429 + Retry-After, forged X-Forwarded-For ignored)
    let form2: Value = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "slug": "rate-test",
            "title": "Rate Test",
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
    let form2_id = form2["id"].as_i64().unwrap();
    let form2_ver = form2["version"].as_i64().unwrap();

    for i in 1..=5u8 {
        let r = client
            .post(format!("{}/api/public/contact/{form2_id}", srv.base_url))
            .header(header::ORIGIN, &srv.base_url)
            .header("X-Forwarded-For", format!("203.0.113.{i}"))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(format!(
                "form_version={form2_ver}&nonce={}&name=User{i}",
                hex_nonce(10 + i)
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 303);
    }
    let sixth = client
        .post(format!("{}/api/public/contact/{form2_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header("X-Forwarded-For", "198.51.100.99")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "form_version={form2_ver}&nonce={}&name=User6",
            hex_nonce(99)
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(sixth.status(), 429);
    assert!(sixth.headers().get(header::RETRY_AFTER).is_some());

    // 9. Explicit submission delete -> 204, then form1 delete -> 204
    assert_eq!(
        client
            .delete(format!(
                "{}/api/admin/contact/submissions/{sub_id}",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .send()
            .await
            .unwrap()
            .status(),
        204
    );
    assert_eq!(
        client
            .delete(format!(
                "{}/api/admin/contact/forms/{form_id}",
                srv.base_url
            ))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, format!("\"v{new_ver}\""))
            .send()
            .await
            .unwrap()
            .status(),
        204
    );
}

#[tokio::test]
async fn s02_remote_contact_forms_crud_mcp_and_sheet_secret_guard() {
    let srv = spawn_server().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let ((admin_cookie, admin_csrf), (ed_cookie, _ed_csrf)) =
        setup_admin_and_editor(&client, &srv.base_url).await;

    let pat_resp = client
        .post(format!("{}/api/admin/tokens", srv.base_url))
        .header(header::COOKIE, &admin_cookie)
        .header("X-CSRF-Token", &admin_csrf)
        .json(&json!({
            "name": "Contact Forms Agent",
            "preset": "full_stack_developer"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(pat_resp.status(), 201);
    let token = pat_resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    // Role::Editor Cookie must receive 403 on new Admin-guarded /api/v1/contact/forms
    assert_eq!(
        client
            .get(format!("{}/api/v1/contact/forms", srv.base_url))
            .header(header::COOKIE, &ed_cookie)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );

    // 1. REST /api/v1/contact/forms CRUD + ETag / If-Match 428 & 412
    let create_res = client
        .post(format!("{}/api/v1/contact/forms", srv.base_url))
        .bearer_auth(&token)
        .json(&json!({
            "slug": "remote-quote",
            "title": "Remote Quote",
            "schema": {
                "version": 1,
                "fields": [
                    { "key": "name", "label": "Name", "kind": "text", "required": true },
                    { "key": "email", "label": "Email", "kind": "email", "required": true }
                ],
                "reply_to_field": "email"
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_res.status(), 201);
    assert_eq!(create_res.headers().get(header::ETAG).unwrap(), "\"v1\"");
    let created: Value = create_res.json().await.unwrap();
    let form_id = created["id"].as_i64().unwrap();
    assert_eq!(created["has_sheet_config"], false);

    // Missing If-Match -> 428
    assert_eq!(
        client
            .put(format!("{}/api/v1/contact/forms/{form_id}", srv.base_url))
            .bearer_auth(&token)
            .json(&json!({
                "slug": "remote-quote",
                "title": "Remote Quote V2",
                "schema": { "version": 1, "fields": [{ "key": "name", "label": "Name", "kind": "text", "required": true }] }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        428
    );

    // Stale If-Match -> 412
    assert_eq!(
        client
            .put(format!("{}/api/v1/contact/forms/{form_id}", srv.base_url))
            .bearer_auth(&token)
            .header(header::IF_MATCH, "\"v99\"")
            .json(&json!({
                "slug": "remote-quote",
                "title": "Remote Quote V2",
                "schema": { "version": 1, "fields": [{ "key": "name", "label": "Name", "kind": "text", "required": true }] }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        412
    );

    // Valid PUT -> 200 & version 2
    let upd_res = client
        .put(format!("{}/api/v1/contact/forms/{form_id}", srv.base_url))
        .bearer_auth(&token)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({
            "slug": "remote-quote",
            "title": "Remote Quote V2",
            "schema": { "version": 1, "fields": [{ "key": "name", "label": "Name", "kind": "text", "required": true }] }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(upd_res.status(), 200);
    assert_eq!(upd_res.headers().get(header::ETAG).unwrap(), "\"v2\"");

    // Attach Google Sheets config via Admin Cookie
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
                "enabled": true,
                "webhook_url": "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec",
                "sheet_name": "Remote",
                "secret_update": { "mode": "replace", "value": "remote_sheets_secret_xyz" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );

    let got: Value = client
        .get(format!("{}/api/v1/contact/forms/{form_id}", srv.base_url))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(got["has_sheet_config"], true);
    assert!(got.get("secret_ref").is_none());
    assert!(got.get("webhook_url").is_none());

    // Bearer delete must be rejected when Google Sheets config is attached
    assert_eq!(
        client
            .delete(format!("{}/api/v1/contact/forms/{form_id}", srv.base_url))
            .bearer_auth(&token)
            .header(header::IF_MATCH, "\"v2\"")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );

    // 2. MCP Contact Forms tools (list, create, update requires explicit version, delete)
    let mcp_create: Value = client
        .post(format!("{}/mcp", srv.base_url))
        .bearer_auth(&token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "create_contact_form",
                "arguments": {
                    "slug": "mcp-lead",
                    "title": "MCP Lead",
                    "schema": { "version": 1, "fields": [{ "key": "email", "label": "Email", "kind": "email", "required": true }], "reply_to_field": "email" }
                }
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mcp_create["result"]["isError"], false);
    let mcp_form: Value =
        serde_json::from_str(mcp_create["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let mcp_form_id = mcp_form["id"].as_i64().unwrap();

    // Missing explicit version must error instead of defaulting to 1
    let mcp_missing_ver: Value = client
        .post(format!("{}/mcp", srv.base_url))
        .bearer_auth(&token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "update_contact_form",
                "arguments": {
                    "id": mcp_form_id,
                    "slug": "mcp-lead",
                    "title": "No Version",
                    "schema": { "version": 1, "fields": [{ "key": "email", "label": "Email", "kind": "email", "required": true }] }
                }
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mcp_missing_ver["result"]["isError"], true);

    let mcp_del_sheet: Value = client
        .post(format!("{}/mcp", srv.base_url))
        .bearer_auth(&token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "delete_contact_form",
                "arguments": { "id": form_id, "version": 2 }
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mcp_del_sheet["result"]["isError"], true);

    let mcp_del_clean: Value = client
        .post(format!("{}/mcp", srv.base_url))
        .bearer_auth(&token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "delete_contact_form",
                "arguments": { "id": mcp_form_id, "version": 1 }
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mcp_del_clean["result"]["isError"], false);

    // Cookie Admin deletes sheet-backed form -> 204 & secret blob removed
    assert_eq!(
        client
            .delete(format!("{}/api/v1/contact/forms/{form_id}", srv.base_url))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::IF_MATCH, "\"v2\"")
            .send()
            .await
            .unwrap()
            .status(),
        204
    );
    let secrets_dir = srv.site_root.join("database/secrets/smtp");
    let remaining_secrets = fs::read_dir(&secrets_dir)
        .ok()
        .map(|rd| rd.filter_map(|e| e.ok()).count())
        .unwrap_or(0);
    assert_eq!(remaining_secrets, 0);
}
