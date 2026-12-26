#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::fs;

use harness::*;
use reqwest::{StatusCode, header};
use serde_json::{Value, json};

#[tokio::test]
async fn sec18_sec19_public_contact_and_admin_security_headers() {
    let tmp = TempDirGuard::new("sec-b2-headers");
    let root = tmp.path().join("site");
    let db_path = root.join("database/opendash.sqlite");
    fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let srv = spawn_server(&root, &db_path).await;
    let client = http_client();

    let (st, _, _) = req_json(
        &client,
        reqwest::Method::POST,
        &format!("{}/auth/setup", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let pub_resp = client
        .get(format!("{}/", srv.base_url))
        .send()
        .await
        .expect("public home");
    assert_eq!(
        pub_resp
            .headers()
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("SAMEORIGIN"),
        "public HTML must include X-Frame-Options: SAMEORIGIN"
    );
    assert_eq!(
        pub_resp
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    let contact_resp = client
        .get(format!("{}/api/public/contact/received", srv.base_url))
        .send()
        .await
        .expect("contact received");
    assert_eq!(contact_resp.status(), StatusCode::OK);
    assert_eq!(
        contact_resp
            .headers()
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("SAMEORIGIN")
    );
    assert_eq!(
        contact_resp
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    let admin_resp = client
        .get(format!("{}/admin/", srv.base_url))
        .send()
        .await
        .expect("admin index");
    assert_eq!(admin_resp.status(), StatusCode::OK);
    let admin_csp = admin_resp
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .and_then(|v| v.to_str().ok())
        .expect("admin CSP header");
    let script_src = admin_csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("script-src "))
        .expect("script-src directive");
    assert!(
        !script_src.contains("unsafe-inline") && !script_src.contains("blob:"),
        "admin script-src must exclude 'unsafe-inline' and blob:: {script_src}"
    );
    let worker_src = admin_csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("worker-src "))
        .expect("worker-src directive");
    assert!(worker_src.contains("blob:"), "{worker_src}");
}

#[tokio::test]
async fn sec16_webhook_replay_requires_valid_hmac_first() {
    let site_dir = super::hub_publisher_support::TempDirGuard::new("sec-b2-webhook");
    let secret = "whsec_sec16_replay_test";
    let srv = super::hub_publisher_support::spawn_hub_server(
        &site_dir.0,
        &[
            ("OPENDASH_HUB_MODE", "1"),
            ("OPENDASH_HUB_WEBHOOK_SECRET", secret),
        ],
        true,
    )
    .await;
    let client = reqwest::Client::new();
    let payload = serde_json::to_vec(&json!({
        "ref": "refs/tags/v1.0.0",
        "repository": { "full_name": "acme/demo-pkg" }
    }))
    .unwrap();
    let good_sig = format!(
        "sha256={}",
        super::hub_github_sync::hmac_sha256_hex(secret.as_bytes(), &payload)
    );
    let url = format!("{}/api/public/hub/github-webhook", srv.origin);

    let bad_resp = client
        .post(&url)
        .header("X-GitHub-Event", "push")
        .header("X-GitHub-Delivery", "deliv-sec16-1")
        .header("X-Hub-Signature-256", format!("sha256={}", "0".repeat(64)))
        .body(payload.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::UNAUTHORIZED);

    let first_resp = client
        .post(&url)
        .header("X-GitHub-Event", "push")
        .header("X-GitHub-Delivery", "deliv-sec16-1")
        .header("X-Hub-Signature-256", &good_sig)
        .body(payload.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(first_resp.status(), StatusCode::OK);
    let first_json: Value = first_resp.json().await.unwrap();
    assert_eq!(first_json["ok"], true);
    assert!(first_json.get("ignored").is_none());

    let replay_resp = client
        .post(&url)
        .header("X-GitHub-Event", "push")
        .header("X-GitHub-Delivery", "deliv-sec16-1")
        .header("X-Hub-Signature-256", &good_sig)
        .body(payload)
        .send()
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::OK);
    let replay_json: Value = replay_resp.json().await.unwrap();
    assert_eq!(replay_json["ignored"], true);
    assert_eq!(replay_json["reason"], "duplicate_delivery");
}

#[test]
fn sec15_normalize_github_repo_id_defaults_fail_closed() {
    assert!(
        opendash_engine::storage::hub::normalize_github_repo_id("http://127.0.0.1:9999/acme/repo")
            .is_none()
    );
    assert!(
        opendash_engine::storage::hub::normalize_github_repo_id_with_loopback(
            "http://127.0.0.1:9999/acme/repo",
            true
        )
        .is_some()
    );
}
