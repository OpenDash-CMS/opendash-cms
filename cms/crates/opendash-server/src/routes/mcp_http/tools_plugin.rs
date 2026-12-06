//! MCP HTTP tools for folder plugin authoring, validation, reloading, and lifecycle toggling.

use axum::http::{HeaderMap, StatusCode};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    auth::{SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation},
    operations::MutationLease,
    routes::api_v1::record_bearer_audit,
    routes::plugin::{list_plugins_enriched, toggle_plugin_state},
    routes::themes::binary_payload::parse_base64_encoding_param,
    state::AppState,
    storage::plugin::{
        PluginBatchFileOp, PluginPutFileBody, apply_plugin_files_batch_with_binary_limit,
        create_folder_plugin, delete_plugin_text_file, list_plugin_dir_files,
        read_plugin_file_payload, reload_plugin_from_disk, resolve_editable_plugin,
        sanitize_plugin_rel_path, validate_plugin_on_disk, write_plugin_file_bytes,
    },
};

use super::{
    dispatch::{err_text, ok_json},
    tools_theme::mcp_actor,
};

async fn require_plugin_write(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(SessionContext, MutationLease), Value> {
    let actor = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await
    .map_err(|e| err_text(e.1.to_string()))?;
    let lease = state
        .coordinator
        .admit_mutation()
        .map_err(|e| err_text(crate::error::ApiError::from(e).1.to_string()))?;
    Ok((actor, lease))
}

pub async fn handle(name: &str, args: &Value, state: &AppState, headers: &HeaderMap) -> Value {
    match name {
        "list_plugins" => list_plugins(state, headers).await,
        "create_plugin" => create_plugin(state, headers, args).await,
        "list_plugin_files" => list_plugin_files(state, headers, args).await,
        "read_plugin_file" => read_plugin_file(state, headers, args).await,
        "write_plugin_file" => write_plugin_file(state, headers, args).await,
        "write_plugin_files" => write_plugin_files(state, headers, args).await,
        "delete_plugin_file" => delete_plugin_file(state, headers, args).await,
        "validate_plugin" => validate_plugin(state, headers, args).await,
        "reload_plugin" => reload_plugin(state, headers, args).await,
        "toggle_plugin" => toggle_plugin(state, headers, args).await,
        _ => err_text(format!("Unknown plugin tool: {name}")),
    }
}

async fn list_plugins(state: &AppState, headers: &HeaderMap) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    match list_plugins_enriched(state).await {
        Ok(items) => ok_json(json!({ "items": items })),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn create_plugin(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (authed, _lease) = match require_plugin_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let root = state.coordinator.paths().plugins_dir();
    let actor = mcp_actor(&authed);
    match create_folder_plugin(
        state,
        &root,
        slug,
        args.get("name").and_then(Value::as_str),
        args.get("description").and_then(Value::as_str),
        args.get("template").and_then(Value::as_str),
        &actor,
    )
    .await
    {
        Ok(out) => {
            record_bearer_audit(&state.db, &authed, "MCP", "create_plugin", StatusCode::OK).await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn list_plugin_files(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let root = state.coordinator.paths().plugins_dir();
    let resolved = match resolve_editable_plugin(
        &state.db,
        &root,
        slug,
        state.recovery.is_safe_mode(),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => return err_text(e.1.to_string()),
    };
    let mut files = Vec::new();
    if let Some(ref dir) = resolved.plugin_dir {
        let _guard = crate::package_fs::gate().read().await;
        files = match list_plugin_dir_files(dir) {
            Ok(f) => f,
            Err(e) => return err_text(e.1.to_string()),
        };
    }
    ok_json(json!({
        "plugin_id": resolved.plugin_id,
        "folder_slug": resolved.folder_slug,
        "enabled": resolved.enabled,
        "editable": resolved.writable,
        "readonly_reason": resolved.readonly_reason,
        "files": files,
    }))
}

async fn read_plugin_file(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let (Some(slug), Some(raw_path)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("path").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `path` are required.".into());
    };
    let force_base64 =
        match parse_base64_encoding_param(args.get("encoding").and_then(Value::as_str)) {
            Ok(v) => v,
            Err(e) => return err_text(e.1.to_string()),
        };
    let rel_path = match sanitize_plugin_rel_path(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let root = state.coordinator.paths().plugins_dir();
    let resolved = match resolve_editable_plugin(
        &state.db,
        &root,
        slug,
        state.recovery.is_safe_mode(),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => return err_text(e.1.to_string()),
    };
    match read_plugin_file_payload(
        &resolved,
        &rel_path,
        force_base64,
        crate::plugin::package_asset_sec::MAX_MCP_PLUGIN_BINARY_BYTES,
        true,
    )
    .await
    {
        Ok(file) => ok_json(file.json),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn write_plugin_file(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (authed, _lease) = match require_plugin_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(raw_path)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("path").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `path` are required.".into());
    };
    let body = PluginPutFileBody {
        content: args
            .get("content")
            .and_then(Value::as_str)
            .map(str::to_owned),
        content_base64: args
            .get("content_base64")
            .and_then(Value::as_str)
            .map(str::to_owned),
    };
    let rel_path = match sanitize_plugin_rel_path(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let bytes = match body.decode_bytes(
        &rel_path,
        crate::plugin::package_asset_sec::MAX_MCP_PLUGIN_BINARY_BYTES,
        true,
    ) {
        Ok(b) => b,
        Err(e) => return err_text(e.1.to_string()),
    };
    let root = state.coordinator.paths().plugins_dir();
    let actor = mcp_actor(&authed);
    match write_plugin_file_bytes(state, &root, slug, &rel_path, &bytes, None, &actor).await {
        Ok(out) => {
            record_bearer_audit(
                &state.db,
                &authed,
                "MCP",
                "write_plugin_file",
                StatusCode::OK,
            )
            .await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn write_plugin_files(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (authed, _lease) = match require_plugin_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let Some(files_val) = args.get("files") else {
        return err_text("`files` array is required.".into());
    };
    let ops: Vec<PluginBatchFileOp> = match serde_json::from_value(files_val.clone()) {
        Ok(v) => v,
        Err(e) => return err_text(format!("Invalid `files` payload: {e}")),
    };
    let root = state.coordinator.paths().plugins_dir();
    let actor = mcp_actor(&authed);
    match apply_plugin_files_batch_with_binary_limit(
        state,
        &root,
        slug,
        &ops,
        &actor,
        crate::plugin::package_asset_sec::MAX_MCP_PLUGIN_BINARY_BYTES,
        true,
    )
    .await
    {
        Ok(out) => {
            record_bearer_audit(
                &state.db,
                &authed,
                "MCP",
                "write_plugin_files",
                StatusCode::OK,
            )
            .await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn delete_plugin_file(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (authed, _lease) = match require_plugin_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(raw_path)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("path").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `path` are required.".into());
    };
    let rel_path = match sanitize_plugin_rel_path(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let root = state.coordinator.paths().plugins_dir();
    let actor = mcp_actor(&authed);
    match delete_plugin_text_file(state, &root, slug, &rel_path, None, &actor).await {
        Ok(out) => {
            record_bearer_audit(
                &state.db,
                &authed,
                "MCP",
                "delete_plugin_file",
                StatusCode::OK,
            )
            .await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn validate_plugin(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let root = state.coordinator.paths().plugins_dir();
    match validate_plugin_on_disk(state, &root, slug).await {
        Ok(out) => ok_json(json!(out)),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn reload_plugin(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (authed, _lease) = match require_plugin_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let root = state.coordinator.paths().plugins_dir();
    let actor = mcp_actor(&authed);
    match reload_plugin_from_disk(state, &root, slug, &actor).await {
        Ok(out) => {
            record_bearer_audit(&state.db, &authed, "MCP", "reload_plugin", StatusCode::OK).await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn toggle_plugin(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (authed, lease) = match require_plugin_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(enabled)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("enabled").and_then(Value::as_bool),
    ) else {
        return err_text("`slug` (string) and `enabled` (boolean) are required.".into());
    };
    match toggle_plugin_state(state, slug, enabled, lease).await {
        Ok(out) => {
            record_bearer_audit(&state.db, &authed, "MCP", "toggle_plugin", StatusCode::OK).await;
            ok_json(out)
        }
        Err(e) => err_text(e.1.to_string()),
    }
}
