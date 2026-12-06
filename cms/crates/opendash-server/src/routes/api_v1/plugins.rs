//! Public REST v1 endpoints (`/api/v1/plugins/*`) for bearer-scoped plugin authoring.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, OriginalUri, Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    auth::{require_admin_api_scope, require_admin_api_scope_for_mutation},
    operations::AdmittedMutation,
    routes::plugin::{
        file_editor::{BatchPluginFilesBody, CreatePluginBody, ReadPluginFileQuery},
        list_plugins_enriched, toggle_plugin_state,
    },
    routes::themes::{
        binary_payload::parse_base64_encoding_param,
        file_editor_fs::reject_encoded_traversal,
    },
    state::AppState,
    storage::plugin::{
        PluginPutFileBody, apply_plugin_files_batch_with_binary_limit, create_folder_plugin,
        delete_plugin_text_file, list_plugin_dir_files, read_plugin_file_payload,
        reload_plugin_from_disk, resolve_editable_plugin, sanitize_plugin_rel_path,
        validate_plugin_on_disk, write_plugin_file_bytes,
    },
};

use super::{ApiV1Error, record_bearer_audit, themes::actor_from_v1};

const MAX_PLUGIN_BATCH_BODY: usize = 6 * 1024 * 1024;
const MAX_PLUGIN_SINGLE_FILE_BODY: usize = 12 * 1024 * 1024;

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/plugins", get(list_plugins).post(create_plugin))
        .route("/api/v1/plugins/{slug}/files", get(list_files))
        .route(
            "/api/v1/plugins/{slug}/files/batch",
            post(batch_files).layer(DefaultBodyLimit::max(MAX_PLUGIN_BATCH_BODY)),
        )
        .route(
            "/api/v1/plugins/{slug}/files/{*path}",
            get(read_file)
                .put(put_file)
                .delete(delete_file)
                .layer(DefaultBodyLimit::max(MAX_PLUGIN_SINGLE_FILE_BODY)),
        )
        .route("/api/v1/plugins/{slug}/validate", post(validate_plugin))
        .route("/api/v1/plugins/{slug}/reload", post(reload_plugin))
        .route("/api/v1/plugins/{slug}/enable", post(enable_plugin))
        .route("/api/v1/plugins/{slug}/disable", post(disable_plugin))
}

async fn list_plugins(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let items = list_plugins_enriched(&state).await?;
    Ok(Json(json!({ "items": items })))
}

async fn create_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreatePluginBody>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    let audit_actor = actor_from_v1(&actor);
    let root = state.coordinator.paths().plugins_dir();
    let out = create_folder_plugin(
        &state,
        &root,
        &body.slug,
        body.name.as_deref(),
        body.description.as_deref(),
        body.template.as_deref(),
        &audit_actor,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/plugins",
        StatusCode::CREATED,
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!(out))))
}

async fn list_files(
    State(state): State<AppState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let root = state.coordinator.paths().plugins_dir();
    let resolved =
        resolve_editable_plugin(&state.db, &root, &slug, state.recovery.is_safe_mode()).await?;
    let mut files = Vec::new();
    if let Some(ref dir) = resolved.plugin_dir {
        let _guard = crate::package_fs::gate().read().await;
        files = list_plugin_dir_files(dir)?;
    }
    Ok(Json(json!({
        "plugin_id": resolved.plugin_id,
        "folder_slug": resolved.folder_slug,
        "enabled": resolved.enabled,
        "editable": resolved.writable,
        "readonly_reason": resolved.readonly_reason,
        "files": files,
    })))
}

async fn read_file(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    Query(query): Query<ReadPluginFileQuery>,
    headers: HeaderMap,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    reject_encoded_traversal(uri.path())?;
    let force_base64 = parse_base64_encoding_param(query.encoding.as_deref())?;
    let rel_path = sanitize_plugin_rel_path(&raw_path)?;
    let root = state.coordinator.paths().plugins_dir();
    let resolved =
        resolve_editable_plugin(&state.db, &root, &slug, state.recovery.is_safe_mode()).await?;
    let file = read_plugin_file_payload(
        &resolved,
        &rel_path,
        force_base64,
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES,
        false,
    )
    .await?;
    Ok(([(header::ETAG, file.etag)], Json(file.json)))
}

async fn put_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<PluginPutFileBody>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    reject_encoded_traversal(uri.path())?;
    let rel_path = sanitize_plugin_rel_path(&raw_path)?;
    let bytes = body.decode_bytes(
        &rel_path,
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES,
        false,
    )?;
    let audit_actor = actor_from_v1(&actor);
    let root = state.coordinator.paths().plugins_dir();
    let out = write_plugin_file_bytes(
        &state,
        &root,
        &slug,
        &rel_path,
        &bytes,
        Some(&headers),
        &audit_actor,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/plugins/{slug}/files/{rel_path}"),
        StatusCode::OK,
    )
    .await;
    Ok(([(header::ETAG, out.etag.clone())], Json(json!(out))))
}

async fn batch_files(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(body): Json<BatchPluginFilesBody>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    let audit_actor = actor_from_v1(&actor);
    let root = state.coordinator.paths().plugins_dir();
    let out = apply_plugin_files_batch_with_binary_limit(
        &state,
        &root,
        &slug,
        &body.files,
        &audit_actor,
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES,
        false,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/plugins/{slug}/files/batch"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!(out)))
}

async fn delete_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    RoutePath((slug, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    reject_encoded_traversal(uri.path())?;
    let rel_path = sanitize_plugin_rel_path(&raw_path)?;
    let audit_actor = actor_from_v1(&actor);
    let root = state.coordinator.paths().plugins_dir();
    let out = delete_plugin_text_file(
        &state,
        &root,
        &slug,
        &rel_path,
        Some(&headers),
        &audit_actor,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "DELETE",
        &format!("/api/v1/plugins/{slug}/files/{rel_path}"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!(out)))
}

async fn validate_plugin(
    State(state): State<AppState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let root = state.coordinator.paths().plugins_dir();
    let out = validate_plugin_on_disk(&state, &root, &slug).await?;
    Ok(Json(json!(out)))
}

async fn reload_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    let audit_actor = actor_from_v1(&actor);
    let root = state.coordinator.paths().plugins_dir();
    let out = reload_plugin_from_disk(&state, &root, &slug, &audit_actor).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/plugins/{slug}/reload"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!(out)))
}

async fn enable_plugin(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    let val = toggle_plugin_state(&state, &slug, true, lease).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/plugins/{slug}/enable"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(val))
}

async fn disable_plugin(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    let val = toggle_plugin_state(&state, &slug, false, lease).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/plugins/{slug}/disable"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(val))
}
