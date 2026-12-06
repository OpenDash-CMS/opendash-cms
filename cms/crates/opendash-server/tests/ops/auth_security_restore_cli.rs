#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

use harness::*;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

#[tokio::test]
async fn backup_restore_preserves_2fa_secrets_and_cli_recovers_offline() {
    let tmp = TempDirGuard::new("restore-cli");
    let source_root = tmp.path().join("src");
    let source_db = source_root.join("database/opendash.sqlite");
    fs::create_dir_all(source_db.parent().unwrap()).unwrap();
    let srv = spawn_server(&source_root, &source_db).await;
    let client = http_client();

    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/auth/setup", srv.base_url),
            None,
            None,
            None,
            &[],
            Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
        )
        .await
        .0,
        StatusCode::CREATED
    );
    let (cookie, csrf, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "Chrome",
    )
    .await;

    let (_, _, setup_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/setup", srv.base_url),
        Some(&cookie),
        Some(&csrf),
        None,
        &[],
        Some(json!({ "current_password": "AdminPassword123!" })),
    )
    .await;
    let (_, _, conf_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/confirm", srv.base_url),
        Some(&cookie),
        Some(&csrf),
        None,
        &[],
        Some(json!({ "code": totp_now(setup_v["secret_base32"].as_str().unwrap()) })),
    )
    .await;
    let recovery_code = conf_v["recovery_codes"][1].as_str().unwrap().to_string();
    assert_eq!(
        fs::read_dir(source_root.join("database/secrets/auth"))
            .unwrap()
            .count(),
        1
    );

    // Offline CLI fails cleanly while server holds SiteCoordinator lock
    let lock_fail = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args(["auth", "reset-2fa", "--username", "admin"])
        .env("OPENDASH_SITE_ROOT", &source_root)
        .env("OPENDASH_DB_PATH", &source_db)
        .output()
        .unwrap();
    assert!(!lock_fail.status.success());

    // Backup & Restore into a fresh root preserves 2FA + AuthSecret while wiping ephemeral sessions
    let pass = "backup-auth-passphrase-123";
    let (bs, _, bv) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/operations/backups", srv.base_url),
        Some(&cookie),
        Some(&csrf),
        None,
        &[],
        Some(json!({ "passphrase": pass, "confirm_passphrase": pass, "reason": "2fa backup" })),
    )
    .await;
    assert_eq!(bs, StatusCode::ACCEPTED);
    let bid = bv["id"].as_str().unwrap().to_string();
    loop {
        let (_, _, job) = req_json(
            &client,
            Method::GET,
            &format!("{}/api/admin/operations/jobs/{bid}", srv.base_url),
            Some(&cookie),
            None,
            None,
            &[],
            None,
        )
        .await;
        if job["state"] == "succeeded" {
            break;
        }
        assert_ne!(job["state"], "failed", "backup failed: {job}");
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    let bytes = client
        .get(format!(
            "{}/api/admin/operations/backups/{bid}/file",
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
    let up_v: Value = client
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(bytes)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let (_, _, rv) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/operations/restores", srv.base_url),
        Some(&cookie),
        Some(&csrf),
        None,
        &[],
        Some(
            json!({ "upload_id": up_v["upload_id"], "passphrase": pass, "reason": "2fa restore" }),
        ),
    )
    .await;
    let rid = rv["id"].as_str().unwrap().to_string();
    let rjob = loop {
        let (_, _, job) = req_json(
            &client,
            Method::GET,
            &format!("{}/api/admin/operations/jobs/{rid}", srv.base_url),
            Some(&cookie),
            None,
            None,
            &[],
            None,
        )
        .await;
        if job["state"] == "succeeded" {
            break job;
        }
        assert_ne!(job["state"], "failed", "restore failed: {job}");
        tokio::time::sleep(Duration::from_millis(80)).await;
    };
    let rsum: Value = serde_json::from_str(rjob["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(rsum["target_root"].as_str().unwrap());
    let restored_db = restored_root.join("database/opendash.sqlite");
    assert_eq!(
        fs::read_dir(restored_root.join("database/secrets/auth"))
            .unwrap()
            .count(),
        1
    );
    drop(srv);

    // Restored instance invalidates old session and preserves 2FA + recovery code login
    let srv2 = spawn_server(&restored_root, &restored_db).await;
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv2.base_url),
            Some(&cookie),
            None,
            None,
            &[],
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let (_, _, ch) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/login", srv2.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(ch["mfa_required"], true);
    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/auth/login/2fa", srv2.base_url),
            None,
            None,
            None,
            &[],
            Some(json!({ "challenge_token": ch["challenge_token"], "code": recovery_code })),
        )
        .await
        .0,
        StatusCode::OK
    );

    // Offline CLI recovery on source_root clears 2FA and resets password cleanly
    let cli_2fa = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args(["auth", "reset-2fa", "--username", "admin"])
        .env("OPENDASH_SITE_ROOT", &source_root)
        .env("OPENDASH_DB_PATH", &source_db)
        .output()
        .unwrap();
    assert!(
        cli_2fa.status.success(),
        "{}",
        String::from_utf8_lossy(&cli_2fa.stderr)
    );

    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args([
            "auth",
            "reset-password",
            "--username",
            "admin",
            "--password-stdin",
        ])
        .env("OPENDASH_SITE_ROOT", &source_root)
        .env("OPENDASH_DB_PATH", &source_db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"CliRecoveredPass123!\n")
        .unwrap();
    let pw_out = child.wait_with_output().unwrap();
    assert!(
        pw_out.status.success(),
        "{}",
        String::from_utf8_lossy(&pw_out.stderr)
    );

    drop(srv2);
    let srv3 = spawn_server(&source_root, &source_db).await;
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv3.base_url),
            Some(&cookie),
            None,
            None,
            &[],
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let (ok_l, _, ok_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/login", srv3.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "CliRecoveredPass123!" })),
    )
    .await;
    assert_eq!(ok_l, StatusCode::OK);
    assert_eq!(ok_v["mfa_required"], false);
}
