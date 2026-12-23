//! Two-stage official package update flow: outside-lock preflight/compilation,
//! per-plugin drain BEFORE `package_fs::gate().write()`, atomic DB+digest tx, and rollback staging.

use std::{path::PathBuf, time::Duration};

use axum::http::StatusCode;
use opendash_core::updates::{
    OfficialPackageKind, cms_satisfies_min_version_strict, format_policy_package_key,
    is_auto_update_eligible, requires_major_upgrade_confirm,
};

pub(crate) use super::apply_stage::{
    AutoSkipOrApplied, build_candidate_changed_err, check_shared_preconditions,
    promote_rollback_stage_dir, validate_and_prepare_draft, write_stage_files,
};
use super::helpers::{
    ApplyOfficialUpdateRequest, ApplyUpdateResponse, RollbackSnapshotV1, UpdatesActionError,
    compute_local_mod_state, package_rollback_dir, read_disk_package_files,
    refresh_runtime_after_package_change, resolve_package_folder_root, rollback_root_dir,
    write_updates_activity_log,
};
use crate::{
    auth::SessionContext,
    state::AppState,
    storage::{
        package_installations::{
            PublishPackageOptions, find as find_installed_pkg, publish_checked_with_gate,
        },
        theme::compute_canonical_file_map_digest,
        updates::{
            compute_plugin_db_schema_fingerprint, is_package_active_or_enabled, load_updates_state,
        },
    },
};

pub async fn apply_manual_update(
    state: &AppState,
    req: ApplyOfficialUpdateRequest,
    actor: &SessionContext,
    ip_address: Option<String>,
) -> Result<ApplyUpdateResponse, UpdatesActionError> {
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

    match apply_inner(
        state,
        Some(&req),
        req.expected_generation,
        req.kind,
        &req.package_id,
        Some(actor),
        ip_address,
    )
    .await?
    {
        AutoSkipOrApplied::Applied(resp) => Ok(resp),
        AutoSkipOrApplied::Skipped => Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.candidate_changed",
            "No eligible update candidate matched the request.",
        )),
    }
}

pub(crate) async fn apply_auto_update(
    state: &AppState,
    kind: OfficialPackageKind,
    package_id: &str,
    generation: i64,
) -> Result<AutoSkipOrApplied, UpdatesActionError> {
    let _permit = state
        .updates_service
        .apply_semaphore()
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| {
            UpdatesActionError::simple(
                StatusCode::CONFLICT,
                "updates.in_progress",
                "Update serializer closed.",
            )
        })?;
    apply_inner(state, None, generation, kind, package_id, None, None).await
}

async fn apply_inner(
    state: &AppState,
    manual_req: Option<&ApplyOfficialUpdateRequest>,
    generation: i64,
    kind: OfficialPackageKind,
    package_id: &str,
    actor: Option<&SessionContext>,
    ip_address: Option<String>,
) -> Result<AutoSkipOrApplied, UpdatesActionError> {
    check_shared_preconditions(state, kind, package_id, false).await?;
    let snap = state
        .updates_service
        .get_or_refresh_feed(&state.db, &state.coordinator, false)
        .await?;
    let initial_policy = crate::storage::updates::load_updates_policy(&state.db).await?;
    let Some(release) = snap
        .index
        .packages
        .iter()
        .find(|r| r.kind == kind && r.package_id == package_id)
        .cloned()
    else {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.candidate_changed",
            "Package not found in verified official updates feed.",
        ));
    };

    if let Some(req) = manual_req
        && (req.expected_version != release.version
            || req.expected_content_digest != release.content_digest)
    {
        return Err(build_candidate_changed_err(&release));
    }

    let current_cms = env!("CARGO_PKG_VERSION");
    if !cms_satisfies_min_version_strict(current_cms, release.min_cms_version.as_deref())
        .unwrap_or(false)
    {
        if manual_req.is_none() {
            return Ok(AutoSkipOrApplied::Skipped);
        }
        return Err(UpdatesActionError::simple(
            StatusCode::UNPROCESSABLE_ENTITY,
            "updates.incompatible_cms",
            "This update requires a newer version of OpenDash CMS.",
        ));
    }

    let paths = state.coordinator.paths();
    let pkg_root = resolve_package_folder_root(paths, kind);
    let installed = find_installed_pkg(&state.db, kind.as_str(), package_id).await?;
    let active_installed = installed.as_ref().filter(|p| {
        generation > 0 && p.install_generation == generation && super::inventory::valid(state, p)
    });
    let Some(p) = active_installed else {
        if manual_req.is_none() {
            return Ok(AutoSkipOrApplied::Skipped);
        }
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Package installation changed.",
        ));
    };
    let current_generation = p.install_generation;
    if snap.stale
        || !crate::storage::updates::feed_health::read(&state.db, state.updates_service.protocol)
            .await?
            .trusted(state.updates_service.protocol, &snap.anchor)
    {
        return Err(UpdatesActionError::simple(
            StatusCode::SERVICE_UNAVAILABLE,
            "updates.unavailable",
            "Refresh the release feed.",
        ));
    }
    if !super::inventory::newer(&release.version, &p.display_version) {
        if manual_req.is_none() {
            return Ok(AutoSkipOrApplied::Skipped);
        }
        return Err(UpdatesActionError::simple(
            StatusCode::UNPROCESSABLE_ENTITY,
            "updates.invalid_request",
            "A newer version is required.",
        ));
    }
    let folder_slug = p.folder_slug.clone().expect("validated folder");
    let current_version = Some(p.display_version.clone());
    let previous_source_origin = Some(p.source_origin.clone());
    let before_manifest_json = Some(p.manifest_json.clone());
    if let Some(ref cur_ver) = current_version {
        if manual_req.is_none()
            && !is_auto_update_eligible(cur_ver, &release.version).unwrap_or(false)
        {
            return Ok(AutoSkipOrApplied::Skipped);
        }
        if requires_major_upgrade_confirm(cur_ver, &release.version).unwrap_or(false)
            && let Some(req) = manual_req
            && !req.confirm_major_upgrade
        {
            return Err(UpdatesActionError::simple(
                StatusCode::UNPROCESSABLE_ENTITY,
                "updates.major_confirm",
                "Major or minor-series upgrade requires explicit confirmation.",
            ));
        }
    }

    let stored_state = load_updates_state(&state.db).await?;
    let pkg_key = format_policy_package_key(kind, package_id);
    let existing_dir = pkg_root.join(&folder_slug);
    let (local_modified, modified_files, snap_disk_files) = compute_local_mod_state(
        active_installed,
        current_version.as_deref(),
        existing_dir.is_dir().then_some(existing_dir.as_path()),
        kind,
        &pkg_key,
        &stored_state,
        Some(&release),
    );
    if local_modified {
        if manual_req.is_none() {
            return Ok(AutoSkipOrApplied::Skipped);
        }
        if let Some(req) = manual_req
            && !req.allow_overwrite_modified
        {
            let mut extras = serde_json::Map::new();
            extras.insert("modified_files".into(), serde_json::json!(modified_files));
            return Err(UpdatesActionError::with_extras(
                StatusCode::UNPROCESSABLE_ENTITY,
                "updates.local_modified_confirm",
                "Local file modifications detected; confirm overwrite to proceed.",
                extras,
            ));
        }
    }

    let snap_disk_digest = snap_disk_files
        .as_ref()
        .map(|f| compute_canonical_file_map_digest(f).0);
    let snap_db_content_digest = installed.as_ref().and_then(|p| p.content_digest.clone());
    let snap_db_updated_at = installed.as_ref().map(|p| p.updated_at.clone());

    let zip_bytes = state.updates_service.fetch_package_zip(&release).await?;
    let slug_clone = folder_slug.clone();
    let release_clone = release.clone();
    let pkg_id_owned = package_id.to_owned();
    let before_manifest_clone = before_manifest_json.clone();

    let (draft, new_files, perm_diff) = tokio::task::spawn_blocking(move || {
        validate_and_prepare_draft(
            kind,
            &pkg_id_owned,
            &slug_clone,
            &release_clone,
            zip_bytes,
            before_manifest_clone,
        )
    })
    .await
    .map_err(|_| {
        UpdatesActionError::simple(
            StatusCode::INTERNAL_SERVER_ERROR,
            "updates.package_invalid",
            "Package validation worker failed.",
        )
    })??;

    if perm_diff.has_expansion() {
        if manual_req.is_none() {
            return Ok(AutoSkipOrApplied::Skipped);
        }
        if let Some(req) = manual_req
            && !req.confirm_permission_changes
        {
            let mut extras = serde_json::Map::new();
            extras.insert(
                "permission_changes".into(),
                serde_json::json!(perm_diff.added),
            );
            extras.insert(
                "new_public_assets".into(),
                serde_json::json!(perm_diff.new_public_assets),
            );
            return Err(UpdatesActionError::with_extras(
                StatusCode::UNPROCESSABLE_ENTITY,
                "updates.permissions_confirm",
                "Plugin update requests new permissions or public assets; confirm to apply.",
                extras,
            ));
        }
    }

    // Drain active plugin workers & close plugin SQLite pools BEFORE taking package_fs::gate().write().
    let _plugin_fence = if kind == OfficialPackageKind::Plugin {
        Some(
            state
                .plugin_manager
                .drain_and_evict_plugin(package_id, Duration::from_secs(5))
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

    // Phase 2 re-verification inside lock against TOCTOU (Code Editor / REST / MCP edits).
    let fresh_installed = find_installed_pkg(&state.db, kind.as_str(), package_id).await?;
    let fresh_gen = fresh_installed.as_ref().map_or(0, |p| p.install_generation);
    let fresh_digest = fresh_installed
        .as_ref()
        .and_then(|p| p.content_digest.as_deref());
    let fresh_updated = fresh_installed.as_ref().map(|p| p.updated_at.as_str());
    check_shared_preconditions(state, kind, package_id, false).await?;
    if manual_req.is_none() {
        let policy = crate::storage::updates::load_updates_policy(&state.db).await?;
        if !policy.check_enabled || !policy.auto_update_packages.contains(&pkg_key) {
            return Ok(AutoSkipOrApplied::Skipped);
        }
    }
    let trusted = state
        .updates_service
        .cached_snapshot()
        .await
        .is_some_and(|s| {
            !s.stale
                && s.index.sequence == snap.index.sequence
                && s.index.packages.iter().any(|r| {
                    r.kind == kind
                        && r.package_id == package_id
                        && r.version == release.version
                        && r.content_digest == release.content_digest
                })
        });
    if !trusted
        || !crate::storage::updates::feed_health::read(&state.db, state.updates_service.protocol)
            .await?
            .trusted(state.updates_service.protocol, &snap.anchor)
        || !fresh_installed.as_ref().is_some_and(|p| {
            super::inventory::valid(state, p)
                && super::inventory::newer(&release.version, &p.display_version)
        })
        || fresh_gen != current_generation
        || fresh_digest != snap_db_content_digest.as_deref()
        || fresh_updated != snap_db_updated_at.as_deref()
    {
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Package changed while preparing the update; reload and retry.",
        ));
    }

    let live_disk_files = if existing_dir.is_dir() {
        Some(read_disk_package_files(kind, &existing_dir).map_err(|e| {
            UpdatesActionError::simple(
                StatusCode::PRECONDITION_FAILED,
                "updates.generation_mismatch",
                e,
            )
        })?)
    } else {
        None
    };
    let live_disk_digest = live_disk_files
        .as_ref()
        .map(|f| compute_canonical_file_map_digest(f).0);
    if live_disk_digest != snap_disk_digest {
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Local package files changed while downloading the update; reload and retry.",
        ));
    }

    let rollback_available = live_disk_files.is_some();
    let mut staged_rollback: Option<(PathBuf, PathBuf, PathBuf, String)> = None;
    if let Some(ref old_files) = live_disk_files {
        let rb_root = rollback_root_dir(paths, kind);
        let tx_stamp = crate::auth::generate_random_token();
        let stage_dir = rb_root.join(format!(".staging-{tx_stamp}"));
        let stage_files_dir = stage_dir.join("files");
        let (prev_digest, prev_file_digests) = compute_canonical_file_map_digest(old_files);
        if let Err(err) = write_stage_files(&stage_files_dir, old_files) {
            let _ = crate::package_fs::remove_dir_all(&stage_dir);
            return Err(UpdatesActionError::simple(
                StatusCode::INTERNAL_SERVER_ERROR,
                "updates.package_invalid",
                format!("Failed staging rollback snapshot: {err}"),
            ));
        }

        let mut had_plugin_db_snapshot = false;
        let mut plugin_db_schema_fingerprint = None;
        if kind == OfficialPackageKind::Plugin {
            let db_path = paths.plugin_dbs_dir().join(format!("{package_id}.db"));
            if db_path.is_file() {
                crate::secrets::ensure_no_reparse_or_symlink(&db_path)?;
                let snap_db_path = stage_dir.join("plugin-pre-update.db");
                if let Err(err) = crate::storage::plugin_db::vacuum_into_plugin_db_snapshot(
                    &db_path,
                    &snap_db_path,
                )
                .await
                {
                    let _ = crate::package_fs::remove_dir_all(&stage_dir);
                    return Err(err.into());
                }
                plugin_db_schema_fingerprint =
                    compute_plugin_db_schema_fingerprint(&snap_db_path).await?;
                had_plugin_db_snapshot = true;
            }
        }

        let snap_record = RollbackSnapshotV1 {
            schema_version: 1,
            rollback_available: true,
            kind,
            package_id: package_id.to_owned(),
            folder_slug: folder_slug.clone(),
            previous_version: current_version.clone(),
            previous_source_origin: previous_source_origin.clone(),
            previous_content_digest: Some(prev_digest),
            previous_file_digests: prev_file_digests,
            was_registered: active_installed.is_some(),
            target_version: release.version.clone(),
            target_generation: current_generation.checked_add(1),
            had_plugin_db_snapshot,
            plugin_db_schema_fingerprint,
            created_at: jiff::Timestamp::now().to_string(),
        };
        if let Err(err) =
            crate::package_fs::write_json(&stage_dir.join("snapshot.json"), &snap_record)
        {
            let _ = crate::package_fs::remove_dir_all(&stage_dir);
            return Err(err.into());
        }
        staged_rollback = Some((
            rb_root,
            stage_dir,
            package_rollback_dir(paths, kind, package_id),
            tx_stamp,
        ));
    }

    // Keep the revision stable across the final DB and filesystem commit.
    let cache = state.updates_service.feed_cache.read().await;
    if cache.as_ref().is_none_or(|c| {
        c.anchor != snap.anchor || !std::sync::Arc::ptr_eq(&c.revision, &snap.revision)
    }) {
        if let Some((_, ref stage_dir, _, _)) = staged_rollback {
            let _ = crate::package_fs::remove_dir_all(stage_dir);
        }
        return Err(build_candidate_changed_err(&release));
    }
    let options = PublishPackageOptions {
        feed_guard: Some(crate::storage::updates::feed_health::ApplyGuard {
            protocol: state.updates_service.protocol,
            anchor: snap.anchor,
            deadline: snap.deadline,
            expires: snap.expires,
            policy: initial_policy,
            package: pkg_key.clone(),
        }),
        allow_official_public_asset_expansion: true,
        allow_adopt_existing_folder: false,
        official_digest_update: Some((pkg_key, Some(release.content_digest.clone()))),
    };
    let committed = match publish_checked_with_gate(
        &state.db,
        &pkg_root,
        &draft,
        &new_files,
        Some(current_generation),
        false,
        &options,
        &gate,
    )
    .await
    {
        Ok(pkg) => pkg,
        Err(err) => {
            if let Some((_, ref stage_dir, _, _)) = staged_rollback {
                let _ = crate::package_fs::remove_dir_all(stage_dir);
            }
            return Err(err.into());
        }
    };

    drop(cache);
    if current_generation.checked_add(1) == Some(committed.install_generation)
        && let Some((rb_root, stage_dir, final_dir, tx_stamp)) = staged_rollback
        && let Err(err) = promote_rollback_stage_dir(&rb_root, &stage_dir, &final_dir, &tx_stamp)
    {
        eprintln!(
            "Warning: update succeeded but rollback promotion failed for {package_id}: {err}"
        );
    }

    drop(gate);
    drop(_mutation);
    drop(_plugin_fence);

    let active_now = is_package_active_or_enabled(&state.db, kind, package_id)
        .await
        .unwrap_or(false);
    refresh_runtime_after_package_change(state, kind, package_id, active_now).await;

    let action = if manual_req.is_some() {
        "package.updated"
    } else {
        "package.auto_updated"
    };
    let meta_json = serde_json::json!({
        "from_version": current_version,
        "to_version": committed.display_version,
        "data_preserved": true,
    })
    .to_string();
    write_updates_activity_log(
        state,
        actor,
        ip_address,
        action,
        kind.as_str(),
        Some(package_id),
        Some(&release.name),
        "ok",
        200,
        Some(meta_json),
    )
    .await;

    Ok(AutoSkipOrApplied::Applied(ApplyUpdateResponse {
        updated: true,
        kind,
        package_id: package_id.to_owned(),
        previous_version: current_version,
        version: committed.display_version,
        install_generation: committed.install_generation,
        rollback_available,
    }))
}
