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
    let site_root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("opendash-multi-provider-{nanos}"));
    fs::create_dir_all(&site_root).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn opendash server");

    let base_url = format!("http://127.0.0.1:{port}");
    let client = Client::new();
    for _ in 0..800 {
        if let Ok(Some(status)) = child.try_wait() {
            panic!("opendash server exited early with status {status}");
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

fn extract_cookies(headers: &header::HeaderMap) -> String {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_string())
        .collect::<Vec<_>>()
        .join("; ")
}

async fn setup_admin(client: &Client, base_url: &str) -> (String, String) {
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
    let cookie = extract_cookies(login.headers());
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    (cookie, csrf)
}

async fn setup_home_with_form(client: &Client, base: &str, cookie: &str, csrf: &str) -> (i64, i64) {
    let form_resp: Value = client
        .post(format!("{base}/api/admin/contact/forms"))
        .header(header::COOKIE, cookie)
        .header("X-CSRF-Token", csrf)
        .json(&json!({
            "slug": "multi-provider",
            "title": "Multi Provider",
            "schema": {
                "version": 1,
                "reply_to_field": "email",
                "fields": [
                    { "key": "name", "label": "Ho ten", "kind": "text", "required": true },
                    { "key": "email", "label": "Email", "kind": "email", "required": true }
                ]
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let form_id = form_resp["id"].as_i64().unwrap();
    let form_ver = form_resp["version"].as_i64().unwrap();

    let created = client
        .post(format!("{base}/api/admin/content-types/page/entries"))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, base)
        .header("X-CSRF-Token", csrf)
        .json(&json!({ "title": "Home", "slug": "home", "values": { "body": "Home" } }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status().as_u16(), 201);
    let entry: Value = created.json().await.unwrap();
    let page_id = entry["id"].as_i64().unwrap();
    let pub_resp = client
        .post(format!(
            "{base}/api/admin/content-types/page/entries/{page_id}/publication"
        ))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, base)
        .header("X-CSRF-Token", csrf)
        .header(
            "If-Match",
            format!("\"v{}\"", entry["version"].as_i64().unwrap()),
        )
        .json(&json!({ "status": "published" }))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_resp.status().as_u16(), 200);

    let reading = client
        .get(format!("{base}/api/admin/settings/reading"))
        .header(header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(reading.status().as_u16(), 200);
    let r_etag = reading.headers()["etag"].to_str().unwrap().to_owned();
    let sel_resp = client
        .put(format!("{base}/api/admin/settings/reading"))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, base)
        .header("X-CSRF-Token", csrf)
        .header(header::IF_MATCH, r_etag)
        .json(&json!({ "homepage_page_id": page_id, "posts_page_id": null }))
        .send()
        .await
        .unwrap();
    assert_eq!(sel_resp.status().as_u16(), 200);

    let doc = json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-1",
            "block_id": "core/section",
            "children": [{
                "id": "row-1",
                "block_id": "core/row",
                "children": [{
                    "id": "col-1",
                    "block_id": "core/column",
                    "children": [{
                        "id": "el-form-1",
                        "block_id": "core/contact-form",
                        "props": { "form_id": form_id.to_string(), "submit_label": "Gui" }
                    }]
                }]
            }]
        }]
    });
    let hp_put = client
        .put(format!("{base}/api/admin/entries/page/{page_id}/builder"))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, base)
        .header("X-CSRF-Token", csrf)
        .header("If-Match", "\"v2\"")
        .json(&doc)
        .send()
        .await
        .unwrap();
    assert_eq!(hp_put.status().as_u16(), 200);
    (form_id, form_ver)
}

async fn put_settings(
    client: &Client,
    base: &str,
    cookie: &str,
    csrf: &str,
    version: i64,
    payload: Value,
) -> reqwest::Response {
    client
        .put(format!("{base}/api/admin/settings/smtp"))
        .header(header::COOKIE, cookie)
        .header("X-CSRF-Token", csrf)
        .header(header::IF_MATCH, format!("\"v{version}\""))
        .json(&payload)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn multi_provider_settings_guards_and_attempt_provider() {
    let srv = spawn_server().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let (cookie, csrf) = setup_admin(&client, &srv.base_url).await;

    // 1. Initial GET defaults to smtp with empty provider_config and no secret leakage.
    let initial: Value = client
        .get(format!("{}/api/admin/settings/smtp", srv.base_url))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(initial["enabled"], false);
    assert_eq!(initial["provider"], "smtp");
    assert_eq!(
        initial["provider_config"],
        json!({ "mailgun_domain": "", "mailgun_region": "us" })
    );
    assert_eq!(initial["has_password"], false);
    assert!(initial.get("secret_ref").is_none());
    let ver1 = initial["version"].as_i64().unwrap();

    // 2. Enabling Resend without API key fails 400; whitespace/CRLF key fails 400 with no orphan files.
    let no_key = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver1,
        json!({
            "enabled": true,
            "provider": "resend",
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "keep" }
        }),
    )
    .await;
    assert_eq!(no_key.status(), 400);

    let bad_key = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver1,
        json!({
            "enabled": true,
            "provider": "resend",
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "replace", "value": "bad key\r\n" }
        }),
    )
    .await;
    assert_eq!(bad_key.status(), 400);
    let secrets_dir = srv.site_root.join("database").join("secrets").join("smtp");
    let count_secrets = fs::read_dir(&secrets_dir)
        .map(|rd| rd.flatten().count())
        .unwrap_or(0);
    assert_eq!(count_secrets, 0);

    // 3. Populate SMTP columns first, then switch to Resend omitting SMTP fields -> preserved!
    let save_smtp = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver1,
        json!({
            "enabled": false,
            "provider": "smtp",
            "host": "smtp.legacy.example",
            "port": 2525,
            "tls_mode": "starttls",
            "username": "legacy-user",
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "keep" }
        }),
    )
    .await;
    assert_eq!(save_smtp.status(), 200);
    let ver_smtp = save_smtp.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    let save_resend = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver_smtp,
        json!({
            "enabled": true,
            "provider": "resend",
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "replace", "value": "re_test_1234567890" }
        }),
    )
    .await;
    assert_eq!(save_resend.status(), 200);
    let resend_json: Value = save_resend.json().await.unwrap();
    assert_eq!(resend_json["provider"], "resend");
    assert_eq!(resend_json["has_password"], true);
    assert_eq!(resend_json["host"], "smtp.legacy.example");
    assert_eq!(resend_json["port"], 2525);
    assert_eq!(resend_json["username"], "legacy-user");
    assert!(resend_json.get("secret_ref").is_none());
    let ver2 = resend_json["version"].as_i64().unwrap();

    // 4. Stale If-Match returns 409 before cross-provider check; current If-Match + keep returns 400.
    let stale_switch = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver1,
        json!({
            "enabled": true,
            "provider": "mailgun",
            "provider_config": { "mailgun_domain": "mg.example.com", "mailgun_region": "us" },
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "keep" }
        }),
    )
    .await;
    assert_eq!(stale_switch.status(), 409);

    let keep_switch = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver2,
        json!({
            "enabled": true,
            "provider": "mailgun",
            "provider_config": { "mailgun_domain": "mg.example.com", "mailgun_region": "us" },
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "keep" }
        }),
    )
    .await;
    assert_eq!(keep_switch.status(), 400);

    // 5. Stray mailgun fields on non-Mailgun rejected (400).
    let stray_cfg = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver2,
        json!({
            "enabled": true,
            "provider": "resend",
            "provider_config": { "mailgun_domain": "mg.example.com", "mailgun_region": "us" },
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "keep" }
        }),
    )
    .await;
    assert_eq!(stray_cfg.status(), 400);

    // 6. Switch to Mailgun (domain normalized lowercase, EU region) + new secret.
    let mg_put = put_settings(
        &client,
        &srv.base_url,
        &cookie,
        &csrf,
        ver2,
        json!({
            "enabled": true,
            "provider": "mailgun",
            "provider_config": { "mailgun_domain": "MG.Example.com", "mailgun_region": "eu" },
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "replace", "value": "mg-test-secret-key" }
        }),
    )
    .await;
    assert_eq!(mg_put.status(), 200);
    let mg_json: Value = mg_put.json().await.unwrap();
    assert_eq!(mg_json["provider"], "mailgun");
    assert_eq!(
        mg_json["provider_config"]["mailgun_domain"],
        "mg.example.com"
    );
    assert_eq!(mg_json["provider_config"]["mailgun_region"], "eu");
    assert_eq!(mg_json["host"], "smtp.legacy.example");

    // 7. Submit public form -> notification attempt records provider="mailgun" without leaking secret.
    let (form_id, form_ver) = setup_home_with_form(&client, &srv.base_url, &cookie, &csrf).await;
    let home_html = client
        .get(format!("{}/", srv.base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let marker = "name=\"nonce\" value=\"";
    let n_start = home_html.find(marker).unwrap() + marker.len();
    let n_end = n_start + home_html[n_start..].find('"').unwrap();
    let nonce = &home_html[n_start..n_end];

    tokio::time::sleep(Duration::from_millis(3100)).await;
    let submit_resp = client
        .post(format!("{}/api/public/contact/{form_id}", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "form_version={form_ver}&nonce={nonce}&name=Ada&email=ada@example.com"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(submit_resp.status(), 303);

    let subs: Vec<Value> = client
        .get(format!("{}/api/admin/contact/submissions", srv.base_url))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sub_id = subs[0]["id"].as_i64().unwrap();

    let mut attempt = Value::Null;
    for _ in 0..150 {
        let det: Value = client
            .get(format!(
                "{}/api/admin/contact/submissions/{sub_id}",
                srv.base_url
            ))
            .header(header::COOKIE, &cookie)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if let Some(att) = det["notification_attempts"]
            .as_array()
            .and_then(|a| a.first())
            && att["state"] != "sending"
        {
            attempt = att.clone();
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_ne!(attempt, Value::Null, "notification attempt did not finish");
    assert_eq!(attempt["provider"], "mailgun");
    assert!(matches!(
        attempt["state"].as_str(),
        Some("failed" | "unknown")
    ));
    assert!(attempt.get("secret_ref").is_none());
    assert!(attempt.get("transport_snapshot_json").is_none());
    if let Some(diag) = attempt["diagnostic_code"].as_str() {
        assert!(!diag.contains("mg-test-secret-key"));
    }
}
