//! Admin Theme Code Editor HTTP endpoints (`files`, read/put/delete file, reload).
use crate::l10n::host_extractors::{HostBytes as Bytes, HostPath as RoutePath};

use std::{collections::BTreeMap, path::Path};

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
        actor_from_session, apply_override_shadow_flags, display_warnings, list_dir_entries,
        sanitize_rel_path, validation_error_response,
    },
    file_editor_helpers::{
        ThemeFileOpError, execute_reload_theme, execute_single_theme_file_delete,
        execute_single_theme_file_write,
    },
};
use crate::{
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostQuery,
    operations::AdmittedMutation,
    state::AppState,
    storage::{
        overrides::{ResetThemeOverridesInput, reset_theme_studio_overrides},
        theme::{
            compute_canonical_file_map_digest, load_theme_studio_overrides, resolve_editable_theme,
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
    let commerce_create = match (&disk_files, &resolved.folder_slug) {
        (Some(files), Some(folder)) if resolved.is_active && resolved.editable => {
            let digest = compute_canonical_file_map_digest(files).0;
            crate::storage::theme::commerce_create_context(
                &state.db,
                &resolved.theme_id,
                folder,
                &digest,
            )
            .await?
        }
        _ => None,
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
            "commerce_create":commerce_create,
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

pub(crate) use crate::theme::refresh_active_theme_runtime;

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
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let input: PutFileBody = serde_json::from_slice(&body).map_err(|_| {
        ApiError::bad_request(
            "JSON payload must contain exactly one of `content` or `content_base64`.",
        )
    })?;
    let bytes = input.decode_bytes(&rel_path, MAX_REST_THEME_BINARY_BYTES, false)?;
    let actor = actor_from_session(&session);
    let outcome = match execute_single_theme_file_write(
        &state,
        &root.0,
        &theme_id,
        &rel_path,
        &bytes,
        Some(&headers),
        &actor,
    )
    .await
    {
        Ok(out) => out,
        Err(ThemeFileOpError::Api(err)) => return Err(err),
        Err(ThemeFileOpError::Validation(val)) => return Ok(validation_error_response(val)),
    };

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp_headers.insert(
        header::ETAG,
        HeaderValue::from_str(&outcome.etag).map_err(|_| ApiError::internal("Invalid ETag."))?,
    );
    Ok((
        if outcome.created {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        resp_headers,
        Json(serde_json::json!({
            "path": outcome.path,
            "etag": outcome.etag,
            "size": outcome.size,
            "created": outcome.created,
            "synced_block": outcome.synced_block,
            "is_active": outcome.is_active,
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
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let actor = actor_from_session(&session);
    let outcome = match execute_single_theme_file_delete(
        &state,
        &root.0,
        &theme_id,
        &rel_path,
        Some(&headers),
        &actor,
    )
    .await
    {
        Ok(out) => out,
        Err(ThemeFileOpError::Api(err)) => return Err(err),
        Err(ThemeFileOpError::Validation(val)) => return Ok(validation_error_response(val)),
    };

    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "deleted": true,
            "path": outcome.path,
            "is_active": outcome.is_active,
        })),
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
    let actor = actor_from_session(&session);
    let outcome = match execute_reload_theme(&state, &root.0, &theme_id, &actor).await {
        Ok(out) => out,
        Err(ThemeFileOpError::Api(err)) => return Err(err),
        Err(ThemeFileOpError::Validation(val)) => return Ok(validation_error_response(val)),
    };

    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "reloaded": true,
            "theme_id": outcome.theme_id,
            "folder_slug": outcome.folder_slug,
            "version": outcome.version,
            "is_active": outcome.is_active,
            "content_digest": outcome.content_digest,
            "display_warnings": display_warnings(&state, &outcome.warnings).await,
            "warnings": outcome.warnings,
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
