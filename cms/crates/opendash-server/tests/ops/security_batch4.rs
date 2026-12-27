#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::fs;

use harness::*;
use reqwest::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn sec21_confirming_2fa_revokes_other_preexisting_normal_sessions() {
    let tmp = TempDirGuard::new("sec-b4-2fa-revoke");
    let root = tmp.path().join("site");
    let db_path = root.join("database/opendash.sqlite");
    fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let srv = spawn_server(&root, &db_path).await;
    let client = http_client();

    let (st, _, _) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/setup", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (cookie1, csrf1, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "sec-b4-s1",
    )
    .await;
    let (cookie2, _, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "sec-b4-s2",
    )
    .await;

    let (s_setup, _, setup_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/setup", srv.base_url),
        Some(&cookie1),
        Some(&csrf1),
        None,
        &[],
        Some(json!({ "current_password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(s_setup, StatusCode::OK);
    let sec_b32 = setup_v["secret_base32"].as_str().unwrap().to_owned();
    let code = totp_now(&sec_b32);

    let (s_conf, _, _) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/confirm", srv.base_url),
        Some(&cookie1),
        Some(&csrf1),
        None,
        &[],
        Some(json!({ "code": code })),
    )
    .await;
    assert_eq!(s_conf, StatusCode::OK);

    let (s1, _, _) = req_json(
        &client,
        Method::GET,
        &format!("{}/auth/me", srv.base_url),
        Some(&cookie1),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(
        s1,
        StatusCode::OK,
        "confirming session must stay active after 2FA enrollment"
    );

    let (s2, _, _) = req_json(
        &client,
        Method::GET,
        &format!("{}/auth/me", srv.base_url),
        Some(&cookie2),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(
        s2,
        StatusCode::UNAUTHORIZED,
        "pre-existing normal session must be revoked when 2FA is confirmed"
    );
}

#[test]
fn sec26_canonicalize_commerce_catalog_query_returns_none_when_oversized() {
    assert_eq!(
        opendash_engine::cache::canonicalize_commerce_catalog_query(None),
        Some(String::new())
    );
    assert_eq!(
        opendash_engine::cache::canonicalize_commerce_catalog_query(Some("page=2&sort=price")),
        Some("page=2&sort=price".to_owned())
    );
    let mut parts = Vec::new();
    for i in 0..16 {
        parts.push(format!("attr.f{i}={}", "v".repeat(40)));
    }
    let huge = parts.join("&");
    assert_eq!(
        opendash_engine::cache::canonicalize_commerce_catalog_query(Some(&huge)),
        None
    );
}

#[tokio::test]
async fn sec27_oauth_dcr_prunes_stale_unused_clients_when_full() {
    let tmp = TempDirGuard::new("sec-b4-oauth-dcr");
    let db_path = tmp.path().join("opendash.sqlite");
    let db = opendash_engine::storage::init_db(&db_path).await.unwrap();

    for i in 0..opendash_engine::storage::oauth::MAX_ACTIVE_OAUTH_CLIENTS {
        let cid = format!("client-{i:03}");
        opendash_engine::storage::oauth::register_oauth_client(
            &db,
            &cid,
            "Test Client",
            &["https://example.org/callback".to_owned()],
            "none",
            None,
            &["authorization_code".to_owned()],
            &["content:read".to_owned()],
            Some("127.0.0.1"),
        )
        .await
        .unwrap();
    }

    // Without stale clients (>24h unused), registration fails closed with 429.
    let err = opendash_engine::storage::oauth::register_oauth_client(
        &db,
        "client-overflow",
        "Overflow Client",
        &["https://example.org/callback".to_owned()],
        "none",
        None,
        &["authorization_code".to_owned()],
        &["content:read".to_owned()],
        Some("127.0.0.1"),
    )
    .await
    .unwrap_err();
    assert_eq!(err.0, StatusCode::TOO_MANY_REQUESTS);

    // Backdate one unused client past 24h; next registration prunes it and succeeds.
    sqlx::query(
        "UPDATE oauth_clients SET created_at = '2020-01-01T00:00:00.000Z' WHERE client_id = 'client-000'",
    )
    .execute(&db)
    .await
    .unwrap();
    let created = opendash_engine::storage::oauth::register_oauth_client(
        &db,
        "client-after-prune",
        "After Prune",
        &["https://example.org/callback".to_owned()],
        "none",
        None,
        &["authorization_code".to_owned()],
        &["content:read".to_owned()],
        Some("127.0.0.1"),
    )
    .await
    .unwrap();
    assert_eq!(created.client_id, "client-after-prune");
    assert!(
        opendash_engine::storage::oauth::find_active_oauth_client(&db, "client-000")
            .await
            .unwrap()
            .is_none()
    );
}
