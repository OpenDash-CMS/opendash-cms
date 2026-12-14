#[path = "../support/seo_authoring_harness.rs"]
mod support;

use reqwest::Method;
use serde_json::{Value, json};
use support::Site;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn legacy_layout_paths_and_headers_fail_before_mutation() {
    let site = Site::start().await;
    let token = site.token("theme_developer").await;
    let root = format!("{}/api/v1/themes", site.base);
    let files = format!("{root}/legacy-check/files");
    let create = site
        .http
        .post(&root)
        .bearer_auth(&token)
        .json(&json!({"slug":"legacy-check","name":"Legacy check"}))
        .send()
        .await
        .unwrap();
    assert_eq!(create.status(), 201);
    let html = "templates/commerce/cart.html";
    let valid = json!({"path":html, "content":"<section>Test cart</section>"});
    let batch = |ops: Value| {
        site.http
            .post(format!("{files}/batch"))
            .bearer_auth(&token)
            .json(&json!({"files":ops}))
    };
    for request in [
        batch(json!([valid])),
        site.http
            .put(format!("{files}/{html}"))
            .bearer_auth(&token)
            .header("If-None-Match", "*")
            .json(&json!({"content":"<p>Test</p>"})),
        site.http
            .delete(format!("{files}/{html}"))
            .bearer_auth(&token),
    ] {
        let res = request
            .header("X-OpenDash-Commerce-Create", "obsolete")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 400);
        assert!(
            res.text()
                .await
                .unwrap()
                .contains("commerce_create_retired")
        );
    }
    for path in [
        "templates/commerce/cart.json",
        "templates/commerce/vi/cart.json",
    ] {
        for op in [
            json!({"path":path,"content":"{}"}),
            json!({"path":path,"content_base64":"e30="}),
            json!({"path":path,"delete":true}),
        ] {
            let res = batch(json!([valid, op])).send().await.unwrap();
            let status = res.status();
            let body = res.text().await.unwrap();
            assert_eq!(status, 422, "{op}: {body}");
            assert!(
                body.contains("commerce_layout_read_only") && body.contains(path),
                "{body}"
            );
        }
        for method in [Method::PUT, Method::DELETE] {
            let res = site
                .http
                .request(method, format!("{files}/{path}"))
                .bearer_auth(&token)
                .json(&json!({"content":"{}"}))
                .send()
                .await
                .unwrap();
            assert_eq!(res.status(), 422);
            assert!(
                res.text()
                    .await
                    .unwrap()
                    .contains("commerce_layout_read_only")
            );
        }
    }
    // The package allowlist rejects paths deeper than a locale before writer validation.
    let malformed = "templates/commerce/a/b/test.json";
    let invalid = batch(json!([valid, {"path":malformed,"content":"{}"}]))
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 400);
    for method in [Method::PUT, Method::DELETE] {
        let res = site
            .http
            .request(method, format!("{files}/{malformed}"))
            .bearer_auth(&token)
            .json(&json!({"content":"{}"}))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 400);
    }
    let absent = site
        .http
        .get(format!("{files}/{html}"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(absent.status(), 404);
    let ok = batch(json!([valid,{"path":"assets/style.css","content":".cart {color: green}"}]))
        .send()
        .await
        .unwrap();
    assert!(ok.status().is_success(), "{}", ok.text().await.unwrap());
}
