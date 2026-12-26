#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::fs;

use harness::*;
use reqwest::{Client, Method, StatusCode, header};
use serde_json::{Value, json};

struct SiteCtx {
    _tmp: TempDirGuard,
    srv: ServerGuard,
    client: Client,
    admin_cookie: String,
    admin_csrf: String,
}

impl SiteCtx {
    async fn boot(label: &str) -> Self {
        let tmp = TempDirGuard::new(label);
        let root = tmp.path().join("site");
        let db_path = root.join("database/opendash.sqlite");
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let srv = spawn_server(&root, &db_path).await;
        let client = http_client();
        let (st, _, _) = req_json(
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
        assert_eq!(st, StatusCode::CREATED);
        let (admin_cookie, admin_csrf, _) = login_ua(
            &client,
            &srv.base_url,
            "admin",
            "AdminPassword123!",
            "sec-b1-admin",
        )
        .await;
        Self {
            _tmp: tmp,
            srv,
            client,
            admin_cookie,
            admin_csrf,
        }
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        cookie: &str,
        csrf: Option<&str>,
        if_match: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let origin = [(header::ORIGIN.as_str(), self.srv.base_url.as_str())];
        let extra: &[(&str, &str)] = if csrf.is_some() { &origin } else { &[] };
        let (st, _, val) = req_json(
            &self.client,
            method,
            &format!("{}{path}", self.srv.base_url),
            Some(cookie),
            csrf,
            if_match,
            extra,
            body,
        )
        .await;
        (st, val)
    }

    async fn create_editor(&self) -> (String, String) {
        let (st, body) = self
            .call(
                Method::POST,
                "/api/admin/users",
                &self.admin_cookie,
                Some(&self.admin_csrf),
                None,
                Some(
                    json!({ "username": "editor1", "password": "EditorPassword123!", "role": "editor" }),
                ),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "create editor failed: {body}");
        let (c, csrf, _) = login_ua(
            &self.client,
            &self.srv.base_url,
            "editor1",
            "EditorPassword123!",
            "sec-b1-ed",
        )
        .await;
        (c, csrf)
    }

    async fn create_pat(&self, name: &str, scopes: &[&str]) -> String {
        let (st, body) = self
            .call(
                Method::POST,
                "/api/admin/tokens",
                &self.admin_cookie,
                Some(&self.admin_csrf),
                None,
                Some(json!({ "name": name, "scopes": scopes })),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "create pat failed: {body}");
        body["token"].as_str().unwrap().to_owned()
    }

    async fn mcp_cookie(
        &self,
        cookie: &str,
        csrf: &str,
        method: &str,
        params: Value,
    ) -> (StatusCode, Value) {
        self.call(
            Method::POST,
            "/mcp",
            cookie,
            Some(csrf),
            None,
            Some(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })),
        )
        .await
    }

    async fn mcp_bearer(&self, token: &str, method: &str, params: Value) -> (StatusCode, Value) {
        let auth = format!("Bearer {token}");
        let (st, _, val) = req_json(
            &self.client,
            Method::POST,
            &format!("{}/mcp", self.srv.base_url),
            None,
            None,
            None,
            &[(header::AUTHORIZATION.as_str(), auth.as_str())],
            Some(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })),
        )
        .await;
        (st, val)
    }
}

#[tokio::test]
async fn sec01_editor_cookie_blocked_on_admin_api_v1_and_mcp() {
    let ctx = SiteCtx::boot("sec01").await;
    let (ed_cookie, ed_csrf) = ctx.create_editor().await;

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
        let (st, resp) = ctx
            .call(
                method,
                path,
                &ed_cookie,
                Some(&ed_csrf),
                Some("\"v1\""),
                body,
            )
            .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "Editor on {path}: {st} {resp}");
    }

    for (tool, args) in [
        ("list_contact_submissions", json!({})),
        ("list_themes", json!({})),
        (
            "update_general_settings",
            json!({ "version": 1, "site_title": "Nope", "tagline": "", "timezone": "UTC" }),
        ),
    ] {
        let (st, body) = ctx
            .mcp_cookie(
                &ed_cookie,
                &ed_csrf,
                "tools/call",
                json!({ "name": tool, "arguments": args }),
            )
            .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(body["result"]["isError"], true, "Editor MCP {tool}: {body}");
    }

    let (_, res_body) = ctx
        .mcp_cookie(
            &ed_cookie,
            &ed_csrf,
            "resources/read",
            json!({ "uri": "opendash://menus" }),
        )
        .await;
    assert!(
        res_body["error"].is_object(),
        "Editor menus resource: {res_body}"
    );

    let (admin_st, _) = ctx
        .call(
            Method::GET,
            "/api/v1/contact/submissions",
            &ctx.admin_cookie,
            None,
            None,
            None,
        )
        .await;
    assert_eq!(admin_st, StatusCode::OK);
}

#[tokio::test]
async fn sec02_mfa_setup_only_cookie_blocked_on_api_v1_and_mcp() {
    let ctx = SiteCtx::boot("sec02").await;
    let (s_setup, setup_v) = ctx
        .call(
            Method::POST,
            "/api/admin/profile/2fa/setup",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            None,
            Some(json!({ "current_password": "AdminPassword123!" })),
        )
        .await;
    assert_eq!(s_setup, StatusCode::OK, "2fa setup failed: {setup_v}");
    let sec_b32 = setup_v["secret_base32"].as_str().unwrap();
    let (s_conf, conf_v) = ctx
        .call(
            Method::POST,
            "/api/admin/profile/2fa/confirm",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            None,
            Some(json!({ "code": totp_now(sec_b32) })),
        )
        .await;
    assert_eq!(s_conf, StatusCode::OK, "2fa confirm failed: {conf_v}");

    let (gst, gbody) = ctx
        .call(
            Method::GET,
            "/api/admin/settings/auth-security",
            &ctx.admin_cookie,
            None,
            None,
            None,
        )
        .await;
    assert_eq!(gst, StatusCode::OK);
    let ver = gbody["version"].as_i64().unwrap();
    let (pst, pbody) = ctx
        .call(
            Method::PUT,
            "/api/admin/settings/auth-security",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            Some(&format!("\"v{ver}\"")),
            Some(json!({ "two_factor_policy": "require_all" })),
        )
        .await;
    assert_eq!(pst, StatusCode::OK, "policy put failed: {pbody}");

    // Editor has not enrolled 2FA -> login issues an mfa_setup_only session cookie.
    let (mfa_cookie, mfa_csrf) = ctx.create_editor().await;

    let (me_st, _) = ctx
        .call(Method::GET, "/auth/me", &mfa_cookie, None, None, None)
        .await;
    assert_eq!(me_st, StatusCode::OK);

    for path in [
        "/api/v1/site/overview",
        "/api/v1/content-types/post/entries",
    ] {
        let (st, body) = ctx
            .call(Method::GET, path, &mfa_cookie, Some(&mfa_csrf), None, None)
            .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{path}: {body}");
        assert!(body.to_string().contains("mfa_setup_required"), "{body}");
    }

    let (mcp_st, mcp_body) = ctx
        .mcp_cookie(&mfa_cookie, &mfa_csrf, "tools/list", json!({}))
        .await;
    assert_eq!(mcp_st, StatusCode::FORBIDDEN, "{mcp_body}");
    assert!(mcp_body.to_string().contains("mfa_setup_required"));
}

#[tokio::test]
async fn sec03_mcp_access_only_token_cannot_read_scoped_tools_or_resources() {
    let ctx = SiteCtx::boot("sec03").await;
    let mcp_only = ctx.create_pat("mcp-only", &["mcp:access"]).await;
    let reader = ctx
        .create_pat("mcp-reader", &["mcp:access", "site:read", "content:read"])
        .await;

    for (tool, args) in [
        ("list_entries", json!({ "content_type": "post" })),
        ("list_contact_submissions", json!({})),
        ("site_overview", json!({})),
        ("list_media", json!({})),
        ("list_redirects", json!({})),
    ] {
        let (_, body) = ctx
            .mcp_bearer(
                &mcp_only,
                "tools/call",
                json!({ "name": tool, "arguments": args }),
            )
            .await;
        assert_eq!(body["result"]["isError"], true, "{tool}: {body}");
    }

    for uri in [
        "opendash://site/overview",
        "opendash://commerce/overview",
        "opendash://menus",
    ] {
        let (_, body) = ctx
            .mcp_bearer(&mcp_only, "resources/read", json!({ "uri": uri }))
            .await;
        assert!(body["error"].is_object(), "{uri}: {body}");
    }

    let (_, ok_tool) = ctx
        .mcp_bearer(
            &reader,
            "tools/call",
            json!({ "name": "site_overview", "arguments": {} }),
        )
        .await;
    assert_eq!(ok_tool["result"]["isError"], false, "{ok_tool}");
    let (_, ok_res) = ctx
        .mcp_bearer(
            &reader,
            "resources/read",
            json!({ "uri": "opendash://site/overview" }),
        )
        .await;
    assert!(ok_res["result"].is_object(), "{ok_res}");
}

#[tokio::test]
async fn sec04_mcp_and_api_v1_enforce_entry_role_gate_sanitization_and_redaction() {
    let ctx = SiteCtx::boot("sec04").await;
    let (ed_cookie, ed_csrf) = ctx.create_editor().await;

    let (_, gcur) = ctx
        .call(
            Method::GET,
            "/api/admin/settings/general",
            &ctx.admin_cookie,
            None,
            None,
            None,
        )
        .await;
    let gver = gcur["version"].as_i64().unwrap();
    let (gst, gput) = ctx
        .call(
            Method::PUT,
            "/api/admin/settings/general",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            Some(&format!("\"v{gver}\"")),
            Some(json!({
                "site_title": gcur["site_title"],
                "tagline": gcur["tagline"],
                "timezone": gcur["timezone"],
                "unfiltered_html_policy": "admin_only"
            })),
        )
        .await;
    assert_eq!(gst, StatusCode::OK, "{gput}");

    let (cst, _) = ctx
        .call(
            Method::POST,
            "/api/admin/content-types",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            None,
            Some(json!({ "key": "brief", "label": "Brief" })),
        )
        .await;
    assert_eq!(cst, StatusCode::CREATED);
    let (fst, fbody) = ctx
        .call(
            Method::POST,
            "/api/admin/content-field-groups",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            None,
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
    assert_eq!(fst, StatusCode::CREATED, "{fbody}");

    let (est, created) = ctx
        .call(
            Method::POST,
            "/api/v1/content-types/brief/entries",
            &ctx.admin_cookie,
            Some(&ctx.admin_csrf),
            None,
            Some(json!({
                "title": "Secret Brief",
                "slug": "secret-brief",
                "values": { "notes": "<p>Safe</p>", "admin_note": "TOP_SECRET_42" }
            })),
        )
        .await;
    assert_eq!(est, StatusCode::CREATED, "{created}");
    let entry_id = created["id"].as_i64().unwrap();

    // REST & MCP reads redact admin_note for Editor.
    for path in [
        "/api/v1/content-types/brief/entries".to_owned(),
        format!("/api/v1/content-types/brief/entries/{entry_id}"),
    ] {
        let (st, body) = ctx
            .call(Method::GET, &path, &ed_cookie, None, None, None)
            .await;
        assert_eq!(st, StatusCode::OK);
        assert!(
            !body.to_string().contains("TOP_SECRET_42"),
            "{path}: {body}"
        );
    }
    for (tool, args) in [
        ("list_entries", json!({ "content_type": "brief" })),
        (
            "get_entry",
            json!({ "content_type": "brief", "id": entry_id }),
        ),
    ] {
        let (_, body) = ctx
            .mcp_cookie(
                &ed_cookie,
                &ed_csrf,
                "tools/call",
                json!({ "name": tool, "arguments": args }),
            )
            .await;
        assert!(
            !body.to_string().contains("TOP_SECRET_42"),
            "{tool}: {body}"
        );
    }

    // MCP create_entry blocks Editor writing admin_note and sanitizes <script> in richtext.
    let (_, denied) = ctx
        .mcp_cookie(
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
    assert_eq!(denied["result"]["isError"], true, "{denied}");

    let (_, san) = ctx
        .mcp_cookie(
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
    let create_text = san["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(!create_text.contains("<script"), "{create_text}");
    assert!(create_text.contains("ok"), "{create_text}");

    // Duplicate (REST and MCP) must not copy or expose admin_note.
    let (dst, dup_body) = ctx
        .call(
            Method::POST,
            &format!("/api/v1/content-types/brief/entries/{entry_id}/duplicate"),
            &ed_cookie,
            Some(&ed_csrf),
            None,
            None,
        )
        .await;
    assert_eq!(dst, StatusCode::CREATED, "{dup_body}");
    let dup_id = dup_body["id"].as_i64().unwrap();
    let (_, admin_dup) = ctx
        .call(
            Method::GET,
            &format!("/api/v1/content-types/brief/entries/{dup_id}"),
            &ctx.admin_cookie,
            None,
            None,
            None,
        )
        .await;
    assert!(!admin_dup.to_string().contains("TOP_SECRET_42"));

    // Wait >1s so duplicate_entry's second-granularity slug suffix does not collide with REST duplicate.
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let (_, mcp_dup) = ctx
        .mcp_cookie(
            &ed_cookie,
            &ed_csrf,
            "tools/call",
            json!({ "name": "duplicate_entry", "arguments": { "content_type": "brief", "id": entry_id } }),
        )
        .await;
    assert_eq!(mcp_dup["result"]["isError"], false, "{mcp_dup}");
    assert!(!mcp_dup.to_string().contains("TOP_SECRET_42"));
    let mcp_dup_val: Value =
        serde_json::from_str(mcp_dup["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let mcp_dup_id = mcp_dup_val["id"].as_i64().unwrap();
    let (_, admin_mcp_dup) = ctx
        .call(
            Method::GET,
            &format!("/api/v1/content-types/brief/entries/{mcp_dup_id}"),
            &ctx.admin_cookie,
            None,
            None,
            None,
        )
        .await;
    assert!(!admin_mcp_dup.to_string().contains("TOP_SECRET_42"));
}
