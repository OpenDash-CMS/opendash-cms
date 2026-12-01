use axum::http::{HeaderMap, StatusCode};
use opendash_core::{
    api_auth::ApiScope,
    blueprint::{BlueprintApplyMode, SiteBlueprintV1},
    builder::{
        BlockPatchOp, BuilderDocument, PatternSlotOverride, apply_block_patches, build_outline,
        compose_from_patterns,
    },
    schemas::{ai_docs_markdown, schema_json_for_kind},
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope_for_mutation},
    paths::SitePaths,
    routes::api_v1::record_bearer_audit,
    storage::{
        blueprint::apply_blueprint,
        builder as builder_storage,
        content::list_content_types,
        entries as entry_storage,
        media::list_filtered as list_media_filtered,
        menu::list_menus,
        page::load_unified_block_catalog_in_conn,
        patterns as pattern_storage, revisions as revision_storage,
        settings::{get_active_public_theme_options, get_general, get_reading, list_locales},
    },
};

fn ok_text(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn ok_json(val: Value) -> Value {
    ok_text(serde_json::to_string_pretty(&val).unwrap_or_default())
}

fn err_text(text: String) -> Value {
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
            tool("site_overview", "Get general settings, locales, reading settings, content types, and menus.", json!({}), vec![]),
            tool("list_blocks", "List active block schemas.", json!({}), vec![]),
            tool("list_patterns", "List theme and site patterns.", json!({}), vec![]),
            tool("list_entries", "List entries for a content type.", json!({ "content_type": { "type": "string" }, "limit": { "type": "integer" } }), vec!["content_type"]),
            tool("get_entry", "Get a single entry by ID.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("get_page_outline", "Get compact Recursive AST outline for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("compose_page_from_patterns", "Compose an entry layout from theme pattern keys.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "patterns": { "type": "array" }, "overrides": { "type": "array" } }), vec!["content_type", "id", "version", "patterns"]),
            tool("patch_page_blocks", "Apply surgical block patches (UpdateProps, InsertBlock, MoveNode, DuplicateNode, DeleteNode).", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "ops": { "type": "array" } }), vec!["content_type", "id", "version", "ops"]),
            tool("preview_page", "Render preview HTML for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("list_revisions", "List revision history for an entry.", json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }), vec!["content_type", "id"]),
            tool("list_media", "List uploaded media assets.", json!({ "limit": { "type": "integer" } }), vec![]),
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
        "list_entries" => {
            let ct = args
                .get("content_type")
                .and_then(Value::as_str)
                .unwrap_or("post");
            let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(20);
            match entry_storage::list_entries(
                &state.db,
                ct,
                limit.clamp(1, 100),
                0,
                entry_storage::EntryFilters::default(),
            )
            .await
            {
                Ok(items) => ok_json(json!({ "items": items })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "get_entry" => {
            let ct = args
                .get("content_type")
                .and_then(Value::as_str)
                .unwrap_or("post");
            let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
            match entry_storage::get_entry(&state.db, ct, id).await {
                Ok(Some(e)) => ok_json(serde_json::to_value(e).unwrap_or_default()),
                Ok(None) => err_text("Entry not found.".into()),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "get_page_outline" => {
            let ct = args
                .get("content_type")
                .and_then(Value::as_str)
                .unwrap_or("page");
            let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
            match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
                Ok(opened) => {
                    let doc = opened.document.unwrap_or_else(BuilderDocument::empty);
                    ok_json(json!({ "version": opened.version, "outline": build_outline(&doc) }))
                }
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "compose_page_from_patterns" => {
            if let Err(e) = require_api_scope_for_mutation(
                headers,
                &state.db,
                &state.recovery,
                ApiScope::BuilderWrite,
            )
            .await
            {
                return err_text(e.1.to_string());
            }
            let Ok(_lease) = state.coordinator.admit_mutation() else {
                return err_text("Site is currently draining for maintenance.".into());
            };
            let ct = args
                .get("content_type")
                .and_then(Value::as_str)
                .unwrap_or("page");
            let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
            let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
            let patterns: Vec<String> = args
                .get("patterns")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let overrides: Vec<PatternSlotOverride> = args
                .get("overrides")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let mut docs = Vec::new();
            for key in &patterns {
                match pattern_storage::get_theme_pattern(&state.db, &themes_root, key).await {
                    Ok(p) => docs.push(p.document),
                    Err(e) => return err_text(e.1.to_string()),
                }
            }
            let doc = match compose_from_patterns(&docs, &overrides) {
                Ok(d) => d,
                Err(e) => return err_text(e.to_string()),
            };
            match builder_storage::save_entry_builder(
                &state.db,
                actor,
                &state.hooks,
                ct,
                id,
                version,
                &doc,
            )
            .await
            {
                Ok(saved) => {
                    record_bearer_audit(actor, "MCP", "compose_page_from_patterns", StatusCode::OK);
                    let out_doc = saved.document.unwrap_or_else(BuilderDocument::empty);
                    ok_json(json!({ "version": saved.version, "outline": build_outline(&out_doc) }))
                }
                Err(e) => err_text(format!("{e:?}")),
            }
        }
        "patch_page_blocks" => {
            if let Err(e) = require_api_scope_for_mutation(
                headers,
                &state.db,
                &state.recovery,
                ApiScope::BuilderWrite,
            )
            .await
            {
                return err_text(e.1.to_string());
            }
            let Ok(_lease) = state.coordinator.admit_mutation() else {
                return err_text("Site is currently draining for maintenance.".into());
            };
            let ct = args
                .get("content_type")
                .and_then(Value::as_str)
                .unwrap_or("page");
            let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
            let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
            let ops: Vec<BlockPatchOp> = match args
                .get("ops")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
            {
                Some(o) => o,
                None => return err_text("Invalid 'ops' array.".into()),
            };
            let opened = match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
                Ok(o) => o,
                Err(e) => return err_text(e.1.to_string()),
            };
            let mut doc = opened.document.unwrap_or_else(BuilderDocument::empty);
            if let Err(e) = apply_block_patches(&mut doc, &ops) {
                return err_text(e.to_string());
            }
            match builder_storage::save_entry_builder(
                &state.db,
                actor,
                &state.hooks,
                ct,
                id,
                version,
                &doc,
            )
            .await
            {
                Ok(saved) => {
                    record_bearer_audit(actor, "MCP", "patch_page_blocks", StatusCode::OK);
                    let out_doc = saved.document.unwrap_or_else(BuilderDocument::empty);
                    ok_json(json!({ "version": saved.version, "outline": build_outline(&out_doc) }))
                }
                Err(e) => err_text(format!("{e:?}")),
            }
        }
        "preview_page" => {
            let ct = args
                .get("content_type")
                .and_then(Value::as_str)
                .unwrap_or("page");
            let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
            let opened = match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
                Ok(o) => o,
                Err(e) => return err_text(e.1.to_string()),
            };
            let doc = opened.document.unwrap_or_else(BuilderDocument::empty);
            match builder_storage::preview_entry_builder_with_cache(
                &state.db,
                &themes_root,
                actor,
                ct,
                id,
                &doc,
                &state.block_template_cache,
            )
            .await
            {
                Ok(r) => ok_json(json!({
                    "html": r.html,
                    "preview_url": format!("/admin/#/studio/entry/{ct}/{id}"),
                })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "list_revisions" => {
            ok_json(json!({ "items": [], "note": "Use /api/admin/revisions/:type_key/:id" }))
        }
        "list_media" => {
            let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(50);
            match list_media_filtered(&state.db, None, limit.clamp(1, 100), 0).await {
                Ok(items) => ok_json(json!({ "items": items })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "blueprint_apply" => {
            if let Err(e) = require_api_scope_for_mutation(
                headers,
                &state.db,
                &state.recovery,
                ApiScope::DesignWrite,
            )
            .await
            {
                return err_text(e.1.to_string());
            }
            let Ok(_lease) = state.coordinator.admit_mutation() else {
                return err_text("Site is currently draining for maintenance.".into());
            };
            let bp: SiteBlueprintV1 = match args
                .get("blueprint")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
            {
                Some(b) => b,
                None => return err_text("Invalid 'blueprint' payload.".into()),
            };
            let dry_run = args
                .get("dry_run")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mode = match args.get("mode").and_then(Value::as_str) {
                Some("create_only") => BlueprintApplyMode::CreateOnly,
                _ => BlueprintApplyMode::Upsert,
            };
            match apply_blueprint(&state.db, &themes_root, &bp, mode, dry_run).await {
                Ok(report) => {
                    record_bearer_audit(actor, "MCP", "blueprint_apply", StatusCode::OK);
                    ok_json(serde_json::to_value(report).unwrap_or_default())
                }
                Err(e) => err_text(format!("{e:?}")),
            }
        }
        "diagnostics_get" => {
            ok_json(json!({ "status": "ok", "recovery_safe_mode": state.recovery.is_safe_mode() }))
        }
        _ => err_text(format!("Unknown tool: {name}")),
    }
}
