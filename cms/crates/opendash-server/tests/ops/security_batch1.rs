#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::fs;

use harness::*;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

async fn setup_site(label: &str) -> (TempDirGuard, ServerGuard, reqwest::Client, String, String) {
    let tmp = TempDirGuard::new(label);
    let root = tmp.path().join("site");
    let db_path = root.join("database/opendash.sqlite");
    fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let srv = spawn_server(&root, &db_path).await;
    let client = http_client();
    let (status, _, _) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/setup", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (cookie, csrf, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "sec-b1-admin",
    )
    .await;
    (tmp, srv, client, cookie, csrf)
}

async fn create_editor(
    client: &reqwest::Client,
    base: &str,
    admin_cookie: &str,
    admin_csrf: &str,
) -> (String, String) {
    let (status, _, body) = req_json(
        client,
        Method::POST,
        &format!("{base}/api/admin/users"),
        Some(admin_cookie),
        Some(admin_csrf),
        None,
        &[(header::ORIGIN.as_str(), base)],
        Some(json!({
            "username": "editor1",
            "password": "EditorPassword123!",
            "role": "editor"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create editor failed: {body}");
    let (cookie, csrf, _) =
        login_ua(client, base, "editor1", "EditorPassword123!", "sec-b1-ed").await;
    (cookie, csrf)
}

async fn create_pat(
    client: &reqwest::Client,
    base: &str,
    admin_cookie: &str,
    admin_csrf: &str,
    name: &str,
    scopes: &[&str],
) -> String {
    let (status, _, body) = req_json(
        client,
        Method::POST,
        &format!("{base}/api/admin/tokens"),
        Some(admin_cookie),
        Some(admin_csrf),
        None,
        &[(header::ORIGIN.as_str(), base)],
        Some(json!({ "name": name, "scopes": scopes })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create pat failed: {body}");
    body["token"].as_str().unwrap().to_owned()
}

async fn mcp_call_cookie(
    client: &reqwest::Client,
    base: &str,
    cookie: &str,
    csrf: &str,
    method: &str,
    params: Value,
) -> (StatusCode, Value) {
    let (status, _, body) = req_json(
        client,
        Method::POST,
        &format!("{base}/mcp"),
        Some(cookie),
        Some(csrf),
        None,
        &[(header::ORIGIN.as_str(), base)],
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })),
    )
    .await;
    (status, body)
}

async fn mcp_call_bearer(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    method: &str,
    params: Value,
) -> (StatusCode, Value) {
    let auth = format!("Bearer {token}");
    let (status, _, body) = req_json(
        client,
        Method::POST,
        &format!("{base}/mcp"),
        None,
        None,
        None,
        &[(header::AUTHORIZATION.as_str(), auth.as_str())],
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })),
    )
    .await;
    (status, body)
}

#[tokio::test]
async fn sec01_editor_cookie_blocked_on_admin_api_v1_and_mcp() {
    let (_tmp, srv, client, admin_cookie, admin_csrf) = setup_site("sec01").await;
    let (ed_cookie, ed_csrf) =
        create_editor(&client, &srv.base_url, &admin_cookie, &admin_csrf).await;
    let origin = [(header::ORIGIN.as_str(), srv.base_url.as_str())];

    let blocked_v1 = [
        (
            Method::POST,
            "/api/v1/themes",
            Some(json!({ "slug": "ed-theme" })),
        ),
        (Method::GET, "/api/v1/themes/opendash-starter/files", None),
        (Method::GET, "/api/v1/contact/submissions", None),
        (
            Method::PUT,
            "/api/v1/settings/general",
            Some(json!({ "site_title": "Nope", "tagline": "", "timezone": "UTC" })),
        ),
        (
            Method::POST,
            "/api/v1/redirects",
            Some(json!({ "source_path": "/a", "target_url": "/b", "status_code": 301 })),
        ),
    ];
    for (method, path, body) in blocked_v1 {
        let (st, _, resp) = req_json(
            &client,
            method,
            &format!("{}{path}", srv.base_url),
            Some(&ed_cookie),
            Some(&ed_csrf),
            Some("\"v1\""),
            &origin,
            body,
        )
        .await;
        assert_eq!(
            st,
            StatusCode::FORBIDDEN,
            "expected 403 for Editor on {path}, got {st}: {resp}"
        );
    }

    for (tool, args) in [
        ("list_contact_submissions", json!({})),
        ("list_themes", json!({})),
        (
            "update_general_settings",
            json!({ "version": 1, "site_title": "Nope", "tagline": "", "timezone": "UTC" }),
        ),
    ] {
        let (st, body) = mcp_call_cookie(
            &client,
            &srv.base_url,
            &ed_cookie,
            &ed_csrf,
            "tools/call",
            json!({ "name": tool, "arguments": args }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            body["result"]["isError"], true,
            "expected MCP isError for Editor on {tool}: {body}"
        );
    }

    let (_, res_body) = mcp_call_cookie(
        &client,
        &srv.base_url,
        &ed_cookie,
        &ed_csrf,
        "resources/read",
        json!({ "uri": "opendash://menus" }),
    )
    .await;
    assert!(
        res_body["error"].is_object(),
        "expected JSON-RPC error for Editor reading opendash://menus: {res_body}"
    );

    // Admin cookie still succeeds on Admin-only endpoints.
    let (admin_st, _, _) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/v1/contact/submissions", srv.base_url),
        Some(&admin_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(admin_st, StatusCode::OK);
}

#[tokio::test]
async fn sec02_mfa_setup_only_cookie_blocked_on_api_v1_and_mcp() {
    let (_tmp, srv, client, admin_cookie, admin_csrf) = setup_site("sec02").await;
    let origin = [(header::ORIGIN.as_str(), srv.base_url.as_str())];

    let (gst, _, gbody) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/settings/auth-security", srv.base_url),
        Some(&admin_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(gst, StatusCode::OK);
    let ver = gbody["version"].as_i64().unwrap();
    let (pst, _, pbody) = req_json(
        &client,
        Method::PUT,
        &format!("{}/api/admin/settings/auth-security", srv.base_url),
        Some(&admin_cookie),
        Some(&admin_csrf),
        Some(&format!("\"v{ver}\"")),
        &origin,
        Some(json!({ "two_factor_policy": "require_all" })),
    )
    .await;
    assert_eq!(pst, StatusCode::OK, "policy put failed: {pbody}");

    // Log in again without 2FA configured -> mfa_setup_only session.
    let (mfa_cookie, mfa_csrf, login_body) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "sec-b1-mfa",
    )
    .await;
    assert_eq!(login_body["mfa_setup_required"], true);

    let (me_st, _, _) = req_json(
        &client,
        Method::GET,
        &format!("{}/auth/me", srv.base_url),
        Some(&mfa_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(me_st, StatusCode::OK);

    for path in [
        "/api/v1/site/overview",
        "/api/v1/content-types/post/entries",
    ] {
        let (st, _, body) = req_json(
            &client,
            Method::GET,
            &format!("{}{path}", srv.base_url),
            Some(&mfa_cookie),
            Some(&mfa_csrf),
            None,
            &[],
            None,
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "expected 403 on {path}: {body}");
        assert!(
            body.to_string().contains("mfa_setup_required"),
            "expected mfa_setup_required on {path}: {body}"
        );
    }

    let (mcp_st, mcp_body) = mcp_call_cookie(
        &client,
        &srv.base_url,
        &mfa_cookie,
        &mfa_csrf,
        "tools/list",
        json!({}),
    )
    .await;
    assert_eq!(mcp_st, StatusCode::FORBIDDEN, "mcp body: {mcp_body}");
    assert!(mcp_body.to_string().contains("mfa_setup_required"));
}

#[tokio::test]
async fn sec03_mcp_access_only_token_cannot_read_scoped_tools_or_resources() {
    let (_tmp, srv, client, admin_cookie, admin_csrf) = setup_site("sec03").await;
    let mcp_only = create_pat(
        &client,
        &srv.base_url,
        &admin_cookie,
        &admin_csrf,
        "mcp-only",
        &["mcp:access"],
    )
    .await;
    let reader = create_pat(
        &client,
        &srv.base_url,
        &admin_cookie,
        &admin_csrf,
        "mcp-reader",
        &["mcp:access", "site:read", "content:read"],
    )
    .await;

    for (tool, args) in [
        ("list_entries", json!({ "content_type": "post" })),
        ("list_contact_submissions", json!({})),
        ("site_overview", json!({})),
        ("list_media", json!({})),
        ("list_redirects", json!({})),
    ] {
        let (_, body) = mcp_call_bearer(
            &client,
            &srv.base_url,
            &mcp_only,
            "tools/call",
            json!({ "name": tool, "arguments": args }),
        )
        .await;
        assert_eq!(
            body["result"]["isError"], true,
            "expected mcp:access-only token denied on {tool}: {body}"
        );
    }

    for uri in [
        "opendash://site/overview",
        "opendash://commerce/overview",
        "opendash://menus",
    ] {
        let (_, body) = mcp_call_bearer(
            &client,
            &srv.base_url,
            &mcp_only,
            "resources/read",
            json!({ "uri": uri }),
        )
        .await;
        assert!(
            body["error"].is_object(),
            "expected JSON-RPC error for mcp:access-only on {uri}: {body}"
        );
    }

    let (_, ok_tool) = mcp_call_bearer(
        &client,
        &srv.base_url,
        &reader,
        "tools/call",
        json!({ "name": "site_overview", "arguments": {} }),
    )
    .await;
    assert_eq!(ok_tool["result"]["isError"], false, "ok_tool: {ok_tool}");

    let (_, ok_res) = mcp_call_bearer(
        &client,
        &srv.base_url,
        &reader,
        "resources/read",
        json!({ "uri": "opendash://site/overview" }),
    )
    .await;
    assert!(ok_res["result"].is_object(), "ok_res: {ok_res}");
}

#[tokio::test]
async fn sec04_mcp_and_api_v1_enforce_entry_role_gate_sanitization_and_redaction() {
    let (_tmp, srv, client, admin_cookie, admin_csrf) = setup_site("sec04").await;
    let (ed_cookie, ed_csrf) =
        create_editor(&client, &srv.base_url, &admin_cookie, &admin_csrf).await;
    let origin = [(header::ORIGIN.as_str(), srv.base_url.as_str())];

    let (_, _, gcur) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/settings/general", srv.base_url),
        Some(&admin_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    let gver = gcur["version"].as_i64().unwrap();
    let (gst, _, gput) = req_json(
        &client,
        Method::PUT,
        &format!("{}/api/admin/settings/general", srv.base_url),
        Some(&admin_cookie),
        Some(&admin_csrf),
        Some(&format!("\"v{gver}\"")),
        &origin,
        Some(json!({
            "site_title": gcur["site_title"],
            "tagline": gcur["tagline"],
            "timezone": gcur["timezone"],
            "unfiltered_html_policy": "admin_only"
        })),
    )
    .await;
    assert_eq!(gst, StatusCode::OK, "general put failed: {gput}");

    let (cst, _, _) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/content-types", srv.base_url),
        Some(&admin_cookie),
        Some(&admin_csrf),
        None,
        &origin,
        Some(json!({ "key": "brief", "label": "Brief" })),
    )
    .await;
    assert_eq!(cst, StatusCode::CREATED);

    let (fst, _, fbody) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/content-field-groups", srv.base_url),
        Some(&admin_cookie),
        Some(&admin_csrf),
        None,
        &origin,
        Some(json!({
            "local_key": "brief_fields",
            "title": "Brief Fields",
            "target_types": ["brief"],
            "fields": [
                { "key": "notes", "label": "Notes", "type": "richtext" },
                {
                    "key": "admin_note",
                    "label": "Admin Note",
                    "type": "text",
                    "acl": { "min_view_role": "admin", "min_edit_role": "admin", "public_exposure": "private" }
                }
            ]
        })),
    )
    .await;
    assert_eq!(fst, StatusCode::CREATED, "field group failed: {fbody}");

    let (est, _, created) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/v1/content-types/brief/entries", srv.base_url),
        Some(&admin_cookie),
        Some(&admin_csrf),
        None,
        &origin,
        Some(json!({
            "title": "Secret Brief",
            "slug": "secret-brief",
            "values": { "notes": "<p>Safe</p>", "admin_note": "TOP_SECRET_42" }
        })),
    )
    .await;
    assert_eq!(est, StatusCode::CREATED, "admin create failed: {created}");
    let entry_id = created["id"].as_i64().unwrap();

    // REST reads redact admin_note for Editor.
    let (lst, _, list_body) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/v1/content-types/brief/entries", srv.base_url),
        Some(&ed_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(lst, StatusCode::OK);
    assert!(!list_body.to_string().contains("TOP_SECRET_42"));

    let (gst2, _, get_body) = req_json(
        &client,
        Method::GET,
        &format!(
            "{}/api/v1/content-types/brief/entries/{entry_id}",
            srv.base_url
        ),
        Some(&ed_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(gst2, StatusCode::OK);
    assert!(!get_body.to_string().contains("TOP_SECRET_42"));

    // MCP reads redact admin_note for Editor.
    for (tool, args) in [
        ("list_entries", json!({ "content_type": "brief" })),
        (
            "get_entry",
            json!({ "content_type": "brief", "id": entry_id }),
        ),
    ] {
        let (_, mbody) = mcp_call_cookie(
            &client,
            &srv.base_url,
            &ed_cookie,
            &ed_csrf,
            "tools/call",
            json!({ "name": tool, "arguments": args }),
        )
        .await;
        assert!(
            !mbody.to_string().contains("TOP_SECRET_42"),
            "{tool}: {mbody}"
        );
    }

    // MCP create_entry blocks Editor writing admin_note and sanitizes <script> in richtext.
    let (_, denied_write) = mcp_call_cookie(
        &client,
        &srv.base_url,
        &ed_cookie,
        &ed_csrf,
        "tools/call",
        json!({
            "name": "create_entry",
            "arguments": {
                "content_type": "brief",
                "title": "Blocked",
                "slug": "blocked-note",
                "values": { "admin_note": "forged" }
            }
        }),
    )
    .await;
    assert_eq!(denied_write["result"]["isError"], true, "{denied_write}");

    let (_, sanitized_create) = mcp_call_cookie(
        &client,
        &srv.base_url,
        &ed_cookie,
        &ed_csrf,
        "tools/call",
        json!({
            "name": "create_entry",
            "arguments": {
                "content_type": "brief",
                "title": "Sanitized",
                "slug": "sanitized-note",
                "values": { "notes": "<script>alert(1)</script><p>ok</p>" }
            }
        }),
    )
    .await;
    let create_text = sanitized_create["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert!(
        !create_text.contains("<script"),
        "script leaked: {create_text}"
    );
    assert!(
        create_text.contains("ok"),
        "expected safe body: {create_text}"
    );

    // Duplicate (REST and MCP) must not copy or expose admin_note.
    let (dst, _, dup_body) = req_json(
        &client,
        Method::POST,
        &format!(
            "{}/api/v1/content-types/brief/entries/{entry_id}/duplicate",
            srv.base_url
        ),
        Some(&ed_cookie),
        Some(&ed_csrf),
        None,
        &origin,
        None,
    )
    .await;
    assert_eq!(dst, StatusCode::CREATED, "rest dup failed: {dup_body}");
    let dup_id = dup_body["id"].as_i64().unwrap();
    let (_, _, admin_dup_read) = req_json(
        &client,
        Method::GET,
        &format!(
            "{}/api/v1/content-types/brief/entries/{dup_id}",
            srv.base_url
        ),
        Some(&admin_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert!(!admin_dup_read.to_string().contains("TOP_SECRET_42"));

    let (_, mcp_dup) = mcp_call_cookie(
        &client,
        &srv.base_url,
        &ed_cookie,
        &ed_csrf,
        "tools/call",
        json!({ "name": "duplicate_entry", "arguments": { "content_type": "brief", "id": entry_id } }),
    )
    .await;
    assert!(!mcp_dup.to_string().contains("TOP_SECRET_42"));
    let mcp_dup_val: Value =
        serde_json::from_str(mcp_dup["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let mcp_dup_id = mcp_dup_val["id"].as_i64().unwrap();
    let (_, _, admin_mcp_dup_read) = req_json(
        &client,
        Method::GET,
        &format!(
            "{}/api/v1/content-types/brief/entries/{mcp_dup_id}",
            srv.base_url
        ),
        Some(&admin_cookie),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert!(!admin_mcp_dup_read.to_string().contains("TOP_SECRET_42"));
}
