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

use super::{tools_content, tools_design};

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
            { "uri": "opendash://theme/active", "name": "Active Theme Options", "mimeType": "application/json" },
            { "uri": "opendash://blocks/catalog", "name": "Active Block Catalog", "mimeType": "application/json" },
            { "uri": "opendash://patterns/library", "name": "Theme & Site Pattern Library", "mimeType": "application/json" },
            { "uri": "opendash://content-types", "name": "Content Types", "mimeType": "application/json" },
            { "uri": "opendash://menus", "name": "Site Menus", "mimeType": "application/json" },
            { "uri": "opendash://docs/ai", "name": "OpenDash AI Reference", "mimeType": "text/markdown" },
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
    json!({
        "tools": [
            tool("site_overview", "Get general settings, locales, reading settings, and content types.", json!({}), vec![]),
            tool("list_blocks", "List active block schemas.", json!({}), vec![]),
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
            tool("docs_get", "Return OpenDash AI documentation.", json!({}), vec![]),
            tool("schema_get", "Return JSON Schema for theme, block, plugin, or blueprint.", json!({ "kind": { "type": "string" } }), vec!["kind"]),
            tool("diagnostics_get", "Get system diagnostics.", json!({}), vec![])
        ]
    })
}

pub async fn call_http_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    name: &str,
    args: &Value,
) -> Value {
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
    match name {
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
        "list_blocks" => {
            let Ok(mut conn) = state.db.acquire().await else {
                return err_text("DB unavailable.".into());
            };
            let Ok(cat) = load_unified_block_catalog_in_conn(&mut conn).await else {
                return err_text("Failed to load blocks.".into());
            };
            let items: Vec<Value> = cat
                .iter()
                .map(|(id, e)| json!({ "block_id": id, "schema": e.descriptor.schema }))
                .collect();
            ok_json(json!({ "items": items }))
        }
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
