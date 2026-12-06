//! Write, scaffold, and single-file read/delete operations for folder plugins.

use std::{collections::BTreeMap, fs, path::Path};

use axum::http::{HeaderMap, StatusCode};
use sqlx::SqlitePool;

use super::*;
use crate::{
    error::{ApiError, ApiResult},
    package_fs::{read_bounded_owned_file, remove_dir_all, sha256_hex, write_file_atomic},
    routes::themes::file_editor_fs::check_preconditions,
    state::AppState,
    storage::theme::EditorAuditActor,
};
use opendash_core::{
    id::validate_package_id, package_storage::valid_package_slug, plugin::CURRENT_HOST_VERSION,
};

pub(super) async fn log_plugin_editor_activity(
    db: &SqlitePool,
    actor: &EditorAuditActor,
    action: &str,
    plugin_id: &str,
    slug: &str,
    file_path: Option<&str>,
) -> ApiResult<()> {
    let actor_type = if actor.token_id.is_some() {
        "agent"
    } else if actor.user_id.is_some() {
        "user"
    } else {
        "system"
    };
    let channel = if matches!(
        actor.channel.as_str(),
        "admin_ui" | "api_v1" | "mcp" | "system"
    ) {
        actor.channel.clone()
    } else {
        "system".to_owned()
    };
    crate::storage::activity_logs::insert_activity_log(
        db,
        &crate::storage::activity_logs::NewActivityLog {
            actor_type: actor_type.to_owned(),
            actor_user_id: actor.user_id,
            actor_label: actor.actor_label.clone(),
            token_id: actor.token_id.clone(),
            token_prefix: actor.token_prefix.clone(),
            channel,
            category: "plugins".to_owned(),
            action: action.to_owned(),
            target_type: Some("plugin".to_owned()),
            target_id: Some(plugin_id.to_owned()),
            target_title: file_path
                .map(str::to_owned)
                .or_else(|| Some(plugin_id.to_owned())),
            locale: None,
            outcome: "ok".to_owned(),
            http_status: 200,
            ip_address: None,
            meta_json: Some(
                serde_json::json!({ "folder_slug": slug, "file_path": file_path }).to_string(),
            ),
        },
    )
    .await
}

pub(super) async fn sync_after_mutation_locked_or_drop(
    state: &AppState,
    plugins_root: &Path,
    slug: &str,
    write_guard: tokio::sync::RwLockWriteGuard<'_, ()>,
) -> ApiResult<()> {
    if crate::storage::storage_layout::is_calendar(&state.db).await? {
        crate::storage::plugin::sync_folder_plugin_calendar_unlocked(&state.db, plugins_root, slug)
            .await?;
        drop(write_guard);
    } else {
        drop(write_guard);
        crate::storage::plugin::activate_folder_plugin(&state.db, plugins_root, slug, false)
            .await
            .map_err(ApiError::unprocessable)?;
    }
    refresh_plugin_runtime(state).await
}

pub async fn create_folder_plugin(
    state: &AppState,
    plugins_root: &Path,
    slug_raw: &str,
    name: Option<&str>,
    description: Option<&str>,
    template: Option<&str>,
    actor: &EditorAuditActor,
) -> ApiResult<CreatedPluginOutcome> {
    if state.recovery.is_safe_mode() {
        return Err(ApiError(
            StatusCode::LOCKED,
            "Safe Mode is enabled; plugins cannot be created.".into(),
        ));
    }
    let slug = slug_raw.trim();
    validate_package_id(slug).map_err(ApiError::bad_request)?;
    if !valid_package_slug(slug) {
        return Err(ApiError::bad_request("Invalid plugin folder slug."));
    }
    let collision_db: Option<String> = sqlx::query_scalar(
        "SELECT id FROM plugins WHERE id = ?
         UNION ALL
         SELECT package_id FROM installed_packages WHERE kind = 'plugin' AND availability != 'removed' AND (package_id = ? OR lower(folder_slug) = lower(?))
         LIMIT 1",
    )
    .bind(slug)
    .bind(slug)
    .bind(slug)
    .fetch_optional(&state.db)
    .await?;
    let plugin_dir = plugins_root.join(slug);
    if collision_db.is_some() || plugin_dir.exists() {
        return Err(ApiError::conflict("Plugin ID or folder already exists."));
    }

    let display_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(slug);
    let desc = description.map(str::trim).unwrap_or("");
    let with_route_db = matches!(template, Some("routes-db" | "commerce" | "shop"));
    let manifest_val = if with_route_db {
        serde_json::json!({
            "id": slug,
            "version": "0.1.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": CURRENT_HOST_VERSION,
            "name": display_name,
            "description": desc,
            "entrypoint": "plugin.js",
            "permissions": { "sqlite": ["read", "write"] },
            "routes": [{ "id": "status", "method": "GET", "path": "/status", "access": "public", "mount": "scoped" }]
        })
    } else {
        serde_json::json!({
            "id": slug,
            "version": "0.1.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": CURRENT_HOST_VERSION,
            "name": display_name,
            "description": desc,
            "entrypoint": "plugin.js",
            "permissions": {}
        })
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_val)?;
    let slug_js = serde_json::to_string(slug)?;
    let js_src = if with_route_db {
        format!(
            "od.on(\"plugin/manual_run\", (env) => ({{ ok: true, plugin: {slug_js}, input: env.payload }}));\n\
             od.addRoute(\"status\", () => ({{ status: 200, json: {{ ok: true, plugin: {slug_js} }} }}));\n"
        )
    } else {
        format!(
            "od.on(\"plugin/manual_run\", (env) => ({{ ok: true, plugin: {slug_js}, input: env.payload }}));\n"
        )
    };
    let mut files = BTreeMap::new();
    files.insert("manifest.json".to_owned(), manifest_bytes.clone());
    files.insert("plugin.js".to_owned(), js_src.as_bytes().to_vec());
    validate_plugin_file_map(state.plugin_manager.engine(), slug, &files)?;

    let listed = {
        let guard = crate::package_fs::gate().write().await;
        if plugin_dir.exists() {
            return Err(ApiError::conflict("Plugin folder already exists."));
        }
        fs::create_dir_all(&plugin_dir).map_err(crate::package_fs::io_error)?;
        if let Err(err) = (|| -> ApiResult<()> {
            write_file_atomic(&plugin_dir.join("manifest.json"), &manifest_bytes)?;
            write_file_atomic(&plugin_dir.join("plugin.js"), js_src.as_bytes())?;
            Ok(())
        })() {
            let _ = remove_dir_all(&plugin_dir);
            return Err(err);
        }
        if let Err(err) = sync_after_mutation_locked_or_drop(state, plugins_root, slug, guard).await
        {
            let _ = remove_dir_all(&plugin_dir);
            return Err(err);
        }
        let _rguard = crate::package_fs::gate().read().await;
        list_plugin_dir_files(&plugin_dir)?
    };
    log_plugin_editor_activity(&state.db, actor, "plugin_create", slug, slug, None).await?;
    Ok(CreatedPluginOutcome {
        plugin_id: slug.to_owned(),
        folder_slug: slug.to_owned(),
        version: "0.1.0".to_owned(),
        files: listed,
    })
}

pub async fn read_plugin_file_payload(
    resolved: &ResolvedEditablePlugin,
    rel_path: &str,
    force_base64: bool,
    max_binary_bytes: usize,
    is_mcp: bool,
) -> ApiResult<ReadPluginFilePayload> {
    let dir = resolved
        .plugin_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Plugin does not support direct file reads."))?;
    if rel_path == "plugin.wasm" || crate::storage::l10n_compile_sync::is_mo_rel(rel_path).is_some()
    {
        return Err(ApiError::bad_request(
            "Binary entrypoints (plugin.wasm) and compiled .mo files cannot be read directly.",
        ));
    }
    if force_base64 && !rel_path.starts_with("assets/") {
        return Err(ApiError::bad_request(
            "Base64 encoding is only supported for files under assets/.",
        ));
    }
    let (kind, editable, binary) = classify_plugin_file(rel_path);
    let read_cap = if binary {
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES.min(max_binary_bytes)
    } else if crate::plugin::package_asset_sec::is_text_plugin_asset(rel_path) {
        crate::plugin::package_asset_sec::MAX_PLUGIN_TEXT_ASSET_BYTES
    } else {
        MAX_PLUGIN_EDIT_TEXT_BYTES
    };
    let _guard = crate::package_fs::gate().read().await;
    let target = dir.join(rel_path);
    if !target.is_file() {
        return Err(ApiError::not_found("Plugin file not found."));
    }
    let bytes = read_bounded_owned_file(dir, &target, read_cap).ok_or_else(|| {
        if is_mcp && binary {
            ApiError::bad_request(
                "Binary plugin asset exceeds the 2.5 MiB MCP limit; read via GET /api/v1/plugins/{slug}/files/{path}.",
            )
        } else {
            ApiError::bad_request("Failed to read bounded plugin file.")
        }
    })?;
    let etag = format!("\"{}\"", sha256_hex(&bytes));
    let use_base64 = binary || force_base64;
    let json = if use_base64 {
        serde_json::json!({
            "path": rel_path,
            "encoding": "base64",
            "content_base64": crate::storage::plugin_db::encode_base64(&bytes),
            "size": bytes.len(),
            "etag": etag,
            "kind": kind,
            "editable": editable && resolved.writable,
            "binary": binary,
        })
    } else {
        let content = String::from_utf8(bytes.clone())
            .map_err(|_| ApiError::bad_request("Plugin file is not valid UTF-8."))?;
        serde_json::json!({
            "path": rel_path,
            "content": content,
            "size": bytes.len(),
            "etag": etag,
            "kind": kind,
            "editable": editable && resolved.writable,
        })
    };
    Ok(ReadPluginFilePayload { etag, json })
}

pub async fn write_plugin_file_bytes(
    state: &AppState,
    plugins_root: &Path,
    id_or_slug: &str,
    rel_path: &str,
    bytes: &[u8],
    headers: Option<&HeaderMap>,
    actor: &EditorAuditActor,
) -> ApiResult<WritePluginFileOutcome> {
    if crate::storage::l10n_compile_sync::is_mo_rel(rel_path).is_some() {
        return Err(ApiError::bad_request(
            "Compiled .mo files are auto-generated from languages/<stem>.po; write the .po file instead.",
        ));
    }
    let (_, editable, binary) = classify_plugin_file(rel_path);
    if !editable {
        return Err(ApiError::bad_request(
            "This file path cannot be modified via the plugin editor.",
        ));
    }
    if rel_path.starts_with("assets/") {
        crate::plugin::package_asset_sec::validate_plugin_asset_entry(rel_path, bytes)
            .map_err(ApiError::bad_request)?;
    } else {
        if binary {
            return Err(ApiError::bad_request(
                "This binary file path cannot be modified via the plugin editor.",
            ));
        }
        if bytes.len() > MAX_PLUGIN_EDIT_TEXT_BYTES {
            return Err(ApiError::bad_request(
                "Plugin file exceeds 512 KiB text limit.",
            ));
        }
    }
    let resolved = resolve_editable_plugin(
        &state.db,
        plugins_root,
        id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (slug, dir) = ensure_plugin_writable(&resolved, state.recovery.is_safe_mode())?;
    let target = dir.join(rel_path);
    let mut files = {
        let _guard = crate::package_fs::gate().read().await;
        if let Some(hdrs) = headers {
            let _ = check_preconditions(hdrs, &target)?;
        }
        let mut total = 0usize;
        let mut map = BTreeMap::new();
        collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut map)?;
        map
    };
    files.insert(rel_path.to_owned(), bytes.to_vec());
    let mut written = std::collections::BTreeSet::new();
    written.insert(rel_path.to_owned());
    let l10n_plan = crate::storage::l10n_compile_sync::sync_po_mo_in_sim_map(
        &mut files,
        &written,
        &std::collections::BTreeSet::new(),
        crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILES,
        Some(crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILE_BYTES),
        Some(crate::plugin::package::MAX_PLUGIN_FILES),
        Some(crate::plugin::package::MAX_UNCOMPRESSED_TOTAL_BYTES),
    )
    .map_err(|err| ApiError::unprocessable(err.message))?;
    let pkg = validate_plugin_file_map(state.plugin_manager.engine(), &resolved.plugin_id, &files)?;

    let created;
    {
        let guard = crate::package_fs::gate().write().await;
        created = if let Some(hdrs) = headers {
            check_preconditions(hdrs, &target)?.is_none()
        } else {
            !target.exists()
        };
        crate::storage::l10n_compile_sync::write_primary_and_l10n_sidecars(
            dir,
            rel_path,
            bytes,
            &l10n_plan,
        )?;
        if resolved.is_installed {
            sync_after_mutation_locked_or_drop(state, plugins_root, slug, guard).await?;
        }
    }
    if !resolved.is_installed {
        refresh_plugin_runtime(state).await?;
    }
    let action = if created {
        "plugin_file_create"
    } else {
        "plugin_file_save"
    };
    log_plugin_editor_activity(
        &state.db,
        actor,
        action,
        &resolved.plugin_id,
        slug,
        Some(rel_path),
    )
    .await?;
    Ok(WritePluginFileOutcome {
        path: rel_path.to_owned(),
        etag: format!("\"{}\"", sha256_hex(bytes)),
        created,
        synced: resolved.is_installed,
        version: pkg.manifest.version,
    })
}

pub async fn delete_plugin_text_file(
    state: &AppState,
    plugins_root: &Path,
    id_or_slug: &str,
    rel_path: &str,
    headers: Option<&HeaderMap>,
    actor: &EditorAuditActor,
) -> ApiResult<DeletePluginFileOutcome> {
    if matches!(rel_path, "manifest.json" | "plugin.js" | "plugin.wasm") {
        return Err(ApiError::conflict(format!(
            "Cannot delete essential file '{rel_path}'."
        )));
    }
    let resolved = resolve_editable_plugin(
        &state.db,
        plugins_root,
        id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (slug, dir) = ensure_plugin_writable(&resolved, state.recovery.is_safe_mode())?;
    let target = dir.join(rel_path);
    let mut files = {
        let _guard = crate::package_fs::gate().read().await;
        if !target.exists() {
            return Err(ApiError::not_found("Plugin file not found."));
        }
        if let Some(hdrs) = headers {
            let _ = check_preconditions(hdrs, &target)?;
        }
        let mut total = 0usize;
        let mut map = BTreeMap::new();
        collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut map)?;
        map
    };
    files.remove(rel_path);
    let mut deleted = std::collections::BTreeSet::new();
    deleted.insert(rel_path.to_owned());
    let l10n_plan = crate::storage::l10n_compile_sync::sync_po_mo_in_sim_map(
        &mut files,
        &std::collections::BTreeSet::new(),
        &deleted,
        crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILES,
        Some(crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILE_BYTES),
        Some(crate::plugin::package::MAX_PLUGIN_FILES),
        Some(crate::plugin::package::MAX_UNCOMPRESSED_TOTAL_BYTES),
    )
    .map_err(|err| ApiError::unprocessable(err.message))?;
    validate_plugin_file_map(state.plugin_manager.engine(), &resolved.plugin_id, &files)?;

    {
        let guard = crate::package_fs::gate().write().await;
        if let Some(hdrs) = headers {
            let _ = check_preconditions(hdrs, &target)?;
        }
        crate::storage::l10n_compile_sync::remove_primary_and_l10n_sidecars(
            dir,
            rel_path,
            &l10n_plan,
        )?;
        if rel_path.starts_with("blocks/")
            && let Some(parent) = target.parent()
            && fs::read_dir(parent).is_ok_and(|mut rd| rd.next().is_none())
        {
            let _ = fs::remove_dir(parent);
        }
        if resolved.is_installed {
            sync_after_mutation_locked_or_drop(state, plugins_root, slug, guard).await?;
        }
    }
    if !resolved.is_installed {
        refresh_plugin_runtime(state).await?;
    }
    log_plugin_editor_activity(
        &state.db,
        actor,
        "plugin_file_delete",
        &resolved.plugin_id,
        slug,
        Some(rel_path),
    )
    .await?;
    Ok(DeletePluginFileOutcome {
        deleted: true,
        path: rel_path.to_owned(),
        synced: resolved.is_installed,
    })
}
