use axum::{
    Extension, Json,
    extract::{OriginalUri, Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode, header},
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{require_admin_api_scope, require_api_scope, require_api_scope_for_mutation},
    error::ApiError,
    operations::AdmittedMutation,
    package_fs::{AssetReadError, read_unhashed_theme_asset},
    routes::themes::{
        ThemeStoreRoot,
        binary_payload::{
            MAX_REST_THEME_BINARY_BYTES, PutFileBody, parse_base64_encoding_param,
            read_theme_file_payload,
        },
        file_editor_fs::{apply_override_shadow_flags, list_dir_entries, sanitize_rel_path},
        file_editor_helpers::{
            ThemeFileOpError, execute_single_theme_file_delete, execute_single_theme_file_write,
        },
    },
    storage::theme::{
        BatchApplyError, BatchFileOp, apply_theme_files_batch_with_binary_limit,
        load_theme_studio_overrides, resolve_editable_theme,
    },
};

use super::{
    ApiV1Error, record_bearer_audit,
    themes::{actor_from_v1, validation_err_v1},
};

#[derive(Deserialize)]
pub(super) struct ReadFileQuery {
    #[serde(default)]
    pub encoding: Option<String>,
}

pub(super) async fn list_files(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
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
    Ok(Json(json!({
        "theme_id": resolved.theme_id,
        "folder_slug": resolved.folder_slug,
        "is_active": resolved.is_active,
        "editable": resolved.editable,
        "readonly_reason": resolved.readonly_reason,
        "active_studio_overrides": override_map.active_overrides,
        "files": files,
    })))
}

pub(super) async fn read_file(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    Query(query): Query<ReadFileQuery>,
    headers: HeaderMap,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let force_base64 = parse_base64_encoding_param(query.encoding.as_deref())?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let dir = resolved
        .theme_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("The theme does not support reading files directly."))?;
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
    Ok(([(header::ETAG, payload.etag)], Json(payload.json)))
}

pub(super) async fn read_asset(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> Result<axum::response::Response, ApiV1Error> {
    use axum::{http::HeaderValue, response::IntoResponse};

    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    crate::routes::themes::file_editor_fs::reject_encoded_traversal(uri.path())?;
    let trimmed = raw_path.trim_start_matches('/');
    let rel_path = if trimmed.starts_with("assets/") {
        trimmed.to_owned()
    } else {
        format!("assets/{trimmed}")
    };
    opendash_core::backup::validate_safe_relative_key(&rel_path).map_err(ApiError::bad_request)?;
    let mime = crate::theme::theme_asset_mime(&rel_path)
        .ok_or_else(|| ApiV1Error::not_found("Unsupported or unknown theme asset type."))?;
    let max_bytes = crate::theme::theme_entry_cap_and_allowlist(&rel_path)
        .map_err(|_| ApiV1Error::not_found("Disallowed theme asset path."))?;

    let direct_dir = root.0.join(&slug);
    let folder_slug = if opendash_core::package_storage::valid_package_slug(&slug)
        && direct_dir.is_dir()
        && crate::secrets::ensure_no_reparse_or_symlink(&direct_dir).is_ok()
    {
        slug
    } else {
        let resolved =
            resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode())
                .await?;
        resolved
            .folder_slug
            .ok_or_else(|| ApiV1Error::not_found("Theme folder not found."))?
    };

    let bytes = {
        let _guard = crate::package_fs::gate().read().await;
        read_unhashed_theme_asset(&root.0, &folder_slug, &rel_path, max_bytes).map_err(
            |e| match e {
                AssetReadError::NotFound => ApiV1Error::not_found("Theme asset not found."),
                AssetReadError::TooLarge => {
                    ApiV1Error::bad_request("Theme asset exceeds maximum allowed size.")
                }
                AssetReadError::Forbidden | AssetReadError::Io => ApiV1Error::new(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "Cannot read theme asset.",
                ),
            },
        )?
    };

    let mut resp = (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    )
        .into_response();
    if mime == "image/svg+xml" {
        resp.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
        );
    } else if mime.starts_with("font/") {
        resp.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
    }
    Ok(resp)
}

pub(super) async fn put_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
    Json(input): Json<PutFileBody>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let bytes = input.decode_bytes(&rel_path, MAX_REST_THEME_BINARY_BYTES, false)?;
    let audit_actor = actor_from_v1(&actor);
    let outcome = execute_single_theme_file_write(
        &state,
        &root.0,
        &slug,
        &rel_path,
        &bytes,
        Some(&headers),
        &audit_actor,
    )
    .await
    .map_err(|e| match e {
        ThemeFileOpError::Api(err) => ApiV1Error::from(err),
        ThemeFileOpError::Validation(val) => validation_err_v1(val),
    })?;
    let status = if outcome.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/themes/{slug}/files/{rel_path}"),
        status,
    )
    .await;
    Ok((
        status,
        Json(json!({
            "path": outcome.path,
            "etag": outcome.etag,
            "size": outcome.size,
            "created": outcome.created,
            "synced_block": outcome.synced_block,
            "is_active": outcome.is_active,
            "warnings": outcome.warnings,
        })),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BatchWriteBody {
    pub files: Vec<BatchFileOp>,
    #[serde(default)]
    pub message: Option<String>,
}

pub(super) async fn batch_write_files(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(input): Json<BatchWriteBody>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await?;
    crate::routes::themes::file_editor_helpers::reject_retired_header(&headers)?;
    let _ = input.message;
    let audit_actor = actor_from_v1(&actor);
    let out = apply_theme_files_batch_with_binary_limit(
        &state,
        &root.0,
        &slug,
        &input.files,
        &audit_actor,
        MAX_REST_THEME_BINARY_BYTES,
    )
    .await
    .map_err(|e| match e {
        BatchApplyError::Api(err) => ApiV1Error::from(err),
        BatchApplyError::Validation(val) => validation_err_v1(val),
    })?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/themes/{slug}/files/batch"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!(out)))
}

pub(super) async fn delete_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let audit_actor = actor_from_v1(&actor);
    let outcome = execute_single_theme_file_delete(
        &state,
        &root.0,
        &slug,
        &rel_path,
        Some(&headers),
        &audit_actor,
    )
    .await
    .map_err(|e| match e {
        ThemeFileOpError::Api(err) => ApiV1Error::from(err),
        ThemeFileOpError::Validation(val) => validation_err_v1(val),
    })?;
    record_bearer_audit(
        &state.db,
        &actor,
        "DELETE",
        &format!("/api/v1/themes/{slug}/files/{rel_path}"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({
        "deleted": true,
        "path": outcome.path,
        "is_active": outcome.is_active,
    })))
}
