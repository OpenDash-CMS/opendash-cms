use std::{sync::atomic::Ordering, time::Duration};

use axum::http::StatusCode;
use reqwest::Method;
use serde_json::json;

use super::test_support::{TestSite, extract_reset_token, setup_admin_and_login};

#[tokio::test]
async fn password_reset_smtp_http_origin_quota_failure_refund_and_safe_mode() {
    let site = TestSite::start(None).await;
    let (cookie, csrf) = setup_admin_and_login(&site).await;

    let (us, _, _) = site.req(Method::POST, "/api/admin/users", Some(&cookie), Some(&csrf), None, &[],
        Some(json!({ "username": "no_mail", "password": "EditorPassword123!", "role": "editor" }))).await;
    assert_eq!(us, StatusCode::CREATED);
    let (ps, _, pv) = site
        .req(
            Method::POST,
            "/api/admin/tokens",
            Some(&cookie),
            Some(&csrf),
            None,
            &[],
            Some(json!({ "name": "CI", "scopes": ["site:read"] })),
        )
        .await;
    assert_eq!(ps, StatusCode::CREATED);
    let pat = pv["token"].as_str().unwrap().to_string();
    assert_eq!(
        site.client
            .get(format!("{}/api/v1/site/overview", site.base_url))
            .bearer_auth(&pat)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // 1. SMTP delivery + poisoned Host/X-Forwarded-Host -> listener origin wins
    let (_, _, smtp_cur) = site
        .req(
            Method::GET,
            "/api/admin/settings/smtp",
            Some(&cookie),
            None,
            None,
            &[],
            None,
        )
        .await;
    let ver = format!("\"v{}\"", smtp_cur["version"]);
    assert_eq!(site.req(Method::PUT, "/api/admin/settings/smtp", Some(&cookie), Some(&csrf), Some(&ver), &[], Some(json!({
        "enabled": true, "provider": "smtp", "host": "smtp.example.org", "port": 587, "tls_mode": "starttls",
        "username": "mailer", "password_update": { "mode": "replace", "value": "smtp-pass" },
        "from_address": "noreply@example.com", "recipient_address": "ops@example.com"
    }))).await.0, StatusCode::OK);

    let (r1s, _, r1_body) = site
        .req(
            Method::POST,
            "/auth/password-reset/request",
            None,
            None,
            None,
            &[
                ("Host", "evil.attacker.example"),
                ("X-Forwarded-Host", "evil.attacker.example"),
            ],
            Some(json!({ "identifier": "ADMIN@EXAMPLE.COM" })),
        )
        .await;
    assert_eq!(r1s, StatusCode::OK);
    let mails1 = site.wait_for_mails(1).await;
    assert_eq!(mails1[0].kind, "smtp");
    assert_eq!(mails1[0].to, "admin@example.com");
    let (orig1, tok1) = extract_reset_token(&mails1[0].body);
    assert_eq!(orig1, site.base_url);

    // 2. Configure public_origin + switch to Resend -> HTTP delivery (#2)
    let (_, _, pub_cur) = site
        .req(
            Method::GET,
            "/api/admin/settings/public",
            Some(&cookie),
            None,
            None,
            &[],
            None,
        )
        .await;
    let pver = format!("\"v{}\"", pub_cur["version"]);
    assert_eq!(site.req(Method::PUT, "/api/admin/settings/public", Some(&cookie), Some(&csrf), Some(&pver), &[], Some(json!({
        "public_origin": "https://cms.example.org/", "content_language": pub_cur["content_language"], "indexing_enabled": pub_cur["indexing_enabled"]
    }))).await.0, StatusCode::OK);
    let (_, _, smtp2) = site
        .req(
            Method::GET,
            "/api/admin/settings/smtp",
            Some(&cookie),
            None,
            None,
            &[],
            None,
        )
        .await;
    let s2ver = format!("\"v{}\"", smtp2["version"]);
    assert_eq!(site.req(Method::PUT, "/api/admin/settings/smtp", Some(&cookie), Some(&csrf), Some(&s2ver), &[], Some(json!({
        "enabled": true, "provider": "resend", "from_address": "noreply@example.com",
        "recipient_address": "ops@example.com", "password_update": { "mode": "replace", "value": "re_live_123" }
    }))).await.0, StatusCode::OK);

    assert_eq!(
        site.req(
            Method::POST,
            "/auth/password-reset/request",
            None,
            None,
            None,
            &[("X-Forwarded-Host", "evil.attacker.example")],
            Some(json!({ "identifier": "admin" }))
        )
        .await
        .0,
        StatusCode::OK
    );
    let mails2 = site.wait_for_mails(1).await;
    assert_eq!(mails2[0].kind, "resend");
    assert_eq!(
        extract_reset_token(&mails2[0].body).0,
        "https://cms.example.org"
    );

    // 3. Failed send refunds unused token -> retry succeeds (#3), 4th hits DB cap quietly
    site.recorder.fail_next.store(true, Ordering::SeqCst);
    site.req(
        Method::POST,
        "/auth/password-reset/request",
        None,
        None,
        None,
        &[("X-Forwarded-For", "198.51.100.10")],
        Some(json!({ "identifier": "admin" })),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(site.recorder.count(), 0);
    site.req(
        Method::POST,
        "/auth/password-reset/request",
        None,
        None,
        None,
        &[("X-Forwarded-For", "198.51.100.11")],
        Some(json!({ "identifier": "admin" })),
    )
    .await;
    assert_eq!(site.wait_for_mails(1).await.len(), 1);
    for ident in ["admin@example.com", "unknown@example.com", "no_mail"] {
        let (s, _, v) = site
            .req(
                Method::POST,
                "/auth/password-reset/request",
                None,
                None,
                None,
                &[("X-Forwarded-For", "198.51.100.12")],
                Some(json!({ "identifier": ident })),
            )
            .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v, r1_body);
    }
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(site.recorder.count(), 0);

    // 4. Confirm token #1 succeeds, cannot replay, revokes session cookie & PAT
    assert_eq!(
        site.req(
            Method::POST,
            "/auth/password-reset/confirm",
            None,
            None,
            None,
            &[],
            Some(json!({ "token": tok1, "new_password": "NewAdminPassword999!" }))
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        site.req(
            Method::POST,
            "/auth/password-reset/confirm",
            None,
            None,
            None,
            &[],
            Some(json!({ "token": tok1, "new_password": "NewAdminPassword999!" }))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        site.req(
            Method::GET,
            "/auth/me",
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
    let pat_check = site
        .client
        .get(format!("{}/api/v1/site/overview", site.base_url))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap();
    assert_eq!(pat_check.status(), StatusCode::UNAUTHORIZED);

    // 5. Safe Mode disables password_reset_available and suppresses reset emails
    site.recovery.set_safe_mode(true);
    let (_, _, health) = site
        .req(Method::GET, "/api/health", None, None, None, &[], None)
        .await;
    assert_eq!(health["password_reset_available"], false);
    site.req(
        Method::POST,
        "/auth/password-reset/request",
        None,
        None,
        None,
        &[("X-Forwarded-For", "198.51.100.13")],
        Some(json!({ "identifier": "admin@example.com" })),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(site.recorder.count(), 0);
}
