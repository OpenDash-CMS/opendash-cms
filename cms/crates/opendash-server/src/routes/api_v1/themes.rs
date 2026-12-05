use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path as RoutePath, State},
    http::{HeaderMap, StatusCode},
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
    package::MAX_THEME_FILE_HTTP_BODY_BYTES,
    routes::themes::{
        ThemeStoreRoot,
        file_editor::refresh_active_theme_runtime,
        file_editor_fs::ensure_writable,
    },
    storage::theme::{
        EditorAuditActor, compute_canonical_file_map_digest, create_folder_theme,
        delete_non_active_folder_theme, fork_theme_to_folder, resolve_editable_theme,
        sync_theme_metadata_after_disk_change,
    },
    theme::{ThemeValidationError, validate_theme_files_detailed},
};

use super::{ApiV1Error, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/themes", post(create_theme))
        .route("/api/v1/themes/{slug}", axum::routing::delete(delete_theme))
        .route("/api/v1/themes/{slug}/fork", post(fork_theme))
        .route(
            "/api/v1/themes/{slug}/files",
            get(super::themes_files::list_files),
        )
        .route(
            "/api/v1/themes/{slug}/files/batch",
            post(super::themes_files::batch_write_files)
                .layer(DefaultBodyLimit::max(MAX_THEME_FILE_HTTP_BODY_BYTES)),
        )
        .route(
            "/api/v1/themes/{slug}/files/{*path}",
            get(super::themes_files::read_file)
                .put(super::themes_files::put_file)
                .delete(super::themes_files::delete_file)
                .layer(DefaultBodyLimit::max(MAX_THEME_FILE_HTTP_BODY_BYTES)),
        )
        .route(
            "/api/v1/themes/{slug}/overrides/reset",
            post(super::themes_overrides::reset_overrides)
                .layer(DefaultBodyLimit::max(64 * 1024)),
        )
        .route("/api/v1/themes/{slug}/validate", post(validate_theme))
        .route("/api/v1/themes/{slug}/reload", post(reload_theme))
}

pub(super) fn actor_from_v1(session: &SessionContext) -> EditorAuditActor {
    EditorAuditActor {
        user_id: Some(session.user.id),
        actor_label: session.user.username.clone(),
        channel: "api_v1".to_owned(),
        token_id: session.token_id.clone(),
        token_prefix: session.token_prefix.clone(),
    }
}

pub(super) fn validation_err_v1(err: ThemeValidationError) -> ApiV1Error {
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
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/themes",
        StatusCode::CREATED,
    )
    .await;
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
        .ok_or_else(|| ApiError::conflict("The theme is not an on-disk folder theme."))?;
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
        return Err(ApiError::conflict("The theme ID in theme.json does not match.").into());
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
