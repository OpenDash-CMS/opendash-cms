use crate::{
    hub_publisher::post_json,
    hub_publisher_support::{ServerGuard, sha256_hex},
};
use opendash_engine::updates::crypto_v2;
use reqwest::{StatusCode, header};
use serde_json::{Value, json};
use std::path::Path;

const PREPARE: &str = "/api/admin/hub/updates/v2/prepare";
const PUBLISH: &str = "/api/admin/hub/updates/v2/publish";

#[tokio::test]
async fn updates_v2_hub_backup_restore() {
    // Reuse the real populated Hub scenario, including V1 publishing and restore.
    crate::hub_publisher::run_hub_scenario(true).await;
}

pub async fn roundtrip(s: &ServerGuard, key: &Path, v1: &str, theme_hash: &str) {
    let root = format!("{}/updates/v2/", s.origin);
    let request = json!({"expected_sequence":0,"expected_sha256":null,
       "bootstrap_v1_sha256":sha256_hex(v1.as_bytes()),"delta":{"packages":[]}});
    let denied = s
        .client
        .post(format!("{}{PREPARE}", s.origin))
        .json(&request)
        .send()
        .await
        .unwrap();
    assert!(denied.status().is_client_error());
    let (code, doc) = post_json(s, PREPARE, request.clone()).await;
    assert_eq!(code, StatusCode::OK, "{doc}");
    let raw = doc["raw_index_json"].as_str().unwrap();
    assert_eq!(doc["raw_sha256"], sha256_hex(raw.as_bytes()));
    let (bytes, index) = crypto_v2::sign(
        raw.as_bytes(),
        &std::fs::read(key).unwrap(),
        "opendash-2026-primary",
        Some(&root.parse().unwrap()),
    )
    .unwrap();
    assert_eq!(index.sequence, 1);
    let sig: Value = serde_json::from_slice(&bytes).unwrap();
    let body = json!({"request":request,"raw_index_json":raw,"signature":sig});
    let mut bad = body.clone();
    bad["raw_index_json"] = json!(format!("{raw} "));
    assert!(!post_json(s, PUBLISH, bad).await.0.is_success());
    let (a, b) = tokio::join!(
        post_json(s, PUBLISH, body.clone()),
        post_json(s, PUBLISH, body)
    );
    for (status, res) in [a, b] {
        assert_eq!(status, StatusCode::OK, "{res}");
        assert_eq!(res["sequence"], 1);
    }
    assert_eq!(post_json(s, PREPARE, request).await.0, StatusCode::CONFLICT);
    let (code, next) = post_json(
        s,
        PREPARE,
        json!({"expected_sequence":1,"expected_sha256":doc["raw_sha256"],"delta":{"packages":[]}}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{next}");
    assert_eq!(next["unchanged"], true);
    let url = format!("{root}index.json");
    let resp = s.client.get(&url).send().await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let etag = resp.headers()[header::ETAG].clone();
    assert_eq!(resp.text().await.unwrap(), raw);
    assert_eq!(
        s.client
            .get(&url)
            .header(header::IF_NONE_MATCH, etag)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_MODIFIED
    );
    let zip = s
        .client
        .get(format!("{root}packages/themes/hub-sample-theme-1.1.0.zip"))
        .send()
        .await
        .unwrap();
    assert_eq!(sha256_hex(&zip.bytes().await.unwrap()), theme_hash);
}
