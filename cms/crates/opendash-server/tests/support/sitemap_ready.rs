#![allow(dead_code)]
//! Positive fixtures wait for background preparation; withdrawal tests do not.
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;
pub async fn wait(client: &Client, base: &str, cookie: &str) {
    for _ in 0..600 {
        let response = client
            .get(format!("{base}/api/admin/seo/sitemap/status"))
            .header("Cookie", cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let status: Value = response.json().await.unwrap();
        if status["phase"] == "ready" && status["dirty_count"] == 0 {
            assert_eq!(status["failed_count"], 0, "{status}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("sitemap background preparation did not finish within30s");
}
pub async fn ready_part(client: &Client, base: &str, cookie: &str) -> String {
    wait(client, base, cookie).await;
    let response = client
        .get(format!("{base}/sitemaps/1.xml"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.text().await.unwrap()
}

/// Read immediately after the withdrawal. Each response must either be a safe
/// retryable503 or200; the caller still asserts the withdrawn URL is absent.
pub async fn part_after_withdrawal(client: &Client, base: &str) -> String {
    for attempt in 0..3 {
        let response = client
            .get(format!("{base}/sitemaps/1.xml"))
            .send()
            .await
            .unwrap();
        let status = response.status();
        if status == 503 && attempt < 2 {
            assert_eq!(response.headers()["retry-after"], "5");
            let reason = response.text().await.unwrap();
            assert!(reason.starts_with("sitemap_"), "{reason}");
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        }
        let body = response.text().await.unwrap();
        assert_eq!(status, 200, "{body}");
        return body;
    }
    unreachable!("three bounded attempts")
}

pub async fn ready_root(client: &Client, base: &str, cookie: &str) -> reqwest::Response {
    wait(client, base, cookie).await;
    client
        .get(format!("{base}/sitemap.xml"))
        .send()
        .await
        .unwrap()
}

/// Bulk packing fixtures explicitly request a base rebuild; ordinary additions
/// and immediate withdrawals are covered separately without this request.
pub async fn rebuild(client: &Client, base: &str, cookie: &str, csrf: &str) {
    let response = client
        .post(format!("{base}/api/admin/seo/sitemap/rebuild"))
        .header("Cookie", cookie)
        .header("Origin", base)
        .header("X-CSRF-Token", csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 202);
    wait(client, base, cookie).await;
}

pub async fn ready_counts(client: &Client, base: &str, cookie: &str) -> Vec<(String, usize)> {
    let root = ready_root(client, base, cookie).await;
    assert_eq!(root.status(), 200);
    let root = root.text().await.unwrap();
    let mut counts = vec![];
    for value in root.split("<loc>").skip(1) {
        let location = value.split("</loc>").next().unwrap();
        let url = reqwest::Url::parse(location).unwrap();
        let path = url.path().to_string();
        let response = client.get(format!("{base}{path}")).send().await.unwrap();
        assert_eq!(response.status(), 200);
        let xml = response.text().await.unwrap();
        assert!(xml.len() <= 48 * 1024 * 1024);
        let count = xml.matches("<url>").count();
        assert!((1..=5000).contains(&count), "{path}: {count}");
        counts.push((path, count));
    }
    assert!(counts.len() <= 200);
    counts
}
