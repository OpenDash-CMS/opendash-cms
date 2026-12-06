use std::net::SocketAddr;

use axum::{
    Extension,
    extract::ConnectInfo,
    http::{HeaderMap, HeaderValue, StatusCode},
};
use reqwest::Method;
use serde_json::json;

use super::test_support::{TestSite, extract_reset_token, setup_admin_and_login};
use crate::auth::rate_limit::extract_client_ip;

#[tokio::test]
async fn trusted_origin_overrides_public_and_rate_limiter_enforces_proxy_rules() {
    let site = TestSite::start(Some("https://trusted.example.com")).await;

    let mut headers = HeaderMap::new();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_static("203.0.113.1, 198.51.100.7, 127.0.0.1"),
    );
    let loopback = Extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 45000))));
    let non_loopback = Extension(ConnectInfo(SocketAddr::from(([203, 0, 113, 9], 45000))));
    assert_eq!(
        extract_client_ip(&headers, Some(&loopback)).to_string(),
        "198.51.100.7"
    );
    assert_eq!(
        extract_client_ip(&headers, Some(&non_loopback)).to_string(),
        "203.0.113.9"
    );

    // Pre-Argon2 rejection
    assert_eq!(
        site.req(
            Method::POST,
            "/auth/password-reset/confirm",
            None,
            None,
            None,
            &[],
            Some(json!({ "token": "bad", "new_password": "ValidPassword123!" }))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        site.req(
            Method::POST,
            "/auth/password-reset/confirm",
            None,
            None,
            None,
            &[],
            Some(json!({ "token": "a".repeat(64), "new_password": "ValidPassword123!" }))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    // Trusted origin overrides public_origin
    let (cookie, csrf) = setup_admin_and_login(&site).await;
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
    let sver = format!("\"v{}\"", smtp_cur["version"]);
    site.req(Method::PUT, "/api/admin/settings/smtp", Some(&cookie), Some(&csrf), Some(&sver), &[], Some(json!({
        "enabled": true, "provider": "smtp", "host": "smtp.example.org", "port": 587, "tls_mode": "starttls",
        "username": "u", "password_update": { "mode": "replace", "value": "p" },
        "from_address": "noreply@example.com", "recipient_address": "ops@example.com"
    }))).await;
    site.req(
        Method::POST,
        "/auth/password-reset/request",
        None,
        None,
        None,
        &[("X-Forwarded-Host", "evil.example.com")],
        Some(json!({ "identifier": "admin" })),
    )
    .await;
    let mails = site.wait_for_mails(1).await;
    assert_eq!(
        extract_reset_token(&mails[0].body).0,
        "https://trusted.example.com"
    );

    // Loopback XFF rate limit -> 429 + Retry-After + Cache-Control: no-store
    for i in 0..5 {
        let (s, _, _) = site
            .req(
                Method::POST,
                "/auth/password-reset/request",
                None,
                None,
                None,
                &[("X-Forwarded-For", "198.51.100.77")],
                Some(json!({ "identifier": format!("nobody{i}@example.com") })),
            )
            .await;
        assert_eq!(s, StatusCode::OK);
    }
    let (bs, bh, _) = site
        .req(
            Method::POST,
            "/auth/password-reset/request",
            None,
            None,
            None,
            &[("X-Forwarded-For", "198.51.100.77")],
            Some(json!({ "identifier": "nobody99@example.com" })),
        )
        .await;
    assert_eq!(bs, StatusCode::TOO_MANY_REQUESTS);
    assert!(bh.get(reqwest::header::RETRY_AFTER).is_some());
    assert_eq!(
        bh.get(reqwest::header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );

    // Untrusted non-loopback peer ignores varying spoofed X-Forwarded-For headers
    for i in 0..5 {
        let fake_ip = format!("198.51.100.{}", 150 + i);
        let url = format!("{}/auth/password-reset/request", site.untrusted_peer_url);
        assert_eq!(
            site.req(
                Method::POST,
                &url,
                None,
                None,
                None,
                &[("X-Forwarded-For", &fake_ip)],
                Some(json!({ "identifier": format!("spoof{i}@example.com") }))
            )
            .await
            .0,
            StatusCode::OK
        );
    }
    let blocked_peer = site
        .req(
            Method::POST,
            &format!("{}/auth/password-reset/request", site.untrusted_peer_url),
            None,
            None,
            None,
            &[("X-Forwarded-For", "198.51.100.199")],
            Some(json!({ "identifier": "spoof99@example.com" })),
        )
        .await
        .0;
    assert_eq!(blocked_peer, StatusCode::TOO_MANY_REQUESTS);
}
