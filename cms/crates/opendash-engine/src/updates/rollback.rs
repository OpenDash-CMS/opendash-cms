//! 1-Click package rollback from `<site_root>/runtime/update-rollbacks/`
//! while preserving `database/plugins/<id>.db` (`data_preserved: true`) and keeping
//! `plugin-pre-update.db` as an operator safety snapshot.

use std::{collections::BTreeMap, fs, path::Path, time::Duration};

use axum::http::StatusCode;
use opendash_core::{
    backup::validate_safe_relative_key,
    updates::{OfficialPackageKind, format_policy_package_key},
};
use sha2::{Digest, Sha256};

use super::{
    apply::check_shared_preconditions,
    helpers::{
        RollbackOfficialUpdateRequest, RollbackUpdateResponse, UpdatesActionError,
        diff_modified_files, package_rollback_dir, read_disk_package_files, read_rollback_snapshot,
        refresh_runtime_after_package_change, resolve_package_folder_root,
        write_updates_activity_log,
    },
};
use crate::{
    auth::SessionContext,
    state::AppState,
    storage::{
        package_installations::{
            PackageDraft, PublishPackageOptions, find as find_installed_pkg, plugin_draft,
            plugin_files, publish_checked_with_gate, remove_unregistered_rollback_with_gate,
            theme_draft,
        },
        theme::compute_canonical_file_map_digest,
        updates::{compute_plugin_db_schema_fingerprint, is_package_active_or_enabled},
    },
};

fn read_verified_rollback_files(
    files_dir: &Path,
    expected_digests: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, Vec<u8>>, UpdatesActionError> {
    if !files_dir.is_dir() || crate::secrets::ensure_no_reparse_or_symlink(files_dir).is_err() {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.rollback_unavailable",
            "Rollback snapshot files are missing or invalid.",
        ));
    }
    let mut restored = BTreeMap::new();
    for (rel, expected_hex) in expected_digests {
        if validate_safe_relative_key(rel).is_err() {
            return Err(UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.rollback_unavailable",
                "Rollback snapshot contains an unsafe relative path.",
            ));
        }
        let full = files_dir.join(rel);
        crate::secrets::ensure_no_reparse_or_symlink(&full).map_err(|_| {
            UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.rollback_unavailable",
                "Rollback snapshot contains a symlink.",
            )
        })?;
        let bytes = fs::read(&full).map_err(|_| {
            UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.rollback_unavailable",
                "Missing rollback snapshot file on disk.",
            )
        })?;
        let actual_hex = format!("{:x}", Sha256::digest(&bytes));
        if &actual_hex != expected_hex {
            return Err(UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.rollback_unavailable",
                "Rollback snapshot integrity verification failed.",
            ));
        }
        restored.insert(rel.clone(), bytes);
    }
    Ok(restored)
}

pub async fn rollback_official_update(
    state: &AppState,
    req: RollbackOfficialUpdateRequest,
    actor: &SessionContext,
    ip_address: Option<String>,
) -> Result<RollbackUpdateResponse, UpdatesActionError> {
    let _permit = state
        .updates_service
        .apply_semaphore()
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.in_progress",
                "Another official package update or rollback is already in progress.",
            )
        })?;

    check_shared_preconditions(state, req.kind, &req.package_id, true).await?;

    let installed = find_installed_pkg(&state.db, req.kind.as_str(), &req.package_id)
        .await?
        .filter(|p| p.availability != "removed")
        .ok_or_else(|| {
            UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.rollback_unavailable",
                "Package is not currently installed.",
            )
        })?;

    if installed.install_generation != req.expected_generation {
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Package installation state changed; reload updates before rolling back.",
        ));
    }

    let paths = state.coordinator.paths();
    let Some(mut snapshot) = read_rollback_snapshot(paths, req.kind, &req.package_id) else {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.rollback_unavailable",
            "No rollback snapshot is available for this package.",
        ));
    };

    if !snapshot.rollback_available
        || snapshot.target_version != installed.display_version
        || !matches!(
            snapshot.previous_source_origin.as_deref(),
            None | Some("zip" | "folder")
        )
    {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.rollback_unavailable",
            "The stored rollback snapshot is no longer valid for this version.",
        ));
    }

    let pkg_root = resolve_package_folder_root(paths, req.kind);
    let active_slug = installed
        .folder_slug
        .clone()
        .unwrap_or_else(|| snapshot.folder_slug.clone());
    let live_dir = pkg_root.join(&active_slug);
    let snap_disk_files = if live_dir.is_dir() {
        Some(read_disk_package_files(req.kind, &live_dir).map_err(|e| {
            UpdatesActionError::simple(StatusCode::CONFLICT, "updates.package_invalid", e)
        })?)
    } else {
        None
    };
    let snap_disk_digest = snap_disk_files
        .as_ref()
        .map(|f| compute_canonical_file_map_digest(f).0);
    if let Some(ref disk_files) = snap_disk_files
        && snap_disk_digest.as_deref() != installed.content_digest.as_deref()
        && !req.allow_overwrite_modified
    {
        let installed_digests =
            serde_json::from_str::<BTreeMap<String, String>>(&installed.file_digests_json)
                .unwrap_or_default();
        let mut mods = diff_modified_files(&installed_digests, disk_files);
        if mods.is_empty() {
            mods.push("(files modified on disk)".into());
        }
        let mut extras = serde_json::Map::new();
        extras.insert("modified_files".into(), serde_json::json!(mods));
        return Err(UpdatesActionError::with_extras(
            StatusCode::UNPROCESSABLE_ENTITY,
            "updates.local_modified_confirm",
            "Local modifications detected on the installed version; confirm overwrite to roll back.",
            extras,
        ));
    }

    let rb_dir = package_rollback_dir(paths, req.kind, &req.package_id);
    let files_dir = rb_dir.join("files");
    let expected_digests = snapshot.previous_file_digests.clone();
    let old_files = tokio::task::spawn_blocking(move || {
        read_verified_rollback_files(&files_dir, &expected_digests)
    })
    .await
    .map_err(|_| {
        UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.rollback_unavailable",
            "Rollback verification task failed.",
        )
    })??;

    // Preflight previous snapshot outside all mutation/fs gates.
    let kind_copy = req.kind;
    let slug_clone = snapshot.folder_slug.clone();
    let old_files_preflight = old_files.clone();
    let files_dir_preflight = rb_dir.join("files");
    let origin_for_registered = if snapshot.was_registered {
        snapshot
            .previous_source_origin
            .clone()
            .unwrap_or_else(|| "zip".to_owned())
    } else {
        "folder".to_owned()
    };
    let origin_copy = origin_for_registered.clone();

    let (draft, preflight_files) = tokio::task::spawn_blocking(
        move || -> Result<(PackageDraft, BTreeMap<String, Vec<u8>>), UpdatesActionError> {
            match kind_copy {
                OfficialPackageKind::Theme => {
                    let pkg = crate::theme::validate_theme_files_detailed(old_files_preflight)
                        .map_err(|e| {
                            UpdatesActionError::simple(
                                StatusCode::CONFLICT,
                                "updates.rollback_unavailable",
                                format!("Previous theme snapshot failed validation: {}", e.summary),
                            )
                        })?;
                    let draft = theme_draft(&pkg, &slug_clone, &origin_copy)?;
                    Ok((draft, pkg.files))
                }
                OfficialPackageKind::Plugin => {
                    let pkg =
                        crate::plugin::PluginPackage::from_dir_default_engine(&files_dir_preflight)
                            .map_err(|msg| {
                                UpdatesActionError::simple(
                                    StatusCode::CONFLICT,
                                    "updates.rollback_unavailable",
                                    format!("Previous plugin snapshot failed validation: {msg}"),
                                )
                            })?;
                    let files = plugin_files(&pkg).unwrap_or_else(|_| old_files_preflight);
                    let draft = plugin_draft(&pkg, &slug_clone, &origin_copy, &files)?;
                    Ok((draft, files))
                }
            }
        },
    )
    .await
    .map_err(|_| {
        UpdatesActionError::simple(
            StatusCode::INTERNAL_SERVER_ERROR,
            "updates.package_invalid",
            "Rollback preflight worker failed.",
        )
    })??;

    let _plugin_fence = if req.kind == OfficialPackageKind::Plugin {
        Some(
            state
                .plugin_manager
                .drain_and_evict_plugin(&req.package_id, Duration::from_secs(5))
                .await
                .map_err(|()| {
                    UpdatesActionError::simple(
                        StatusCode::CONFLICT,
                        "updates.plugin_busy",
                        "Plugin workers are currently busy; please retry shortly.",
                    )
                })?,
        )
    } else {
        None
    };

    let _mutation = state.coordinator.admit_mutation()?;
    let gate = crate::package_fs::gate().write().await;

    let fresh_installed = find_installed_pkg(&state.db, req.kind.as_str(), &req.package_id)
        .await?
        .filter(|p| p.availability != "removed")
        .ok_or_else(|| {
            UpdatesActionError::simple(
                StatusCode::PRECONDITION_FAILED,
                "updates.generation_mismatch",
                "Package state changed before rollback commit.",
            )
        })?;
    if fresh_installed.install_generation != installed.install_generation
        || fresh_installed.content_digest != installed.content_digest
        || fresh_installed.updated_at != installed.updated_at
    {
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Package changed while preparing rollback; reload and retry.",
        ));
    }
    let live_disk_digest = if live_dir.is_dir() {
        read_disk_package_files(req.kind, &live_dir)
            .ok()
            .map(|f| compute_canonical_file_map_digest(&f).0)
    } else {
        None
    };
    if live_disk_digest != snap_disk_digest {
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Local package files changed while preparing rollback; reload and retry.",
        ));
    }

    let active_or_enabled = is_package_active_or_enabled(&state.db, req.kind, &req.package_id)
        .await
        .unwrap_or(false);
    let pkg_key = format_policy_package_key(req.kind, &req.package_id);

    let (restored_version, next_generation) = if snapshot.was_registered || active_or_enabled {
        let digest_record = if origin_for_registered == "zip" {
            Some(draft.content_digest.clone())
        } else {
            None
        };
        let options = PublishPackageOptions {
            allow_official_public_asset_expansion: true,
            allow_adopt_existing_folder: false,
            official_digest_update: Some((pkg_key.clone(), digest_record)),
        };
        let p = publish_checked_with_gate(
            &state.db,
            &pkg_root,
            &draft,
            &preflight_files,
            Some(fresh_installed.install_generation),
            false,
            &options,
            &gate,
        )
        .await?;
        (p.display_version, p.install_generation)
    } else {
        let p = remove_unregistered_rollback_with_gate(
            &state.db,
            &pkg_root,
            req.kind.as_str(),
            &req.package_id,
            &snapshot.folder_slug,
            fresh_installed.install_generation,
            &old_files,
            &pkg_key,
            &gate,
        )
        .await?;
        (
            snapshot
                .previous_version
                .clone()
                .unwrap_or_else(|| draft.display_version.clone()),
            p.install_generation,
        )
    };

    let plugin_db_schema_changed = if req.kind == OfficialPackageKind::Plugin
        && let Some(ref old_fp) = snapshot.plugin_db_schema_fingerprint
    {
        let live_db = paths
            .plugin_dbs_dir()
            .join(format!("{}.db", req.package_id));
        compute_plugin_db_schema_fingerprint(&live_db)
            .await
            .ok()
            .flatten()
            .is_some_and(|live_fp| &live_fp != old_fp)
    } else {
        false
    };

    // Consume the one-generation code snapshot while preserving plugin-pre-update.db.
    let _ = crate::package_fs::remove_dir_all(&rb_dir.join("files"));
    snapshot.rollback_available = false;
    let _ = crate::package_fs::write_json(&rb_dir.join("snapshot.json"), &snapshot);

    drop(gate);
    drop(_mutation);
    drop(_plugin_fence);

    refresh_runtime_after_package_change(state, req.kind, &req.package_id, active_or_enabled).await;

    let meta_json = serde_json::json!({
        "from_version": installed.display_version,
        "to_version": restored_version,
        "data_preserved": true,
        "plugin_db_schema_changed": plugin_db_schema_changed,
    })
    .to_string();
    write_updates_activity_log(
        state,
        Some(actor),
        ip_address,
        "package.rolled_back",
        req.kind.as_str(),
        Some(&req.package_id),
        Some(&req.package_id),
        "ok",
        200,
        Some(meta_json),
    )
    .await;

    Ok(RollbackUpdateResponse {
        rolled_back: true,
        kind: req.kind,
        package_id: req.package_id,
        version: restored_version,
        install_generation: next_generation,
        data_preserved: true,
        plugin_db_schema_changed,
    })
}
