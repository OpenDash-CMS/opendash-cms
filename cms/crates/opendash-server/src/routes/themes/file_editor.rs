//! Admin Theme Code Editor HTTP endpoints (`files`, read/put/delete file, reload).
use crate::l10n::host_extractors::{HostBytes as Bytes, HostPath as RoutePath};

use std::{collections::BTreeMap, fs, path::Path};

use axum::{
    Json,
    extract::{Extension, OriginalUri, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

use super::{
    ThemeStoreRoot,
    binary_payload::{
        MAX_REST_THEME_BINARY_BYTES, PutFileBody, parse_base64_encoding_param,
        read_theme_file_payload,
    },
    file_editor_fs::{
        actor_from_session, apply_override_shadow_flags, check_preconditions, display_warnings,
        ensure_safe_parent_dirs, ensure_writable, list_dir_entries, sanitize_rel_path,
        validation_error_response, write_file_atomic,
    },
    file_editor_validation::{
        validate_delete_candidate_with_extra_loader, validate_put_candidate_with_extra_loader,
    },
};
use crate::{
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostQuery,
    operations::AdmittedMutation,
    package_fs::{remove_file, sha256_hex},
    state::AppState,
    storage::{
        overrides::{ResetThemeOverridesInput, reset_theme_studio_overrides},
        theme::{
            compute_canonical_file_map_digest, load_override_warning_for_write,
            load_theme_studio_overrides, resolve_editable_theme,
            sync_theme_metadata_after_disk_change,
        },
    },
};

pub(crate) fn load_syncable_disk_pkg(
    theme_dir: &Path,
) -> ApiResult<Option<(crate::theme::ThemePackage, BTreeMap<String, String>, String)>> {
    let Ok(mut files) = crate::theme::load_theme_files_from_dir(theme_dir) else {
        return Ok(None);
    };
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    crate::theme::retain_complete_block_entries(&mut files);
    let Ok(pkg) = crate::theme::validate_theme_files(files) else {
        return Ok(None);
    };
    Ok(Some((pkg, file_digests, content_digest)))
}

pub async fn list_files(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(theme_id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let safe_mode = state.recovery.is_safe_mode();
    let resolved = resolve_editable_theme(&state.db, &root.0, &theme_id, safe_mode).await?;
    let mut files = Vec::new();
    let disk_files = if let Some(ref dir) = resolved.theme_dir {
        let _guard = crate::package_fs::gate().read().await;
        list_dir_entries(dir, dir, resolved.folder_slug.as_deref(), 0, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        crate::theme::load_theme_files_from_dir(dir).ok()
    } else {
        None
    };
    let override_map =
        load_theme_studio_overrides(&state.db, &resolved.theme_id, disk_files.as_ref()).await?;
    apply_override_shadow_flags(&mut files, &override_map);
    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "theme_id": resolved.theme_id,
            "folder_slug": resolved.folder_slug,
            "is_active": resolved.is_active,
            "editable": resolved.editable,
            "readonly_reason": resolved.readonly_reason,
            "active_studio_overrides": override_map.active_overrides,
            "files": files,
        })),
    )
        .into_response())
}

#[derive(serde::Deserialize)]
pub(crate) struct ReadFileQuery {
    #[serde(default)]
    pub encoding: Option<String>,
}

pub async fn read_file(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    HostQuery(query): HostQuery<ReadFileQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let force_base64 = parse_base64_encoding_param(query.encoding.as_deref())?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode())
            .await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let dir = resolved.theme_dir.as_deref().ok_or_else(|| {
        ApiError::conflict("Immutable theme revisions do not support direct file reads.")
    })?;
    let payload = {
        let _guard = crate::package_fs::gate().read().await;
        read_theme_file_payload(
            dir,
            &rel_path,
            resolved.editable,
            force_base64,
            MAX_REST_THEME_BINARY_BYTES,
            false,
        )?
    };
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp_headers.insert(
        header::ETAG,
        HeaderValue::from_str(&payload.etag).map_err(|_| ApiError::internal("Invalid ETag."))?,
    );
    Ok((resp_headers, Json(payload.json)).into_response())
}

pub(crate) async fn refresh_active_theme_runtime(state: &AppState, is_active: bool) {
    if !is_active {
        return;
    }
    state.plugin_manager.invalidate_active_theme_cache().await;
    if let Ok(catalog) = crate::storage::content::load_content_type_catalog(&state.db).await {
        *state.content_registry.write().await = catalog;
    }
    let _ = state
        .catalog_registry
        .reload_site_with_active_packages(&state.db, state.coordinator.paths())
        .await;
}

pub async fn put_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
    Bytes(body): Bytes,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode())
            .await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let input: PutFileBody = serde_json::from_slice(&body).map_err(|_| {
        ApiError::bad_request(
            "JSON payload must contain exactly one of `content` or `content_base64`.",
        )
    })?;
    let bytes = input.decode_bytes(&rel_path, MAX_REST_THEME_BINARY_BYTES, false)?;

    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        let _ = check_preconditions(&headers, &target)?;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let override_warning = load_override_warning_for_write(
        &state.db,
        &resolved.theme_id,
        &sim_files,
        &rel_path,
        &bytes,
    )
    .await?;
    let extra_loader =
        crate::storage::plugin_templates::collect_plugin_loader_templates_for_theme_files(
            &state.db,
            &state.coordinator.paths().plugins_dir(),
            &sim_files,
        )
        .await;
    let mut outcome = match validate_put_candidate_with_extra_loader(
        sim_files,
        &rel_path,
        &bytes,
        &resolved.theme_id,
        &extra_loader,
    ) {
        Ok(ok) => ok,
        Err(err) => return Ok(validation_error_response(err)),
    };
    if let Some(warning) = override_warning {
        outcome.warnings.push(warning);
    }

    let created;
    let new_etag;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = check_preconditions(&headers, &target)?.is_none();
        ensure_safe_parent_dirs(dir, &target)?;
        write_file_atomic(&target, &bytes)?;
        new_etag = format!("\"{}\"", sha256_hex(&bytes));
        let sync_pkg = load_syncable_disk_pkg(dir)?;
        let actor = actor_from_session(&session);
        let action = if created {
            "theme_file_create"
        } else {
            "theme_file_save"
        };
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            slug,
            pkg_ref,
            &actor,
            action,
            Some(&rel_path),
        )
        .await?;
    }

    refresh_active_theme_runtime(&state, is_active).await;

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp_headers.insert(
        header::ETAG,
        HeaderValue::from_str(&new_etag).map_err(|_| ApiError::internal("Invalid ETag."))?,
    );
    Ok((
        if created {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        resp_headers,
        Json(serde_json::json!({
            "path": rel_path,
            "etag": new_etag,
            "size": bytes.len(),
            "created": created,
            "synced_block": outcome.synced_block,
            "is_active": is_active,
            "display_warnings": display_warnings(&state, &outcome.warnings).await,
            "warnings": outcome.warnings,
        })),
    )
        .into_response())
}

pub async fn delete_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode())
            .await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    if rel_path == "theme.json" {
        return Err(ApiError::conflict("Cannot delete theme.json."));
    }
    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        if !target.exists() {
            return Err(ApiError::not_found("Theme file not found."));
        }
        let _ = check_preconditions(&headers, &target)?;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let extra_loader =
        crate::storage::plugin_templates::collect_plugin_loader_templates_for_theme_files(
            &state.db,
            &state.coordinator.paths().plugins_dir(),
            &sim_files,
        )
        .await;
    if let Err(err) = validate_delete_candidate_with_extra_loader(
        &sim_files,
        &rel_path,
        &resolved.theme_id,
        &extra_loader,
    ) {
        return Ok(validation_error_response(err));
    }

    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        if !target.exists() {
            return Err(ApiError::not_found("Theme file not found."));
        }
        let _ = check_preconditions(&headers, &target)?;
        remove_file(&target).map_err(crate::package_fs::io_error)?;
        if rel_path.starts_with("blocks/")
            && let Some(parent) = target.parent()
            && fs::read_dir(parent).is_ok_and(|mut rd| rd.next().is_none())
        {
            let _ = fs::remove_dir(parent);
        }
        let sync_pkg = load_syncable_disk_pkg(dir)?;
        let actor = actor_from_session(&session);
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            slug,
            pkg_ref,
            &actor,
            "theme_file_delete",
            Some(&rel_path),
        )
        .await?;
    }

    refresh_active_theme_runtime(&state, is_active).await;

    Ok((
        super::headers(None),
        Json(serde_json::json!({ "deleted": true, "path": rel_path, "is_active": is_active })),
    )
        .into_response())
}

pub async fn reload_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(theme_id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode())
            .await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let (content_digest, file_digests) =
        crate::storage::theme::compute_canonical_file_map_digest(&files);
    let pkg = match crate::theme::validate_theme_files_detailed(files) {
        Ok(p) => p,
        Err(err) => return Ok(validation_error_response(err)),
    };
    if pkg.manifest.theme_id != resolved.theme_id {
        return Err(ApiError::conflict(
            "The theme ID in theme.json does not match the installed package.",
        ));
    }
    let actor = actor_from_session(&session);
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            slug,
            Some((&pkg, &file_digests, &content_digest)),
            &actor,
            "theme_reload",
            None,
        )
        .await?
    };

    refresh_active_theme_runtime(&state, is_active).await;

    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "reloaded": true,
            "theme_id": resolved.theme_id,
            "folder_slug": slug,
            "version": pkg.manifest.version,
            "is_active": is_active,
            "content_digest": content_digest,
            "display_warnings": display_warnings(&state, &pkg.warnings).await,
            "warnings": pkg.warnings,
        })),
    )
        .into_response())
}

pub async fn reset_overrides(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(theme_id): RoutePath<String>,
    headers: HeaderMap,
    Json(input): Json<ResetThemeOverridesInput>,
) -> ApiResult<Response> {
    let _session = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError(
            StatusCode::LOCKED,
            "Safe Mode is enabled; Studio overrides cannot be reset.".into(),
        ));
    }
    let resolved = resolve_editable_theme(&state.db, &root.0, &theme_id, false).await?;
    let out = reset_theme_studio_overrides(&state.db, &resolved.theme_id, &input).await?;
    refresh_active_theme_runtime(&state, resolved.is_active).await;
    Ok((super::headers(None), Json(serde_json::json!(out))).into_response())
}
