use std::{fs, path::Path};

use axum::http::{HeaderMap, StatusCode};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope, require_api_scope_for_mutation},
    package_fs::{remove_file, sha256_hex},
    routes::{
        api_v1::record_bearer_audit,
        themes::{
            binary_payload::{
                MAX_MCP_THEME_BINARY_BYTES, PutFileBody, parse_base64_encoding_param,
                read_theme_file_payload,
            },
            file_editor::{load_syncable_disk_pkg, refresh_active_theme_runtime},
            file_editor_fs::{
                apply_override_shadow_flags, ensure_safe_parent_dirs, ensure_writable,
                list_dir_entries, write_file_atomic,
            },
            file_editor_validation::{
                validate_delete_candidate_with_extra_loader,
                validate_put_candidate_with_extra_loader,
            },
        },
    },
    storage::theme::{
        BatchApplyError, BatchFileOp, EditorAuditActor, apply_theme_files_batch_with_binary_limit,
        create_folder_theme, fork_theme_to_folder, load_override_warning_for_write,
        load_theme_studio_overrides, resolve_editable_theme, sanitize_rel_path_str,
        sync_theme_metadata_after_disk_change,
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
    let authed = require_api_scope_for_mutation(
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
    if let Err(e) = require_api_scope(headers, &state.db, ApiScope::SiteRead).await {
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
    if let Err(e) = require_api_scope(headers, &state.db, ApiScope::SiteRead).await {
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
    let (folder_slug, dir) = match ensure_writable(&resolved, state.recovery.is_safe_mode()) {
        Ok(v) => v,
        Err(e) => return err_text(e.1.to_string()),
    };
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        match crate::theme::load_theme_files_from_dir(dir) {
            Ok(f) => f,
            Err(e) => return err_text(e),
        }
    };
    let override_warning = match load_override_warning_for_write(
        &state.db,
        &resolved.theme_id,
        &sim_files,
        &rel_path,
        &bytes,
    )
    .await
    {
        Ok(w) => w,
        Err(e) => return err_text(e.1.to_string()),
    };
    let extra_loader =
        crate::storage::plugin_templates::collect_plugin_loader_templates_for_theme_files(
            &state.db,
            &state.coordinator.paths().plugins_dir(),
            &sim_files,
        )
        .await;
    let mut outcome = match validate_put_candidate_with_extra_loader(
        sim_files,
        &rel_path,
        &bytes,
        &resolved.theme_id,
        &extra_loader,
    ) {
        Ok(o) => o,
        Err(val) => {
            return err_text(
                serde_json::to_string_pretty(&json!({
                    "error": val.summary,
                    "diagnostics": val.diagnostics,
                }))
                .unwrap_or(val.summary),
            );
        }
    };
    if let Some(warning) = override_warning {
        outcome.warnings.push(warning);
    }
    let target = dir.join(&rel_path);
    let created;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = !target.exists();
        if let Err(e) = ensure_safe_parent_dirs(dir, &target) {
            return err_text(e.1.to_string());
        }
        if let Err(e) = write_file_atomic(&target, &bytes) {
            return err_text(e.1.to_string());
        }
        let sync_pkg = match load_syncable_disk_pkg(dir) {
            Ok(p) => p,
            Err(e) => return err_text(e.1.to_string()),
        };
        let audit = mcp_actor(&authed);
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = match sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            folder_slug,
            pkg_ref,
            &audit,
            if created {
                "theme_file_create"
            } else {
                "theme_file_save"
            },
            Some(&rel_path),
        )
        .await
        {
            Ok(a) => a,
            Err(e) => return err_text(e.1.to_string()),
        };
    }
    refresh_active_theme_runtime(state, is_active).await;
    record_bearer_audit(
        &state.db,
        &authed,
        "MCP",
        "write_theme_file",
        StatusCode::OK,
    )
    .await;
    ok_json(json!({
        "path": rel_path,
        "etag": format!("\"{}\"", sha256_hex(&bytes)),
        "size": bytes.len(),
        "created": created,
        "synced_block": outcome.synced_block,
        "is_active": is_active,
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
    if rel_path == "theme.json" {
        return err_text("Cannot delete theme.json.".into());
    }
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
    let (folder_slug, dir) = match ensure_writable(&resolved, state.recovery.is_safe_mode()) {
        Ok(v) => v,
        Err(e) => return err_text(e.1.to_string()),
    };
    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        if !target.exists() {
            return err_text("Theme file not found.".into());
        }
        match crate::theme::load_theme_files_from_dir(dir) {
            Ok(f) => f,
            Err(e) => return err_text(e),
        }
    };
    let extra_loader =
        crate::storage::plugin_templates::collect_plugin_loader_templates_for_theme_files(
            &state.db,
            &state.coordinator.paths().plugins_dir(),
            &sim_files,
        )
        .await;
    if let Err(val) = validate_delete_candidate_with_extra_loader(
        &sim_files,
        &rel_path,
        &resolved.theme_id,
        &extra_loader,
    ) {
        return err_text(
            serde_json::to_string_pretty(&json!({
                "error": val.summary,
                "diagnostics": val.diagnostics,
            }))
            .unwrap_or(val.summary),
        );
    }
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        if let Err(e) = remove_file(&target) {
            return err_text(format!("Delete failed: {e}"));
        }
        if rel_path.starts_with("blocks/")
            && let Some(parent) = target.parent()
            && fs::read_dir(parent).is_ok_and(|mut rd| rd.next().is_none())
        {
            let _ = fs::remove_dir(parent);
        }
        let sync_pkg = match load_syncable_disk_pkg(dir) {
            Ok(p) => p,
            Err(e) => return err_text(e.1.to_string()),
        };
        let audit = mcp_actor(&authed);
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        match sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            folder_slug,
            pkg_ref,
            &audit,
            "theme_file_delete",
            Some(&rel_path),
        )
        .await
        {
            Ok(a) => a,
            Err(e) => return err_text(e.1.to_string()),
        }
    };
    refresh_active_theme_runtime(state, is_active).await;
    record_bearer_audit(
        &state.db,
        &authed,
        "MCP",
        "delete_theme_file",
        StatusCode::OK,
    )
    .await;
    ok_json(json!({ "deleted": true, "path": rel_path, "is_active": is_active }))
}
