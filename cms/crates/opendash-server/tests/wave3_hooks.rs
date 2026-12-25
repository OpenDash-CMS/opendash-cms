#[path = "commerce/mod_helpers.rs"]
pub mod mod_helpers;

#[path = "wave3_hooks/slots_tests.rs"]
mod slots_tests;

#[path = "wave3_hooks/cart_validation_tests.rs"]
mod cart_validation_tests;

#[path = "wave3_hooks/commerce_hooks_tests.rs"]
mod commerce_hooks_tests;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

pub async fn install_folder_plugin(
    site: &mod_helpers::CommerceSite,
    slug: &str,
    name: &str,
    files: &[(&str, String)],
) {
    let created = site
        .admin_req(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);

    let batch_ops: Vec<Value> = files
        .iter()
        .map(|(path, content)| json!({ "path": path, "content": content }))
        .collect();
    let batch = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({ "files": batch_ops })),
        )
        .await;
    let st = batch.status();
    let txt = batch.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "files/batch failed for {slug}: {txt}");

    let en = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/enable"),
            None,
            None,
        )
        .await;
    let en_st = en.status();
    let en_txt = en.text().await.unwrap();
    assert_eq!(en_st, StatusCode::OK, "enable failed for {slug}: {en_txt}");
}

pub async fn call_plugin_action(
    site: &mod_helpers::CommerceSite,
    slug: &str,
    action: &str,
    payload: Value,
) -> Value {
    let resp = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/actions/{action}"),
            None,
            Some(payload),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "action {slug}/{action} failed: {txt}");
    serde_json::from_str(&txt).unwrap()
}

pub async fn poll_plugin_events(
    site: &mod_helpers::CommerceSite,
    slug: &str,
    action: &str,
    expected_min: usize,
) -> Vec<Value> {
    for _ in 0..80 {
        let res = call_plugin_action(site, slug, action, json!({})).await;
        if let Some(arr) = res["data"]["events"].as_array()
            && arr.len() >= expected_min
        {
            return arr.clone();
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    let last = call_plugin_action(site, slug, action, json!({})).await;
    last["data"]["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}
