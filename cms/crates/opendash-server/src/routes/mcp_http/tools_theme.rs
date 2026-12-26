use std::path::Path;

use axum::http::{HeaderMap, StatusCode};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation},
    routes::{
        api_v1::record_bearer_audit,
        themes::{
            binary_payload::{
                MAX_MCP_THEME_BINARY_BYTES, PutFileBody, parse_base64_encoding_param,
                read_theme_file_payload,
            },
            file_editor_fs::{apply_override_shadow_flags, list_dir_entries},
            file_editor_helpers::{
                ThemeFileOpError, execute_single_theme_file_delete, execute_single_theme_file_write,
            },
        },
    },
    storage::theme::{
        BatchApplyError, BatchFileOp, EditorAuditActor, apply_theme_files_batch_with_binary_limit,
        create_folder_theme, fork_theme_to_folder, load_theme_studio_overrides,
        resolve_editable_theme, sanitize_rel_path_str,
    },
};

use super::{
    dispatch::{err_text, ok_json},
    tools_theme_lifecycle::{
        delete_theme, preview_theme_route, reload_theme, reset_theme_studio_overrides_tool,
        validate_theme,
    },
};

pub async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    _actor: &SessionContext,
    themes_root: &Path,
    name: &str,
    args: &Value,
) -> Option<Value> {
    Some(match name {
        "create_theme" => create_theme(state, headers, themes_root, args).await,
        "fork_theme" => fork_theme(state, headers, themes_root, args).await,
        "list_theme_icons" => {
            let mut params = args.clone();
            let Some(slug) = params.as_object_mut().and_then(|obj| obj.remove("slug")) else {
                return Some(err_text("Missing slug".into()));
            };
            let Ok(query) = serde_json::from_value(params) else {
                return Some(err_text("Invalid icon query".into()));
            };
            match crate::routes::api_v1::theme_icons::discover(
                state,
                headers,
                themes_root,
                slug.as_str().unwrap_or_default(),
                query,
            )
            .await
            {
                Ok(value) => ok_json(value),
                Err(e) => err_text(
                    serde_json::json!({"status":e.status.as_u16(),"code":e.code}).to_string(),
                ),
            }
        }
        "list_theme_files" => list_theme_files(state, headers, themes_root, args).await,
        "read_theme_file" => read_theme_file(state, headers, themes_root, args).await,
        "write_theme_file" => write_theme_file(state, headers, themes_root, args).await,
        "write_theme_files" => write_theme_files(state, headers, themes_root, args).await,
        "delete_theme_file" => delete_theme_file(state, headers, themes_root, args).await,
        "validate_theme" => validate_theme(state, headers, themes_root, args).await,
        "reload_theme" => reload_theme(state, headers, themes_root, args).await,
        "delete_theme" => delete_theme(state, headers, themes_root, args).await,
        "preview_theme_route" => preview_theme_route(state, headers, themes_root, args).await,
        "reset_theme_studio_overrides" => {
            reset_theme_studio_overrides_tool(state, headers, themes_root, args).await
        }
        _ => return None,
    })
}

pub(super) fn mcp_actor(actor: &SessionContext) -> EditorAuditActor {
    EditorAuditActor {
        user_id: Some(actor.user.id),
        actor_label: actor.user.username.clone(),
        channel: "mcp".to_owned(),
        token_id: actor.token_id.clone(),
        token_prefix: actor.token_prefix.clone(),
    }
}

pub(super) async fn require_theme_write(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(SessionContext, crate::operations::MutationLease), Value> {
    let authed = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await
    .map_err(|e| err_text(e.1.to_string()))?;
    let lease = state
        .coordinator
        .admit_mutation()
        .map_err(|e| err_text(crate::error::ApiError::from(e).1.to_string()))?;
    Ok((authed, lease))
}

async fn create_theme(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let (authed, _lease) = match require_theme_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let name = args.get("name").and_then(Value::as_str);
    let desc = args.get("description").and_then(Value::as_str);
    let audit = mcp_actor(&authed);
    match create_folder_theme(&state.db, themes_root, slug.trim(), name, desc, &audit).await {
        Ok(out) => {
            record_bearer_audit(
                &state.db,
                &authed,
                "MCP",
                "create_theme",
                StatusCode::CREATED,
            )
            .await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn fork_theme(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let (authed, _lease) = match require_theme_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(source_slug) = args.get("source_slug").and_then(Value::as_str) else {
        return err_text("`source_slug` is required.".into());
    };
    let Some(new_slug) = args.get("new_slug").and_then(Value::as_str) else {
        return err_text("`new_slug` is required.".into());
    };
    let new_name = args.get("name").and_then(Value::as_str);
    let audit = mcp_actor(&authed);
    match fork_theme_to_folder(
        &state.db,
        themes_root,
        source_slug.trim(),
        new_slug.trim(),
        new_name,
        &audit,
    )
    .await
    {
        Ok(out) => {
            record_bearer_audit(&state.db, &authed, "MCP", "fork_theme", StatusCode::CREATED).await;
            ok_json(json!(out))
        }
        Err(Ok(val)) => err_text(
            serde_json::to_string_pretty(&json!({
                "error": val.summary,
                "diagnostics": val.diagnostics,
            }))
            .unwrap_or(val.summary),
        ),
        Err(Err(e)) => err_text(e.1.to_string()),
    }
}

async fn list_theme_files(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let resolved = match resolve_editable_theme(
        &state.db,
        themes_root,
        slug.trim(),
        state.recovery.is_safe_mode(),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => return err_text(e.1.to_string()),
    };
    let mut files = Vec::new();
    let disk_files = if let Some(ref dir) = resolved.theme_dir {
        let _guard = crate::package_fs::gate().read().await;
        if let Err(e) = list_dir_entries(dir, dir, resolved.folder_slug.as_deref(), 0, &mut files) {
            return err_text(e.1.to_string());
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        crate::theme::load_theme_files_from_dir(dir).ok()
    } else {
        None
    };
    let override_map =
        match load_theme_studio_overrides(&state.db, &resolved.theme_id, disk_files.as_ref()).await
        {
            Ok(m) => m,
            Err(e) => return err_text(e.1.to_string()),
        };
    apply_override_shadow_flags(&mut files, &override_map);
    ok_json(json!({
        "theme_id": resolved.theme_id,
        "folder_slug": resolved.folder_slug,
        "is_active": resolved.is_active,
        "editable": resolved.editable,
        "readonly_reason": resolved.readonly_reason,
        "active_studio_overrides": override_map.active_overrides,
        "files": files,
    }))
}

async fn read_theme_file(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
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
    let rel_path = match sanitize_rel_path_str(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let resolved = match resolve_editable_theme(
        &state.db,
        themes_root,
        slug.trim(),
        state.recovery.is_safe_mode(),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => return err_text(e.1.to_string()),
    };
    let Some(dir) = resolved.theme_dir.as_deref() else {
        return err_text("Theme does not support direct file reads.".into());
    };
    let _guard = crate::package_fs::gate().read().await;
    match read_theme_file_payload(
        dir,
        &rel_path,
        resolved.editable,
        force_base64,
        MAX_MCP_THEME_BINARY_BYTES,
        true,
    ) {
        Ok(payload) => ok_json(payload.json),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn write_theme_file(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let (authed, _lease) = match require_theme_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(raw_path)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("path").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `path` are required.".into());
    };
    let body = PutFileBody {
        content: args
            .get("content")
            .and_then(Value::as_str)
            .map(str::to_owned),
        content_base64: args
            .get("content_base64")
            .and_then(Value::as_str)
            .map(str::to_owned),
    };
    let rel_path = match sanitize_rel_path_str(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let bytes = match body.decode_bytes(&rel_path, MAX_MCP_THEME_BINARY_BYTES, true) {
        Ok(b) => b,
        Err(e) => return err_text(e.1.to_string()),
    };
    let audit = mcp_actor(&authed);
    let outcome = match execute_single_theme_file_write(
        state,
        themes_root,
        slug.trim(),
        &rel_path,
        &bytes,
        None,
        &audit,
    )
    .await
    {
        Ok(out) => out,
        Err(ThemeFileOpError::Api(e)) => return err_text(e.1.to_string()),
        Err(ThemeFileOpError::Validation(val)) => {
            return err_text(
                serde_json::to_string_pretty(&json!({
                    "error": val.summary,
                    "diagnostics": val.diagnostics,
                }))
                .unwrap_or(val.summary),
            );
        }
    };
    record_bearer_audit(
        &state.db,
        &authed,
        "MCP",
        "write_theme_file",
        StatusCode::OK,
    )
    .await;
    ok_json(json!({
        "path": outcome.path,
        "etag": outcome.etag,
        "size": outcome.size,
        "created": outcome.created,
        "synced_block": outcome.synced_block,
        "is_active": outcome.is_active,
        "warnings": outcome.warnings,
    }))
}

async fn write_theme_files(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let (authed, _lease) = match require_theme_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let Some(files_val) = args.get("files") else {
        return err_text("`files` array is required.".into());
    };
    let ops: Vec<BatchFileOp> = match serde_json::from_value(files_val.clone()) {
        Ok(v) => v,
        Err(e) => return err_text(format!("Invalid `files` payload: {e}")),
    };
    let audit = mcp_actor(&authed);
    match apply_theme_files_batch_with_binary_limit(
        state,
        themes_root,
        slug.trim(),
        &ops,
        &audit,
        MAX_MCP_THEME_BINARY_BYTES,
    )
    .await
    {
        Ok(out) => {
            record_bearer_audit(
                &state.db,
                &authed,
                "MCP",
                "write_theme_files",
                StatusCode::OK,
            )
            .await;
            ok_json(json!(out))
        }
        Err(BatchApplyError::Validation(val)) => err_text(
            serde_json::to_string_pretty(&json!({
                "error": val.summary,
                "diagnostics": val.diagnostics,
            }))
            .unwrap_or(val.summary),
        ),
        Err(BatchApplyError::Api(e)) => err_text(e.1.to_string()),
    }
}

async fn delete_theme_file(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let (authed, _lease) = match require_theme_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(raw_path)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("path").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `path` are required.".into());
    };
    let rel_path = match sanitize_rel_path_str(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let audit = mcp_actor(&authed);
    let outcome = match execute_single_theme_file_delete(
        state,
        themes_root,
        slug.trim(),
        &rel_path,
        None,
        &audit,
    )
    .await
    {
        Ok(out) => out,
        Err(ThemeFileOpError::Api(e)) => return err_text(e.1.to_string()),
        Err(ThemeFileOpError::Validation(val)) => {
            return err_text(
                serde_json::to_string_pretty(&json!({
                    "error": val.summary,
                    "diagnostics": val.diagnostics,
                }))
                .unwrap_or(val.summary),
            );
        }
    };
    record_bearer_audit(
        &state.db,
        &authed,
        "MCP",
        "delete_theme_file",
        StatusCode::OK,
    )
    .await;
    ok_json(json!({
        "deleted": true,
        "path": outcome.path,
        "is_active": outcome.is_active,
    }))
}
