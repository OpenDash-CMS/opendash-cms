//! Admin HTTP handlers for editing, scaffolding, validating, and reloading folder plugins.

use axum::{
    Json,
    extract::{OriginalUri, Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::{AdmittedMutation, MutationLease},
    routes::themes::{
        binary_payload::parse_base64_encoding_param,
        file_editor_fs::{actor_from_session, reject_encoded_traversal},
    },
    state::AppState,
    storage::plugin::{
        PluginBatchFileOp, PluginPutFileBody, apply_plugin_files_batch, create_folder_plugin,
        delete_plugin_text_file, list_plugin_dir_files, read_plugin_file_payload,
        refresh_plugin_runtime, reload_plugin_from_disk, resolve_editable_plugin,
        sanitize_plugin_rel_path, validate_plugin_on_disk, write_plugin_file_bytes,
    },
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatePluginBody {
    pub slug: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub template: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchPluginFilesBody {
    pub files: Vec<PluginBatchFileOp>,
}

pub async fn create_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreatePluginBody>,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let actor = actor_from_session(&session);
    let root = state.coordinator.paths().plugins_dir();
    let out = create_folder_plugin(
        &state,
        &root,
        &body.slug,
        body.name.as_deref(),
        body.description.as_deref(),
        body.template.as_deref(),
        &actor,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(out)).into_response())
}

pub async fn list_files(
    State(state): State<AppState>,
    RoutePath(id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let root = state.coordinator.paths().plugins_dir();
    let resolved =
        resolve_editable_plugin(&state.db, &root, &id, state.recovery.is_safe_mode()).await?;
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
    }))
    .into_response())
}

#[derive(Debug, Deserialize)]
pub struct ReadPluginFileQuery {
    #[serde(default)]
    pub encoding: Option<String>,
}

pub async fn read_file(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    RoutePath((id, raw_path)): RoutePath<(String, String)>,
    Query(query): Query<ReadPluginFileQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    reject_encoded_traversal(uri.path())?;
    let force_base64 = parse_base64_encoding_param(query.encoding.as_deref())?;
    let rel_path = sanitize_plugin_rel_path(&raw_path)?;
    let root = state.coordinator.paths().plugins_dir();
    let resolved =
        resolve_editable_plugin(&state.db, &root, &id, state.recovery.is_safe_mode()).await?;
    let payload = read_plugin_file_payload(
        &resolved,
        &rel_path,
        force_base64,
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES,
        false,
    )
    .await?;
    Ok(([(header::ETAG, payload.etag)], Json(payload.json)).into_response())
}

pub async fn put_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    RoutePath((id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<PluginPutFileBody>,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    reject_encoded_traversal(uri.path())?;
    let rel_path = sanitize_plugin_rel_path(&raw_path)?;
    let bytes = body.decode_bytes(
        &rel_path,
        crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES,
        false,
    )?;
    let actor = actor_from_session(&session);
    let root = state.coordinator.paths().plugins_dir();
    let out = write_plugin_file_bytes(
        &state,
        &root,
        &id,
        &rel_path,
        &bytes,
        Some(&headers),
        &actor,
    )
    .await?;
    Ok(([(header::ETAG, out.etag.clone())], Json(out)).into_response())
}

pub async fn batch_files(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    RoutePath(id): RoutePath<String>,
    headers: HeaderMap,
    Json(body): Json<BatchPluginFilesBody>,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let actor = actor_from_session(&session);
    let root = state.coordinator.paths().plugins_dir();
    let out = apply_plugin_files_batch(&state, &root, &id, &body.files, &actor).await?;
    Ok(Json(out).into_response())
}

pub async fn delete_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    RoutePath((id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    reject_encoded_traversal(uri.path())?;
    let rel_path = sanitize_plugin_rel_path(&raw_path)?;
    let actor = actor_from_session(&session);
    let root = state.coordinator.paths().plugins_dir();
    let out =
        delete_plugin_text_file(&state, &root, &id, &rel_path, Some(&headers), &actor).await?;
    Ok(Json(out).into_response())
}

pub async fn validate_plugin(
    State(state): State<AppState>,
    RoutePath(id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &state.db).await?;
    let root = state.coordinator.paths().plugins_dir();
    let out = validate_plugin_on_disk(&state, &root, &id).await?;
    Ok(Json(out).into_response())
}

pub async fn reload_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    RoutePath(id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let actor = actor_from_session(&session);
    let root = state.coordinator.paths().plugins_dir();
    let out = reload_plugin_from_disk(&state, &root, &id, &actor).await?;
    Ok(Json(out).into_response())
}

pub(crate) async fn list_plugins_enriched(state: &AppState) -> ApiResult<Vec<Value>> {
    let items = state
        .plugin_manager
        .list_plugins()
        .await
        .map_err(ApiError::internal)?;
    let root = state.coordinator.paths().plugins_dir();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let mut val =
            crate::routes::themes::package_lifecycle::extend_plugin_view(&state.db, &root, &item)
                .await?;
        let editable = match val.get("source_origin").and_then(Value::as_str) {
            Some(origin) => origin == "folder",
            None => item.source_kind == "folder",
        };
        val["editable"] = json!(editable);
        out.push(val);
    }
    Ok(out)
}

pub(crate) async fn toggle_plugin_state(
    state: &AppState,
    id_or_slug: &str,
    enable: bool,
    lease: MutationLease,
) -> ApiResult<Value> {
    let root = state.coordinator.paths().plugins_dir();
    let resolved =
        resolve_editable_plugin(&state.db, &root, id_or_slug, state.recovery.is_safe_mode())
            .await?;
    let plugin_id = resolved.plugin_id.clone();
    if enable {
        match state
            .plugin_manager
            .enable_plugin_cas(&plugin_id, None)
            .await
        {
            Ok(_) => {}
            Err(crate::storage::plugin::PluginStorageError::NotFound(_)) => {
                let slug = resolved
                    .folder_slug
                    .as_deref()
                    .ok_or_else(|| ApiError::not_found("Plugin not found."))?;
                crate::storage::plugin::activate_folder_plugin(&state.db, &root, slug, true)
                    .await
                    .map_err(ApiError::unprocessable)?;
            }
            Err(err) => return Err(super::map_plugin_storage_err(err)),
        }
    } else {
        state
            .plugin_manager
            .disable_plugin_cas(&plugin_id, None)
            .await
            .map_err(super::map_plugin_storage_err)?;
    }
    refresh_plugin_runtime(state).await?;
    let event = if enable {
        opendash_core::hooks::HookEvent::PluginAfterEnable
    } else {
        opendash_core::hooks::HookEvent::PluginAfterDisable
    };
    let summary = state
        .plugin_manager
        .get_plugin(&plugin_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Plugin not installed."))?;
    state.hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event,
        principal: opendash_core::hooks::ExecutionPrincipal::Admin,
        locale: None,
        type_key: None,
        payload: json!({ "plugin_id": &plugin_id, "cas_version": summary.cas_version }),
        dispatch_depth: 0,
        lease,
    });
    if enable {
        super::maybe_spawn_projection_recompute(
            &state.db,
            &state.plugin_manager,
            &state.hooks,
            &state.coordinator,
            &plugin_id,
        )
        .await;
    }
    crate::routes::themes::package_lifecycle::extend_plugin_view(&state.db, &root, &summary).await
}
