//! Package 2 REST v1 (`/api/v1/plugins*`) & OAuth + MCP plugin authoring tests.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use std::io::Write;

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::Site;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn base64url_no_pad(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        }
    }
    out
}

fn build_plugin_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zip = ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in files {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }
    buf
}

async fn call_mcp(site: &Site, token: &str, id: i64, name: &str, args: Value) {
    let res: Value = site
        .http
        .post(format!("{}/mcp", site.base))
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
        .unwrap();
    assert_eq!(res["result"]["isError"], false, "mcp {name}: {res}");
}

#[tokio::test]
async fn p2_rest_v1_and_mcp_plugin_authoring_and_zip_readonly() {
    let site = Site::start().await;

    // 1. PAT scope enforcement: read-only PAT fails 403 on plugin code writes.
    let read_pat = site
        .json(
            Method::POST,
            "/api/admin/tokens",
            None,
            Some(json!({
                "name": "ro",
                "scopes": ["site:read", "mcp:access"],
                "expires_days": 1
            })),
        )
        .await["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let deny = site
        .http
        .post(format!("{}/api/v1/plugins", site.base))
        .bearer_auth(&read_pat)
        .json(&json!({ "slug": "denied-shop" }))
        .send()
        .await
        .unwrap();
    assert_eq!(deny.status(), StatusCode::FORBIDDEN);

    let write_pat = site
        .json(
            Method::POST,
            "/api/admin/tokens",
            None,
            Some(json!({
                "name": "rw",
                "scopes": ["site:read", "plugin_code:write", "mcp:access"],
                "expires_days": 1
            })),
        )
        .await["token"]
        .as_str()
        .unwrap()
        .to_owned();

    // 2. REST v1 plugin scaffold, ETag 412 check, batch write, validate, enable, reload.
    let cr = site
        .http
        .post(format!("{}/api/v1/plugins", site.base))
        .bearer_auth(&write_pat)
        .json(&json!({ "slug": "api-shop", "name": "API Shop" }))
        .send()
        .await
        .unwrap();
    assert_eq!(cr.status(), StatusCode::CREATED);

    let read_js = site
        .http
        .get(format!(
            "{}/api/v1/plugins/api-shop/files/plugin.js",
            site.base
        ))
        .bearer_auth(&write_pat)
        .send()
        .await
        .unwrap();
    assert_eq!(read_js.status(), StatusCode::OK);
    let etag = read_js
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();

    let stale = site
        .http
        .put(format!(
            "{}/api/v1/plugins/api-shop/files/plugin.js",
            site.base
        ))
        .bearer_auth(&write_pat)
        .header(header::IF_MATCH, "\"stale-etag\"")
        .json(&json!({ "content": "od.addRoute('ping', () => ({ json: { ver: 0 } }));" }))
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);

    let put_ok = site
        .http
        .put(format!(
            "{}/api/v1/plugins/api-shop/files/plugin.js",
            site.base
        ))
        .bearer_auth(&write_pat)
        .header(header::IF_MATCH, &etag)
        .json(&json!({ "content": "// updated" }))
        .send()
        .await
        .unwrap();
    assert_eq!(put_ok.status(), StatusCode::OK);

    let m = json!({
        "id": "api-shop",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "API Shop",
        "entrypoint": "plugin.js",
        "routes": [{
            "id": "ping",
            "method": "GET",
            "path": "/api-shop/ping",
            "access": "public",
            "mount": "root"
        }]
    });
    let batch = site
        .http
        .post(format!("{}/api/v1/plugins/api-shop/files/batch", site.base))
        .bearer_auth(&write_pat)
        .json(&json!({
            "files": [
                { "path": "manifest.json", "content": m.to_string() },
                { "path": "plugin.js", "content": "od.addRoute('ping', () => ({ json: { ver: 1 } }));" }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(batch.status(), StatusCode::OK);

    let val = site
        .http
        .post(format!("{}/api/v1/plugins/api-shop/validate", site.base))
        .bearer_auth(&write_pat)
        .send()
        .await
        .unwrap();
    assert_eq!(val.status(), StatusCode::OK);
    assert_eq!(val.json::<Value>().await.unwrap()["valid"], true);

    let en = site
        .http
        .post(format!("{}/api/v1/plugins/api-shop/enable", site.base))
        .bearer_auth(&write_pat)
        .send()
        .await
        .unwrap();
    assert_eq!(en.status(), StatusCode::OK);
    let r1: Value = site
        .http
        .get(format!("{}/api-shop/ping", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r1["ver"], 1);

    // PUT with current ETag updates api-shop, and disk edit + /reload evicts warm worker.
    let etag2 = site
        .http
        .get(format!(
            "{}/api/v1/plugins/api-shop/files/plugin.js",
            site.base
        ))
        .bearer_auth(&write_pat)
        .send()
        .await
        .unwrap()
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let put2 = site
        .http
        .put(format!(
            "{}/api/v1/plugins/api-shop/files/plugin.js",
            site.base
        ))
        .bearer_auth(&write_pat)
        .header(header::IF_MATCH, &etag2)
        .json(&json!({ "content": "od.addRoute('ping', () => ({ json: { ver: 2 } }));" }))
        .send()
        .await
        .unwrap();
    assert_eq!(put2.status(), StatusCode::OK);
    let r2: Value = site
        .http
        .get(format!("{}/api-shop/ping", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r2["ver"], 2);

    std::fs::write(
        site.root.join("plugins/api-shop/plugin.js"),
        "od.addRoute('ping', () => ({ json: { ver: 3 } }));",
    )
    .unwrap();
    let rel = site
        .http
        .post(format!("{}/api/v1/plugins/api-shop/reload", site.base))
        .bearer_auth(&write_pat)
        .send()
        .await
        .unwrap();
    assert_eq!(rel.status(), StatusCode::OK);
    let r3: Value = site
        .http
        .get(format!("{}/api-shop/ping", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r3["ver"], 3);

    // 3. ZIP-installed plugin refuses live file writes with 409 CONFLICT.
    let zip_manifest = json!({
        "id": "zip-ro-plugin",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 3,
        "min_host_version": "0.1.0",
        "name": "Zip RO",
        "entrypoint": "plugin.js"
    });
    let zip_inst = site
        .http
        .post(format!("{}/api/admin/plugins", site.base))
        .header(header::COOKIE, &site.cookie)
        .header(header::ORIGIN, &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(build_plugin_zip(&[
            ("manifest.json", zip_manifest.to_string().as_bytes()),
            ("plugin.js", b"od.addAction('noop', () => ({}));"),
        ]))
        .send()
        .await
        .unwrap();
    assert_eq!(zip_inst.status(), StatusCode::CREATED);
    let zip_edit = site
        .http
        .put(format!(
            "{}/api/v1/plugins/zip-ro-plugin/files/plugin.js",
            site.base
        ))
        .bearer_auth(&write_pat)
        .json(&json!({ "content": "// forbidden" }))
        .send()
        .await
        .unwrap();
    assert_eq!(zip_edit.status(), StatusCode::CONFLICT);

    // 4. OAuth 2.1 DCR + PKCE + /mcp JSON-RPC plugin tools workflow.
    let dcr: Value = site
        .http
        .post(format!("{}/oauth/register", site.base))
        .json(&json!({
            "client_name": "P2 MCP Client",
            "redirect_uris": ["http://127.0.0.1:19998/cb"],
            "token_endpoint_auth_method": "none",
            "scope": "site:read plugin_code:write mcp:access"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let cid = dcr["client_id"].as_str().unwrap();
    let verifier = "p2_pkce_verifier_1234567890_abcdefghijklmnopqrstuvwxyz";
    let challenge = base64url_no_pad(&Sha256::digest(verifier.as_bytes()));
    let redir = site
        .json(
            Method::POST,
            "/api/admin/oauth/authorize/decision",
            None,
            Some(json!({
                "client_id": cid,
                "redirect_uri": "http://127.0.0.1:19998/cb",
                "code_challenge": challenge,
                "scopes": ["site:read", "plugin_code:write", "mcp:access"],
                "state": "p2",
                "resource": null,
                "approve": true
            })),
        )
        .await["redirect_to"]
        .as_str()
        .unwrap()
        .to_owned();
    let code = url::Url::parse(&redir)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let oat = site
        .http
        .post(format!("{}/oauth/token", site.base))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", "http://127.0.0.1:19998/cb"),
            ("client_id", cid),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["access_token"]
        .as_str()
        .unwrap()
        .to_owned();

    call_mcp(
        &site,
        &oat,
        1,
        "create_plugin",
        json!({ "slug": "mcp-shop", "name": "MCP Shop" }),
    )
    .await;
    let mcp_manifest = json!({
        "id": "mcp-shop",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "MCP Shop",
        "entrypoint": "plugin.js",
        "routes": [{
            "id": "status",
            "method": "GET",
            "path": "/mcp-shop/status",
            "access": "public",
            "mount": "root"
        }]
    });
    call_mcp(
        &site,
        &oat,
        2,
        "write_plugin_file",
        json!({ "slug": "mcp-shop", "path": "manifest.json", "content": mcp_manifest.to_string() }),
    )
    .await;
    call_mcp(
        &site,
        &oat,
        3,
        "write_plugin_file",
        json!({ "slug": "mcp-shop", "path": "plugin.js", "content": "od.addRoute('status', () => ({ json: { status: 'mcp-v1' } }));" }),
    )
    .await;
    call_mcp(
        &site,
        &oat,
        4,
        "validate_plugin",
        json!({ "slug": "mcp-shop" }),
    )
    .await;
    call_mcp(
        &site,
        &oat,
        5,
        "toggle_plugin",
        json!({ "slug": "mcp-shop", "enabled": true }),
    )
    .await;

    let m1: Value = site
        .http
        .get(format!("{}/mcp-shop/status", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(m1["status"], "mcp-v1");

    call_mcp(
        &site,
        &oat,
        6,
        "write_plugin_file",
        json!({ "slug": "mcp-shop", "path": "plugin.js", "content": "od.addRoute('status', () => ({ json: { status: 'mcp-v2' } }));" }),
    )
    .await;
    call_mcp(
        &site,
        &oat,
        7,
        "reload_plugin",
        json!({ "slug": "mcp-shop" }),
    )
    .await;
    let m2: Value = site
        .http
        .get(format!("{}/mcp-shop/status", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(m2["status"], "mcp-v2");
}
