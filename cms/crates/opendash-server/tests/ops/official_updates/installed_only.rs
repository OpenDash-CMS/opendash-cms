use super::support::ServerGuard;
use reqwest::{StatusCode, header};
use serde_json::{Value, json};

async fn policy(s: &ServerGuard, guard: Value, key: &str) -> StatusCode {
    s.client
        .put(format!("{}/api/admin/updates/policy", s.origin))
        .header(header::COOKIE, &s.cookie)
        .header(header::ORIGIN, &s.origin)
        .header("X-CSRF-Token", &s.csrf)
        .json(&json!({"policy_guard":guard,"check_enabled":true,"auto_update_packages":[key]}))
        .send()
        .await
        .unwrap()
        .status()
}

pub(super) async fn reject_orphan(s: &ServerGuard, status: &Value, digest: &Value) {
    let guard = &status["policy_guard"];
    assert!(guard["generations"].is_object());
    assert!(guard["generations"].get("plugin:hello-official").is_none());
    assert_eq!(
        policy(s, Value::Null, "plugin:hello-official").await,
        StatusCode::PRECONDITION_REQUIRED
    );
    assert_eq!(
        policy(s, guard.clone(), "plugin:hello-official").await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let response=s.client.post(format!("{}/api/admin/updates/apply",s.origin)).header(header::COOKIE,&s.cookie).header(header::ORIGIN,&s.origin).header("X-CSRF-Token",&s.csrf)
 .json(&json!({"kind":"plugin","package_id":"hello-official","expected_generation":0,"expected_version":"1.0.1","expected_content_digest":digest})).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::PRECONDITION_FAILED);
    assert!(!s.root.join("plugins/hello-official").exists());
}
pub(super) async fn reject_old_guard(s: &ServerGuard, status: &Value) {
    assert_eq!(
        policy(s, status["policy_guard"].clone(), "plugin:vault-db").await,
        StatusCode::PRECONDITION_FAILED
    );
}
