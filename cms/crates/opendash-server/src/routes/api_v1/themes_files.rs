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
    auth::{require_api_scope, require_api_scope_for_mutation},
    error::ApiError,
    operations::AdmittedMutation,
    package_fs::{remove_file, sha256_hex},
    routes::themes::{
        ThemeStoreRoot,
        binary_payload::{
            MAX_REST_THEME_BINARY_BYTES, PutFileBody, parse_base64_encoding_param,
            read_theme_file_payload,
        },
        file_editor::refresh_active_theme_runtime,
        file_editor_fs::{
            apply_override_shadow_flags, check_preconditions, ensure_safe_parent_dirs,
            ensure_writable, list_dir_entries, sanitize_rel_path, write_file_atomic,
        },
        file_editor_validation::{
            validate_delete_candidate_with_extra_loader, validate_put_candidate_with_extra_loader,
        },
    },
    storage::theme::{
        BatchApplyError, BatchFileOp, apply_theme_files_batch_with_binary_limit,
        load_override_warning_for_write, load_theme_studio_overrides, resolve_editable_theme,
        sync_theme_metadata_after_disk_change,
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
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
    let (folder_slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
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
    let mut outcome = validate_put_candidate_with_extra_loader(
        sim_files,
        &rel_path,
        &bytes,
        &resolved.theme_id,
        &extra_loader,
    )
    .map_err(validation_err_v1)?;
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
        let sync_pkg = crate::routes::themes::file_editor::load_syncable_disk_pkg(dir)?;
        let audit_actor = actor_from_v1(&actor);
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
            folder_slug,
            pkg_ref,
            &audit_actor,
            action,
            Some(&rel_path),
        )
        .await?;
    }
    refresh_active_theme_runtime(&state, is_active).await;
    let status = if created {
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
            "path": rel_path,
            "etag": new_etag,
            "size": bytes.len(),
            "created": created,
            "synced_block": outcome.synced_block,
            "is_active": is_active,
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
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
    let (folder_slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    if rel_path == "theme.json" {
        return Err(ApiError::conflict("Không thể xóa theme.json.").into());
    }
    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        if !target.exists() {
            return Err(ApiV1Error::not_found("Không tìm thấy tệp theme."));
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
    validate_delete_candidate_with_extra_loader(
        &sim_files,
        &rel_path,
        &resolved.theme_id,
        &extra_loader,
    )
    .map_err(validation_err_v1)?;

    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        if !target.exists() {
            return Err(ApiV1Error::not_found("Không tìm thấy tệp theme."));
        }
        let _ = check_preconditions(&headers, &target)?;
        remove_file(&target).map_err(crate::package_fs::io_error)?;
        let sync_pkg = crate::routes::themes::file_editor::load_syncable_disk_pkg(dir)?;
        let audit_actor = actor_from_v1(&actor);
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            folder_slug,
            pkg_ref,
            &audit_actor,
            "theme_file_delete",
            Some(&rel_path),
        )
        .await?;
    }
    refresh_active_theme_runtime(&state, is_active).await;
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
        "path": rel_path,
        "is_active": is_active,
    })))
}
