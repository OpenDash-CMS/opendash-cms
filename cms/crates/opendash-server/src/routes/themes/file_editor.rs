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
    file_editor_fs::{
        PutFileBody, actor_from_session, check_preconditions, classify_file, display_warnings,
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
    operations::AdmittedMutation,
    package::V2_MAX_THEME_ASSET_TEXT_BYTES,
    package_fs::{read_bounded_owned_file, remove_file, sha256_hex},
    state::AppState,
    storage::theme::{
        compute_canonical_file_map_digest, resolve_editable_theme,
        sync_theme_metadata_after_disk_change,
    },
};

pub(crate) fn load_syncable_disk_pkg(
    theme_dir: &Path,
) -> ApiResult<Option<(crate::theme::ThemePackage, BTreeMap<String, String>, String)>> {
    let Ok(mut files) = crate::theme::load_theme_files_from_dir(theme_dir) else {
        return Ok(None);
    };
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    // Strip half-created blocks so saving block.json before render.html does not fail sync.
    let mut has_json = std::collections::BTreeSet::new();
    let mut has_html = std::collections::BTreeSet::new();
    for path in files.keys() {
        if let Some(rest) = path.strip_prefix("blocks/")
            && let Some((bslug, leaf)) = rest.split_once('/')
        {
            if leaf == "block.json" {
                has_json.insert(bslug.to_owned());
            } else if leaf == "render.html" {
                has_html.insert(bslug.to_owned());
            }
        }
    }
    let incomplete: std::collections::BTreeSet<String> =
        has_json.symmetric_difference(&has_html).cloned().collect();
    if !incomplete.is_empty() {
        files.retain(|path, _| {
            path.strip_prefix("blocks/")
                .and_then(|r| r.split_once('/'))
                .is_none_or(|(bslug, _)| !incomplete.contains(bslug))
        });
    }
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
    if let Some(ref dir) = resolved.theme_dir {
        let _guard = crate::package_fs::gate().read().await;
        list_dir_entries(dir, dir, resolved.folder_slug.as_deref(), 0, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
    }
    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "theme_id": resolved.theme_id,
            "folder_slug": resolved.folder_slug,
            "is_active": resolved.is_active,
            "editable": resolved.editable,
            "readonly_reason": resolved.readonly_reason,
            "files": files,
        })),
    )
        .into_response())
}

pub async fn read_file(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode())
            .await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let class = classify_file(&rel_path);
    if class.binary {
        return Err(ApiError::unsupported_media_type(
            "Binary files cannot be opened in the code editor.",
        ));
    }
    let dir = resolved.theme_dir.as_deref().ok_or_else(|| {
        ApiError::conflict("Immutable theme revisions do not support direct file reads.")
    })?;
    let _guard = crate::package_fs::gate().read().await;
    let target = dir.join(&rel_path);
    match fs::symlink_metadata(&target) {
        Ok(m) if m.file_type().is_symlink() || !m.is_file() => {
            return Err(ApiError::bad_request(
                "The theme file path contains an invalid symlink.",
            ));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ApiError::not_found("Theme file not found."));
        }
        Err(e) => {
            return Err(ApiError::internal(format!(
                "Could not read theme file: {e}"
            )));
        }
    }
    let cap = crate::theme::theme_entry_cap_and_allowlist(&rel_path)
        .map_err(ApiError::bad_request)?
        .min(V2_MAX_THEME_ASSET_TEXT_BYTES);
    let bytes = read_bounded_owned_file(dir, &target, cap).ok_or_else(|| {
        ApiError::bad_request("The file exceeds the text read limit or is unsafe.")
    })?;
    let content = String::from_utf8(bytes.clone())
        .map_err(|_| ApiError::unsupported_media_type("The file is not valid UTF-8."))?;
    let etag = format!("\"{}\"", sha256_hex(&bytes));
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp_headers.insert(
        header::ETAG,
        HeaderValue::from_str(&etag).map_err(|_| ApiError::internal("Invalid ETag."))?,
    );
    Ok((
        resp_headers,
        Json(serde_json::json!({
            "path": rel_path,
            "content": content,
            "size": bytes.len(),
            "etag": etag,
            "kind": class.kind,
            "editable": class.editable && resolved.editable,
        })),
    )
        .into_response())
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
        ApiError::bad_request("JSON payload must have the shape {\"content\": string}.")
    })?;

    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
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
    let outcome = match validate_put_candidate_with_extra_loader(
        sim_files,
        &rel_path,
        input.content.as_bytes(),
        &resolved.theme_id,
        &extra_loader,
    ) {
        Ok(ok) => ok,
        Err(err) => return Ok(validation_error_response(err)),
    };

    let created;
    let new_etag;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = check_preconditions(&headers, &target)?.is_none();
        ensure_safe_parent_dirs(dir, &target)?;
        write_file_atomic(&target, input.content.as_bytes())?;
        new_etag = format!("\"{}\"", sha256_hex(input.content.as_bytes()));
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
            "size": input.content.len(),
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
