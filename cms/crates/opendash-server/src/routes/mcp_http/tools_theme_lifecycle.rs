use std::path::Path;

use axum::{
    Extension,
    body::to_bytes,
    http::{HeaderMap, Method, StatusCode},
};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{require_api_scope, require_api_scope_for_mutation},
    routes::{
        api_v1::record_bearer_audit,
        themes::{
            ThemeStoreRoot, file_editor::refresh_active_theme_runtime,
            file_editor_fs::ensure_writable,
        },
    },
    storage::{
        overrides::{ResetThemeOverridesInput, reset_theme_studio_overrides},
        theme::{
            PreviewLoadError, compute_canonical_file_map_digest, delete_non_active_folder_theme,
            load_preview_active_theme_with_diagnostics, resolve_editable_theme,
            sync_theme_metadata_after_disk_change,
        },
    },
    theme::validate_theme_files_detailed,
};

use super::{
    dispatch::{err_text, ok_json},
    tools_theme::{mcp_actor, require_theme_write},
};

pub(super) async fn validate_theme(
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

pub(super) async fn reload_theme(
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

pub(super) async fn delete_theme(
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
    match delete_non_active_folder_theme(&state.db, themes_root, slug.trim()).await {
        Ok(()) => {
            record_bearer_audit(&state.db, &authed, "MCP", "delete_theme", StatusCode::OK).await;
            ok_json(json!({ "deleted": true, "slug": slug.trim() }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

pub(super) async fn preview_theme_route(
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
    let preview_theme =
        match load_preview_active_theme_with_diagnostics(themes_root, slug.trim()).await {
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
        csp_policy: crate::routes::public::PublicCspPolicy::from_runtime(
            &state.runtime_config.portable,
            state.recovery.is_safe_mode(),
        ),
        preview_theme: Some(preview_theme),
        current_customer: None,
        cart_token_hash: None,
        cart_used: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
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
            state.clone(),
            (Some(Extension(root)), None, None, None),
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

pub(super) async fn reset_theme_studio_overrides_tool(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let authed = match require_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return err_text(e.1.to_string()),
    };
    let _lease = match state.coordinator.admit_mutation() {
        Ok(l) => l,
        Err(e) => return err_text(crate::error::ApiError::from(e).1.to_string()),
    };
    if state.recovery.is_safe_mode() {
        return err_text("Safe Mode is enabled; Studio overrides cannot be reset.".into());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let confirm = args
        .get("confirm")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let target_keys = match args.get("target_keys") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(s) = item.as_str() else {
                    return err_text("`target_keys` must be an array of strings.".into());
                };
                out.push(s.to_owned());
            }
            out
        }
        Some(_) => return err_text("`target_keys` must be an array of strings.".into()),
    };
    let resolved = match resolve_editable_theme(&state.db, themes_root, slug.trim(), false).await {
        Ok(r) => r,
        Err(e) => return err_text(e.1.to_string()),
    };
    let input = ResetThemeOverridesInput {
        confirm,
        target_keys,
    };
    let out = match reset_theme_studio_overrides(&state.db, &resolved.theme_id, &input).await {
        Ok(res) => res,
        Err(e) => return err_text(e.1.to_string()),
    };
    refresh_active_theme_runtime(state, resolved.is_active).await;
    record_bearer_audit(
        &state.db,
        &authed,
        "MCP",
        "reset_theme_studio_overrides",
        StatusCode::OK,
    )
    .await;
    ok_json(json!(out))
}
