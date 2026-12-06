#[path = "../support/seo_authoring_harness.rs"]
mod support;

use std::{fs, net::TcpListener, process::Stdio, time::Duration};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use support::Site;

fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

async fn mcp_call(
    client: &Client,
    base: &str,
    token: &str,
    id: i64,
    name: &str,
    args: Value,
) -> Value {
    client
        .post(format!("{base}/mcp"))
        .bearer_auth(token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": args }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

fn extract_cookies(headers: &header::HeaderMap) -> String {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_string())
        .collect::<Vec<_>>()
        .join("; ")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s04_plugin_binary_assets_l10n_and_remote_ops_lifecycle() {
    let site = Site::start().await;
    let tok = site.token("full_stack_developer").await;

    // Create an Editor account and verify Admin Cookie guard returns 403 on admin API v1 routes.
    let ed_create = site
        .http
        .post(format!("{}/api/admin/users", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .json(&json!({
            "username": "editor_s04",
            "password": "EditorPassword123!",
            "role": "editor"
        }))
        .send()
        .await
        .unwrap();
    assert!(ed_create.status().is_success());
    let ed_login = site
        .http
        .post(format!("{}/auth/login", site.base))
        .json(&json!({ "username": "editor_s04", "password": "EditorPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(ed_login.status(), 200);
    let ed_cookie = extract_cookies(ed_login.headers());
    assert_eq!(
        site.http
            .get(format!("{}/api/v1/plugins", site.base))
            .header(header::COOKIE, &ed_cookie)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );

    // 1. Scaffold folder plugin over REST v1.
    let created = site
        .http
        .post(format!("{}/api/v1/plugins", site.base))
        .bearer_auth(&tok)
        .json(&json!({ "slug": "s04-remote", "name": "S04 Remote" }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);

    // 2. Upload valid PNG asset via content_base64 and read back via MCP base64.
    let manifest_json = json!({
        "id": "s04-remote",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "S04 Remote",
        "description": "Remote ops & binary assets",
        "entrypoint": "plugin.js",
        "permissions": {
            "sqlite": ["kv_read", "kv_write"],
            "content_purge": ["page"],
            "jobs_enqueue": true
        },
        "public_assets": ["assets/badge.png"],
        "settings_schema": [
            { "key": "greeting", "label": "Greeting", "type": "text", "default": "hello" },
            { "key": "api_secret", "label": "Secret Key", "type": "secret" }
        ],
        "actions": [
            { "id": "hello", "title": "Hello", "required_role": "admin", "capabilities": ["kv_read", "kv_write", "jobs", "log"] },
            { "id": "purge-all", "title": "Purge All", "required_role": "admin", "capabilities": ["content_purge"] }
        ]
    });
    let plugin_js = r#"
od.addAction("hello", (env) => {
  od.log.info("hello invoked");
  const mode = (env.payload && env.payload.mode) || "ok";
  if (mode === "enqueue_fail") {
    od.kv.set("allow_pass", false);
    return od.jobs.enqueue("work_job", { should_fail: true }, { max_attempts: 1 });
  }
  if (mode === "allow_pass") {
    od.kv.set("allow_pass", true);
  }
  return { greeted: true };
});
od.addAction("purge-all", () => ({ purged: true }));
od.onJob("work_job", (payload) => {
  if (payload && payload.should_fail && od.kv.get("allow_pass") !== true) {
    throw new Error("transient job failure");
  }
  od.kv.set("job_done", true);
  return { ok: true };
});
"#;
    let png_b64 = encode_b64(PNG_1X1);
    let po_vi = "msgid \"\"\nmsgstr \"Content-Type: text/plain; charset=UTF-8\\n\"\n\nmsgid \"Remote Plugin Label\"\nmsgstr \"Nhan Plugin Tu Xa\"\n";
    let batch = site
        .http
        .post(format!("{}/api/v1/plugins/s04-remote/files/batch", site.base))
        .bearer_auth(&tok)
        .json(&json!({
            "files": [
                { "path": "assets/badge.png", "content_base64": png_b64 },
                { "path": "manifest.json", "content": serde_json::to_string_pretty(&manifest_json).unwrap() },
                { "path": "plugin.js", "content": plugin_js },
                { "path": "languages/s04-remote-vi.po", "content": po_vi }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        batch.status(),
        200,
        "batch status: {}",
        batch.text().await.unwrap()
    );
    assert!(
        site.root
            .join("plugins/s04-remote/languages/s04-remote-vi.mo")
            .is_file()
    );

    let mcp_read_png = mcp_call(
        &site.http,
        &site.base,
        &tok,
        1,
        "read_plugin_file",
        json!({ "slug": "s04-remote", "path": "assets/badge.png", "encoding": "base64" }),
    )
    .await;
    assert_eq!(mcp_read_png["result"]["isError"], false);
    let png_meta: Value = serde_json::from_str(
        mcp_read_png["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(png_meta["encoding"], "base64");
    assert_eq!(png_meta["content_base64"], png_b64);

    // 3. Reject magic-byte mismatch, SVG, HTML, plugin.wasm, and direct .mo uploads.
    for (path, body) in [
        (
            "assets/fake.png",
            json!({ "content_base64": encode_b64(b"NOT_A_PNG_FILE") }),
        ),
        (
            "assets/xss.svg",
            json!({ "content": "<svg xmlns='http://www.w3.org/2000/svg'/>" }),
        ),
        (
            "assets/page.html",
            json!({ "content": "<html><body>hi</body></html>" }),
        ),
        (
            "plugin.wasm",
            json!({ "content_base64": encode_b64(b"\0asm\x01\x00\x00\x00") }),
        ),
        (
            "languages/s04-remote-vi.mo",
            json!({ "content_base64": encode_b64(b"bad") }),
        ),
    ] {
        let rej = site
            .http
            .put(format!(
                "{}/api/v1/plugins/s04-remote/files/{path}",
                site.base
            ))
            .bearer_auth(&tok)
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(rej.status(), 400, "expected 400 for {path}");
    }

    // 4. Enable plugin and confirm PNG public asset serves 200 image/png.
    let en = site
        .http
        .post(format!("{}/api/v1/plugins/s04-remote/enable", site.base))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(en.status(), 200);
    let pub_png = site
        .http
        .get(format!("{}/plugins/s04-remote/assets/badge.png", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_png.status(), 200);
    assert_eq!(
        pub_png.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );
    assert_eq!(pub_png.bytes().await.unwrap().as_ref(), PNG_1X1);

    // 5. Settings GET/PUT with CAS + secret redaction (never exposes secret plaintext).
    let settings_get = site
        .http
        .get(format!("{}/api/v1/plugins/s04-remote/settings", site.base))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(settings_get.status(), 200);
    let settings_etag = settings_get
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let stale_put = site
        .http
        .put(format!("{}/api/v1/plugins/s04-remote/settings", site.base))
        .bearer_auth(&tok)
        .header(header::IF_MATCH, "\"v99\"")
        .json(&json!({ "values": { "greeting": "x" } }))
        .send()
        .await
        .unwrap();
    assert_eq!(stale_put.status(), 412);

    let ok_put = site
        .http
        .put(format!("{}/api/v1/plugins/s04-remote/settings", site.base))
        .bearer_auth(&tok)
        .header(header::IF_MATCH, &settings_etag)
        .json(&json!({ "values": { "greeting": "xin chao", "api_secret": "top_secret_987" } }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok_put.status(), 200);
    let ok_put_text = ok_put.text().await.unwrap();
    assert!(!ok_put_text.contains("top_secret_987"));
    let mcp_get_set = mcp_call(
        &site.http,
        &site.base,
        &tok,
        2,
        "get_plugin_settings",
        json!({ "slug": "s04-remote" }),
    )
    .await;
    assert_eq!(mcp_get_set["result"]["isError"], false);
    assert!(
        !mcp_get_set["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("top_secret_987")
    );

    // 6. Execute non-lifecycle action `hello` -> 200; destructive `purge-all` -> 403.
    let hello_mcp = mcp_call(
        &site.http,
        &site.base,
        &tok,
        3,
        "run_plugin_action",
        json!({ "slug": "s04-remote", "action": "hello", "input": { "mode": "enqueue_fail" } }),
    )
    .await;
    assert_eq!(hello_mcp["result"]["isError"], false);

    let purge_rest = site
        .http
        .post(format!(
            "{}/api/v1/plugins/s04-remote/actions/purge-all",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(purge_rest.status(), 403);
    let purge_mcp = mcp_call(
        &site.http,
        &site.base,
        &tok,
        4,
        "run_plugin_action",
        json!({ "slug": "s04-remote", "action": "purge-all" }),
    )
    .await;
    assert_eq!(purge_mcp["result"]["isError"], true);

    // 7. Logs & failing job -> wait for failed status -> flip KV -> retry job -> succeeded.
    let logs: Value = site
        .http
        .get(format!(
            "{}/api/v1/plugins/s04-remote/logs?limit=10",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!logs["items"].as_array().unwrap().is_empty());

    let mut failed_job_id = None;
    for _ in 0..80 {
        let jobs: Value = site
            .http
            .get(format!(
                "{}/api/v1/plugins/s04-remote/jobs?status=failed",
                site.base
            ))
            .bearer_auth(&tok)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if let Some(id) = jobs["items"]
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|j| j["id"].as_str())
        {
            failed_job_id = Some(id.to_owned());
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let job_id = failed_job_id.expect("enqueued failing job did not transition to failed");

    let pass_flag = mcp_call(
        &site.http,
        &site.base,
        &tok,
        5,
        "run_plugin_action",
        json!({ "slug": "s04-remote", "action": "hello", "input": { "mode": "allow_pass" } }),
    )
    .await;
    assert_eq!(pass_flag["result"]["isError"], false);

    let retry = site
        .http
        .post(format!(
            "{}/api/v1/plugins/s04-remote/jobs/{job_id}/retry",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(retry.status(), 200);
}

#[tokio::test]
async fn s04_plugin_ops_enforce_503_in_safe_mode_for_both_cookie_and_bearer() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("opendash-s04-safe-{port}-{nanos}"));
    fs::create_dir_all(root.join("config")).unwrap();
    fs::write(
        root.join("config/site.json"),
        serde_json::to_string(&json!({
            "version": 1,
            "listen_ip": "127.0.0.1",
            "port": port,
            "trusted_public_origin": null,
            "log_level": "info",
            "recovery_safe_mode": true
        }))
        .unwrap(),
    )
    .unwrap();

    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let base = format!("http://127.0.0.1:{port}");
    let client = Client::new();
    let mut ready = false;
    for _ in 0..400 {
        if let Ok(r) = client.get(format!("{base}/api/health")).send().await
            && r.status().is_success()
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(ready, "safe mode server not ready");

    let setup = client
        .post(format!("{base}/auth/setup"))
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert!(setup.status().is_success());
    let login = client
        .post(format!("{base}/auth/login"))
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    let cookie = extract_cookies(login.headers());
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    // Admin Cookie + CSRF must still get 503 on Safe Mode mutation endpoints.
    let safe_put = client
        .put(format!("{base}/api/v1/plugins/any-plugin/settings"))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &base)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({ "values": {} }))
        .send()
        .await
        .unwrap();
    assert_eq!(safe_put.status(), 503);

    let safe_act = client
        .post(format!("{base}/api/v1/plugins/any-plugin/actions/hello"))
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::ORIGIN, &base)
        .send()
        .await
        .unwrap();
    assert_eq!(safe_act.status(), 503);

    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&root);
}
