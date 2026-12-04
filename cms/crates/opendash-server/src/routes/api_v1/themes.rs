use std::{collections::BTreeMap, fs};

use axum::{
    Extension, Json, Router,
    body::to_bytes,
    extract::{OriginalUri, Path as RoutePath, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope, require_api_scope_for_mutation},
    error::ApiError,
    operations::AdmittedMutation,
    package::V2_MAX_THEME_ASSET_TEXT_BYTES,
    package_fs::{read_bounded_owned_file, remove_file, sha256_hex},
    routes::themes::{
        ThemeStoreRoot,
        file_editor::refresh_active_theme_runtime,
        file_editor_fs::{
            check_preconditions, classify_file, ensure_safe_parent_dirs, ensure_writable,
            list_dir_entries, sanitize_rel_path, write_file_atomic,
        },
        file_editor_validation::{validate_delete_candidate, validate_put_candidate},
    },
    storage::theme::{
        BatchApplyError, BatchFileOp, EditorAuditActor, PreviewLoadError,
        apply_theme_files_batch, compute_canonical_file_map_digest, create_folder_theme,
        delete_non_active_folder_theme, fork_theme_to_folder,
        load_preview_active_theme_with_diagnostics, resolve_editable_theme,
        sync_theme_metadata_after_disk_change,
    },
    theme::{ThemeValidationError, validate_theme_files_detailed},
};

use super::{ApiV1Error, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/themes", post(create_theme))
        .route(
            "/api/v1/themes/{slug}",
            axum::routing::delete(delete_theme),
        )
        .route("/api/v1/themes/{slug}/fork", post(fork_theme))
        .route("/api/v1/themes/{slug}/files", get(list_files))
        .route("/api/v1/themes/{slug}/files/batch", post(batch_write_files))
        .route(
            "/api/v1/themes/{slug}/files/{*path}",
            get(read_file).put(put_file).delete(delete_file),
        )
        .route("/api/v1/themes/{slug}/validate", post(validate_theme))
        .route("/api/v1/themes/{slug}/reload", post(reload_theme))
        .route("/api/v1/themes/{slug}/preview", post(preview_theme_route))
}

fn actor_from_v1(session: &SessionContext) -> EditorAuditActor {
    EditorAuditActor {
        user_id: Some(session.user.id),
        actor_label: session.user.username.clone(),
        channel: "api_v1".to_owned(),
        token_id: session.token_id.clone(),
        token_prefix: session.token_prefix.clone(),
    }
}

fn validation_err_v1(err: ThemeValidationError) -> ApiV1Error {
    ApiV1Error::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "theme_validation_error",
        err.summary,
    )
    .with_details(json!({ "diagnostics": err.diagnostics }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateThemeBody {
    slug: String,
    name: Option<String>,
    description: Option<String>,
}

async fn create_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    Json(input): Json<CreateThemeBody>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await?;
    let audit_actor = actor_from_v1(&actor);
    let out = create_folder_theme(
        &state.db,
        &root.0,
        input.slug.trim(),
        input.name.as_deref(),
        input.description.as_deref(),
        &audit_actor,
    )
    .await?;
    record_bearer_audit(&state.db, &actor, "POST", "/api/v1/themes", StatusCode::CREATED).await;
    Ok((StatusCode::CREATED, Json(json!(out))))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ForkThemeBody {
    new_slug: String,
    name: Option<String>,
}

async fn fork_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(input): Json<ForkThemeBody>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await?;
    let audit_actor = actor_from_v1(&actor);
    let out = fork_theme_to_folder(
        &state.db,
        &root.0,
        &slug,
        input.new_slug.trim(),
        input.name.as_deref(),
        &audit_actor,
    )
    .await
    .map_err(|e| match e {
        Ok(val_err) => validation_err_v1(val_err),
        Err(api_err) => ApiV1Error::from(api_err),
    })?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/themes/{slug}/fork"),
        StatusCode::CREATED,
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!(out))))
}

async fn list_files(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
    let mut files = Vec::new();
    if let Some(ref dir) = resolved.theme_dir {
        let _guard = crate::package_fs::gate().read().await;
        list_dir_entries(dir, dir, resolved.folder_slug.as_deref(), 0, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
    }
    Ok(Json(json!({
        "theme_id": resolved.theme_id,
        "folder_slug": resolved.folder_slug,
        "is_active": resolved.is_active,
        "editable": resolved.editable,
        "readonly_reason": resolved.readonly_reason,
        "files": files,
    })))
}

async fn read_file(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let class = classify_file(&rel_path);
    if class.binary {
        return Err(ApiError::unsupported_media_type(
            "Không hỗ trợ đọc tệp nhị phân dạng text.",
        )
        .into());
    }
    let dir = resolved
        .theme_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Theme không hỗ trợ đọc tệp trực tiếp."))?;
    let _guard = crate::package_fs::gate().read().await;
    let target = dir.join(&rel_path);
    match fs::symlink_metadata(&target) {
        Ok(m) if m.file_type().is_symlink() || !m.is_file() => {
            return Err(ApiError::bad_request("Đường dẫn file theme không hợp lệ.").into());
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ApiV1Error::not_found("Không tìm thấy tệp theme."));
        }
        Err(e) => return Err(ApiError::internal(format!("Lỗi đọc file theme: {e}")).into()),
    }
    let cap = crate::theme::theme_entry_cap_and_allowlist(&rel_path)
        .map_err(ApiError::bad_request)?
        .min(V2_MAX_THEME_ASSET_TEXT_BYTES);
    let bytes = read_bounded_owned_file(dir, &target, cap)
        .ok_or_else(|| ApiError::bad_request("Tệp vượt quá giới hạn đọc text."))?;
    let content = String::from_utf8(bytes.clone())
        .map_err(|_| ApiError::unsupported_media_type("Tệp không phải UTF-8 hợp lệ."))?;
    let etag = format!("\"{}\"", sha256_hex(&bytes));
    Ok((
        [(header::ETAG, etag.clone())],
        Json(json!({
            "path": rel_path,
            "content": content,
            "size": bytes.len(),
            "etag": etag,
            "kind": class.kind,
            "editable": class.editable && resolved.editable,
        })),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PutFileBody {
    content: String,
}

async fn put_file(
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
    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        let _ = check_preconditions(&headers, &target)?;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let outcome = validate_put_candidate(
        sim_files,
        &rel_path,
        input.content.as_bytes(),
        &resolved.theme_id,
    )
    .map_err(validation_err_v1)?;

    let created;
    let new_etag;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = check_preconditions(&headers, &target)?.is_none();
        ensure_safe_parent_dirs(dir, &target)?;
        write_file_atomic(&target, input.content.as_bytes())?;
        new_etag = format!("\"{}\"", sha256_hex(input.content.as_bytes()));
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
            "size": input.content.len(),
            "created": created,
            "synced_block": outcome.synced_block,
            "is_active": is_active,
            "warnings": outcome.warnings,
        })),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchWriteBody {
    files: Vec<BatchFileOp>,
    #[serde(default)]
    message: Option<String>,
}

async fn batch_write_files(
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
    let out = apply_theme_files_batch(&state, &root.0, &slug, &input.files, &audit_actor)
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

async fn delete_file(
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
    validate_delete_candidate(&sim_files, &rel_path, &resolved.theme_id)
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

async fn validate_theme(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &slug, state.recovery.is_safe_mode()).await?;
    let dir = resolved
        .theme_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Theme không phải folder theme trên đĩa."))?;
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let (content_digest, _) = compute_canonical_file_map_digest(&files);
    match validate_theme_files_detailed(files) {
        Ok(pkg) => Ok(Json(json!({
            "valid": true,
            "theme_id": pkg.manifest.theme_id,
            "version": pkg.manifest.version,
            "content_digest": content_digest,
            "warnings": pkg.warnings,
            "diagnostics": [],
        }))),
        Err(err) => Ok(Json(json!({
            "valid": false,
            "summary": err.summary,
            "diagnostics": err.diagnostics,
        }))),
    }
}

async fn reload_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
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
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let pkg = validate_theme_files_detailed(files).map_err(validation_err_v1)?;
    if pkg.manifest.theme_id != resolved.theme_id {
        return Err(ApiError::conflict("Theme ID trong theme.json không khớp.").into());
    }
    let audit_actor = actor_from_v1(&actor);
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            folder_slug,
            Some((&pkg, &file_digests, &content_digest)),
            &audit_actor,
            "theme_reload",
            None,
        )
        .await?
    };
    refresh_active_theme_runtime(&state, is_active).await;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/themes/{slug}/reload"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({
        "reloaded": true,
        "theme_id": resolved.theme_id,
        "folder_slug": folder_slug,
        "version": pkg.manifest.version,
        "is_active": is_active,
        "content_digest": content_digest,
        "warnings": pkg.warnings,
    })))
}

async fn delete_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ThemeCodeWrite,
    )
    .await?;
    delete_non_active_folder_theme(&state.db, &root.0, &slug).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "DELETE",
        &format!("/api/v1/themes/{slug}"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({ "deleted": true, "slug": slug })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewRouteBody {
    route: String,
    #[serde(default)]
    locale: Option<String>,
}

async fn preview_theme_route(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(input): Json<PreviewRouteBody>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let route = input.route.trim();
    if !route.starts_with('/') {
        return Err(ApiV1Error::bad_request("`route` phải bắt đầu bằng `/`."));
    }
    let lower = route.to_ascii_lowercase();
    if lower.starts_with("/api/")
        || lower == "/api"
        || lower.starts_with("/admin/")
        || lower == "/admin"
        || lower.starts_with("/mcp")
        || lower.starts_with("/oauth/")
        || lower.starts_with("/.well-known/")
    {
        return Err(ApiV1Error::bad_request(
            "Không được preview các đường dẫn hệ thống.",
        ));
    }

    let preview_theme = load_preview_active_theme_with_diagnostics(&root.0, &slug)
        .await
        .map_err(|e| match e {
            PreviewLoadError::Api(err) => ApiV1Error::from(err),
            PreviewLoadError::Validation(val) => validation_err_v1(val),
        })?;

    let resp = crate::routes::seo::render_public_route_with_preview_theme(
        &state,
        root,
        &headers,
        route,
        input.locale.as_deref(),
        preview_theme,
    )
    .await?;

    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html; charset=utf-8")
        .to_owned();
    let mut resp_headers = BTreeMap::new();
    for (k, v) in resp.headers() {
        if let Ok(val) = v.to_str() {
            resp_headers.insert(k.as_str().to_owned(), val.to_owned());
        }
    }
    let body_bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .map_err(|e| ApiError::internal(format!("Preview body read error: {e}")))?;
    let html = String::from_utf8_lossy(&body_bytes).into_owned();

    Ok(Json(json!({
        "status": status,
        "content_type": content_type,
        "html": html,
        "headers": resp_headers,
        "warnings": [],
    })))
}
