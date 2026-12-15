use serde_json::json;

use super::{PluginTestTempDir, build_inline_demo_js_zip, create_test_db};
use crate::plugin::PluginManager;

#[tokio::test]
async fn test_sample_plugin_full_execution() {
    use crate::plugin::host_ops::RuntimeOwner;
    use opendash_core::hooks::{EnvelopeKind, ExecutionPrincipal, HookExecutionMode};
    let _serial_plugin_test = crate::plugin::PLUGIN_TEST_SERIAL.acquire().await.unwrap();
    let tmp = PluginTestTempDir::new("od_js_dispatch");
    let db = create_test_db().await;
    let manager = PluginManager::with_plugins_root(db.clone(), true, tmp.plugins_root());
    let zip_bytes = build_inline_demo_js_zip("demo-plugin");

    // 1. Install
    let summary = manager
        .install_plugin(&zip_bytes)
        .await
        .expect("Cài đặt plugin thành công");
    assert_eq!(summary.id, "demo-plugin");
    assert!(!summary.enabled);
    manager
        .enable_plugin("demo-plugin")
        .await
        .expect("Bật plugin thành công");

    // 2. Run first time
    let input1 = json!({ "text": "hello opendash" });
    let res1 = manager
        .run_owner_dispatch(
            &RuntimeOwner::plugin("demo-plugin"),
            EnvelopeKind::Action,
            json!({}),
            "action:run",
            1,
            "corr-s05-1".into(),
            None,
            ExecutionPrincipal::Admin,
            0,
            input1,
            HookExecutionMode::Standard,
            None,
        )
        .await
        .expect("Run 1 thành công");
    assert!(res1.success);
    let data1 = res1.data.unwrap();
    assert_eq!(data1["status"], "ok");
    assert_eq!(data1["transformed"], "HELLO OPENDASH");
    assert_eq!(data1["run_count"], 1);

    // Verify KV in DB
    let val1: String = sqlx::query_scalar(
        "SELECT value_json FROM plugin_kv WHERE plugin_id = 'demo-plugin' AND key = 'run_count'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(val1, "1");

    // 3. Run second time
    let input2 = json!({ "text": "second invocation" });
    let res2 = manager
        .run_owner_dispatch(
            &RuntimeOwner::plugin("demo-plugin"),
            EnvelopeKind::Action,
            json!({}),
            "action:run",
            2,
            "corr-s05-2".into(),
            None,
            ExecutionPrincipal::Admin,
            0,
            input2,
            HookExecutionMode::Standard,
            None,
        )
        .await
        .expect("Run 2 thành công");
    assert!(res2.success);
    let data2 = res2.data.unwrap();
    assert_eq!(data2["transformed"], "SECOND INVOCATION");
    assert_eq!(data2["run_count"], 2);

    // Verify KV in DB updated
    let val2: String = sqlx::query_scalar(
        "SELECT value_json FROM plugin_kv WHERE plugin_id = 'demo-plugin' AND key = 'run_count'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(val2, "2");
}

#[tokio::test]
async fn test_complex_json_input_and_escaping() {
    let _serial_plugin_test = crate::plugin::PLUGIN_TEST_SERIAL.acquire().await.unwrap();
    let tmp = PluginTestTempDir::new("od_js_dispatch_json");
    let db = create_test_db().await;
    let manager = PluginManager::with_plugins_root(db.clone(), true, tmp.plugins_root());
    let zip_bytes = build_inline_demo_js_zip("demo-plugin");
    manager.install_plugin(&zip_bytes).await.unwrap();
    manager.enable_plugin("demo-plugin").await.unwrap();

    // Complex JSON input containing escaped quotes, newlines, backslashes and unicode
    let complex_text = "Hello \"World\"\nLine 2\\Backslash \u{0041}";
    let input = json!({
        "text": complex_text,
        "nested": { "key": [1, 2, 3] },
        "flag": true
    });

    let res = manager
        .run_owner_dispatch(
            &crate::plugin::host_ops::RuntimeOwner::plugin("demo-plugin"),
            opendash_core::hooks::EnvelopeKind::Action,
            json!({}),
            "action:run",
            1,
            "corr-json-1".into(),
            None,
            opendash_core::hooks::ExecutionPrincipal::Admin,
            0,
            input,
            opendash_core::hooks::HookExecutionMode::Standard,
            None,
        )
        .await
        .expect("Demo JS plugin should parse complex JSON without 400 invalid_output");

    assert!(res.success);
    let data = res.data.unwrap();
    assert_eq!(data["status"], "ok");
    assert_eq!(data["transformed"], complex_text.to_uppercase());
    assert_eq!(data["run_count"], 1);
}
