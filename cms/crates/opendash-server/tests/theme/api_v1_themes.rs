#[path = "../support/seo_authoring_harness.rs"]
mod support;
use reqwest::Method;
use serde_json::{Value, json};
use support::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_v1_themes_lifecycle_batch_preview_and_guardrails() {
    let site = Site::start().await;
    let safe_tok = site.token("safe_draft_assistant").await;
    let dev_tok = site.token("theme_developer").await;

    // 1. Unknown content_type returns 404 JSON error (not 200 empty list).
    let unknown_ct = site
        .http
        .get(format!(
            "{}/api/v1/content-types/__nonexistent__/entries",
            site.base
        ))
        .bearer_auth(&safe_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(unknown_ct.status(), 404);

    // 2. safe_draft_assistant cannot create or mutate theme code (403).
    let forbidden_create = site
        .http
        .post(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&safe_tok)
        .json(&json!({ "slug": "blocked-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(forbidden_create.status(), 403);

    // 3. theme_developer creates a new V1 folder theme.
    let created = site
        .http
        .post(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "slug": "ai-custom-v1",
            "name": "AI Custom V1",
            "description": "Created by AI test"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let created_json: Value = created.json().await.unwrap();
    assert_eq!(created_json["folder_slug"], "ai-custom-v1");

    // 4. Atomic batch write: invalid template fails with 422 + diagnostics and rolls back.
    let bad_batch = site
        .http
        .post(format!(
            "{}/api/v1/themes/ai-custom-v1/files/batch",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "files": [
                { "path": "assets/style.css", "content": "body { color: #111; }\n" },
                { "path": "index.html", "content": "<!doctype html><html><body>{% if unclosed %}</body></html>" }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_batch.status(), 422);
    let bad_json: Value = bad_batch.json().await.unwrap();
    assert_eq!(bad_json["error"]["code"], "theme_validation_error");

    // Verify rollback: assets/style.css must still have original content.
    let style_read: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/ai-custom-v1/files/assets/style.css",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!style_read["content"].as_str().unwrap().contains("#111"));

    // 5. Valid atomic batch write including theme.json ("functions": {}) + functions.js + updated index.html.
    let manifest_read: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/ai-custom-v1/files/theme.json",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mut manifest_val: Value =
        serde_json::from_str(manifest_read["content"].as_str().unwrap()).unwrap();
    manifest_val["functions"] = json!({});

    let index_read: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/ai-custom-v1/files/index.html",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let updated_index = index_read["content"]
        .as_str()
        .unwrap()
        .replace("Welcome", "PREVIEW_MARKER_AI_V1");

    let good_batch = site
        .http
        .post(format!(
            "{}/api/v1/themes/ai-custom-v1/files/batch",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "files": [
                { "path": "theme.json", "content": serde_json::to_string_pretty(&manifest_val).unwrap() },
                { "path": "assets/style.css", "content": "body { background: #fafafa; }\n" },
                { "path": "functions.js", "content": "od.addFilter(\"filter:render/head\", () => '<meta name=\"ai-theme\" content=\"v1\">');\n" },
                { "path": "index.html", "content": updated_index }
            ]
        }))
        .send()
        .await
        .unwrap();
    let good_status = good_batch.status();
    let good_text = good_batch.text().await.unwrap();
    assert_eq!(good_status, 200, "good_batch failed: {good_text}");

    // 6. Validate + Reload + Non-active Preview!
    let val_res: Value = site
        .http
        .post(format!("{}/api/v1/themes/ai-custom-v1/validate", site.base))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(val_res["valid"], true);

    let prev_resp = site
        .http
        .post(format!("{}/api/v1/themes/ai-custom-v1/preview", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({ "route": "/" }))
        .send()
        .await
        .unwrap();
    let prev_http_status = prev_resp.status();
    let prev_text = prev_resp.text().await.unwrap();
    assert_eq!(prev_http_status, 200, "preview failed: {prev_text}");
    let prev_res: Value = serde_json::from_str(&prev_text).unwrap();
    assert_eq!(prev_res["status"], 200, "preview inner status: {prev_res}");
    assert!(
        prev_res["html"]
            .as_str()
            .unwrap()
            .contains("PREVIEW_MARKER_AI_V1")
    );

    // Live `/` still uses the default active theme, NOT ai-custom-v1.
    let live_home = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!live_home.contains("PREVIEW_MARKER_AI_V1"));

    // 7. Fork opendash-starter into an editable folder theme, then delete non-active themes.
    let forked = site
        .http
        .post(format!("{}/api/v1/themes/opendash-starter/fork", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({ "new_slug": "starter-fork", "name": "Starter Fork" }))
        .send()
        .await
        .unwrap();
    let fork_status = forked.status();
    let fork_body = forked.text().await.unwrap();
    assert_eq!(fork_status, 201, "fork failed: {fork_body}");

    let del_res = site
        .http
        .request(
            Method::DELETE,
            format!("{}/api/v1/themes/ai-custom-v1", site.base),
        )
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    let del_status = del_res.status();
    let del_body = del_res.text().await.unwrap();
    assert_eq!(del_status, 200, "delete failed: {del_body}");
}
