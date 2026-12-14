//! Shared single-file write, delete, and reload helpers for folder themes with auto `.po` -> `.mo`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use axum::http::HeaderMap;

use super::{
    file_editor::{load_syncable_disk_pkg, refresh_active_theme_runtime},
    file_editor_fs::{check_preconditions, ensure_writable},
    file_editor_validation::{
        validate_delete_candidate_with_extra_loader, validate_put_candidate_with_extra_loader,
    },
};
use crate::{
    error::ApiError,
    package::{V2_MAX_THEME_FILES, V2_MAX_THEME_TEMPLATE_TEXT_BYTES, V2ZipError},
    package_fs::sha256_hex,
    state::AppState,
    storage::{
        l10n_compile_sync::{
            L10nSyncError, apply_l10n_plan_on_disk, is_mo_rel, remove_primary_and_l10n_sidecars,
            sync_po_mo_in_reload_map, sync_po_mo_in_sim_map, write_primary_and_l10n_sidecars,
        },
        theme::{
            EditorAuditActor, compute_canonical_file_map_digest, load_override_warning_for_write,
            resolve_editable_theme, sync_theme_metadata_after_disk_change,
        },
    },
    theme::{MAX_THEME_LOCALE_FILES, ThemeValidationError, validate_theme_files_detailed},
};

pub(crate) enum ThemeFileOpError {
    Api(ApiError),
    Validation(ThemeValidationError),
}

impl From<ApiError> for ThemeFileOpError {
    fn from(value: ApiError) -> Self {
        Self::Api(value)
    }
}

impl From<ThemeValidationError> for ThemeFileOpError {
    fn from(value: ThemeValidationError) -> Self {
        Self::Validation(value)
    }
}

fn l10n_err_to_validation(err: L10nSyncError) -> ThemeFileOpError {
    ThemeFileOpError::Validation(ThemeValidationError::from_diag(
        err.message.clone(),
        opendash_core::theme::TemplateDiagnostic::new(&err.file, err.code, &err.message),
        V2ZipError::BadRequest("Invalid localization file."),
    ))
}

pub(crate) struct ThemeFileWriteOutcome {
    pub path: String,
    pub etag: String,
    pub size: usize,
    pub created: bool,
    pub synced_block: bool,
    pub is_active: bool,
    pub warnings: Vec<String>,
}

pub(crate) struct ThemeFileDeleteOutcome {
    pub path: String,
    pub is_active: bool,
}

pub(crate) struct ThemeReloadOutcome {
    pub theme_id: String,
    pub folder_slug: String,
    pub version: String,
    pub is_active: bool,
    pub content_digest: String,
    pub warnings: Vec<String>,
}

pub(crate) fn reject_retired_header(headers: &HeaderMap) -> Result<(), ApiError> {
    if headers.contains_key("x-opendash-commerce-create") {
        return Err(ApiError::bad_request(
            "commerce_create_retired: Remove X-OpenDash-Commerce-Create. Use HTML or CSS for store pages.",
        ));
    }
    Ok(())
}

pub(crate) async fn execute_single_theme_file_write(
    state: &AppState,
    themes_root: &Path,
    theme_id_or_slug: &str,
    rel_path: &str,
    bytes: &[u8],
    precondition_headers: Option<&HeaderMap>,
    audit_actor: &EditorAuditActor,
) -> Result<ThemeFileWriteOutcome, ThemeFileOpError> {
    if let Some(headers) = precondition_headers {
        reject_retired_header(headers)?;
    }
    if is_mo_rel(rel_path).is_some() {
        return Err(ThemeFileOpError::Validation(
            ThemeValidationError::from_diag(
                "Compiled .mo files are auto-generated from languages/<stem>.po; write the .po file instead.",
                opendash_core::theme::TemplateDiagnostic::new(
                    rel_path,
                    "readonly_l10n_mo",
                    "Compiled .mo files are auto-generated from languages/<stem>.po; write the .po file instead.",
                ),
                V2ZipError::BadRequest("Compiled .mo files cannot be uploaded directly."),
            ),
        ));
    }

    let resolved = resolve_editable_theme(
        &state.db,
        themes_root,
        theme_id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    crate::theme::validate_theme_write_path(rel_path)?;
    let target = dir.join(rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        if let Some(hdrs) = precondition_headers {
            let _ = check_preconditions(hdrs, &target)?;
        }
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let override_warning =
        load_override_warning_for_write(&state.db, &resolved.theme_id, &sim_files, rel_path, bytes)
            .await?;
    let extra_loader =
        crate::storage::plugin_templates::collect_plugin_loader_templates_for_theme_files(
            &state.db,
            &state.coordinator.paths().plugins_dir(),
            &sim_files,
        )
        .await;
    let mut next_files = sim_files.clone();
    next_files.insert(rel_path.to_owned(), bytes.to_vec());
    let mut written = BTreeSet::new();
    written.insert(rel_path.to_owned());
    let l10n_plan = sync_po_mo_in_sim_map(
        &mut next_files,
        &written,
        &BTreeSet::new(),
        MAX_THEME_LOCALE_FILES,
        Some(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        Some(V2_MAX_THEME_FILES),
        None,
    )
    .map_err(l10n_err_to_validation)?;

    if rel_path == "theme.json" {
        validate_token_budget(state, sim_files.get(rel_path).map(Vec::as_slice), bytes).await?;
    }
    let mut outcome = validate_put_candidate_with_extra_loader(
        sim_files,
        rel_path,
        bytes,
        &resolved.theme_id,
        &extra_loader,
    )?;
    if let Some(warning) = override_warning {
        outcome.warnings.push(warning);
    }

    let created;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = if let Some(hdrs) = precondition_headers {
            check_preconditions(hdrs, &target)?.is_none()
        } else {
            !target.exists()
        };
        write_primary_and_l10n_sidecars(dir, rel_path, bytes, &l10n_plan)?;
        let sync_pkg = load_syncable_disk_pkg(dir)?;
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        let action = if created {
            "theme_file_create"
        } else {
            "theme_file_save"
        };
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            slug,
            pkg_ref,
            audit_actor,
            action,
            Some(rel_path),
        )
        .await?;
    }
    refresh_active_theme_runtime(state, is_active).await;

    Ok(ThemeFileWriteOutcome {
        path: rel_path.to_owned(),
        etag: format!("\"{}\"", sha256_hex(bytes)),
        size: bytes.len(),
        created,
        synced_block: outcome.synced_block,
        is_active,
        warnings: outcome.warnings,
    })
}

pub(crate) async fn execute_single_theme_file_delete(
    state: &AppState,
    themes_root: &Path,
    theme_id_or_slug: &str,
    rel_path: &str,
    precondition_headers: Option<&HeaderMap>,
    audit_actor: &EditorAuditActor,
) -> Result<ThemeFileDeleteOutcome, ThemeFileOpError> {
    if let Some(headers) = precondition_headers {
        reject_retired_header(headers)?;
    }
    if rel_path == "theme.json" {
        return Err(ApiError::conflict("Cannot delete theme.json.").into());
    }
    let resolved = resolve_editable_theme(
        &state.db,
        themes_root,
        theme_id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    crate::theme::validate_theme_write_path(rel_path)?;
    let target = dir.join(rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        if !target.exists() {
            return Err(ApiError::not_found("Theme file not found.").into());
        }
        if let Some(hdrs) = precondition_headers {
            let _ = check_preconditions(hdrs, &target)?;
        }
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let extra_loader =
        crate::storage::plugin_templates::collect_plugin_loader_templates_for_theme_files(
            &state.db,
            &state.coordinator.paths().plugins_dir(),
            &sim_files,
        )
        .await;
    validate_delete_candidate_with_extra_loader(
        &sim_files,
        rel_path,
        &resolved.theme_id,
        &extra_loader,
    )?;

    let mut after = sim_files;
    after.remove(rel_path);
    let mut deleted = BTreeSet::new();
    deleted.insert(rel_path.to_owned());
    let l10n_plan = sync_po_mo_in_sim_map(
        &mut after,
        &BTreeSet::new(),
        &deleted,
        MAX_THEME_LOCALE_FILES,
        Some(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        Some(V2_MAX_THEME_FILES),
        None,
    )
    .map_err(l10n_err_to_validation)?;

    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        if !target.exists() {
            return Err(ApiError::not_found("Theme file not found.").into());
        }
        if let Some(hdrs) = precondition_headers {
            let _ = check_preconditions(hdrs, &target)?;
        }
        remove_primary_and_l10n_sidecars(dir, rel_path, &l10n_plan)?;
        if rel_path.starts_with("blocks/")
            && let Some(parent) = target.parent()
            && fs::read_dir(parent).is_ok_and(|mut rd| rd.next().is_none())
        {
            let _ = fs::remove_dir(parent);
        }
        let sync_pkg = load_syncable_disk_pkg(dir)?;
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            slug,
            pkg_ref,
            audit_actor,
            "theme_file_delete",
            Some(rel_path),
        )
        .await?;
    }
    refresh_active_theme_runtime(state, is_active).await;

    Ok(ThemeFileDeleteOutcome {
        path: rel_path.to_owned(),
        is_active,
    })
}

pub(crate) async fn execute_reload_theme(
    state: &AppState,
    themes_root: &Path,
    theme_id_or_slug: &str,
    audit_actor: &EditorAuditActor,
) -> Result<ThemeReloadOutcome, ThemeFileOpError> {
    let resolved = resolve_editable_theme(
        &state.db,
        themes_root,
        theme_id_or_slug,
        state.recovery.is_safe_mode(),
    )
    .await?;
    let (folder_slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let folder_slug_owned = folder_slug.to_owned();
    let mut files: BTreeMap<String, Vec<u8>> = {
        let _guard = crate::package_fs::gate().read().await;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let l10n_plan = sync_po_mo_in_reload_map(
        &mut files,
        MAX_THEME_LOCALE_FILES,
        Some(V2_MAX_THEME_TEMPLATE_TEXT_BYTES),
        Some(V2_MAX_THEME_FILES),
        None,
    )
    .map_err(l10n_err_to_validation)?;
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let pkg = validate_theme_files_detailed(files)?;
    if pkg.manifest.theme_id != resolved.theme_id {
        return Err(ApiError::conflict(
            "The theme ID in theme.json does not match the installed package.",
        )
        .into());
    }
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        apply_l10n_plan_on_disk(dir, &l10n_plan)?;
        sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            folder_slug,
            Some((&pkg, &file_digests, &content_digest)),
            audit_actor,
            "theme_reload",
            None,
        )
        .await?
    };
    refresh_active_theme_runtime(state, is_active).await;

    Ok(ThemeReloadOutcome {
        theme_id: resolved.theme_id,
        folder_slug: folder_slug_owned,
        version: pkg.manifest.version,
        is_active,
        content_digest,
        warnings: pkg.warnings,
    })
}

async fn validate_token_budget(
    state: &AppState,
    previous: Option<&[u8]>,
    bytes: &[u8],
) -> Result<(), ThemeFileOpError> {
    use opendash_core::theme::ThemeManifest;
    // Leave malformed manifests to the normal diagnostic path. Avoid
    // blocking unrelated edits on sites with pre-existing overages.
    let Ok(candidate) = serde_json::from_slice::<ThemeManifest>(bytes) else {
        return Ok(());
    };
    let Some(tokens) = candidate.design_tokens else {
        return Ok(());
    };
    if tokens.validate().is_err()
        || previous
            .and_then(|raw| serde_json::from_slice::<ThemeManifest>(raw).ok())
            .and_then(|old| old.design_tokens)
            .as_ref()
            == Some(&tokens)
    {
        return Ok(());
    }
    let (_, site) = crate::storage::settings::get_design_tokens_override(&state.db).await?;
    if site.validate().is_ok() && tokens.merge(&site).validate().is_err() {
        let message = "Theme and site together exceed 1000 design tokens.";
        return Err(ThemeValidationError::from_diag(
            message.to_owned(),
            opendash_core::theme::TemplateDiagnostic::new(
                "theme.json",
                "merged_token_limit",
                message,
            ),
            V2ZipError::BadRequest(message),
        )
        .into());
    }
    Ok(())
}
