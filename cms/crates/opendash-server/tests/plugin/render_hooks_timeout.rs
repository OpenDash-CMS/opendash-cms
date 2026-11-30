//! Timeout assertions run after successful hook/cache checks, under the real phase budget.
use super::*;

pub(super) async fn assert_timeout_fail_open(
    client: &Client,
    base_url: &str,
    cookie: &str,
    csrf: &str,
) {
    // 3. Install Timeout/Fail-Open Plugin C
    let plugin_c_manifest = json!({
        "id": "timeout-render-plugin",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 3,
        "min_host_version": "0.1.0",
        "name": "Timeout Render Plugin",
        "entrypoint": "plugin.js",
        "filters": ["filter:render/slot"]
    });
    let plugin_c_js = r#"
        od.addFilter("filter:render/slot", (env) => {
            if (env.payload.slot === "timeout_slot") {
                while (true) {}
            }
            return { html: "" };
        });
    "#;
    let resp = client
        .post(format!("{base_url}/api/admin/plugins"))
        .header("Cookie", cookie)
        .header("Origin", base_url)
        .header("X-CSRF-Token", csrf)
        .header("Content-Type", "application/zip")
        .body(build_zip(&[
            ("manifest.json", plugin_c_manifest.to_string().as_bytes()),
            ("plugin.js", plugin_c_js.as_bytes()),
        ]))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED, "install plugin C");
    current::enable(&client, &base_url, &cookie, &csrf, "timeout-render-plugin").await;

    // Repeated failures must remain valid public pages, without leaking slot nonces.
    // Do not require late subscribers: fail-open may exhaust the entire phase budget.
    for _ in 0..2 {
        let response = client
            .get(format!("{base_url}/render-hook-post"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let html = response.text().await.unwrap();
        assert!(
            !html.contains("OD_HOOK_"),
            "timeout leaked slot nonce: {html}"
        );
        assert!(
            !html.contains("OD_ICON_"),
            "timeout leaked icon nonce: {html}"
        );
        assert!(html.contains(r#"<span class="core-icon"><svg"#));
    }
}
