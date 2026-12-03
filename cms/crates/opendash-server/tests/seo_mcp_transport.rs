#[path = "support/seo_authoring_harness.rs"]
mod support;
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};
use support::*;

fn stdio(site: &Site, token: &str, method: &str, params: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .arg("mcp")
        .env("OPENDASH_SITE_ROOT", &site.root)
        .env("OPENDASH_URL", &site.base)
        .env("OPENDASH_TOKEN", token)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
    )
    .unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    value["result"].clone()
}
async fn http(site: &Site, token: &str, method: &str, params: Value) -> Value {
    let r = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(token)
        .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
        .send()
        .await
        .unwrap();
    let status = r.status();
    let text = r.text().await.unwrap();
    assert_eq!(status, 200, "{text}");
    serde_json::from_str::<Value>(&text).unwrap()["result"].clone()
}
fn unpack(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}
fn call(name: &str, args: Value) -> Value {
    json!({"name":name,"arguments":args})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn seo_catalog_saved_reads_and_idempotent_proposals_match_http_stdio() {
    let site = Site::start().await;
    let created = site.create("post", "transport-parity").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let token = site.token("safe_draft_assistant").await;
    let http_tools = http(&site, &token, "tools/list", json!({})).await;
    let stdio_tools = stdio(&site, &token, "tools/list", json!({}));
    let names = [
        "get_seo_context",
        "analyze_seo",
        "propose_seo_changes",
        "explain_sitemap_url",
        "update_seo",
        "update_home_seo",
    ];
    for name in names {
        let a = http_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap();
        let b = stdio_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap();
        assert_eq!(a, b, "schema: {name}");
    }
    let context = site.context("post", id).await;
    for name in ["get_seo_context", "analyze_seo", "explain_sitemap_url"] {
        let params = call(name, json!({"content_type":"post","id":id}));
        let a = http(&site, &token, "tools/call", params.clone()).await;
        let b = stdio(&site, &token, "tools/call", params);
        assert_eq!(a["isError"], false, "{a}");
        assert_eq!(b["isError"], false, "{b}");
        assert_eq!(unpack(&a), unpack(&b), "read:{name}");
    }
    let proposal = call(
        "propose_seo_changes",
        json!({"content_type":"post","id":id,"base_entry_version":1,
        "base_context_digest":context["context_digest"],"patch":{"description":"Human reviewed","noindex":false},
        "rationale":"Transport parity","client_request_id":"12345678-1234-4234-8234-123456789abc"}),
    );
    let a = http(&site, &token, "tools/call", proposal.clone()).await;
    let b = stdio(&site, &token, "tools/call", proposal);
    assert_eq!(a["isError"], false, "{a}");
    assert_eq!(b["isError"], false, "{b}");
    assert_eq!(unpack(&a), unpack(&b));
    assert_eq!(site.context("post", id).await["entry_version"], 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sparse_omission_null_false_and_errors_match_transports() {
    let site = Site::start().await;
    let created = site.create("post", "sparse-transport").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let token = site.token("safe_draft_assistant").await;
    let args = json!({"content_type":"post","id":id,"version":1,"title":"Keep this","description":"Clear this","noindex":true});
    let first = http(&site, &token, "tools/call", call("update_seo", args)).await;
    assert_eq!(first["isError"], false, "{first}");
    let next = stdio(
        &site,
        &token,
        "tools/call",
        call(
            "update_seo",
            json!({"content_type":"post","id":id,"version":2,"description":null,"noindex":false}),
        ),
    );
    assert_eq!(next["isError"], false, "{next}");
    let context = site.context("post", id).await;
    assert_eq!(context["saved"]["title"], "Keep this");
    assert!(context["saved"]["description"].is_null());
    assert_eq!(context["saved"]["noindex"], false);
    assert_eq!(context["entry_version"], 3);
    for (name, args) in [
        ("get_seo_context", json!({"content_type":"post","id":0})),
        (
            "get_seo_context",
            json!({"content_type":"post","id":999999}),
        ),
        (
            "update_seo",
            json!({"content_type":"post","id":id,"version":1,"title":"Stale"}),
        ),
        (
            "update_seo",
            json!({"content_type":"post","id":id,"version":3,"robots":{"nofollow":null}}),
        ),
        (
            "update_seo",
            json!({"content_type":"post","id":id,"version":3,"noindex":null}),
        ),
        (
            "update_home_seo",
            json!({"version":1,"allow_public_update":true,"locale":null}),
        ),
        (
            "analyze_seo",
            json!({"content_type":"post","id":id,"unknown":true}),
        ),
    ] {
        let params = call(name, args);
        let a = http(&site, &token, "tools/call", params.clone()).await;
        let b = stdio(&site, &token, "tools/call", params);
        assert_eq!(a["isError"], true, "{a}");
        assert_eq!(b["isError"], true, "{b}");
        assert_eq!(unpack(&a), unpack(&b), "error:{name}");
    }
}

#[tokio::test]
async fn template_page_one_and_unicode_truncation_warning_are_explicit() {
    let site = Site::start().await;
    let profiles = site
        .json(Method::GET, "/api/admin/seo/profiles", None, None)
        .await;
    let locale = profiles["locale"].as_str().unwrap();
    let response = site
        .json(
            Method::POST,
            "/api/admin/seo/profile-preview",
            None,
            Some(json!({
                "profile":profile(locale,"cpt_single","post",Some("{page} {title}"),None,json!({})),
                "title":"ấ".repeat(130),"excerpt":""
            })),
        )
        .await;
    assert!(response["title"].as_str().unwrap().starts_with("1 "));
    assert_eq!(response["title"].as_str().unwrap().chars().count(), 120);
    assert_eq!(response["title_truncated"], true);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn homepage_locale_sparse_write_and_public_confirmation_match_transports() {
    let site = Site::start().await;
    let token = site.token("full_site_builder").await;
    let old = site
        .json(Method::GET, "/api/admin/seo/home", None, None)
        .await;
    let locale = site
        .json(Method::GET, "/api/admin/seo/profiles", None, None)
        .await["locale"]
        .as_str()
        .unwrap()
        .to_owned();
    let args = json!({"version":old["version"],"locale":locale,"title":"Home transport title","allow_public_update":true});
    let first = http(&site, &token, "tools/call", call("update_home_seo", args)).await;
    assert_eq!(first["isError"], false, "{first}");
    let first = unpack(&first);
    let args = json!({"version":first["version"],"locale":locale,"description":"Home transport description","allow_public_update":true});
    let second = stdio(&site, &token, "tools/call", call("update_home_seo", args));
    assert_eq!(second["isError"], false, "{second}");
    let saved = site
        .json(
            Method::GET,
            &format!("/api/admin/seo/home?locale={locale}"),
            None,
            None,
        )
        .await;
    assert_eq!(saved["title"], "Home transport title");
    assert_eq!(saved["description"], "Home transport description");
    for args in [
        json!({"version":saved["version"],"locale":locale,"title":"Unconfirmed","allow_public_update":false}),
        json!({"version":1,"locale":locale,"title":"Stale","allow_public_update":true}),
    ] {
        let a = http(
            &site,
            &token,
            "tools/call",
            call("update_home_seo", args.clone()),
        )
        .await;
        let b = stdio(&site, &token, "tools/call", call("update_home_seo", args));
        assert_eq!(a["isError"], true, "{a}");
        assert_eq!(b["isError"], true, "{b}");
        assert_eq!(unpack(&a), unpack(&b));
    }
}
