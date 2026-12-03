#[path = "support/seo_authoring_harness.rs"]
mod support;
use reqwest::Method;
use serde_json::{Value, json};
use support::*;
#[tokio::test]
async fn proposals_are_idempotent_stage_only_and_accept_with_one_atomic_save() {
    let site = Site::start().await;
    let created = site.create("post", "proposal-save").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let context = site.context("post", id).await;
    let token = site.token("safe_draft_assistant").await;
    let input = json!({"base_entry_version":1,"base_context_digest":context["context_digest"],"patch":{"title":"Agent title","focus_keywords":["CMS Việt Nam"]},"rationale":"A concise descriptive title.","client_request_id":"11111111-2222-4333-8444-555555555555"});
    let url = format!("{}/api/v1/seo/entries/post/{id}/proposals", site.base);
    let proposal = site
        .http
        .post(&url)
        .bearer_auth(&token)
        .json(&input)
        .send()
        .await
        .unwrap();
    assert_eq!(proposal.status(), 201);
    let proposal: Value = proposal.json().await.unwrap();
    let duplicate = site
        .http
        .post(&url)
        .bearer_auth(&token)
        .json(&input)
        .send()
        .await
        .unwrap();
    assert!(duplicate.status().is_success());
    let duplicate: Value = duplicate.json().await.unwrap();
    assert_eq!(duplicate["id"], proposal["id"]);
    assert_eq!(site.context("post", id).await["entry_version"], 1);
    assert_eq!(
        site.context("post", id).await["saved"]["title"],
        Value::Null
    );
    let mut changed = input.clone();
    changed["patch"]["title"] = json!("Different");
    assert_eq!(
        site.http
            .post(&url)
            .bearer_auth(&token)
            .json(&changed)
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
    let acceptance = json!({"id":proposal["id"],"version":proposal["version"],"selected_fields":["title","focus_keywords"],"base_context_digest":context["context_digest"]});
    let body = json!({"expected_version":1,"expected_schema_token":context["schema_token"],"title":"Title proposal-save","slug":"proposal-save","values":{},"seo":{"title":"Agent title","noindex":false},"seo_authoring":{"focus_keywords":["CMS Việt Nam"],"robots":{}},"seo_proposal_acceptance":acceptance});
    let saved = site
        .json(
            Method::PUT,
            &format!("/api/admin/content-types/post/entries/{id}/composite"),
            None,
            Some(body),
        )
        .await;
    assert_eq!(saved["entry"]["version"], 2);
    assert_eq!(saved["seo"]["title"], "Agent title");
    let list = site
        .json(
            Method::GET,
            &format!("/api/admin/content-types/post/entries/{id}/seo/proposals"),
            None,
            None,
        )
        .await;
    assert_eq!(list["items"][0]["status"], "accepted");
    let stale = site
        .http
        .patch(format!("{}/api/v1/entries/post/{id}/seo", site.base))
        .bearer_auth(&token)
        .header("If-Match", "\"v1\"")
        .json(&json!({"description":"Sparse"}))
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status(), 412);
}
#[tokio::test]
async fn static_home_metadata_invalidates_digest_and_direct_live_write_requires_confirmation() {
    let site = Site::start().await;
    site.set_public(true).await;
    let created = site.create("page", "home-proposal").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    site.publish("page", id, 1).await;
    let reading = site
        .json(Method::GET, "/api/admin/settings/reading", None, None)
        .await;
    site.json(
        Method::PUT,
        "/api/admin/settings/reading",
        Some(reading["version"].as_i64().unwrap()),
        Some(json!({"homepage_page_id":id,"posts_page_id":null})),
    )
    .await;
    let before = site.context("page", id).await;
    let token = site.token("safe_draft_assistant").await;
    let input = json!({"base_entry_version":before["entry_version"],"base_context_digest":before["context_digest"],"patch":{"description":"Agent description"},"rationale":"Improve description.","client_request_id":"aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee"});
    let proposal = site
        .http
        .post(format!(
            "{}/api/v1/seo/entries/page/{id}/proposals",
            site.base
        ))
        .bearer_auth(&token)
        .json(&input)
        .send()
        .await
        .unwrap();
    assert_eq!(proposal.status(), 201);
    let proposal: Value = proposal.json().await.unwrap();
    let home = site
        .json(Method::GET, "/api/admin/seo/home", None, None)
        .await;
    site.json(
        Method::PUT,
        "/api/admin/seo/home",
        Some(home["version"].as_i64().unwrap()),
        Some(json!({"title":"Changed homepage","noindex":true})),
    )
    .await;
    let after = site.context("page", id).await;
    assert_ne!(before["context_digest"], after["context_digest"]);
    assert_eq!(before["entry_version"], after["entry_version"]);
    let invalid=site.api(Method::PUT,&format!("/api/admin/content-types/page/entries/{id}/composite"),None,Some(json!({"expected_version":after["entry_version"],"expected_schema_token":after["schema_token"],"title":"Title home-proposal","slug":"home-proposal","values":{},"seo":{"description":"Agent description","noindex":false},"seo_proposal_acceptance":{"id":proposal["id"],"version":proposal["version"],"selected_fields":["description"],"base_context_digest":before["context_digest"]}}))).await;
    assert_eq!(invalid.status(), 409);
    assert_eq!(
        site.context("page", id).await["entry_version"],
        after["entry_version"]
    );
    let denied = site
        .http
        .patch(format!("{}/api/v1/entries/page/{id}/seo", site.base))
        .bearer_auth(&token)
        .header(
            "If-Match",
            format!("\"v{}\"", after["entry_version"].as_i64().unwrap()),
        )
        .json(&json!({"title":"Direct"}))
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), 409);
}
