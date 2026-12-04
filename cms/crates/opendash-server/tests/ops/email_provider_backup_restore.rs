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
            .join(format!("opendash-email-backup-{label}-{nanos}-{id}"));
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
async fn backup_and_restore_preserves_http_mail_provider_and_secret_ref() {
    let tmp = TempDirGuard::new("resend");
    let source_root = tmp.path().join("source-site");
    let source_db = source_root.join("database").join("opendash.sqlite");
    fs::create_dir_all(source_db.parent().unwrap()).unwrap();

    let srv = spawn_server(&source_root, &source_db).await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let (cookie, csrf) =
        setup_and_login(&client, &srv.base_url, "admin", "admin-password-123").await;

    // 1. Configure Resend provider with API key stored under database/secrets/smtp/.
    let initial: Value = client
        .get(format!("{}/api/admin/settings/smtp", srv.base_url))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ver1 = initial["version"].as_i64().unwrap();

    let put_res = client
        .put(format!("{}/api/admin/settings/smtp", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, format!("\"v{ver1}\""))
        .json(&json!({
            "enabled": true,
            "provider": "resend",
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "replace", "value": "re_backup_secret_987" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(put_res.status(), StatusCode::OK);
    let src_secrets: Vec<_> = fs::read_dir(source_root.join("database/secrets/smtp"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(
        src_secrets.len(),
        1,
        "expected 1 secret file (.json or .bin)"
    );
    assert!(matches!(
        src_secrets[0].path().extension().and_then(|e| e.to_str()),
        Some("json" | "bin")
    ));

    // 2. Create backup, download archive, upload & restore into a new target root.
    let passphrase = "email-provider-restore-pass";
    let b_resp = client
        .post(format!("{}/api/admin/operations/backups", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({
            "passphrase": passphrase,
            "confirm_passphrase": passphrase,
            "reason": "verify mail secret backup restore"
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
        .json(&json!({ "upload_id": upload_id, "passphrase": passphrase, "reason": "mail test" }))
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

    // 3. Secret lives in restored database/secrets/smtp (not top-level secrets/smtp).
    let restored_secrets: Vec<_> = fs::read_dir(restored_root.join("database/secrets/smtp"))
        .expect("restored database/secrets/smtp exists")
        .flatten()
        .collect();
    assert_eq!(restored_secrets.len(), 1);
    assert!(matches!(
        restored_secrets[0]
            .path()
            .extension()
            .and_then(|e| e.to_str()),
        Some("json" | "bin")
    ));
    assert!(!restored_root.join("secrets/smtp").exists());

    // 4. Start restored site -> Safe Mode blocks test email (503) -> activate -> keep secret works!
    drop(srv);
    let target = spawn_server(&restored_root, &rebased_db).await;
    let (t_cookie, t_csrf) =
        login_session(&client, &target.base_url, "admin", "admin-password-123").await;

    let safe_test = client
        .post(format!("{}/api/admin/settings/smtp/test", target.base_url))
        .header(header::COOKIE, &t_cookie)
        .header("X-CSRF-Token", &t_csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(safe_test.status(), StatusCode::SERVICE_UNAVAILABLE);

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
    assert_eq!(rec_status["safe_mode"], true);
    assert_eq!(rec_status["smtp_enabled"], false);
    let generation = rec_status["expected_generation"].as_str().unwrap();

    let act_resp = client
        .post(format!(
            "{}/api/admin/operations/recovery/activate",
            target.base_url
        ))
        .header(header::COOKIE, &t_cookie)
        .header("X-CSRF-Token", &t_csrf)
        .json(&json!({ "password": "admin-password-123", "expected_generation": generation }))
        .send()
        .await
        .unwrap();
    assert_eq!(act_resp.status(), StatusCode::OK);

    let restored_cfg: Value = client
        .get(format!("{}/api/admin/settings/smtp", target.base_url))
        .header(header::COOKIE, &t_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(restored_cfg["enabled"], false);
    assert_eq!(restored_cfg["provider"], "resend");
    assert_eq!(restored_cfg["has_password"], true);
    let t_ver = restored_cfg["version"].as_i64().unwrap();

    let reenable = client
        .put(format!("{}/api/admin/settings/smtp", target.base_url))
        .header(header::COOKIE, &t_cookie)
        .header("X-CSRF-Token", &t_csrf)
        .header(header::IF_MATCH, format!("\"v{t_ver}\""))
        .json(&json!({
            "enabled": true,
            "provider": "resend",
            "from_address": "noreply@example.com",
            "recipient_address": "admin@example.com",
            "password_update": { "mode": "keep" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(reenable.status(), StatusCode::OK);
    let reenabled_json: Value = reenable.json().await.unwrap();
    assert_eq!(reenabled_json["enabled"], true);
    assert_eq!(reenabled_json["provider"], "resend");
    assert_eq!(reenabled_json["has_password"], true);
}
