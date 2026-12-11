//! Status and zero-I/O summary builders for Official OpenDash Update Center (`UpdatesV1`).

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use opendash_core::{
    package_storage::valid_package_slug,
    updates::{
        OfficialPackageKind, OfficialPackageReleaseV1, cms_satisfies_min_version_strict,
        format_policy_package_key, is_auto_update_eligible, requires_major_upgrade_confirm,
        upgrade_commands_for_version,
    },
};

use super::{
    CachedFeedSnapshot, detect_deployment_channel,
    dto::{
        CoreNoticeDto, PackageUpdateItemDto, PermissionDiffDto, UpdatesActionError,
        UpdatesStateView, UpdatesStatusResponse, UpdatesSummaryResponse,
    },
    helpers::{
        compute_local_mod_state, is_dev_overlay_active, read_rollback_snapshot,
        resolve_package_folder_root,
    },
};
use crate::{
    builtin_themes::is_builtin_theme_id,
    state::AppState,
    storage::{
        package_installations::InstalledPackage,
        plugin::scan_folder_plugins,
        storage_layout,
        theme::scan_folder_themes,
        updates::{load_updates_policy, load_updates_state},
    },
};

pub async fn build_updates_status(
    state: &AppState,
    feed_snapshot: Option<CachedFeedSnapshot>,
    degraded_error: Option<String>,
) -> Result<UpdatesStatusResponse, UpdatesActionError> {
    let policy = load_updates_policy(&state.db).await?;
    let stored_state = load_updates_state(&state.db).await?;
    let is_cal = storage_layout::is_calendar(&state.db).await?;
    let current_cms = env!("CARGO_PKG_VERSION").to_owned();
    let channel = detect_deployment_channel(&state.runtime_config);
    let auto_set: BTreeSet<&str> = policy
        .auto_update_packages
        .iter()
        .map(String::as_str)
        .collect();

    let (latest_core, core_avail, core_sec, core_rel_at, core_url, core_notes) =
        if let Some(ref snap) = feed_snapshot {
            let core = &snap.index.core;
            let avail = opendash_core::updates::SemverVersion::parse(&core.latest_version)
                .ok()
                .zip(opendash_core::updates::SemverVersion::parse(&current_cms).ok())
                .is_some_and(|(latest, cur)| latest > cur);
            (
                Some(core.latest_version.clone()),
                avail,
                core.security_advisory,
                core.released_at.clone(),
                Some(core.release_url.clone()),
                core.changelog_highlights.clone(),
            )
        } else {
            (None, false, false, None, None, Vec::new())
        };

    let cmd_version = latest_core.as_deref().unwrap_or(&current_cms);
    let upgrade_commands = upgrade_commands_for_version(cmd_version);

    let mut registered: BTreeMap<(OfficialPackageKind, String), InstalledPackage> = BTreeMap::new();
    let mut folder_only: BTreeMap<
        (OfficialPackageKind, String),
        (String, String, Option<String>, PathBuf),
    > = BTreeMap::new();
    let paths = state.coordinator.paths();
    let themes_root = paths.themes_dir();
    let plugins_root = paths.plugins_dir();

    if is_cal {
        for p in crate::storage::package_installations::list(&state.db, "theme").await? {
            registered.insert((OfficialPackageKind::Theme, p.package_id.clone()), p);
        }
        for p in crate::storage::package_installations::list(&state.db, "plugin").await? {
            registered.insert((OfficialPackageKind::Plugin, p.package_id.clone()), p);
        }
        for t in scan_folder_themes(&themes_root) {
            let key = (OfficialPackageKind::Theme, t.theme_id.clone());
            if !registered.contains_key(&key) && t.manifest.is_some() {
                let name = t
                    .manifest
                    .as_ref()
                    .map_or_else(|| t.theme_id.clone(), |m| m.name.clone());
                folder_only.insert(
                    key,
                    (
                        t.slug.clone(),
                        name,
                        Some(t.display_version),
                        themes_root.join(&t.slug),
                    ),
                );
            }
        }
        for p in scan_folder_plugins(&plugins_root) {
            if let Some(m) = p.manifest {
                let key = (OfficialPackageKind::Plugin, m.id.clone());
                if !registered.contains_key(&key) {
                    folder_only.insert(key, (p.slug, m.name, Some(m.version), p.dir));
                }
            }
        }
    }

    let mut feed_map: BTreeMap<(OfficialPackageKind, String), OfficialPackageReleaseV1> =
        BTreeMap::new();
    if let Some(ref snap) = feed_snapshot {
        for rel in &snap.index.packages {
            feed_map.insert((rel.kind, rel.package_id.clone()), rel.clone());
        }
    }

    let mut all_keys: BTreeSet<(OfficialPackageKind, String)> = BTreeSet::new();
    all_keys.extend(registered.keys().cloned());
    all_keys.extend(folder_only.keys().cloned());
    all_keys.extend(feed_map.keys().cloned());

    let mut items = Vec::with_capacity(all_keys.len());
    for (kind, package_id) in all_keys {
        let reg = registered.get(&(kind, package_id.clone()));
        let fold = folder_only.get(&(kind, package_id.clone()));
        let rel = feed_map.get(&(kind, package_id.clone()));
        if reg.is_none() && fold.is_none() && rel.is_none() {
            continue;
        }
        let managed_by_core =
            kind == OfficialPackageKind::Theme && is_builtin_theme_id(&package_id);
        let folder_slug = reg
            .and_then(|r| r.folder_slug.clone())
            .or_else(|| fold.map(|f| f.0.clone()))
            .or_else(|| {
                rel.map(|r| r.slug.clone())
                    .filter(|s| valid_package_slug(s))
            });
        let folder_path = folder_slug
            .as_deref()
            .map(|slug| resolve_package_folder_root(paths, kind).join(slug));
        let installed_version = reg
            .map(|r| r.display_version.clone())
            .or_else(|| fold.and_then(|f| f.2.clone()));
        let name = rel
            .map(|r| r.name.clone())
            .or_else(|| {
                reg.and_then(|r| {
                    serde_json::from_str::<serde_json::Value>(&r.manifest_json)
                        .ok()
                        .and_then(|v| v.get("name").and_then(|s| s.as_str()).map(str::to_owned))
                })
            })
            .or_else(|| fold.map(|f| f.1.clone()))
            .unwrap_or_else(|| package_id.clone());
        let source_origin = reg
            .map(|r| r.source_origin.clone())
            .or_else(|| fold.map(|_| "folder".to_owned()))
            .unwrap_or_else(|| "available".to_owned());
        let install_generation = reg.map_or(0, |r| r.install_generation);
        let latest_version = rel.map(|r| r.version.clone());
        let update_available = !managed_by_core
            && match (&installed_version, &latest_version) {
                (Some(cur), Some(lat)) => opendash_core::updates::SemverVersion::parse(lat)
                    .ok()
                    .zip(opendash_core::updates::SemverVersion::parse(cur).ok())
                    .is_some_and(|(l, c)| l > c),
                (None, Some(_)) => true,
                _ => false,
            };
        let compatible_with_cms = rel.is_none_or(|r| {
            cms_satisfies_min_version_strict(&current_cms, r.min_cms_version.as_deref())
                .unwrap_or(false)
        });
        let major_upgrade_required = match (&installed_version, &latest_version) {
            (Some(cur), Some(lat)) => requires_major_upgrade_confirm(cur, lat).unwrap_or(false),
            _ => false,
        };
        let pkg_key = format_policy_package_key(kind, &package_id);
        let auto_update_enabled = auto_set.contains(pkg_key.as_str());
        let (local_modified, modified_files, _) = if installed_version.is_some() && !managed_by_core
        {
            compute_local_mod_state(
                reg,
                installed_version.as_deref(),
                folder_path.as_deref(),
                kind,
                &pkg_key,
                &stored_state,
                rel,
            )
        } else {
            (false, Vec::new(), None)
        };
        let auto_update_eligible = !managed_by_core
            && compatible_with_cms
            && !local_modified
            && !is_dev_overlay_active(kind, &package_id)
            && match (&installed_version, &latest_version) {
                (Some(cur), Some(lat)) => is_auto_update_eligible(cur, lat).unwrap_or(false),
                _ => false,
            };

        let rb = read_rollback_snapshot(paths, kind, &package_id).filter(|s| {
            s.rollback_available && s.target_version == installed_version.as_deref().unwrap_or("")
        });
        let plugin_db_schema_changed = if kind == OfficialPackageKind::Plugin
            && let Some(ref snap) = rb
            && let Some(ref old_fp) = snap.plugin_db_schema_fingerprint
        {
            let live_db = paths.plugin_dbs_dir().join(format!("{package_id}.db"));
            crate::storage::updates::compute_plugin_db_schema_fingerprint(&live_db)
                .await
                .ok()
                .flatten()
                .is_some_and(|live_fp| &live_fp != old_fp)
        } else {
            false
        };

        items.push(PackageUpdateItemDto {
            kind,
            package_id: package_id.clone(),
            folder_slug,
            name,
            source_origin,
            install_generation,
            installed_version,
            latest_version,
            update_available,
            managed_by_core,
            dev_overlay_active: is_dev_overlay_active(kind, &package_id),
            compatible_with_cms,
            min_cms_version: rel.and_then(|r| r.min_cms_version.clone()),
            major_upgrade_required,
            auto_update_enabled,
            auto_update_eligible,
            local_modified,
            modified_files,
            permission_changes: PermissionDiffDto::default(),
            security_advisory: rel.is_some_and(|r| r.security_advisory),
            changelog_summary: rel.and_then(|r| r.changelog_summary.clone()),
            release_url: rel.and_then(|r| r.release_url.clone()),
            content_digest: rel.map(|r| r.content_digest.clone()),
            rollback_available: rb.is_some(),
            rollback_version: rb.and_then(|s| s.previous_version),
            plugin_db_schema_changed,
        });
    }

    Ok(UpdatesStatusResponse {
        policy,
        state: UpdatesStateView {
            last_verified_sequence: stored_state.last_verified_sequence,
            last_checked_at: stored_state.last_checked_at,
            last_auto_run_at: stored_state.last_auto_run_at,
            last_error: stored_state.last_error,
            last_verified_key_id: stored_state.last_verified_key_id,
            cached_at_age_secs: feed_snapshot.as_ref().map(|s| s.cached_at_age_secs),
            stale: feed_snapshot.as_ref().is_none_or(|s| s.stale),
            signature_verified: feed_snapshot.is_some(),
        },
        safe_mode: state.updates_service.is_safe_mode(),
        updates_disabled: state.updates_service.is_disabled(),
        dev_mode: crate::dev_mode::DevOverlayConfig::global().is_some(),
        degraded_error,
        core_notice: CoreNoticeDto {
            current_version: current_cms,
            latest_version: latest_core,
            update_available: core_avail,
            security_advisory: core_sec,
            released_at: core_rel_at,
            release_url: core_url,
            changelog_highlights: core_notes,
            deployment_channel: channel,
            upgrade_commands,
        },
        packages: items,
    })
}

pub async fn build_updates_summary(
    state: &AppState,
) -> Result<UpdatesSummaryResponse, UpdatesActionError> {
    let cached = state.updates_service.cached_snapshot().await;
    let status = build_updates_status(state, cached, None).await?;
    let package_updates_count = status
        .packages
        .iter()
        .filter(|p| p.installed_version.is_some() && p.update_available && !p.managed_by_core)
        .count();
    let rollback_available_count = status
        .packages
        .iter()
        .filter(|p| p.rollback_available)
        .count();
    Ok(UpdatesSummaryResponse {
        core_update_available: status.core_notice.update_available,
        core_latest_version: status.core_notice.latest_version,
        core_security_advisory: status.core_notice.security_advisory,
        package_updates_count,
        rollback_available_count,
        safe_mode: status.safe_mode,
        updates_disabled: status.updates_disabled,
    })
}
