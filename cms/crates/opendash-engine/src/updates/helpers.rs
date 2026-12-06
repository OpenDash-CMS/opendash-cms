//! Shared helpers for Official Update Center (`UpdatesV1`): disk folder canonical
//! digest scanning, permission diffs, staging paths, runtime cache invalidation,
//! and `activity_logs` emission.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use opendash_core::{
    backup::validate_safe_relative_key,
    package_storage::id_key,
    plugin::PluginManifest,
    updates::{OfficialPackageKind, OfficialPackageReleaseV1, UpdatesStateV1},
};
use sha2::{Digest, Sha256};

pub use super::dto::*;
use crate::{
    auth::SessionContext,
    paths::SitePaths,
    plugin::package::{
        MAX_PLUGIN_DIR_DEPTH, MAX_PLUGIN_FILES, MAX_UNCOMPRESSED_TOTAL_BYTES,
        plugin_entry_max_bytes,
    },
    state::AppState,
    storage::{
        activity_logs::{NewActivityLog, insert_activity_log},
        package_installations::InstalledPackage,
        theme::compute_canonical_file_map_digest,
    },
};

pub fn rollback_root_dir(paths: &SitePaths, kind: OfficialPackageKind) -> PathBuf {
    paths
        .runtime_dir()
        .join("update-rollbacks")
        .join(kind.as_str())
}

pub fn package_rollback_dir(
    paths: &SitePaths,
    kind: OfficialPackageKind,
    package_id: &str,
) -> PathBuf {
    rollback_root_dir(paths, kind).join(id_key(package_id))
}

pub fn read_rollback_snapshot(
    paths: &SitePaths,
    kind: OfficialPackageKind,
    package_id: &str,
) -> Option<RollbackSnapshotV1> {
    let dir = package_rollback_dir(paths, kind, package_id);
    if !dir.is_dir() || crate::secrets::ensure_no_reparse_or_symlink(&dir).is_err() {
        return None;
    }
    let snap_path = dir.join("snapshot.json");
    if !snap_path.is_file() {
        return None;
    }
    crate::package_fs::read_json::<RollbackSnapshotV1>(&snap_path)
        .ok()
        .filter(|s| s.schema_version == 1 && s.kind == kind && s.package_id == package_id)
}

pub fn cleanup_stale_rollback_temp_dirs(paths: &SitePaths) {
    for kind in [OfficialPackageKind::Theme, OfficialPackageKind::Plugin] {
        let root = rollback_root_dir(paths, kind);
        if !root.is_dir() || crate::secrets::ensure_no_reparse_or_symlink(&root).is_err() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if name.starts_with(".staging-") || name.starts_with(".prev-") {
                let p = entry.path();
                if crate::secrets::ensure_no_reparse_or_symlink(&p).is_ok() {
                    let _ = crate::package_fs::remove_dir_all(&p);
                }
            }
        }
    }
}

pub fn is_dev_overlay_active(kind: OfficialPackageKind, package_id: &str) -> bool {
    crate::dev_mode::DevOverlayConfig::global().is_some_and(|dev| match kind {
        OfficialPackageKind::Theme => dev.dev_theme_id() == Some(package_id),
        OfficialPackageKind::Plugin => dev.has_dev_plugin(package_id),
    })
}

pub fn read_disk_plugin_files_raw(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    crate::secrets::ensure_no_reparse_or_symlink(dir).map_err(|e| e.1.into_owned())?;
    let meta = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("Invalid plugin directory.".to_owned());
    }
    let mut files = BTreeMap::new();
    let mut seen_lower = BTreeSet::new();
    let mut total = 0usize;
    walk_plugin_raw(dir, "", 0, &mut total, &mut seen_lower, &mut files)?;
    Ok(files)
}

fn walk_plugin_raw(
    dir: &Path,
    prefix: &str,
    depth: usize,
    total: &mut usize,
    seen_lower: &mut BTreeSet<String>,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let fname = entry.file_name();
        let Some(name) = fname.to_str() else {
            return Err("Non-UTF-8 plugin path.".into());
        };
        let rel = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        let path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path).map_err(|e| e.1.into_owned())?;
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            return Err(format!("Plugin symlink forbidden: {rel}"));
        }
        if meta.file_type().is_file()
            && matches!(
                name.to_ascii_lowercase().as_str(),
                ".ds_store" | "thumbs.db" | "desktop.ini"
            )
        {
            continue;
        }
        if name.starts_with('.') {
            return Err(format!("Hidden plugin file forbidden: {rel}"));
        }
        if meta.file_type().is_dir() {
            if depth >= MAX_PLUGIN_DIR_DEPTH {
                return Err(format!("Plugin directory too deep: {rel}"));
            }
            if !seen_lower.insert(rel.to_ascii_lowercase()) {
                return Err(format!("Case-colliding plugin path: {rel}"));
            }
            walk_plugin_raw(&path, &rel, depth + 1, total, seen_lower, files)?;
        } else if meta.file_type().is_file() {
            validate_safe_relative_key(&rel).map_err(str::to_owned)?;
            if files.len() >= MAX_PLUGIN_FILES || !seen_lower.insert(rel.to_ascii_lowercase()) {
                return Err("Plugin exceeds file limits or has duplicate path.".into());
            }
            let cap = plugin_entry_max_bytes(&rel).unwrap_or(MAX_UNCOMPRESSED_TOTAL_BYTES);
            if meta.len() > cap as u64 {
                return Err(format!("Plugin file exceeds size cap: {rel}"));
            }
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            *total = total.saturating_add(bytes.len());
            if *total > MAX_UNCOMPRESSED_TOTAL_BYTES {
                return Err("Plugin exceeds uncompressed size cap.".into());
            }
            files.insert(rel, bytes);
        }
    }
    Ok(())
}

pub fn read_disk_package_files(
    kind: OfficialPackageKind,
    dir: &Path,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    match kind {
        OfficialPackageKind::Theme => crate::theme::load_theme_files_from_dir(dir),
        OfficialPackageKind::Plugin => read_disk_plugin_files_raw(dir),
    }
}

pub fn diff_modified_files(
    expected_digests: &BTreeMap<String, String>,
    disk_files: &BTreeMap<String, Vec<u8>>,
) -> Vec<String> {
    let mut changed = BTreeSet::new();
    for (rel, exp_hex) in expected_digests {
        match disk_files.get(rel) {
            Some(bytes) if &format!("{:x}", Sha256::digest(bytes)) == exp_hex => {}
            _ => {
                changed.insert(rel.clone());
            }
        }
    }
    for rel in disk_files.keys() {
        if !expected_digests.contains_key(rel) {
            changed.insert(rel.clone());
        }
    }
    changed.into_iter().collect()
}

pub(crate) fn compute_local_mod_state(
    installed: Option<&InstalledPackage>,
    version: Option<&str>,
    folder_dir: Option<&Path>,
    kind: OfficialPackageKind,
    pkg_key: &str,
    state: &UpdatesStateV1,
    release: Option<&OfficialPackageReleaseV1>,
) -> (bool, Vec<String>, Option<BTreeMap<String, Vec<u8>>>) {
    let Some(dir) = folder_dir.filter(|d| d.is_dir()) else {
        return (false, Vec::new(), None);
    };
    let Ok(disk_files) = read_disk_package_files(kind, dir) else {
        return (true, vec!["(unreadable package directory)".into()], None);
    };
    let (disk_digest, _) = compute_canonical_file_map_digest(&disk_files);

    let baseline_official = state.installed_official_digests.get(pkg_key).or_else(|| {
        let cur_ver = version?;
        let rel = release?;
        if rel.version == cur_ver {
            Some(&rel.content_digest)
        } else {
            rel.known_version_digests.get(cur_ver)
        }
    });

    if let Some(inst) = installed {
        let db_digests = serde_json::from_str::<BTreeMap<String, String>>(&inst.file_digests_json)
            .unwrap_or_default();
        if inst.content_digest.as_deref() != Some(disk_digest.as_str()) {
            let mut mods = diff_modified_files(&db_digests, &disk_files);
            if mods.is_empty() {
                mods.push("(files modified on disk)".into());
            }
            return (true, mods, Some(disk_files));
        }
        if let Some(official_hex) = baseline_official {
            if official_hex != &disk_digest {
                return (
                    true,
                    vec!["(modified relative to official release)".into()],
                    Some(disk_files),
                );
            }
            return (false, Vec::new(), Some(disk_files));
        }
        if inst.source_origin == "folder" {
            return (
                true,
                vec!["(unverified local folder files)".into()],
                Some(disk_files),
            );
        }
        (false, Vec::new(), Some(disk_files))
    } else if let Some(official_hex) = baseline_official {
        if official_hex == &disk_digest {
            (false, Vec::new(), Some(disk_files))
        } else {
            (
                true,
                vec!["(modified relative to official release)".into()],
                Some(disk_files),
            )
        }
    } else {
        (
            true,
            vec!["(untracked local folder modifications)".into()],
            Some(disk_files),
        )
    }
}

fn manifest_permission_tokens(manifest: &PluginManifest) -> BTreeSet<String> {
    let p = &manifest.permissions;
    let mut out = BTreeSet::new();
    for s in &p.sqlite {
        out.insert(format!("sqlite:{s}"));
    }
    for h in &p.http {
        out.insert(format!("http:{h}"));
    }
    for n in &p.network {
        out.insert(format!(
            "network:{}:{}:{:?}:{:?}",
            n.scheme, n.host, n.port, n.methods
        ));
    }
    for r in &p.content_read {
        out.insert(format!("content_read:{r}"));
    }
    if p.content_read_all_public {
        out.insert("content_read_all_public".into());
    }
    for w in &p.content_write {
        out.insert(format!("content_write:{w}"));
    }
    for g in &p.content_read_private {
        out.insert(format!(
            "content_read_private:{}:{:?}",
            g.content_type, g.field_keys
        ));
    }
    for g in &p.content_write_private {
        out.insert(format!(
            "content_write_private:{}:{:?}",
            g.content_type, g.field_keys
        ));
    }
    if p.taxonomy_read {
        out.insert("taxonomy_read".into());
    }
    if p.taxonomy_write {
        out.insert("taxonomy_write".into());
    }
    if p.media_read {
        out.insert("media_read".into());
    }
    if p.media_write {
        out.insert("media_write".into());
    }
    if p.site_options_read {
        out.insert("site_options_read".into());
    }
    if p.plugin_settings_read {
        out.insert("plugin_settings_read".into());
    }
    for s in &p.plugin_secrets_read {
        out.insert(format!("plugin_secrets_read:{s}"));
    }
    for d in &p.content_delete {
        out.insert(format!("content_delete:{d}"));
    }
    for t in &p.content_trash_read {
        out.insert(format!("content_trash_read:{t}"));
    }
    for r in &p.content_restore {
        out.insert(format!("content_restore:{r}"));
    }
    for pg in &p.content_purge {
        out.insert(format!("content_purge:{pg}"));
    }
    if p.mail_send {
        out.insert("mail_send".into());
    }
    if p.customer_read {
        out.insert("customer_read".into());
    }
    if p.customer_write {
        out.insert("customer_write".into());
    }
    if p.jobs_enqueue {
        out.insert("jobs_enqueue".into());
    }
    for h in &p.custom_hooks_emit {
        out.insert(format!("custom_hooks_emit:{h}"));
    }
    if !p.render_trusted_html {
        out.insert("render_trusted_html:false".into());
    }
    out
}

pub fn compute_plugin_permission_diff(
    before_manifest_json: Option<&str>,
    after_manifest: &PluginManifest,
    after_public_assets: &[String],
) -> PermissionDiffDto {
    let Some(raw) = before_manifest_json else {
        return PermissionDiffDto::default();
    };
    let Ok((before_manifest, before_assets)) = PluginManifest::from_json_with_package_assets(raw)
    else {
        return PermissionDiffDto::default();
    };
    let before_perms = manifest_permission_tokens(&before_manifest);
    let after_perms = manifest_permission_tokens(after_manifest);
    let added = after_perms.difference(&before_perms).cloned().collect();
    let removed = before_perms.difference(&after_perms).cloned().collect();
    let before_asset_set: BTreeSet<&str> = before_assets.iter().map(String::as_str).collect();
    let mut new_public_assets: Vec<String> = after_public_assets
        .iter()
        .filter(|p| !before_asset_set.contains(p.as_str()))
        .cloned()
        .collect();
    new_public_assets.sort();
    new_public_assets.dedup();
    PermissionDiffDto {
        added,
        removed,
        new_public_assets,
    }
}

pub fn resolve_package_folder_root(paths: &SitePaths, kind: OfficialPackageKind) -> PathBuf {
    match kind {
        OfficialPackageKind::Theme => paths.themes_dir(),
        OfficialPackageKind::Plugin => paths.plugins_dir(),
    }
}

pub async fn refresh_runtime_after_package_change(
    state: &AppState,
    kind: OfficialPackageKind,
    package_id: &str,
    was_active_or_enabled: bool,
) {
    crate::page::BlockTemplateCache::global().clear();
    crate::template_sec::ThemeCompositionCache::global().clear();
    state.render_cache.clear();
    crate::cache::SiteCacheEpoch::global().bump();
    if let Ok(catalog) = crate::storage::content::load_content_type_catalog(&state.db).await {
        *state.content_registry.write().await = catalog;
    }
    let _ = state
        .catalog_registry
        .reload_site_with_active_packages(&state.db, state.coordinator.paths())
        .await;
    match kind {
        OfficialPackageKind::Theme => {
            crate::storage::theme::live_cache::invalidate_live_theme_cache(
                Some(&state.coordinator.paths().themes_dir()),
                None,
            );
            state.plugin_manager.invalidate_active_theme_cache().await;
        }
        OfficialPackageKind::Plugin => {
            state.plugin_manager.invalidate_cache().await;
            if was_active_or_enabled {
                crate::storage::plugin_projections::maybe_spawn_projection_recompute(
                    &state.db,
                    &state.plugin_manager,
                    &state.hooks,
                    &state.coordinator,
                    package_id,
                )
                .await;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn write_updates_activity_log(
    state: &AppState,
    actor: Option<&SessionContext>,
    ip_address: Option<String>,
    action: &str,
    target_type: &str,
    target_id: Option<&str>,
    target_title: Option<&str>,
    outcome: &str,
    http_status: i64,
    meta_json: Option<String>,
) {
    let (actor_type, actor_user_id, actor_label, channel) = match actor {
        Some(sess) => (
            "user".to_owned(),
            Some(sess.user.id),
            sess.user.username.clone(),
            "admin_ui".to_owned(),
        ),
        None => (
            "system".to_owned(),
            None,
            "scheduler".to_owned(),
            "system".to_owned(),
        ),
    };
    let _ = insert_activity_log(
        &state.db,
        &NewActivityLog {
            actor_type,
            actor_user_id,
            actor_label,
            token_id: None,
            token_prefix: None,
            channel,
            category: "system".to_owned(),
            action: action.to_owned(),
            target_type: Some(target_type.to_owned()),
            target_id: target_id.map(ToOwned::to_owned),
            target_title: target_title.map(ToOwned::to_owned),
            locale: None,
            outcome: outcome.to_owned(),
            http_status,
            ip_address,
            meta_json,
        },
    )
    .await;
}
