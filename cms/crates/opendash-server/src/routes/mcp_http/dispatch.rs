use axum::http::HeaderMap;
use opendash_core::schemas::{ai_docs_markdown, schema_json_for_kind};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::SessionContext,
    paths::SitePaths,
    storage::{
        content::list_content_types,
        menu::list_menus,
        page::load_unified_block_catalog_in_conn,
        patterns as pattern_storage,
        settings::{get_active_public_theme_options, get_general, get_reading, list_locales},
    },
};

use super::{
    tools_commerce, tools_contact, tools_content, tools_design, tools_plugin, tools_plugin_ops,
    tools_site, tools_theme,
};

pub(super) fn ok_text(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

pub(super) fn ok_json(val: Value) -> Value {
    ok_text(serde_json::to_string_pretty(&val).unwrap_or_default())
}

pub(super) fn err_text(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": true
    })
}

pub fn list_http_resources_json() -> Value {
    json!({
        "resources": [
            { "uri": "opendash://site/overview", "name": "Site Overview", "mimeType": "application/json" },
            { "uri": "opendash://commerce/overview", "name": "Commerce Overview", "mimeType": "application/json" },
            { "uri": "opendash://theme/active", "name": "Active Theme Options", "mimeType": "application/json" },
            { "uri": "opendash://blocks/digest", "name": "Compact Active Block Digest", "mimeType": "application/json" },
            { "uri": "opendash://blocks/catalog", "name": "Active Block Catalog", "mimeType": "application/json" },
            { "uri": "opendash://patterns/library", "name": "Theme & Site Pattern Library", "mimeType": "application/json" },
            { "uri": "opendash://content-types", "name": "Content Types", "mimeType": "application/json" },
            { "uri": "opendash://menus", "name": "Site Menus", "mimeType": "application/json" },
            { "uri": "opendash://docs/ai", "name": "OpenDash AI Reference", "mimeType": "text/markdown" },
            { "uri": "opendash://schemas/theme", "name": "Theme Manifest Schema (theme.json)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/block", "name": "Block Schema (block.json)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/builder", "name": "Builder Document Schema (BuilderDocument V1)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/plugin", "name": "Plugin Manifest Schema (manifest.json)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/blueprint", "name": "Site Blueprint Schema", "mimeType": "application/json" }
        ]
    })
}

pub async fn read_http_resource(state: &AppState, uri: &str) -> Result<Value, String> {
    let themes_root = SitePaths::from_env()
        .map(|p| p.themes_dir())
        .unwrap_or_else(|_| std::path::PathBuf::from("themes"));
    let text = match uri {
        "opendash://site/overview" => {
            let general = get_general(&state.db).await.map_err(|e| e.1.to_string())?;
            let locales = list_locales(&state.db).await.map_err(|e| e.1.to_string())?;
            let reading = get_reading(&state.db).await.map_err(|e| e.1.to_string())?;
            serde_json::to_string_pretty(&json!({
                "general": general,
                "locales": locales,
                "reading": reading,
            }))
            .unwrap_or_default()
        }
        "opendash://theme/active" => {
            let opts = get_active_public_theme_options(&state.db)
                .await
                .map_err(|e| e.1.to_string())?;
            serde_json::to_string_pretty(&opts).unwrap_or_default()
        }
        "opendash://blocks/digest" => {
            let val = super::block_digest::read_digest_resource_json(state).await?;
            serde_json::to_string_pretty(&val).unwrap_or_default()
        }
        "opendash://blocks/catalog" => {
            let mut conn = state.db.acquire().await.map_err(|e| e.to_string())?;
            let catalog = load_unified_block_catalog_in_conn(&mut conn)
                .await
                .map_err(|e| e.1.to_string())?;
            let items: Vec<Value> = catalog
                .iter()
                .map(|(id, e)| json!({ "block_id": id, "schema": e.descriptor.schema }))
                .collect();
            serde_json::to_string_pretty(&json!({ "items": items })).unwrap_or_default()
        }
        "opendash://patterns/library" => {
            let theme_patterns =
                pattern_storage::list_theme_patterns(&state.db, &themes_root, None, None)
                    .await
                    .map_err(|e| e.1.to_string())?;
            let site_patterns = pattern_storage::list(&state.db)
                .await
                .map_err(|e| e.1.to_string())?;
            serde_json::to_string_pretty(&json!({
                "theme_patterns": theme_patterns,
                "site_patterns": site_patterns,
            }))
            .unwrap_or_default()
        }
        "opendash://content-types" => {
            let cts = list_content_types(&state.db)
                .await
                .map_err(|e| e.1.to_string())?;
            serde_json::to_string_pretty(&cts).unwrap_or_default()
        }
        "opendash://menus" => {
            let menus = list_menus(&state.db, 50, 0)
                .await
                .map_err(|e| e.1.to_string())?;
            serde_json::to_string_pretty(&menus).unwrap_or_default()
        }
        "opendash://docs/ai" => ai_docs_markdown().to_string(),
        "opendash://commerce/overview" => {
            let overview = crate::storage::commerce::get_commerce_overview(&state.db, Some("30d"))
                .await
                .map_err(|e| e.1.to_string())?;
            serde_json::to_string_pretty(&overview).unwrap_or_default()
        }
        _ if uri.starts_with("opendash://schemas/") => {
            let kind = uri.trim_start_matches("opendash://schemas/");
            let schema =
                schema_json_for_kind(kind).ok_or_else(|| format!("Unknown schema kind: {kind}"))?;
            serde_json::to_string_pretty(&schema).unwrap_or_default()
        }
        _ => return Err(format!("Unknown resource URI: {uri}")),
    };
    let mime = if uri == "opendash://docs/ai" {
        "text/markdown"
    } else {
        "application/json"
    };
    Ok(json!({
        "contents": [{ "uri": uri, "mimeType": mime, "text": text }]
    }))
}

pub fn list_http_tools_json() -> Value {
    let tool = |name: &str, desc: &str, props: Value, required: Vec<&str>| {
        json!({
            "name": name,
            "description": desc,
            "inputSchema": {
                "type": "object",
                "properties": props,
                "required": required,
            }
        })
    };
    let tools = vec![
            tool("site_overview", "Get general settings, locales, reading settings, and content types.", json!({}), vec![]),
            tool("list_blocks", "List active blocks (compact digest by default; set full: true for full schemas).", json!({ "category": { "type": "string" }, "context": { "type": "string" }, "full": { "type": "boolean" } }), vec![]),
            tool("get_block_schema", "Fetch full BlockSchemaV1 definitions for up to 20 block IDs.", json!({ "block_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 20 } }), vec!["block_ids"]),
            tool("list_patterns", "List theme and site patterns.", json!({}), vec![]),
            tool("list_entries", "List entries for a content type.", json!({ "content_type": { "type": "string" }, "limit": { "type": "integer" } }), vec!["content_type"]),
            tool("get_entry", "Get a single entry by ID.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("create_entry", "Create a new draft entry.", json!({ "content_type": { "type": "string" }, "title": { "type": "string" }, "slug": { "type": "string" }, "values": { "type": "object" }, "locale": { "type": "string" } }), vec!["content_type", "title", "slug"]),
            tool("update_entry", "Update an existing entry with CAS version.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "title": { "type": "string" }, "slug": { "type": "string" }, "values": { "type": "object" } }), vec!["content_type", "id", "version", "title", "slug"]),
            tool("publish_entry", "Publish or unpublish an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "publish": { "type": "boolean" } }), vec!["content_type", "id", "version"]),
            tool("trash_entry", "Move an entry to trash.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" } }), vec!["content_type", "id", "version"]),
            tool("restore_entry", "Restore a trashed entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" } }), vec!["content_type", "id", "version"]),
            tool("list_revisions", "List revision history for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "limit": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("restore_revision", "Restore an entry to a previous revision.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "revision_id": { "type": "integer" }, "version": { "type": "integer" } }), vec!["content_type", "id", "revision_id", "version"]),
            tool("get_page_outline", "Get compact Recursive AST outline for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("compose_page_from_patterns", "Compose an entry layout from theme pattern keys.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "patterns": { "type": "array" }, "overrides": { "type": "array" } }), vec!["content_type", "id", "version", "patterns"]),
            tool("patch_page_blocks", "Apply surgical block patches (UpdateProps, InsertBlock, MoveNode, DuplicateNode, DeleteNode).", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "ops": { "type": "array" } }), vec!["content_type", "id", "version", "ops"]),
            tool("preview_page", "Render preview HTML for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("update_theme_options", "Update active theme options.", json!({ "theme_id": { "type": "string" }, "version": { "type": "integer" }, "values": { "type": "object" }, "locale": { "type": "string" } }), vec!["theme_id", "version", "values"]),
            tool("update_design_tokens", "Update global design token overrides.", json!({ "tokens": { "type": "object" }, "version": { "type": "integer" } }), vec!["tokens"]),
            tool("update_template_override", "Save a theme template or template-part override.", json!({ "target": { "type": "object" }, "document": { "type": "object" }, "source_token": { "type": "string" }, "version": { "type": "integer" } }), vec!["target", "document", "source_token"]),
            tool("manage_menu", "Create, update, or assign navigation menus.", json!({ "action": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "menu_key": { "type": "string" }, "title": { "type": "string" }, "items": { "type": "array" }, "theme_id": { "type": "string" }, "assignments": { "type": "object" } }), vec!["action"]),
            tool("update_reading_settings", "Update homepage and posts page reading settings.", json!({ "version": { "type": "integer" }, "homepage_page_id": { "type": "integer" }, "posts_page_id": { "type": "integer" } }), vec!["version"]),
            tool("update_seo", "Update SEO metadata for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "title": { "type": "string" }, "description": { "type": "string" }, "noindex": { "type": "boolean" } }), vec!["content_type", "id", "version"]),
            tool("list_media", "List uploaded media assets.", json!({ "limit": { "type": "integer" } }), vec![]),
            tool("upload_media", "Upload an image asset from base64.", json!({ "filename": { "type": "string" }, "content_type": { "type": "string" }, "data_base64": { "type": "string" } }), vec!["data_base64"]),
            tool("blueprint_apply", "Apply a SiteBlueprintV1 JSON payload.", json!({ "blueprint": { "type": "object" }, "dry_run": { "type": "boolean" }, "mode": { "type": "string" } }), vec!["blueprint"]),
            tool("update_general_settings", "Update site title, tagline, and timezone.", json!({ "version": { "type": "integer" }, "site_title": { "type": "string" }, "tagline": { "type": "string" }, "timezone": { "type": "string" } }), vec!["version", "site_title"]),
            tool("list_locales", "List configured site locales.", json!({}), vec![]),
            tool("list_terms", "List taxonomy terms for a kind (e.g. category, tag).", json!({ "kind": { "type": "string" } }), vec!["kind"]),
            tool("create_term", "Create a taxonomy term.", json!({ "kind": { "type": "string" }, "name": { "type": "string" }, "slug": { "type": "string" }, "parent_id": { "type": "integer" } }), vec!["kind", "name", "slug"]),
            tool("delete_term", "Delete a taxonomy term.", json!({ "id": { "type": "integer" }, "version": { "type": "integer" } }), vec!["id", "version"]),
            tool("get_template_document", "Read a theme template or template-part document and source_token.", json!({ "target": { "type": "object" } }), vec!["target"]),
            tool("create_translation", "Create a linked translation for an existing entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "target_locale": { "type": "string" }, "title": { "type": "string" }, "slug": { "type": "string" } }), vec!["content_type", "id", "version", "target_locale", "title", "slug"]),
            tool("update_media_metadata", "Update media title or alt_text.", json!({ "id": { "type": "string" }, "version": { "type": "integer" }, "title": { "type": "string" }, "alt_text": { "type": "string" } }), vec!["id", "version"]),
            tool("duplicate_entry", "Duplicate an entry as a new draft.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("update_home_seo", "Update homepage SEO metadata.", json!({ "version": { "type": "integer" }, "title": { "type": "string" }, "description": { "type": "string" }, "noindex": { "type": "boolean" } }), vec!["version"]),
            tool("list_redirects", "List manual URL redirects.", json!({}), vec![]),
            tool("create_redirect", "Create a manual 301/302 redirect.", json!({ "source_path": { "type": "string" }, "target_url": { "type": "string" }, "status_code": { "type": "integer" }, "note": { "type": "string" } }), vec!["source_path", "target_url"]),
            tool("list_404_logs", "List recent 404 not-found logs.", json!({}), vec![]),
            tool("list_themes", "List installed themes.", json!({}), vec![]),
            tool("activate_theme", "Activate a folder theme by slug.", json!({ "slug": { "type": "string" }, "version": { "type": "integer" } }), vec!["slug", "version"]),
            tool("list_options_pages", "List custom options pages.", json!({}), vec![]),
            tool("get_options_page_values", "Get values for a custom options page.", json!({ "page_ref": { "type": "string" } }), vec!["page_ref"]),
            tool("update_options_page_values", "Update values for a custom options page.", json!({ "page_ref": { "type": "string" }, "version": { "type": "integer" }, "values": { "type": "object" } }), vec!["page_ref", "version", "values"]),
            tool("list_contact_submissions", "List contact form submissions.", json!({ "limit": { "type": "integer" } }), vec![]),
            tool("triage_contact", "Update triage status of a contact submission.", json!({ "id": { "type": "integer" }, "triage_status": { "type": "string" } }), vec!["id", "triage_status"]),
            tool("list_contact_forms", "List contact forms with schema and has_sheet_config flag.", json!({}), vec![]),
            tool("create_contact_form", "Create a structured contact form (requires design:write and Admin role).", json!({ "slug": { "type": "string" }, "title": { "type": "string" }, "status": { "type": "string", "enum": ["active", "disabled"] }, "schema": { "type": "object" } }), vec!["slug", "title", "schema"]),
            tool("update_contact_form", "Update a contact form with explicit optimistic concurrency version (requires design:write and Admin role).", json!({ "id": { "type": "integer" }, "version": { "type": "integer" }, "slug": { "type": "string" }, "title": { "type": "string" }, "status": { "type": "string", "enum": ["active", "disabled"] }, "schema": { "type": "object" } }), vec!["id", "version", "slug", "title", "schema"]),
            tool("delete_contact_form", "Delete an unused contact form with explicit version (blocked for Bearer tokens if Google Sheets config exists).", json!({ "id": { "type": "integer" }, "version": { "type": "integer" } }), vec!["id", "version"]),
            tool("docs_get", "Return OpenDash AI documentation.", json!({}), vec![]),
            tool("schema_get", "Return JSON Schema for theme, block, builder, plugin, or blueprint.", json!({ "kind": { "type": "string" } }), vec!["kind"]),
            tool("diagnostics_get", "Get system diagnostics.", json!({}), vec![]),
            tool("create_theme", "Scaffold a new editable V1 folder theme (requires theme_code:write).", json!({ "slug": { "type": "string" }, "name": { "type": "string" }, "description": { "type": "string" } }), vec!["slug"]),
            tool("fork_theme", "Fork an existing or built-in theme into a new editable folder theme (requires theme_code:write).", json!({ "source_slug": { "type": "string" }, "new_slug": { "type": "string" }, "name": { "type": "string" } }), vec!["source_slug", "new_slug"]),
            tool("list_theme_files", "List source files and Studio override shadowing in a theme.", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("read_theme_file", "Read a theme file (UTF-8 or base64 for binary assets <= 2.5 MiB) and its ETag.", json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "encoding": { "type": "string", "enum": ["utf8", "base64"] } }), vec!["slug", "path"]),
            tool("write_theme_file", "Create or update a theme source or asset file (<= 2.5 MiB binary via content_base64; larger files use REST /api/v1/themes/{slug}/files/{path}).", json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "content": { "type": "string" }, "content_base64": { "type": "string" } }), vec!["slug", "path"]),
            tool("write_theme_files", "Atomically write/delete up to 200 theme files (16 MiB total; binary assets <= 2.5 MiB each on MCP) with full V1 validation.", json!({ "slug": { "type": "string" }, "files": { "type": "array" }, "message": { "type": "string" } }), vec!["slug", "files"]),
            tool("delete_theme_file", "Delete a theme source file (requires theme_code:write).", json!({ "slug": { "type": "string" }, "path": { "type": "string" } }), vec!["slug", "path"]),
            tool("validate_theme", "Validate a folder theme and return file:line:col diagnostics.", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("reload_theme", "Reload and sync a folder theme's metadata (requires theme_code:write).", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("delete_theme", "Delete a non-active folder theme (requires theme_code:write).", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("preview_theme_route", "Render a public route using a non-active folder theme without activating it.", json!({ "slug": { "type": "string" }, "route": { "type": "string" }, "locale": { "type": "string" } }), vec!["slug"]),
            tool("reset_theme_studio_overrides", "Clear active Studio template_overrides for a theme (requires design:write; pass confirm: true or target_keys).", json!({ "slug": { "type": "string" }, "confirm": { "type": "boolean" }, "target_keys": { "type": "array", "items": { "type": "string" } } }), vec!["slug"]),
            tool("list_plugins", "List installed and folder plugins.", json!({}), vec![]),
            tool("create_plugin", "Scaffold a new folder plugin (requires plugin_code:write).", json!({ "slug": { "type": "string" }, "name": { "type": "string" }, "description": { "type": "string" }, "template": { "type": "string" } }), vec!["slug"]),
            tool("list_plugin_files", "List source files in a plugin folder.", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("read_plugin_file", "Read a plugin source file (UTF-8 or base64 for assets/*) and its ETag.", json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "encoding": { "type": "string", "enum": ["utf8", "base64"] } }), vec!["slug", "path"]),
            tool("write_plugin_file", "Create or update a plugin source or Schema-4 asset file (content or content_base64 <= 2.5 MiB).", json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "content": { "type": "string" }, "content_base64": { "type": "string" } }), vec!["slug", "path"]),
            tool("write_plugin_files", "Atomically write or delete multiple plugin files and sync metadata (supports content_base64 for assets/*).", json!({ "slug": { "type": "string" }, "files": { "type": "array" } }), vec!["slug", "files"]),
            tool("delete_plugin_file", "Delete a non-essential plugin source file (requires plugin_code:write).", json!({ "slug": { "type": "string" }, "path": { "type": "string" } }), vec!["slug", "path"]),
            tool("validate_plugin", "Validate a folder plugin manifest and JS entrypoint on disk.", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("reload_plugin", "Reload, resync, and evict warm workers for a folder plugin (requires plugin_code:write).", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("toggle_plugin", "Enable or disable a plugin (requires plugin_code:write).", json!({ "slug": { "type": "string" }, "enabled": { "type": "boolean" } }), vec!["slug", "enabled"]),
            tool("get_plugin_settings", "Read plugin settings snapshot with redacted secrets (requires Admin + site:read).", json!({ "slug": { "type": "string" } }), vec!["slug"]),
            tool("update_plugin_settings", "Update plugin settings with explicit CAS version (requires Admin + plugin_code:write).", json!({ "slug": { "type": "string" }, "version": { "type": "integer" }, "values": { "type": "object" } }), vec!["slug", "version", "values"]),
            tool("list_plugin_logs", "List runtime owner logs for an installed plugin (requires Admin + site:read).", json!({ "slug": { "type": "string" }, "limit": { "type": "integer" } }), vec!["slug"]),
            tool("list_plugin_jobs", "List background jobs for an installed plugin (requires Admin + site:read).", json!({ "slug": { "type": "string" }, "status": { "type": "string", "enum": ["pending", "running", "succeeded", "failed"] } }), vec!["slug"]),
            tool("retry_plugin_job", "Retry a pending or failed plugin background job (requires Admin + plugin_code:write).", json!({ "slug": { "type": "string" }, "job_id": { "type": "string" } }), vec!["slug", "job_id"]),
            tool("run_plugin_action", "Execute a non-lifecycle plugin action (blocks content_restore/content_purge; requires Admin + plugin_code:write).", json!({ "slug": { "type": "string" }, "action": { "type": "string" }, "input": { "type": "object" } }), vec!["slug", "action"]),
            tool("commerce_overview", "Get core e-commerce revenue, orders, and stock metrics (requires site:read).", json!({ "range": { "type": "string", "enum": ["7d", "30d", "90d", "all"] } }), vec![]),
            tool("commerce_upsert_product", "Create or update a product entry and its commerce options/variants (requires content:write; content:publish if status='published').", json!({ "entry_id": { "type": "integer" }, "slug": { "type": "string" }, "title": { "type": "string" }, "status": { "type": "string", "enum": ["draft", "published"] }, "locale": { "type": "string" }, "values": { "type": "object" }, "term_ids": { "type": "array", "items": { "type": "integer" } }, "commerce": { "type": "object" } }), vec!["slug", "title", "commerce"]),
            tool("commerce_list_orders", "List store orders with optional filters (requires content:read).", json!({ "q": { "type": "string" }, "payment_status": { "type": "string" }, "fulfillment_status": { "type": "string" }, "page": { "type": "integer" }, "limit": { "type": "integer" } }), vec![]),
            tool("commerce_adjust_inventory", "Adjust stock quantity for a tracked product variant with ledger entry (requires content:write).", json!({ "variant_id": { "type": "integer" }, "delta_qty": { "type": "integer" }, "set_stock_qty": { "type": "integer" }, "note": { "type": "string" }, "expected_version": { "type": "integer" } }), vec!["variant_id", "expected_version"]),
    ];
    crate::mcp::seo_tools::add_seo_tools(json!({ "tools": tools }))
}

pub async fn call_http_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    secrets: &crate::secrets::SecretStore,
    name: &str,
    args: &Value,
) -> Value {
    if let Some(result) = super::tools_seo::handle(state, headers, actor, name, args).await {
        return result;
    }
    let themes_root = SitePaths::from_env()
        .map(|p| p.themes_dir())
        .unwrap_or_else(|_| std::path::PathBuf::from("themes"));
    if let Some(res) = tools_content::handle(state, headers, actor, &themes_root, name, args).await
    {
        return res;
    }
    if let Some(res) = tools_design::handle(state, headers, actor, &themes_root, name, args).await {
        return res;
    }
    if let Some(res) = tools_commerce::handle(state, headers, actor, name, args).await {
        return res;
    }
    if let Some(res) = tools_contact::handle(state, headers, actor, secrets, name, args).await {
        return res;
    }
    if let Some(res) = tools_site::handle(state, headers, actor, &themes_root, name, args).await {
        return res;
    }
    if let Some(res) = tools_theme::handle(state, headers, actor, &themes_root, name, args).await {
        return res;
    }
    match name {
        "list_plugins" | "create_plugin" | "list_plugin_files" | "read_plugin_file"
        | "write_plugin_file" | "write_plugin_files" | "delete_plugin_file" | "validate_plugin"
        | "reload_plugin" | "toggle_plugin" => {
            tools_plugin::handle(name, args, state, headers).await
        }
        "get_plugin_settings"
        | "update_plugin_settings"
        | "list_plugin_logs"
        | "list_plugin_jobs"
        | "retry_plugin_job"
        | "run_plugin_action" => tools_plugin_ops::handle(name, args, state, headers).await,
        "docs_get" => ok_text(ai_docs_markdown().to_string()),
        "schema_get" => {
            let kind = args.get("kind").and_then(Value::as_str).unwrap_or("");
            match schema_json_for_kind(kind) {
                Some(s) => ok_json(s),
                None => err_text(format!("Unknown schema kind: {kind}")),
            }
        }
        "site_overview" => {
            let Ok(general) = get_general(&state.db).await else {
                return err_text("Failed to load general settings.".into());
            };
            let locales = list_locales(&state.db).await.ok();
            let reading = get_reading(&state.db).await.ok();
            let content_types = list_content_types(&state.db).await.unwrap_or_default();
            ok_json(json!({
                "general": general,
                "locales": locales,
                "reading": reading,
                "content_types": content_types,
            }))
        }
        "list_blocks" => super::block_digest::handle_list_blocks(state, args).await,
        "get_block_schema" => super::block_digest::handle_get_block_schema(state, args).await,
        "list_patterns" => {
            let theme_patterns =
                pattern_storage::list_theme_patterns(&state.db, &themes_root, None, None)
                    .await
                    .ok();
            let site_patterns = pattern_storage::list(&state.db).await.unwrap_or_default();
            ok_json(json!({
                "theme_patterns": theme_patterns,
                "site_patterns": site_patterns,
            }))
        }
        "diagnostics_get" => {
            ok_json(json!({ "status": "ok", "recovery_safe_mode": state.recovery.is_safe_mode() }))
        }
        _ => err_text(format!("Unknown tool: {name}")),
    }
}
