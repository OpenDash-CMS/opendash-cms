#[path = "support/seo_authoring_harness.rs"]
mod support;
use reqwest::Method;
use serde_json::{Value, json};
use support::*;
#[tokio::test]
async fn inheritance_sparse_compatibility_revision_and_profile_cas() {
    let site = Site::start().await;
    site.set_public(true).await;
    let created = site.create("post", "seo-foundation").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let context = site.context("post", id).await;
    let locale = context["locale"].as_str().unwrap();
    let profiles = site
        .json(
            Method::GET,
            &format!("/api/admin/seo/profiles?locale={locale}"),
            None,
            None,
        )
        .await;
    let payload = profile(
        locale,
        "cpt_single",
        "post",
        Some("{title} | {site_name}"),
        None,
        json!({"noindex":true,"nofollow":true}),
    );
    let path = format!("/api/admin/seo/profiles/cpt_single/post?locale={locale}");
    let saved = site
        .json(
            Method::PUT,
            &path,
            Some(profiles["settings_version"].as_i64().unwrap()),
            Some(payload.clone()),
        )
        .await;
    assert_eq!(
        site.api(
            Method::PUT,
            &path,
            Some(profiles["settings_version"].as_i64().unwrap()),
            Some(payload)
        )
        .await
        .status(),
        412
    );
    let inherited = site.context("post", id).await;
    assert!(
        inherited["resolved"]["title"]
            .as_str()
            .unwrap()
            .contains('|')
    );
    assert_eq!(inherited["saved"]["title"], Value::Null);
    assert!(
        inherited["resolved"]["robots"]
            .as_str()
            .unwrap()
            .contains("noindex")
    );
    let patched=site.json(Method::PATCH,&format!("/api/admin/content-types/post/entries/{id}/seo"),Some(1),Some(json!({"title":"Manual","focus_keywords":["  thiết   kế CMS ","THIẾT KẾ CMS"],"robots":{"nosnippet":true}}))).await;
    assert_eq!(
        patched["seo_authoring"]["focus_keywords"],
        json!(["thiết kế CMS"])
    );
    let old_put = site
        .json(
            Method::PUT,
            &format!("/api/admin/content-types/post/entries/{id}/seo"),
            Some(2),
            Some(json!({"title":"Legacy replacement","noindex":false})),
        )
        .await;
    assert_eq!(old_put["entry_version"], 3);
    let after = site.context("post", id).await;
    assert_eq!(
        after["seo_authoring"]["focus_keywords"],
        json!(["thiết kế CMS"])
    );
    assert_eq!(after["seo_authoring"]["robots"]["nosnippet"], true);
    assert_eq!(after["resolved"]["title"], "Legacy replacement");
    assert!(
        after["resolved"]["robots"]
            .as_str()
            .unwrap()
            .contains("noindex")
    );
    assert_eq!(
        site.api(
            Method::PATCH,
            &format!("/api/admin/content-types/post/entries/{id}/seo"),
            Some(3),
            Some(json!({"noindex":null}))
        )
        .await
        .status(),
        422
    );
    let schema = site.schema("post").await;
    let cleared=site.json(Method::PUT,&format!("/api/admin/content-types/post/entries/{id}/composite"),None,Some(json!({"expected_version":3,"expected_schema_token":schema,"title":"Title seo-foundation","slug":"seo-foundation","values":{},"seo":null}))).await;
    assert_eq!(
        cleared["seo_authoring"]["focus_keywords"],
        json!(["thiết kế CMS"])
    );
    // An old revision predates authoring data; restoring it clears only local overrides.
    let revisions = site
        .json(
            Method::GET,
            &format!("/api/admin/content-types/post/entries/{id}/revisions"),
            None,
            None,
        )
        .await;
    let items = revisions["items"].as_array().unwrap();
    let first = items
        .iter()
        .min_by_key(|r| r["revision_number"].as_i64())
        .unwrap();
    let restore = site
        .json(
            Method::POST,
            &format!(
                "/api/admin/content-types/post/entries/{id}/revisions/{}/restore",
                first["id"].as_i64().unwrap()
            ),
            Some(cleared["entry"]["version"].as_i64().unwrap()),
            Some(json!({"expected_schema_token":site.schema("post").await})),
        )
        .await;
    assert_eq!(restore["seo_authoring"]["focus_keywords"], json!([]));
    assert_eq!(restore["seo_authoring"]["robots"], json!({}));
    let after_restore = site.context("post", id).await;
    assert!(
        after_restore["resolved"]["robots"]
            .as_str()
            .unwrap()
            .contains("noindex")
    );
    assert!(saved["settings_version"].as_i64().unwrap() > 1);
    let pool = site.pool().await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_schema")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(count <= 256, "schema ceiling exceeded: {count}");
}
#[tokio::test]
async fn analysis_is_read_only_private_and_limited_per_session() {
    let site = Site::start().await;
    let created = site.create("post", "analysis-budget").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let context = site.context("post", id).await;
    let path = format!("/api/admin/content-types/post/entries/{id}/seo/analyze");
    let input = json!({"source":"snapshot","expected_version":1,"schema_token":context["schema_token"],"title":"Thiết kế CMS","locale":context["locale"],"values":{"body":"<h2>Thiết kế CMS</h2><p>Nội dung thiết kế CMS.</p><img src='/one.png' alt=''><img src='/two.png'><a href='/guide'>Guide</a>"},"seo":{"title":"Thiết kế CMS","description":"Hướng dẫn thiết kế CMS","noindex":false},"seo_authoring":{"focus_keywords":["thiết kế CMS"],"robots":{}}});
    let analysis = site.json(Method::POST, &path, None, Some(input)).await;
    let findings = analysis["findings"].as_array().unwrap();
    assert_eq!(
        findings
            .iter()
            .find(|f| f["rule_id"] == "keyword_content")
            .unwrap()["status"],
        "pass"
    );
    assert_eq!(
        findings
            .iter()
            .find(|f| f["rule_id"] == "image_alt")
            .unwrap()["status"],
        "warning"
    );
    assert!(analysis.get("score").is_none());
    let unauth = site
        .http
        .post(format!("{}{path}", site.base))
        .json(&json!({"source":"saved"}))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), 401);
    for _ in 1..30 {
        let result = site
            .api(Method::POST, &path, None, Some(json!({"source":"saved"})))
            .await;
        assert_eq!(result.status(), 200);
    }
    assert_eq!(
        site.api(Method::POST, &path, None, Some(json!({"source":"saved"})))
            .await
            .status(),
        429
    );
    assert_eq!(site.context("post", id).await["entry_version"], 1);
}
