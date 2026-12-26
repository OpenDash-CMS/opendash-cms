use std::sync::Arc;

use axum::http::HeaderMap;
use opendash_core::{
    api_auth::ApiScope,
    schemas::{ai_docs_markdown, schema_json_for_kind},
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_admin_api_scope, require_api_scope},
    cloud_library::CloudLibraryService,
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
    tools_commerce, tools_contact, tools_content, tools_design, tools_hub, tools_plugin,
    tools_plugin_ops, tools_site, tools_theme,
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
    if let Ok(issue) = serde_json::from_str::<Value>(&text)
        && issue["code"] == "builder_policy_violation"
    {
        return json!({"content":[{"type":"text","text":text}],"isError":true,"structuredContent":issue});
    }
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
            { "uri":"opendash://schemas/field","name":"FieldSpec","mimeType":"application/json" }, { "uri":"opendash://schemas/field-set","name":"Field Set","mimeType":"application/json" }, { "uri": "opendash://schemas/theme", "name": "Theme Manifest Schema (theme.json)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/block", "name": "Block Schema (block.json)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/builder", "name": "Builder Document Schema (BuilderDocument V1)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/plugin", "name": "Plugin Manifest Schema (manifest.json)", "mimeType": "application/json" },
            { "uri": "opendash://schemas/blueprint", "name": "Site Blueprint Schema", "mimeType": "application/json" }
        ]
    })
}

pub async fn read_http_resource(
    state: &AppState,
    headers: &HeaderMap,
    uri: &str,
) -> Result<Value, String> {
    match uri {
        "opendash://menus" | "opendash://theme/active" => {
            require_admin_api_scope(headers, &state.db, ApiScope::SiteRead)
                .await
                .map_err(|e| e.1.to_string())?;
        }
        "opendash://site/overview"
        | "opendash://blocks/digest"
        | "opendash://blocks/catalog"
        | "opendash://patterns/library"
        | "opendash://content-types"
        | "opendash://commerce/overview"
        | "opendash://docs/ai" => {
            require_api_scope(headers, &state.db, ApiScope::SiteRead)
                .await
                .map_err(|e| e.1.to_string())?;
        }
        _ if uri.starts_with("opendash://schemas/") => {
            require_api_scope(headers, &state.db, ApiScope::SiteRead)
                .await
                .map_err(|e| e.1.to_string())?;
        }
        _ => {}
    }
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

pub use super::tool_catalog::list_http_tools_json;

pub async fn call_http_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    secrets: &crate::secrets::SecretStore,
    cloud_service: &Arc<CloudLibraryService>,
    name: &str,
    args: &Value,
) -> Value {
    if matches!(name, "theme_starter" | "theme_audit") {
        let Some(slug) = args["slug"].as_str() else {
            return err_text("Missing theme ID".into());
        };
        let mut body = args.clone();
        body.as_object_mut().unwrap().remove("slug");
        let result = if name == "theme_audit" {
            crate::routes::api_v1::portability::inspect(state, headers, slug, &body).await
        } else {
            crate::routes::api_v1::portability::execute(state, headers, slug, &body).await
        };
        return match result {
            Ok(v) => ok_json(v),
            Err(e) => err_text(
                json!({"error":{"code":e.code,"message":e.message,"details":e.details}})
                    .to_string(),
            ),
        };
    }
    if let Some(result) = tools_hub::handle(state, headers, actor, name, args).await {
        return result;
    }
    if let Some(result) = super::tools_seo::handle(state, headers, actor, name, args).await {
        return result;
    }
    let themes_root = state.coordinator.paths().themes_dir();
    if let Some(res) = tools_content::handle(
        state,
        headers,
        actor,
        &themes_root,
        cloud_service,
        name,
        args,
    )
    .await
    {
        return res;
    }
    if let Some(res) = tools_design::handle(
        state,
        headers,
        actor,
        &themes_root,
        cloud_service,
        name,
        args,
    )
    .await
    {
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
    if matches!(
        name,
        "list_field_types"
            | "list_field_sets"
            | "get_field_set_schema"
            | "get_field_type_schema"
            | "schema_get"
            | "site_overview"
            | "list_blocks"
            | "get_block_schema"
            | "list_patterns"
            | "diagnostics_get"
    ) && let Err(e) = require_api_scope(headers, &state.db, ApiScope::SiteRead).await
    {
        return err_text(e.1.to_string());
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
        "list_field_types" => ok_json(opendash_core::field_discovery::types()),
        "list_field_sets" => ok_json(opendash_core::field_discovery::sets()),
        "get_field_set_schema" => args
            .get("id")
            .and_then(Value::as_str)
            .and_then(opendash_core::field_discovery::set_detail)
            .map(ok_json)
            .unwrap_or_else(|| err_text("Expected a known core field set id.".into())),
        "get_field_type_schema" => args
            .get("type")
            .and_then(Value::as_str)
            .and_then(opendash_core::field_discovery::type_detail)
            .map(ok_json)
            .unwrap_or_else(|| err_text("Expected a known field type.".into())),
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
