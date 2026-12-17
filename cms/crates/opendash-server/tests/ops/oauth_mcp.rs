#[path = "../support/seo_authoring_harness.rs"]
mod support;
use reqwest::header;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::*;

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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn oauth_dcr_pkce_rotation_and_mcp_theme_tools_e2e() {
    let site = Site::start().await;

    // 1. /mcp unauthenticated returns 401 with WWW-Authenticate resource_metadata.
    let unauth = site
        .http
        .post(format!("{}/mcp", site.base))
        .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), 401);
    let www = unauth
        .headers()
        .get(header::WWW_AUTHENTICATE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(www.contains("resource_metadata="));
    assert!(www.contains("/.well-known/oauth-protected-resource"));

    // 2. Discovery endpoints.
    let prm: Value = site
        .http
        .get(format!(
            "{}/.well-known/oauth-protected-resource",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(prm["resource"], format!("{}/mcp", site.base));
    let scopes_supported = prm["scopes_supported"].as_array().unwrap();
    assert!(scopes_supported.iter().any(|v| v == "theme_code:write"));
    assert!(!scopes_supported.iter().any(|v| v == "admin"));

    // 3. DCR blocks "admin" scope and bad redirect_uri, accepts valid loopback PKCE client.
    let bad_dcr = site
        .http
        .post(format!("{}/oauth/register", site.base))
        .json(&json!({
            "client_name": "Bad",
            "redirect_uris": ["http://127.0.0.1:9999/cb"],
            "scope": "admin"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_dcr.status(), 400);

    let dcr_res: Value = site
        .http
        .post(format!("{}/oauth/register", site.base))
        .json(&json!({
            "client_name": "Test MCP Client",
            "redirect_uris": ["http://127.0.0.1:19999/callback"],
            "token_endpoint_auth_method": "none",
            "scope": "site:read content:read theme_code:write mcp:access"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let client_id = dcr_res["client_id"].as_str().unwrap().to_owned();

    // 4. PKCE S256 authorize decision via Admin session.
    let verifier = "opendash_pkce_verifier_1234567890_abcdefghijklmnopqrstuvwxyz";
    let challenge = base64url_no_pad(&Sha256::digest(verifier.as_bytes()));

    let ctx_res = site
        .api(
            reqwest::Method::GET,
            &format!(
                "/api/admin/oauth/authorize/context?client_id={}&redirect_uri={}&code_challenge={}&scope=site:read+theme_code:write+mcp:access&state=st1",
                client_id, "http://127.0.0.1:19999/callback", challenge
            ),
            None,
            None,
        )
        .await;
    assert_eq!(ctx_res.status(), 200);
    let ctx_json: Value = ctx_res.json().await.unwrap();
    assert_eq!(ctx_json["high_risk_theme_code"], true);

    let dec_res = site
        .json(
            reqwest::Method::POST,
            "/api/admin/oauth/authorize/decision",
            None,
            Some(json!({
                "client_id": client_id,
                "redirect_uri": "http://127.0.0.1:19999/callback",
                "code_challenge": challenge,
                "scopes": ["site:read", "theme_code:write", "mcp:access"],
                "state": "st1",
                "resource": null,
                "approve": true
            })),
        )
        .await;
    let redirect_to = dec_res["redirect_to"].as_str().unwrap();
    let parsed = url::Url::parse(redirect_to).unwrap();
    let code = parsed
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();

    // 5. Exchange code -> od_oat_ + od_ort_.
    let tok_res = site
        .http
        .post(format!("{}/oauth/token", site.base))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", "http://127.0.0.1:19999/callback"),
            ("client_id", client_id.as_str()),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(tok_res.status(), 200);
    let tok_json: Value = tok_res.json().await.unwrap();
    let access_token = tok_json["access_token"].as_str().unwrap().to_owned();
    let refresh_token = tok_json["refresh_token"].as_str().unwrap().to_owned();
    assert!(access_token.starts_with("od_oat_"));

    // 6. Call /mcp with od_oat_ token, verify MCP-Protocol-Version header & theme tools!
    let init_resp = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&access_token)
        .header("mcp-protocol-version", "2025-03-26")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0" }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(init_resp.status(), 200);
    assert_eq!(
        init_resp
            .headers()
            .get("mcp-protocol-version")
            .unwrap()
            .to_str()
            .unwrap(),
        "2025-03-26"
    );

    let mcp_create = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&access_token)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "create_theme",
                "arguments": { "slug": "mcp-oauth-theme", "name": "MCP OAuth Theme" }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(mcp_create.status(), 200);
    let mcp_create_json: Value = mcp_create.json().await.unwrap();
    assert_eq!(mcp_create_json["result"]["isError"], false);

    // OAuth token cannot access /api/admin/*.
    let admin_deny = site
        .http
        .get(format!("{}/api/admin/users", site.base))
        .bearer_auth(&access_token)
        .send()
        .await
        .unwrap();
    assert_eq!(admin_deny.status(), 403);

    // 7. Refresh token rotation + replay reuse detection revokes family.
    let rot1: Value = site
        .http
        .post(format!("{}/oauth/token", site.base))
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.as_str()),
            ("client_id", client_id.as_str()),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let access2 = rot1["access_token"].as_str().unwrap().to_owned();

    // Replay old refresh_token -> fails and revokes entire family (access2 also invalid).
    let replay = site
        .http
        .post(format!("{}/oauth/token", site.base))
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.as_str()),
            ("client_id", client_id.as_str()),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status(), 400);

    let after_revoke = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&access2)
        .json(&json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" }))
        .send()
        .await
        .unwrap();
    assert_eq!(after_revoke.status(), 401);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_body_limit_allows_large_media_and_blueprint_rejects_others() {
    let site = Site::start().await;
    let tok = site.token("full_site_builder").await;
    let pad = "a".repeat(4 * 1024 * 1024 + 8192);

    // Non-media / non-blueprint MCP calls > 4 MiB are rejected with 413 Payload Too Large.
    let denied = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&tok)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "list_media",
                "arguments": { "padding": pad }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), reqwest::StatusCode::PAYLOAD_TOO_LARGE);

    // upload_media > 4 MiB passes the route limit & MCP dispatcher check (reaches handler, not 413).
    let upload = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&tok)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "upload_media",
                "arguments": {
                    "filename": "large.png",
                    "content_type": "image/png",
                    "data_base64": "A".repeat(4 * 1024 * 1024 + 4096)
                }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(upload.status(), reqwest::StatusCode::OK);

    // blueprint_apply > 4 MiB also passes the MCP dispatcher limit cleanly.
    let bp = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&tok)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "blueprint_apply",
                "arguments": {
                    "dry_run": true,
                    "blueprint": {
                        "blueprint_version": 1,
                        "entries": [{
                            "content_type": "post",
                            "slug": "big-bp-post",
                            "title": "Big Post",
                            "values": { "body": "B".repeat(4 * 1024 * 1024 + 4096) }
                        }]
                    }
                }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bp.status(), reqwest::StatusCode::OK);
}
