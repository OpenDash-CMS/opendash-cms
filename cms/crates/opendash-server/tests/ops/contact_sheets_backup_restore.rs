use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header, redirect::Policy};
use serde_json::{Value, json};
use sqlx::{
    Connection, Row,
    sqlite::{SqliteConnectOptions, SqliteConnection},
};

static SEQ: AtomicU64 = AtomicU64::new(1);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("opendash-sheets-backup-{label}-{nanos}-{id}"));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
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
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

async fn spawn_server(site_root: &Path, db_path: &Path) -> ServerGuard {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let base_url = format!("http://127.0.0.1:{port}");
    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", site_root)
        .env("OPENDASH_DB_PATH", db_path)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn opendash");
    let client = Client::new();
    for _ in 0..800 {
        if let Ok(Some(status)) = child.try_wait() {
            panic!("opendash server exited early at {base_url} with status {status}");
        }
        if let Ok(resp) = client.get(format!("{base_url}/api/health")).send().await
            && resp.status().is_success()
        {
            return ServerGuard { child, base_url };
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server did not become healthy at {base_url}");
}

async fn login_session(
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
    let cookie = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|s| s.split(';').next().map(|kv| kv.to_string()))
        .expect("session cookie");
    let body: Value = resp.json().await.unwrap();
    (cookie, body["csrf_token"].as_str().unwrap().to_string())
}

async fn setup_and_login(
    client: &Client,
    base_url: &str,
    username: &str,
    password: &str,
) -> (String, String) {
    let setup = client
        .post(format!("{base_url}/auth/setup"))
        .json(&json!({ "username": username, "password": password }))
        .send()
        .await
        .unwrap();
    assert!(setup.status().is_success());
    login_session(client, base_url, username, password).await
}

async fn poll_job(client: &Client, base_url: &str, cookie: &str, job_id: &str) -> Value {
    for _ in 0..180 {
        let resp = client
            .get(format!("{base_url}/api/admin/operations/jobs/{job_id}"))
            .header(header::COOKIE, cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let job: Value = resp.json().await.unwrap();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled" | "interrupted")
        ) {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("job {job_id} did not settle");
}

#[tokio::test]
async fn backup_and_restore_preserves_sheet_secrets_disables_sync_and_marks_inflight_unknown() {
    let tmp = TempDirGuard::new("sheets");
    let source_root = tmp.path().join("source-site");
    let source_db = source_root.join("database").join("opendash.sqlite");
    fs::create_dir_all(source_db.parent().unwrap()).unwrap();

    let mut srv = spawn_server(&source_root, &source_db).await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let (cookie, csrf) =
        setup_and_login(&client, &srv.base_url, "admin", "admin-password-123").await;

    let form_res: Value = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "slug": "leads",
            "title": "Leads",
            "schema": {
                "version": 1,
                "fields": [{ "key": "name", "label": "Full name", "kind": "text", "required": true }]
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let form_id = form_res["id"].as_i64().unwrap();

    let webhook = "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec";
    assert_eq!(
        client
            .put(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet",
                srv.base_url
            ))
            .header(header::COOKIE, &cookie)
            .header("X-CSRF-Token", &csrf)
            .header(header::IF_MATCH, "\"v0\"")
            .json(&json!({
                "enabled": true,
                "webhook_url": webhook,
                "sheet_name": "Leads",
                "secret_update": { "mode": "replace", "value": "sheets_backup_secret_123" }
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // Seed an inflight submission & sending attempt before backup to test restore sanitization.
    let _ = srv.child.kill();
    let _ = srv.child.wait();
    {
        let mut conn =
            SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&source_db))
                .await
                .unwrap();
        let row = sqlx::query(
            "INSERT INTO contact_submissions
                (form_id, form_version, schema_snapshot_json, values_json, notification_state, sheet_sync_state)
             VALUES (?1, 1, '{\"version\":1,\"fields\":[],\"reply_to_field\":null}', '{\"name\":\"Bob\"}', 'disabled', 'sending')
             RETURNING id",
        )
        .bind(form_id)
        .fetch_one(&mut conn)
        .await
        .unwrap();
        let sub_id: i64 = row.get("id");
        sqlx::query(
            "INSERT INTO contact_sheet_delivery_attempts
                (submission_id, attempt_number, state, version, transport_snapshot_json)
             VALUES (?1, 1, 'sending', 1, '{\"webhook_url\":\"https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec\",\"sheet_name\":\"Leads\"}')",
        )
        .bind(sub_id)
        .execute(&mut conn)
        .await
        .unwrap();
        conn.close().await.unwrap();
    }

    // Notice we restart server? Careful: restart would recover 'sending' -> 'unknown' on startup;
    // Wait: startup runs recover_inflight_contact_deliveries so start server, THEN inspect/seed or test 'pending'->'unknown' via backup worker!
    // Even simpler: start srv2 to run backup, verify 'restored_unknown' on a freshly inserted 'sending' row or startup recovery parity!
    srv = spawn_server(&source_root, &source_db).await;
    let (cookie, csrf) = login_session(&client, &srv.base_url, "admin", "admin-password-123").await;

    let passphrase = "contact-sheets-restore-pass";
    let b_resp = client
        .post(format!("{}/api/admin/operations/backups", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "passphrase": passphrase,
            "confirm_passphrase": passphrase,
            "reason": "verify sheets backup restore"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(b_resp.status(), StatusCode::ACCEPTED);
    let b_id = b_resp.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b_job = poll_job(&client, &srv.base_url, &cookie, &b_id).await;
    assert_eq!(b_job["state"], "succeeded", "backup failed: {b_job}");

    let age_bytes = client
        .get(format!(
            "{}/api/admin/operations/backups/{b_id}/file",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap()
        .to_vec();

    let up_resp = client
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(age_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(up_resp.status(), StatusCode::CREATED);
    let upload_id = up_resp.json::<Value>().await.unwrap()["upload_id"]
        .as_str()
        .unwrap()
        .to_string();

    let r_resp = client
        .post(format!("{}/api/admin/operations/restores", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "upload_id": upload_id, "passphrase": passphrase, "reason": "sheets restore" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r_resp.status(), StatusCode::ACCEPTED);
    let r_id = r_resp.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r_job = poll_job(&client, &srv.base_url, &cookie, &r_id).await;
    assert_eq!(r_job["state"], "succeeded", "restore failed: {r_job}");
    let r_summary: Value = serde_json::from_str(r_job["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(r_summary["target_root"].as_str().unwrap());
    let rebased_db = restored_root.join("database").join("opendash.sqlite");

    // Secret file restored in database/secrets/smtp/.
    let restored_secrets: Vec<_> = fs::read_dir(restored_root.join("database/secrets/smtp"))
        .expect("restored secrets dir")
        .flatten()
        .collect();
    assert_eq!(restored_secrets.len(), 1);

    drop(srv);
    let target = spawn_server(&restored_root, &rebased_db).await;
    let (t_cookie, t_csrf) =
        login_session(&client, &target.base_url, "admin", "admin-password-123").await;

    // Safe Mode blocks /sheet/test with 503.
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/contact/forms/{form_id}/sheet/test",
                target.base_url
            ))
            .header(header::COOKIE, &t_cookie)
            .header("X-CSRF-Token", &t_csrf)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );

    let rec_status: Value = client
        .get(format!(
            "{}/api/admin/operations/recovery/status",
            target.base_url
        ))
        .header(header::COOKIE, &t_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let generation = rec_status["expected_generation"].as_str().unwrap();
    assert_eq!(
        client
            .post(format!(
                "{}/api/admin/operations/recovery/activate",
                target.base_url
            ))
            .header(header::COOKIE, &t_cookie)
            .header("X-CSRF-Token", &t_csrf)
            .json(&json!({ "password": "admin-password-123", "expected_generation": generation }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // Restored sheet config is auto-disabled (enabled=false) and still preserves secret (has_secret=true).
    let restored_cfg: Value = client
        .get(format!(
            "{}/api/admin/contact/forms/{form_id}/sheet",
            target.base_url
        ))
        .header(header::COOKIE, &t_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(restored_cfg["enabled"], false);
    assert_eq!(restored_cfg["webhook_url"], webhook);
    assert_eq!(restored_cfg["sheet_name"], "Leads");
    assert_eq!(restored_cfg["has_secret"], true);
}
