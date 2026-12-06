//! Atomic multi-file batch updates, validation, and disk reload for folder plugins.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use super::*;
use crate::{
    auth::generate_random_token,
    error::{ApiError, ApiResult},
    package_fs::{remove_dir_all, rename},
    state::AppState,
    storage::theme::{EditorAuditActor, compute_canonical_file_map_digest},
};

pub async fn apply_plugin_files_batch(
    state: &AppState,
    plugins_root: &Path,
    id_or_slug: &str,
    ops: &[PluginBatchFileOp],
    actor: &EditorAuditActor,
) -> ApiResult<PluginBatchOutcome> {
    apply_plugin_files_batch_with_binary_limit(
        state,
        plugins_root,
        id_or_slug,
        ops,
        actor,
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES,
        false,
    )
    .await
}

pub async fn apply_plugin_files_batch_with_binary_limit(
    state: &AppState,
    plugins_root: &Path,
    id_or_slug: &str,
    ops: &[PluginBatchFileOp],
    actor: &EditorAuditActor,
    max_binary_bytes: usize,
    is_mcp: bool,
) -> ApiResult<PluginBatchOutcome> {
    if ops.is_empty() || ops.len() > MAX_PLUGIN_BATCH_FILES {
        return Err(ApiError::bad_request(
            "Batch must contain between 1 and 50 files.",
        ));
    }
    let resolved = resolve_editable_plugin(
        &state.db,
        plugins_root,
        id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (slug_ref, dir_ref) = ensure_plugin_writable(&resolved, state.recovery.is_safe_mode())?;
    let slug = slug_ref.to_owned();
    let dir = dir_ref.to_path_buf();
    let dir = dir.as_path();
    let mut seen = BTreeSet::new();
    let mut parsed_ops: Vec<(String, Option<Vec<u8>>)> = Vec::with_capacity(ops.len());
    let mut written_set = BTreeSet::new();
    let mut deleted_set = BTreeSet::new();
    let mut total_bytes: usize = 0;
    for op in ops {
        let rel = sanitize_plugin_rel_path(&op.path)?;
        if !seen.insert(rel.clone()) {
            return Err(ApiError::bad_request(format!(
                "Duplicate file path in batch: {rel}"
            )));
        }
        let is_delete = op.delete.unwrap_or(false);
        match (is_delete, &op.content, &op.content_base64) {
            (true, None, None) => {
                if matches!(rel.as_str(), "manifest.json" | "plugin.js" | "plugin.wasm") {
                    return Err(ApiError::conflict(format!(
                        "Cannot delete essential file '{rel}'."
                    )));
                }
                deleted_set.insert(rel.clone());
                parsed_ops.push((rel, None));
            }
            (false, Some(_), None) | (false, None, Some(_)) => {
                let body = PluginPutFileBody {
                    content: op.content.clone(),
                    content_base64: op.content_base64.clone(),
                };
                let bytes = body.decode_bytes(&rel, max_binary_bytes, is_mcp)?;
                total_bytes = total_bytes.saturating_add(bytes.len());
                if total_bytes > MAX_PLUGIN_BATCH_BYTES {
                    return Err(ApiError::bad_request("Batch payload exceeds 4 MiB limit."));
                }
                written_set.insert(rel.clone());
                parsed_ops.push((rel, Some(bytes)));
            }
            _ => {
                return Err(ApiError::bad_request(format!(
                    "Batch entry '{rel}' must specify exactly one of `content`, `content_base64`, or `delete: true`."
                )));
            }
        }
    }

    let (pre_digest, mut next_files) = {
        let _guard = crate::package_fs::gate().read().await;
        let mut total = 0usize;
        let mut map = BTreeMap::new();
        collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut map)?;
        (compute_canonical_file_map_digest(&map).0, map)
    };
    for (rel, bytes) in &parsed_ops {
        match bytes {
            Some(b) => {
                next_files.insert(rel.clone(), b.clone());
            }
            None => {
                next_files.remove(rel);
            }
        }
    }
    crate::storage::l10n_compile_sync::sync_po_mo_in_sim_map(
        &mut next_files,
        &written_set,
        &deleted_set,
        crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILES,
        Some(crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILE_BYTES),
        Some(crate::plugin::package::MAX_PLUGIN_FILES),
        Some(crate::plugin::package::MAX_UNCOMPRESSED_TOTAL_BYTES),
    )
    .map_err(|err| ApiError::unprocessable(err.message))?;
    let (content_digest, _) = compute_canonical_file_map_digest(&next_files);
    validate_plugin_file_map(
        state.plugin_manager.engine(),
        &resolved.plugin_id,
        &next_files,
    )?;

    let rand_id = &generate_random_token()[..16];
    let staging_dir = plugins_root.join(format!(".staging-{slug}-{rand_id}"));
    let backup_dir = plugins_root.join(format!(".bak-{slug}-{rand_id}"));
    fs::create_dir_all(&staging_dir).map_err(crate::package_fs::io_error)?;
    for (rel, bytes) in &next_files {
        let target = staging_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(crate::package_fs::io_error)?;
        }
        if let Err(err) = fs::write(&target, bytes) {
            let _ = remove_dir_all(&staging_dir);
            return Err(crate::package_fs::io_error(err));
        }
    }

    let guard = crate::package_fs::gate().write().await;
    let cur_digest = {
        let mut total = 0usize;
        let mut map = BTreeMap::new();
        if let Err(err) = collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut map) {
            let _ = remove_dir_all(&staging_dir);
            return Err(err);
        }
        compute_canonical_file_map_digest(&map).0
    };
    if cur_digest != pre_digest {
        let _ = remove_dir_all(&staging_dir);
        return Err(ApiError::precondition_failed(
            "The plugin folder was modified concurrently; please retry.",
        ));
    }
    if let Err(err) = rename(dir, &backup_dir) {
        let _ = remove_dir_all(&staging_dir);
        return Err(crate::package_fs::io_error(err));
    }
    if let Err(err) = rename(&staging_dir, dir) {
        let _ = rename(&backup_dir, dir);
        let _ = remove_dir_all(&staging_dir);
        return Err(crate::package_fs::io_error(err));
    }
    let _ = remove_dir_all(&backup_dir);
    if resolved.is_installed {
        sync_after_mutation_locked_or_drop(state, plugins_root, &slug, guard).await?;
    } else {
        drop(guard);
        refresh_plugin_runtime(state).await?;
    }
    log_plugin_editor_activity(
        &state.db,
        actor,
        "plugin_batch_save",
        &resolved.plugin_id,
        &slug,
        None,
    )
    .await?;
    Ok(PluginBatchOutcome {
        plugin_id: resolved.plugin_id,
        folder_slug: slug,
        applied_count: parsed_ops.len(),
        content_digest,
    })
}

pub async fn validate_plugin_on_disk(
    state: &AppState,
    plugins_root: &Path,
    id_or_slug: &str,
) -> ApiResult<ValidatePluginOutcome> {
    let resolved = resolve_editable_plugin(
        &state.db,
        plugins_root,
        id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let slug = resolved
        .folder_slug
        .clone()
        .ok_or_else(|| ApiError::conflict("Plugin has no folder on disk to validate."))?;
    let dir = resolved
        .plugin_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Plugin has no folder on disk to validate."))?;
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        let mut total = 0usize;
        let mut map = BTreeMap::new();
        collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut map)?;
        map
    };
    let pkg = validate_plugin_file_map(state.plugin_manager.engine(), &resolved.plugin_id, &files)?;
    Ok(ValidatePluginOutcome {
        plugin_id: resolved.plugin_id,
        folder_slug: slug,
        valid: true,
        version: pkg.manifest.version,
    })
}

pub async fn reload_plugin_from_disk(
    state: &AppState,
    plugins_root: &Path,
    id_or_slug: &str,
    actor: &EditorAuditActor,
) -> ApiResult<ReloadPluginOutcome> {
    let resolved = resolve_editable_plugin(
        &state.db,
        plugins_root,
        id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (slug, dir) = ensure_plugin_writable(&resolved, state.recovery.is_safe_mode())?;
    let slug_owned = slug.to_owned();
    let mut files = {
        let _guard = crate::package_fs::gate().read().await;
        let mut total = 0usize;
        let mut map = BTreeMap::new();
        collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut map)?;
        map
    };
    let l10n_plan = crate::storage::l10n_compile_sync::sync_po_mo_in_reload_map(
        &mut files,
        crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILES,
        Some(crate::plugin::package_l10n::MAX_PLUGIN_L10N_FILE_BYTES),
        Some(crate::plugin::package::MAX_PLUGIN_FILES),
        Some(crate::plugin::package::MAX_UNCOMPRESSED_TOTAL_BYTES),
    )
    .map_err(|err| ApiError::unprocessable(err.message))?;
    let pkg = validate_plugin_file_map(state.plugin_manager.engine(), &resolved.plugin_id, &files)?;
    let (content_digest, _) = compute_canonical_file_map_digest(&files);
    let guard = crate::package_fs::gate().write().await;
    crate::storage::l10n_compile_sync::apply_l10n_plan_on_disk(dir, &l10n_plan)?;
    sync_after_mutation_locked_or_drop(state, plugins_root, &slug_owned, guard).await?;
    log_plugin_editor_activity(
        &state.db,
        actor,
        "plugin_reload",
        &resolved.plugin_id,
        &slug_owned,
        None,
    )
    .await?;
    Ok(ReloadPluginOutcome {
        reloaded: true,
        plugin_id: resolved.plugin_id,
        folder_slug: slug_owned,
        version: pkg.manifest.version,
        enabled: resolved.enabled,
        content_digest,
    })
}
