//! Status and zero-I/O summary builders for Official OpenDash Update Center (`UpdatesV1`).

use opendash_core::updates::{
    OfficialPackageKind, OfficialPackageReleaseV1, cms_satisfies_min_version_strict,
    format_policy_package_key, is_auto_update_eligible, requires_major_upgrade_confirm,
    upgrade_commands_for_version,
};
use std::collections::{BTreeMap, BTreeSet};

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
    builtin_themes::is_builtin_theme_id, state::AppState, storage::updates::load_updates_state,
};

pub async fn build_updates_status(
    state: &AppState,
    feed_snapshot: Option<CachedFeedSnapshot>,
    degraded_error: Option<String>,
) -> Result<UpdatesStatusResponse, UpdatesActionError> {
    let _gate = crate::package_fs::gate().read().await;
    let mut tx = state.db.begin().await?;
    let inventory = super::inventory::read(state, &mut tx).await.ok();
    drop(tx);
    let inventory_warning = inventory.as_ref().is_some_and(|i| i.invalid);
    let inventory_status = if inventory.is_some() {
        "ready"
    } else {
        "unavailable"
    };
    let policy_guard = inventory.as_ref().map(|i| i.guard.clone());
    let policy = policy_guard
        .as_ref()
        .map(|g| g.policy.clone())
        .unwrap_or_default();
    let mut stored_state = load_updates_state(&state.db).await?;
    let protocol = state.updates_service.protocol;
    let health = crate::storage::updates::feed_health::read(&state.db, protocol).await?;
    stored_state.last_verified_sequence = health.anchor.as_ref().map_or(0, |a| a.sequence);
    stored_state.last_verified_key_id = health.anchor.as_ref().map(|a| a.key_id.clone());
    stored_state.last_checked_at = health.last_attempt_at;
    stored_state.last_error = health.last_error;
    let mut feed_snapshot = feed_snapshot;
    if let Some(ref mut s) = feed_snapshot {
        s.stale |= health.anchor.as_ref() != Some(&s.anchor)
            || state
                .updates_service
                .cached_snapshot()
                .await
                .is_none_or(|c| {
                    !std::sync::Arc::ptr_eq(&c.revision, &s.revision)
                        || c.anchor != s.anchor
                        || c.stale
                });
    }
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

    let paths = state.coordinator.paths();
    let feed_status = match &feed_snapshot {
        _ if state.updates_service.is_safe_mode() || state.updates_service.is_disabled() => {
            "unavailable"
        }
        None => "unavailable",
        Some(s) if s.stale || degraded_error.is_some() || stored_state.last_error.is_some() => {
            "stale"
        }
        _ => "fresh",
    };
    let mut feed_map: BTreeMap<(OfficialPackageKind, String), OfficialPackageReleaseV1> =
        BTreeMap::new();
    if let Some(ref snap) = feed_snapshot {
        for rel in &snap.index.packages {
            feed_map.insert((rel.kind, rel.package_id.clone()), rel.clone());
        }
    }

    let mut items = Vec::new();
    for (kind, p) in inventory.into_iter().flat_map(|i| i.packages) {
        let package_id = p.package_id.clone();
        let reg = Some(&p);
        let managed_by_core =
            kind == OfficialPackageKind::Theme && is_builtin_theme_id(&package_id);
        let rel = feed_map
            .get(&(kind, package_id.clone()))
            .filter(|_| !managed_by_core);
        let folder_slug = p.folder_slug.clone();
        let folder_path = folder_slug
            .as_deref()
            .map(|slug| resolve_package_folder_root(paths, kind).join(slug));
        let installed_version = Some(p.display_version.clone());
        let name = rel
            .map(|r| r.name.clone())
            .or_else(|| {
                reg.and_then(|r| {
                    serde_json::from_str::<serde_json::Value>(&r.manifest_json)
                        .ok()
                        .and_then(|v| v.get("name").and_then(|s| s.as_str()).map(str::to_owned))
                })
            })
            .unwrap_or_else(|| package_id.clone());
        let source_origin = p.source_origin.clone();
        let install_generation = p.install_generation;
        let latest_version = rel.map(|r| r.version.clone());
        let update_available =
            rel.is_some_and(|r| super::inventory::newer(&r.version, &p.display_version));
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

        let rb = read_rollback_snapshot(paths, kind, &package_id)
            .filter(|s| !managed_by_core && super::inventory::matches_snapshot(s, &p));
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
            is_active: crate::storage::updates::is_package_active_or_enabled(
                &state.db,
                kind,
                &package_id,
            )
            .await?,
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
            security_advisory: update_available && rel.is_some_and(|r| r.security_advisory),
            changelog_summary: rel.and_then(|r| r.changelog_summary.clone()),
            release_url: rel.and_then(|r| r.release_url.clone()),
            content_digest: rel.map(|r| r.content_digest.clone()),
            rollback_available: rb.is_some(),
            rollback_version: rb.and_then(|s| s.previous_version),
            plugin_db_schema_changed,
        });
    }

    Ok(UpdatesStatusResponse {
        policy_guard,
        inventory_warning,
        inventory_status,
        feed_status,
        policy,
        state: UpdatesStateView {
            feed_protocol: protocol,
            last_success_at: health.last_success_at,
            prolonged_failure: prolonged(health.failure_since.as_deref(), jiff::Timestamp::now()),
            failure_since: health.failure_since,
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
        inventory_status: status.inventory_status,
        feed_status: status.feed_status,
        core_update_available: status.feed_status == "fresh" && status.core_notice.update_available,
        core_latest_version: status.core_notice.latest_version,
        core_security_advisory: status.feed_status == "fresh"
            && status.core_notice.update_available
            && status.core_notice.security_advisory,
        package_updates_count: if status.feed_status == "fresh" {
            package_updates_count
        } else {
            0
        },
        rollback_available_count,
        safe_mode: status.safe_mode,
        updates_disabled: status.updates_disabled,
    })
}

fn prolonged(since: Option<&str>, now: jiff::Timestamp) -> bool {
    since
        .and_then(|s| s.parse::<jiff::Timestamp>().ok())
        .is_some_and(|t| now.as_nanosecond() - t.as_nanosecond() >= 172800_000_000_000)
}
#[test]
fn updates_v2_alert_boundary() {
    let first = "2020-01-01T00:00:00Z";
    for (now, want) in [
        ("2020-01-02T23:59:59.999Z", false),
        ("2020-01-03T00:00:00Z", true),
    ] {
        assert_eq!(prolonged(Some(first), now.parse().unwrap()), want);
        assert!(!prolonged(None, now.parse().unwrap()));
    }
}
