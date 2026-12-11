//! Preconditions, archive validation, permission diffs, and atomic rollback staging for official updates.

use std::{collections::BTreeMap, path::Path};

use axum::http::StatusCode;
use opendash_core::{
    backup::validate_safe_relative_key,
    updates::{OfficialPackageKind, OfficialPackageReleaseV1},
};

use super::helpers::{
    ApplyUpdateResponse, PermissionDiffDto, UpdatesActionError, compute_plugin_permission_diff,
    is_dev_overlay_active,
};
use crate::{
    builtin_themes::is_builtin_theme_id,
    state::AppState,
    storage::{
        package_installations::{PackageDraft, plugin_draft, plugin_files, theme_draft},
        plugin::scan_folder_plugins,
        storage_layout,
        theme::scan_folder_themes,
    },
};

#[derive(Debug)]
pub(crate) enum AutoSkipOrApplied {
    Skipped,
    Applied(ApplyUpdateResponse),
}

pub(crate) async fn check_shared_preconditions(
    state: &AppState,
    kind: OfficialPackageKind,
    package_id: &str,
    allow_when_disabled: bool,
) -> Result<(), UpdatesActionError> {
    opendash_core::id::validate_package_id(package_id).map_err(|_| {
        UpdatesActionError::simple(
            StatusCode::BAD_REQUEST,
            "updates.invalid_request",
            "Invalid package_id.",
        )
    })?;
    if !storage_layout::is_calendar(&state.db).await? {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.storage_migration_required",
            "Updates require storage format 2; migrate site storage first.",
        ));
    }
    if state.updates_service.is_safe_mode()
        || (!allow_when_disabled && state.updates_service.is_disabled())
    {
        return Err(UpdatesActionError::simple(
            StatusCode::SERVICE_UNAVAILABLE,
            "updates.disabled_or_safe_mode",
            "Official update operations are disabled or paused in Safe Mode.",
        ));
    }
    if kind == OfficialPackageKind::Theme && is_builtin_theme_id(package_id) {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.builtin_managed_by_core",
            "Built-in themes are managed by OpenDash Core releases.",
        ));
    }
    if is_dev_overlay_active(kind, package_id) {
        return Err(UpdatesActionError::simple(
            StatusCode::CONFLICT,
            "updates.dev_overlay_active",
            "Cannot update a package currently mounted with --dev-theme or --dev-plugin.",
        ));
    }
    Ok(())
}

pub(crate) fn find_unregistered_folder(
    paths: &crate::paths::SitePaths,
    kind: OfficialPackageKind,
    package_id: &str,
) -> Result<Option<(String, String, serde_json::Value)>, UpdatesActionError> {
    match kind {
        OfficialPackageKind::Theme => {
            let matches: Vec<_> = scan_folder_themes(&paths.themes_dir())
                .into_iter()
                .filter(|t| t.manifest.is_some() && t.theme_id == package_id)
                .collect();
            if matches.len() > 1 {
                return Err(UpdatesActionError::simple(
                    StatusCode::CONFLICT,
                    "updates.invalid_request",
                    "Multiple local folders declare the same package_id.",
                ));
            }
            Ok(matches.into_iter().next().map(|t| {
                let m_val = t
                    .manifest
                    .as_ref()
                    .and_then(|m| serde_json::to_value(m).ok())
                    .unwrap_or(serde_json::Value::Null);
                (t.slug, t.display_version, m_val)
            }))
        }
        OfficialPackageKind::Plugin => {
            let matches: Vec<_> = scan_folder_plugins(&paths.plugins_dir())
                .into_iter()
                .filter(|p| p.manifest.as_ref().is_some_and(|m| m.id == package_id))
                .collect();
            if matches.len() > 1 {
                return Err(UpdatesActionError::simple(
                    StatusCode::CONFLICT,
                    "updates.invalid_request",
                    "Multiple local folders declare the same package_id.",
                ));
            }
            Ok(matches.into_iter().next().and_then(|p| {
                let m = p.manifest?;
                let m_val = serde_json::to_value(&m).unwrap_or(serde_json::Value::Null);
                Some((p.slug, m.version, m_val))
            }))
        }
    }
}

pub(crate) fn build_candidate_changed_err(
    release: &OfficialPackageReleaseV1,
) -> UpdatesActionError {
    let mut extras = serde_json::Map::new();
    extras.insert(
        "latest_version".into(),
        serde_json::Value::String(release.version.clone()),
    );
    extras.insert(
        "latest_content_digest".into(),
        serde_json::Value::String(release.content_digest.clone()),
    );
    UpdatesActionError::with_extras(
        StatusCode::CONFLICT,
        "updates.candidate_changed",
        "The official release metadata changed before applying the update.",
        extras,
    )
}

pub(crate) fn validate_and_prepare_draft(
    kind: OfficialPackageKind,
    package_id: &str,
    folder_slug: &str,
    release: &OfficialPackageReleaseV1,
    zip_bytes: Vec<u8>,
    before_manifest_json: Option<String>,
) -> Result<(PackageDraft, BTreeMap<String, Vec<u8>>, PermissionDiffDto), UpdatesActionError> {
    match kind {
        OfficialPackageKind::Theme => {
            let pkg = crate::theme::parse_theme_zip(&zip_bytes).map_err(|e| {
                UpdatesActionError::simple(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "updates.package_invalid",
                    format!("Downloaded theme archive failed validation: {e:?}"),
                )
            })?;
            if pkg.manifest.theme_id != package_id || pkg.manifest.version != release.version {
                return Err(UpdatesActionError::simple(
                    StatusCode::BAD_GATEWAY,
                    "updates.digest_mismatch",
                    "Theme archive manifest identity or version mismatched feed metadata.",
                ));
            }
            let draft = theme_draft(&pkg, folder_slug, "zip")?;
            if draft.content_digest != release.content_digest {
                return Err(UpdatesActionError::simple(
                    StatusCode::BAD_GATEWAY,
                    "updates.digest_mismatch",
                    "Theme archive canonical content digest mismatched signed feed.",
                ));
            }
            Ok((draft, pkg.files, Default::default()))
        }
        OfficialPackageKind::Plugin => {
            let pkg = crate::plugin::PluginPackage::from_zip_default_engine(&zip_bytes).map_err(
                |msg| {
                    UpdatesActionError::simple(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "updates.package_invalid",
                        format!("Downloaded plugin archive failed validation: {msg}"),
                    )
                },
            )?;
            if pkg.manifest.id != package_id
                || pkg.manifest.version != release.version
                || pkg.manifest.manifest_schema != 4
            {
                return Err(UpdatesActionError::simple(
                    StatusCode::BAD_GATEWAY,
                    "updates.digest_mismatch",
                    "Plugin archive manifest identity, version, or schema_4 requirement failed.",
                ));
            }
            let diff = compute_plugin_permission_diff(
                before_manifest_json.as_deref(),
                &pkg.manifest,
                &pkg.public_assets,
            );
            let files = plugin_files(&pkg)?;
            let draft = plugin_draft(&pkg, folder_slug, "zip", &files)?;
            if draft.content_digest != release.content_digest {
                return Err(UpdatesActionError::simple(
                    StatusCode::BAD_GATEWAY,
                    "updates.digest_mismatch",
                    "Plugin archive canonical content digest mismatched signed feed.",
                ));
            }
            Ok((draft, files, diff))
        }
    }
}

pub(crate) fn write_stage_files(
    base: &Path,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    crate::secrets::ensure_private_directory_tree(base).map_err(|e| e.1.into_owned())?;
    for (rel, bytes) in files {
        validate_safe_relative_key(rel).map_err(str::to_owned)?;
        let dst = base.join(rel);
        if let Some(parent) = dst.parent() {
            crate::secrets::ensure_private_directory_tree(parent).map_err(|e| e.1.into_owned())?;
        }
        let mut f = crate::secrets::create_private_file(&dst).map_err(|e| e.1.into_owned())?;
        use std::io::Write as _;
        f.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(crate) fn promote_rollback_stage_dir(
    root: &Path,
    stage_dir: &Path,
    final_dir: &Path,
    tx_id: &str,
) -> Result<(), String> {
    let prev_dir = root.join(format!(".prev-{tx_id}"));
    if prev_dir.exists() {
        crate::secrets::ensure_no_reparse_or_symlink(&prev_dir).map_err(|e| e.1.into_owned())?;
        crate::package_fs::remove_dir_all(&prev_dir).map_err(|e| e.to_string())?;
    }
    if final_dir.exists() {
        crate::secrets::ensure_no_reparse_or_symlink(final_dir).map_err(|e| e.1.into_owned())?;
        crate::package_fs::rename(final_dir, &prev_dir).map_err(|e| e.to_string())?;
    }
    if let Err(err) = crate::package_fs::rename(stage_dir, final_dir) {
        if prev_dir.exists() && !final_dir.exists() {
            let _ = crate::package_fs::rename(&prev_dir, final_dir);
        }
        return Err(err.to_string());
    }
    if prev_dir.exists() {
        let _ = crate::package_fs::remove_dir_all(&prev_dir);
    }
    Ok(())
}
