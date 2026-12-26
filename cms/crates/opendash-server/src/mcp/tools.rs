use std::{fs, path::Path};

use opendash_core::schemas::{ai_docs_markdown, schema_json_for_kind};
use serde_json::{Value, json};

fn text_ok(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn text_err(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": true
    })
}

pub fn list_tools_json() -> Value {
    let mut base = super::seo_tools::add_seo_tools(json!({
            "tools": [crate::routes::api_v1::portability::starter_tool(),crate::routes::api_v1::portability::audit_tool(),
                {
                    "name": "commerce_overview",
                    "description": "Get store analytics overview (requires site:read).",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "range": { "type": "string", "enum": ["7d", "30d", "90d", "all"] } }
                    }
                },
                {
                    "name": "commerce_upsert_product",
                    "description": "Create or update a product and its commerce metadata (requires content:write; content:publish to publish).",
                    "inputSchema": {
                        "type": "object",
                        "required": ["slug", "title", "commerce"],
                        "properties": {
                            "entry_id": { "type": "integer" },
                            "slug": { "type": "string" },
                            "title": { "type": "string" },
                            "status": { "type": "string", "enum": ["draft", "published"] },
                            "commerce": { "type": "object" }
                        }
                    }
                },
                {
                    "name": "commerce_list_orders",
                    "description": "List store orders (requires content:read).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "q": { "type": "string" },
                            "payment_status": { "type": "string" },
                            "fulfillment_status": { "type": "string" },
                            "page": { "type": "integer" },
                            "limit": { "type": "integer" }
                        }
                    }
                },
    {"name": "commerce_list_attributes", "description": "List product attribute definitions (content:read).", "inputSchema": {"type": "object", "properties": {}}},
    {"name": "commerce_upsert_attribute", "description": "Save a product attribute and its values (content:write). Use expected_version 0 on creation.", "inputSchema": {"type": "object", "properties": {"code": {"type": "string"}, "kind": {"enum": ["product", "variant"]}, "expected_version": {"type": "integer"}, "labels": {"type": "object"}, "unit": {"type": "string"}, "position": {"type": "integer"}, "filterable": {"type": "boolean"}, "values": {"type": "array", "items": {"type": "object", "required": ["code", "labels"]}}}, "required": ["code", "kind", "expected_version", "labels", "values"]}},
                {
                    "name": "commerce_adjust_inventory",
                    "description": "Adjust variant stock with CAS ledger audit (requires content:write).",
                    "inputSchema": {
                        "type": "object",
                        "required": ["variant_id", "expected_version"],
                        "properties": {
                            "variant_id": { "type": "integer" },
                            "delta_qty": { "type": "integer" },
                            "set_stock_qty": { "type": "integer" },
                            "note": { "type": "string" },
                            "expected_version": { "type": "integer" }
                        }
                    }
                },
                {
                    "name": "moderate_commerce_review",
                    "description": "Approve, reject, or reply to a product review with CAS (requires content:publish; omits author_email).",
                    "inputSchema": {
                        "type": "object",
                        "required": ["review_id", "expected_version"],
                        "properties": {
                            "review_id": { "type": "integer" },
                            "expected_version": { "type": "integer" },
                            "status": { "type": "string", "enum": ["pending", "approved", "rejected"] },
                            "admin_reply": { "type": "string" }
                        }
                    }
                },
                {
                    "name": "docs_get",
                    "description": "Return concise AI-first OpenDash CMS documentation.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "schema_get",
                    "description": "Return JSON Schema for theme, block, field, field-set, builder, plugin, or blueprint.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["kind"],
                        "properties": { "kind": { "type": "string", "enum": ["theme", "block", "field", "field-set", "builder", "plugin", "blueprint"] } }
                    }
                },
                {"name":"list_theme_icons","description":"List resolved theme icons. Pass revision and cursor for subsequent pages, or name for a single sanitized SVG.","inputSchema":{"type":"object","required":["slug"],"properties":{"slug":{"type":"string"},"revision":{"type":"string"},"cursor":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":50},"name":{"type":"string"}}}},
                {
                    "name": "list_blocks",
                    "description": "List active blocks from live server (compact digest by default; set full: true for complete schemas).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "category": { "type": "string" },
                            "context": { "type": "string" },
                            "full": { "type": "boolean" }
                        }
                    }
                },
                {
                    "name": "get_block_schema",
                    "description": "Fetch full BlockSchemaV1 definitions for up to 20 block IDs from live server.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["block_ids"],
                        "properties": {
                            "block_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 20 }
                        }
                    }
                },
                {
                    "name": "theme_check",
                    "description": "Validate a local folder theme using OpenDash theme validator.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["path"],
                        "properties": { "path": { "type": "string" } }
                    }
                },
                {
                    "name": "theme_scaffold",
                    "description": "Create a minimal V1 folder theme under themes/<slug>/.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["slug"],
                        "properties": {
                            "slug": { "type": "string" },
                            "name": { "type": "string" },
                            "overwrite": { "type": "boolean" }
                        }
                    }
                },
                {
                    "name": "site_info",
                    "description": "Fetch live site dashboard summary via OPENDASH_URL + OPENDASH_TOKEN.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "blueprint_apply",
                    "description": "Apply a SiteBlueprintV1 JSON payload to the running OpenDash server.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["blueprint"],
                        "properties": {
                            "blueprint": { "type": "object" },
                            "dry_run": { "type": "boolean" },
                            "mode": { "type": "string", "enum": ["upsert", "create_only"] }
                        }
                    }
                },
                {
                    "name": "content_list",
                    "description": "List entries for a content type from the running OpenDash server.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["content_type"],
                        "properties": {
                            "content_type": { "type": "string" },
                            "status": { "type": "string" },
                            "limit": { "type": "integer" },
                            "offset": { "type": "integer" }
                        }
                    }
                },
                {
                    "name": "content_upsert",
                    "description": "Create or update an entry (with optional fields & builder_blocks) via blueprint_apply.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["content_type", "slug", "title"],
                        "properties": {
                            "content_type": { "type": "string" },
                            "slug": { "type": "string" },
                            "title": { "type": "string" },
                            "status": { "type": "string", "enum": ["draft", "published"] },
                            "fields": { "type": "object" },
                            "builder_blocks": { "type": "array" }
                        }
                    }
                },
                {
                    "name": "diagnostics_get",
                    "description": "Fetch system diagnostics from the running OpenDash server.",
                    "inputSchema": { "type": "object", "properties": {} }
                }
            ]
        }));
    if stdio_hub_mode_enabled()
        && let Some(tools) = base.get_mut("tools").and_then(Value::as_array_mut)
    {
        tools.extend([
            json!({
                "name": "hub_get_status",
                "description": "Get Official Hub feed health, vault stats, auto-sign status, and GitHub sync summary.",
                "inputSchema": { "type": "object", "properties": {} }
            }),
            json!({
                "name": "hub_sync_feeds",
                "description": "Run the 3-phase Hub sync (GitHub CPT fetch -> Cloud Library -> UpdatesV1 auto-sign).",
                "inputSchema": {
                    "type": "object",
                    "properties": { "force": { "type": "boolean" } }
                }
            }),
        ]);
    }
    base
}

fn stdio_hub_mode_enabled() -> bool {
    opendash_engine::config::env_hub_mode_override() == Some(true)
}

pub fn call_tool(name: &str, args: &Value) -> Value {
    if super::seo_tools::SEO_TOOL_NAMES.contains(&name) {
        return super::seo_stdio::call(name, args);
    }
    match name {
        "docs_get" => text_ok(ai_docs_markdown().to_string()),
        "schema_get" => {
            let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            match schema_json_for_kind(kind) {
                Some(s) => text_ok(serde_json::to_string_pretty(&s).unwrap_or_default()),
                None => text_err(format!("Unknown schema kind: {kind}")),
            }
        }
        "theme_check" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() {
                return text_err("Missing 'path' argument.".into());
            }
            match crate::theme::check_theme_path(Path::new(path)) {
                Ok(summary) => text_ok(serde_json::to_string_pretty(&summary).unwrap_or_default()),
                Err(err) => text_err(err),
            }
        }
        "theme_scaffold" => run_theme_scaffold(args),
        "site_info"
        | "theme_audit"
        | "theme_starter"
        | "blueprint_apply"
        | "content_list"
        | "content_upsert"
        | "diagnostics_get"
        | "list_theme_icons"
        | "list_blocks"
        | "get_block_schema"
        | "commerce_overview"
        | "commerce_upsert_product"
        | "commerce_list_orders"
        | "commerce_list_attributes"
        | "commerce_upsert_attribute"
        | "commerce_adjust_inventory"
        | "moderate_commerce_review" => run_live_http_tool(name, args),
        "hub_get_status" | "hub_sync_feeds" => {
            if !stdio_hub_mode_enabled() {
                return text_err("Hub Publisher is not enabled (set OPENDASH_HUB_MODE=1).".into());
            }
            run_live_http_tool(name, args)
        }
        _ => text_err(format!("Unknown tool: {name}")),
    }
}

fn run_theme_scaffold(args: &Value) -> Value {
    let slug = args.get("slug").and_then(|v| v.as_str()).unwrap_or("");
    if let Err(err) = opendash_core::id::validate_package_id(slug) {
        return text_err(format!("Invalid theme slug '{slug}': {err}"));
    }
    let name = args
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(slug);
    let overwrite = args
        .get("overwrite")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let themes_dir = crate::paths::SitePaths::from_env()
        .map(|p| p.themes_dir())
        .unwrap_or_else(|_| Path::new("themes").to_path_buf());
    let root = themes_dir.join(slug);
    if root.exists() && !overwrite {
        return text_err(format!(
            "Theme directory {} already exists (pass overwrite: true to replace).",
            root.display()
        ));
    }

    if let Err(err) = fs::create_dir_all(root.join("template-part"))
        .and_then(|_| fs::create_dir_all(root.join("assets")))
    {
        return text_err(format!("Failed to create theme directories: {err}"));
    }

    let manifest = json!({
        "manifest_version": 1,
        "theme_id": slug,
        "name": name,
        "version": "1.0.0",
        "design_tokens": {
            "colors": { "primary": "#0f766e", "surface": "#ffffff", "ink": "#18181b" },
            "fonts": { "body": "system-ui, sans-serif", "heading": "system-ui, sans-serif" },
            "radii": { "md": "0.5rem" }
        },
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" }
        ],
        "parts": {
            "header": "template-part/header.html",
            "footer": "template-part/footer.html"
        },
        "assets": ["assets/style.css"],
        "styles": [{ "handle": "main", "src": "assets/style.css" }]
    });

    let files = [
        (
            "theme.json",
            serde_json::to_string_pretty(&manifest).unwrap_or_default(),
        ),
        (
            "index.html",
            crate::theme::scaffold_root_document("index", true),
        ),
        (
            "single.html",
            crate::theme::scaffold_root_document("single", true),
        ),
        ("page.html", crate::theme::scaffold_root_document("page", true)),
        (
            "template-part/header.html",
            "<header><a href=\"/\">{{ site.title }}</a></header>".to_string(),
        ),
        (
            "template-part/footer.html",
            "<footer><p>&copy; {{ site.current_year }} {{ site.title }}</p></footer>".to_string(),
        ),
        (
            "assets/style.css",
            "body { font-family: var(--od-font-body, system-ui); color: var(--od-color-ink, #18181b); }\n".to_string(),
        ),
    ];

    for (rel, body) in files {
        if let Err(err) = fs::write(root.join(rel), body) {
            return text_err(format!("Failed writing {rel}: {err}"));
        }
    }

    text_ok(format!("Scaffolded theme '{slug}' at {}", root.display()))
}

fn encode_url_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{b:02X}");
        }
    }
    out
}

fn run_live_http_tool(name: &str, args: &Value) -> Value {
    let base_url = std::env::var("OPENDASH_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:3000".to_string());
    let Ok(token) = std::env::var("OPENDASH_TOKEN").map(|s| s.trim().to_string()) else {
        return text_err(
            "Missing OPENDASH_TOKEN env var. Mint a token with `opendash token create --name mcp --preset full_stack_developer` and set OPENDASH_TOKEN."
                .into(),
        );
    };
    if token.is_empty() {
        return text_err("OPENDASH_TOKEN is empty.".into());
    }

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => return text_err(format!("Async runtime error: {err}")),
    };

    let base = base_url.trim_end_matches('/').to_string();
    rt.block_on(async move {
        let client = match crate::cli::hardened_local_http_client() {
            Ok(c) => c,
            Err(err) => return text_err(format!("Failed to build HTTP client: {err}")),
        };
        let resp = match name {
            "site_info" => {
                client
                    .get(format!("{base}/api/v1/site/overview"))
                    .bearer_auth(&token)
                    .send()
                    .await
            }
            "theme_starter" | "theme_audit" => {
                let action = if name == "theme_audit" {
                    "audit"
                } else {
                    "starter"
                };
                let Some(slug) = args["slug"].as_str() else {
                    return text_err("Missing theme ID".into());
                };
                if opendash_core::id::validate_package_id(slug).is_err() {
                    return text_err("Invalid theme ID".into());
                }
                let mut body = args.clone();
                body.as_object_mut().unwrap().remove("slug");
                client
                    .post(format!("{base}/api/v1/themes/{slug}/{action}"))
                    .bearer_auth(&token)
                    .json(&body)
                    .send()
                    .await
            }
            "blueprint_apply" => {
                if args
                    .get("mode")
                    .is_some_and(|m| !matches!(m.as_str(), Some("create_only" | "upsert")))
                {
                    return text_err("Expected upsert or create_only".into());
                }
                let dry_run = args
                    .get("dry_run")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let mode = args
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("upsert");
                let bp = args.get("blueprint").cloned().unwrap_or_else(|| json!({}));
                client
                    .post(format!(
                        "{base}/api/v1/blueprint/apply?dry_run={dry_run}&mode={}",
                        encode_url_component(mode)
                    ))
                    .bearer_auth(&token)
                    .json(&bp)
                    .send()
                    .await
            }
            "content_list" => {
                let ct = args
                    .get("content_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("post");
                let limit = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(20);
                let offset = args.get("offset").and_then(|v| v.as_i64()).unwrap_or(0);
                let mut url = format!(
                    "{base}/api/v1/content-types/{}/entries?limit={limit}&offset={offset}",
                    encode_url_component(ct)
                );
                if let Some(status) = args.get("status").and_then(|v| v.as_str()) {
                    url.push_str(&format!("&status={}", encode_url_component(status)));
                }
                client.get(url).bearer_auth(&token).send().await
            }
            "content_upsert" => {
                let bp = json!({
                    "blueprint_version": 1,
                    "entries": [args]
                });
                client
                    .post(format!("{base}/api/v1/blueprint/apply?mode=upsert"))
                    .bearer_auth(&token)
                    .json(&bp)
                    .send()
                    .await
            }
            "hub_get_status" => {
                client
                    .get(format!("{base}/api/v1/hub/status"))
                    .bearer_auth(&token)
                    .send()
                    .await
            }
            "hub_sync_feeds" => {
                let force = args.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
                client
                    .post(format!("{base}/api/v1/hub/sync"))
                    .bearer_auth(&token)
                    .json(&json!({ "force": force }))
                    .send()
                    .await
            }
            _ => {
                let rpc = json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "tools/call",
                    "params": { "name": name, "arguments": args }
                });
                let resp = client
                    .post(format!("{base}/mcp"))
                    .bearer_auth(&token)
                    .json(&rpc)
                    .send()
                    .await;
                return match resp {
                    Ok(r) if r.status().is_success() => {
                        let body = r.text().await.unwrap_or_default();
                        if let Ok(v) = serde_json::from_str::<Value>(&body)
                            && let Some(res) = v.get("result")
                        {
                            return res.clone();
                        }
                        text_ok(body)
                    }
                    Ok(r) => text_err(format!(
                        "HTTP {}: {}",
                        r.status(),
                        r.text().await.unwrap_or_default()
                    )),
                    Err(err) => text_err(format!("HTTP request to {base} failed: {err}")),
                };
            }
        };

        match resp {
            Ok(r) => {
                let status = r.status();
                let body = r.text().await.unwrap_or_default();
                if status.is_success() {
                    text_ok(body)
                } else {
                    if name == "theme_audit" || name == "theme_starter" {
                        return text_err(body);
                    }
                    if name == "blueprint_apply"
                        && let Ok(value) = serde_json::from_str::<Value>(&body)
                        && let Some(details) = value.pointer("/error/details")
                        && details["field_errors"].is_array()
                    {
                        return text_err(details.to_string());
                    }
                    text_err(format!("HTTP {status}: {body}"))
                }
            }
            Err(err) => text_err(format!("HTTP request to {base} failed: {err}")),
        }
    })
}
