use std::{fs, path::Path};

use axum::{
    Extension,
    body::to_bytes,
    http::{HeaderMap, Method, StatusCode, header},
};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope, require_api_scope_for_mutation},
    package::V2_MAX_THEME_ASSET_TEXT_BYTES,
    package_fs::{read_bounded_owned_file, remove_file, sha256_hex},
    routes::{
        api_v1::record_bearer_audit,
        themes::{
            ThemeStoreRoot,
            file_editor::{load_syncable_disk_pkg, refresh_active_theme_runtime},
            file_editor_fs::{
                classify_file, ensure_safe_parent_dirs, ensure_writable, list_dir_entries,
                write_file_atomic,
            },
            file_editor_validation::{validate_delete_candidate, validate_put_candidate},
        },
    },
    storage::theme::{
        BatchApplyError, BatchFileOp, EditorAuditActor, PreviewLoadError,
        apply_theme_files_batch, compute_canonical_file_map_digest, create_folder_theme,
        delete_non_active_folder_theme, fork_theme_to_folder,
        load_preview_active_theme_with_diagnostics, resolve_editable_theme, sanitize_rel_path_str,
        sync_theme_metadata_after_disk_change,
    },
    theme::validate_theme_files_detailed,
};

use super::dispatch::{err_text, ok_json};

pub async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    themes_root: &Path,
    name: &str,
    args: &Value,
) -> Option<Value> {
    Some(match name {
        "create_theme" => create_theme(state, headers, actor, themes_root, args).await,
        "fork_theme" => fork_theme(state, headers, actor, themes_root, args).await,
        "list_theme_files" => list_theme_files(state, headers, themes_root, args).await,
        "read_theme_file" => read_theme_file(state, headers, themes_root, args).await,
        "write_theme_file" => write_theme_file(state, headers, actor, themes_root, args).await,
        "write_theme_files" => write_theme_files(state, headers, actor, themes_root, args).await,
        "delete_theme_file" => delete_theme_file(state, headers, actor, themes_root, args).await,
        "validate_theme" => validate_theme(state, headers, themes_root, args).await,
        "reload_theme" => reload_theme(state, headers, actor, themes_root, args).await,
        "delete_theme" => delete_theme(state, headers, actor, themes_root, args).await,
        "preview_theme_route" => preview_theme_route(state, headers, themes_root, args).await,
        _ => return None,
    })
}

fn mcp_actor(actor: &SessionContext) -> EditorAuditActor {
    EditorAuditActor {
        user_id: Some(actor.user.id),
        actor_label: actor.user.username.clone(),
        channel: "mcp".to_owned(),
        token_id: actor.token_id.clone(),
        token_prefix: actor.token_prefix.clone(),
    }
}

async fn require_theme_write(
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
    _actor: &SessionContext,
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
            record_bearer_audit(&state.db, &authed, "MCP", "create_theme", StatusCode::CREATED)
                .await;
            ok_json(json!(out))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn fork_theme(
    state: &AppState,
    headers: &HeaderMap,
    _actor: &SessionContext,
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
    let resolved =
        match resolve_editable_theme(&state.db, themes_root, slug.trim(), state.recovery.is_safe_mode()).await {
            Ok(r) => r,
            Err(e) => return err_text(e.1.to_string()),
        };
    let mut files = Vec::new();
    if let Some(ref dir) = resolved.theme_dir {
        let _guard = crate::package_fs::gate().read().await;
        if let Err(e) = list_dir_entries(dir, dir, resolved.folder_slug.as_deref(), 0, &mut files) {
            return err_text(e.1.to_string());
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
    }
    ok_json(json!({
        "theme_id": resolved.theme_id,
        "folder_slug": resolved.folder_slug,
        "is_active": resolved.is_active,
        "editable": resolved.editable,
        "readonly_reason": resolved.readonly_reason,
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
    let rel_path = match sanitize_rel_path_str(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let class = classify_file(&rel_path);
    if class.binary {
        return err_text("Binary file cannot be read as UTF-8 text.".into());
    }
    let resolved =
        match resolve_editable_theme(&state.db, themes_root, slug.trim(), state.recovery.is_safe_mode()).await {
            Ok(r) => r,
            Err(e) => return err_text(e.1.to_string()),
        };
    let Some(dir) = resolved.theme_dir.as_deref() else {
        return err_text("Theme does not support direct file reads.".into());
    };
    let _guard = crate::package_fs::gate().read().await;
    let target = dir.join(&rel_path);
    if !target.is_file() {
        return err_text("Theme file not found.".into());
    }
    let cap = crate::theme::theme_entry_cap_and_allowlist(&rel_path)
        .unwrap_or(V2_MAX_THEME_ASSET_TEXT_BYTES)
        .min(V2_MAX_THEME_ASSET_TEXT_BYTES);
    let Some(bytes) = read_bounded_owned_file(dir, &target, cap) else {
        return err_text("Failed to read bounded theme file.".into());
    };
    let Ok(content) = String::from_utf8(bytes.clone()) else {
        return err_text("File is not valid UTF-8.".into());
    };
    ok_json(json!({
        "path": rel_path,
        "content": content,
        "size": bytes.len(),
        "etag": format!("\"{}\"", sha256_hex(&bytes)),
        "kind": class.kind,
        "editable": class.editable && resolved.editable,
    }))
}

async fn write_theme_file(
    state: &AppState,
    headers: &HeaderMap,
    _actor: &SessionContext,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let (authed, _lease) = match require_theme_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(raw_path), Some(content)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("path").and_then(Value::as_str),
        args.get("content").and_then(Value::as_str),
    ) else {
        return err_text("`slug`, `path`, and `content` are required.".into());
    };
    let rel_path = match sanitize_rel_path_str(raw_path) {
        Ok(p) => p,
        Err(e) => return err_text(e.1.to_string()),
    };
    let resolved =
        match resolve_editable_theme(&state.db, themes_root, slug.trim(), state.recovery.is_safe_mode()).await {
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
    let outcome = match validate_put_candidate(sim_files, &rel_path, content.as_bytes(), &resolved.theme_id) {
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
    let target = dir.join(&rel_path);
    let created;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = !target.exists();
        if let Err(e) = ensure_safe_parent_dirs(dir, &target) {
            return err_text(e.1.to_string());
        }
        if let Err(e) = write_file_atomic(&target, content.as_bytes()) {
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
            if created { "theme_file_create" } else { "theme_file_save" },
            Some(&rel_path),
        )
        .await
        {
            Ok(a) => a,
            Err(e) => return err_text(e.1.to_string()),
        };
    }
    refresh_active_theme_runtime(state, is_active).await;
    record_bearer_audit(&state.db, &authed, "MCP", "write_theme_file", StatusCode::OK).await;
    ok_json(json!({
        "path": rel_path,
        "etag": format!("\"{}\"", sha256_hex(content.as_bytes())),
        "created": created,
        "synced_block": outcome.synced_block,
        "is_active": is_active,
        "warnings": outcome.warnings,
    }))
}

async fn write_theme_files(
    state: &AppState,
    headers: &HeaderMap,
    _actor: &SessionContext,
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
    match apply_theme_files_batch(state, themes_root, slug.trim(), &ops, &audit).await {
        Ok(out) => {
            record_bearer_audit(&state.db, &authed, "MCP", "write_theme_files", StatusCode::OK)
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
    _actor: &SessionContext,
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
    let resolved =
        match resolve_editable_theme(&state.db, themes_root, slug.trim(), state.recovery.is_safe_mode()).await {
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
    if let Err(val) = validate_delete_candidate(&sim_files, &rel_path, &resolved.theme_id) {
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
    record_bearer_audit(&state.db, &authed, "MCP", "delete_theme_file", StatusCode::OK).await;
    ok_json(json!({ "deleted": true, "path": rel_path, "is_active": is_active }))
}

async fn validate_theme(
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
    let resolved =
        match resolve_editable_theme(&state.db, themes_root, slug.trim(), state.recovery.is_safe_mode()).await {
            Ok(r) => r,
            Err(e) => return err_text(e.1.to_string()),
        };
    let Some(dir) = resolved.theme_dir.as_deref() else {
        return err_text("Theme is not an on-disk folder theme.".into());
    };
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        match crate::theme::load_theme_files_from_dir(dir) {
            Ok(f) => f,
            Err(e) => return err_text(e),
        }
    };
    let (content_digest, _) = compute_canonical_file_map_digest(&files);
    match validate_theme_files_detailed(files) {
        Ok(pkg) => ok_json(json!({
            "valid": true,
            "theme_id": pkg.manifest.theme_id,
            "version": pkg.manifest.version,
            "content_digest": content_digest,
            "warnings": pkg.warnings,
            "diagnostics": [],
        })),
        Err(val) => ok_json(json!({
            "valid": false,
            "summary": val.summary,
            "diagnostics": val.diagnostics,
        })),
    }
}

async fn reload_theme(
    state: &AppState,
    headers: &HeaderMap,
    _actor: &SessionContext,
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
    let resolved =
        match resolve_editable_theme(&state.db, themes_root, slug.trim(), state.recovery.is_safe_mode()).await {
            Ok(r) => r,
            Err(e) => return err_text(e.1.to_string()),
        };
    let (folder_slug, dir) = match ensure_writable(&resolved, state.recovery.is_safe_mode()) {
        Ok(v) => v,
        Err(e) => return err_text(e.1.to_string()),
    };
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        match crate::theme::load_theme_files_from_dir(dir) {
            Ok(f) => f,
            Err(e) => return err_text(e),
        }
    };
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let pkg = match validate_theme_files_detailed(files) {
        Ok(p) => p,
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
    let audit = mcp_actor(&authed);
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        match sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            folder_slug,
            Some((&pkg, &file_digests, &content_digest)),
            &audit,
            "theme_reload",
            None,
        )
        .await
        {
            Ok(a) => a,
            Err(e) => return err_text(e.1.to_string()),
        }
    };
    refresh_active_theme_runtime(state, is_active).await;
    record_bearer_audit(&state.db, &authed, "MCP", "reload_theme", StatusCode::OK).await;
    ok_json(json!({
        "reloaded": true,
        "theme_id": resolved.theme_id,
        "folder_slug": folder_slug,
        "version": pkg.manifest.version,
        "is_active": is_active,
        "content_digest": content_digest,
    }))
}

async fn delete_theme(
    state: &AppState,
    headers: &HeaderMap,
    _actor: &SessionContext,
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
    match delete_non_active_folder_theme(&state.db, themes_root, slug.trim()).await {
        Ok(()) => {
            record_bearer_audit(&state.db, &authed, "MCP", "delete_theme", StatusCode::OK).await;
            ok_json(json!({ "deleted": true, "slug": slug.trim() }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn preview_theme_route(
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
    let route = args
        .get("route")
        .and_then(Value::as_str)
        .unwrap_or("/")
        .trim();
    if !route.starts_with('/') {
        return err_text("`route` must start with `/`.".into());
    }
    let lower = route.to_ascii_lowercase();
    if lower.starts_with("/api/")
        || lower == "/api"
        || lower.starts_with("/admin/")
        || lower == "/admin"
        || lower.starts_with("/mcp")
        || lower.starts_with("/oauth/")
        || lower.starts_with("/.well-known/")
    {
        return err_text("System paths cannot be previewed.".into());
    }
    let locale = args.get("locale").and_then(Value::as_str);
    let preview_theme = match load_preview_active_theme_with_diagnostics(themes_root, slug.trim()).await {
        Ok(t) => t,
        Err(PreviewLoadError::Api(e)) => return err_text(e.1.to_string()),
        Err(PreviewLoadError::Validation(val)) => {
            return err_text(
                serde_json::to_string_pretty(&json!({
                    "error": val.summary,
                    "diagnostics": val.diagnostics,
                }))
                .unwrap_or(val.summary),
            );
        }
    };
    let services = crate::routes::public_content::PublicRenderServices {
        hooks: state.hooks.clone(),
        render_cache: state.render_cache.clone(),
        origin_host: crate::routes::public_content::extract_origin_host(headers),
        csp_policy: crate::routes::public::PublicCspPolicy::default(),
        preview_theme: Some(preview_theme),
    };
    let Ok(uri) = route.parse::<axum::http::Uri>() else {
        return err_text("Invalid preview route URI.".into());
    };
    let root = ThemeStoreRoot(themes_root.to_path_buf());
    let resp = if uri.path() == "/" {
        let target_locale = match locale {
            Some(l) if !l.trim().is_empty() => l.trim().to_owned(),
            _ => crate::storage::settings::get_default_locale_code(&state.db)
                .await
                .unwrap_or_else(|_| "en".to_owned()),
        };
        crate::routes::public::render_home_for_locale(
            &state.db,
            Some(Extension(root)),
            &target_locale,
            "/".to_owned(),
            uri.query(),
            Some(&services),
            None,
            "preview",
        )
        .await
    } else {
        crate::routes::seo::public_fallback_with_services(
            state.db.clone(),
            state.clone(),
            Some(Extension(root)),
            None,
            None,
            None,
            headers.clone(),
            Method::GET,
            uri,
            services,
        )
        .await
    };
    let resp = match resp {
        Ok(r) => r,
        Err(e) => return err_text(e.1.to_string()),
    };
    let status = resp.status().as_u16();
    let Ok(bytes) = to_bytes(resp.into_body(), 4 * 1024 * 1024).await else {
        return err_text("Failed to read preview HTML.".into());
    };
    ok_json(json!({
        "status": status,
        "html": String::from_utf8_lossy(&bytes),
    }))
}
