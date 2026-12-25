//! Bearer-scoped REST v1 endpoints for installed plugin runtime operations
//! (settings, logs, jobs, and non-lifecycle custom actions).

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use opendash_core::{api_auth::ApiScope, hooks::ExecutionPrincipal};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{Role, require_admin_api_scope, require_admin_api_scope_for_mutation},
    error::ApiError,
    operations::AdmittedMutation,
    plugin::cron::{current_utc_secs, format_utc_rfc3339},
    routes::plugin::{PluginLogsQuery, PluginSettingsPutInput, maybe_spawn_projection_recompute},
    storage::{
        plugin::{list_owner_logs, list_plugin_jobs, resolve_editable_plugin, retry_plugin_job},
        settings::{
            get_plugin_manifest_for_settings, get_plugin_settings_redacted, put_plugin_settings,
        },
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

const MAX_PLUGIN_ACTION_BODY_BYTES: usize = 256 * 1024;
const MAX_PLUGIN_SETTINGS_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize, Default)]
struct JobsListQuery {
    #[serde(default)]
    status: Option<String>,
}

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/plugins/{slug}/settings",
            get(get_settings)
                .put(put_settings)
                .layer(DefaultBodyLimit::max(MAX_PLUGIN_SETTINGS_BODY_BYTES)),
        )
        .route("/api/v1/plugins/{slug}/logs", get(get_logs))
        .route("/api/v1/plugins/{slug}/jobs", get(get_jobs))
        .route(
            "/api/v1/plugins/{slug}/jobs/{job_id}/retry",
            post(retry_job),
        )
        .route(
            "/api/v1/plugins/{slug}/actions/{action}",
            post(run_action).layer(DefaultBodyLimit::max(MAX_PLUGIN_ACTION_BODY_BYTES)),
        )
}

async fn resolve_installed_plugin_id(
    state: &AppState,
    slug_or_id: &str,
) -> Result<(String, bool), ApiV1Error> {
    let plugins_root = state.coordinator.paths().plugins_dir();
    let resolved = resolve_editable_plugin(&state.db, &plugins_root, slug_or_id, false).await?;
    if !resolved.is_installed {
        return Err(ApiV1Error::not_found(
            "Plugin is not installed or registered in the database yet.",
        ));
    }
    Ok((resolved.plugin_id, resolved.enabled))
}

fn principal_for_role(role: Role) -> ExecutionPrincipal {
    match role {
        Role::Admin => ExecutionPrincipal::Admin,
        Role::Editor => ExecutionPrincipal::Editor,
    }
}

fn ensure_not_safe_mode(state: &AppState) -> Result<(), ApiV1Error> {
    if state.recovery.is_safe_mode() {
        return Err(ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "safe_mode",
            "Site is in Safe Mode; plugin runtime mutations are disabled.",
        ));
    }
    Ok(())
}

pub(crate) fn is_restricted_lifecycle_capability(cap: &str) -> bool {
    matches!(cap, "content_restore" | "content_purge")
}

async fn get_settings(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let (plugin_id, _) = resolve_installed_plugin_id(&state, &slug).await?;
    let manifest = get_plugin_manifest_for_settings(&state.db, &plugin_id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Plugin not found."))?;
    let snapshot =
        get_plugin_settings_redacted(&state.db, &plugin_id, &manifest.settings_schema).await?;
    let etag = HeaderValue::from_str(&format!("\"v{}\"", snapshot.version))
        .map_err(|_| ApiV1Error::from(ApiError::internal("Invalid ETag.")))?;
    Ok((
        StatusCode::OK,
        [
            (header::ETAG, etag),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        Json(snapshot),
    )
        .into_response())
}

async fn put_settings(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    payload: Result<Json<PluginSettingsPutInput>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = parse_if_match_version(&headers)?;
    let Json(input) = payload.map_err(|err| {
        if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiV1Error::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                "Plugin settings payload exceeds 64 KiB.",
            )
        } else {
            ApiV1Error::bad_request(format!("Invalid plugin settings JSON: {err}"))
        }
    })?;
    let (plugin_id, _) = resolve_installed_plugin_id(&state, &slug).await?;
    let manifest = get_plugin_manifest_for_settings(&state.db, &plugin_id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Plugin not found."))?;
    let outcome = put_plugin_settings(
        &state.db,
        state.plugin_manager.secrets_root(),
        &plugin_id,
        expected_version,
        &manifest.settings_schema,
        &input.values,
    )
    .await?;
    if outcome.changed {
        let _ = crate::storage::seo::request_sitemap_rebuild(&state.db).await;
        maybe_spawn_projection_recompute(
            &state.db,
            &state.plugin_manager,
            &state.hooks,
            &state.coordinator,
            &plugin_id,
        )
        .await;
    }
    state.hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event: opendash_core::hooks::HookEvent::SettingsAfterSave,
        principal: principal_for_role(actor.user.role),
        locale: None,
        type_key: None,
        payload: json!({
            "scope": "plugin",
            "plugin_id": &plugin_id,
            "version": outcome.snapshot.version,
        }),
        dispatch_depth: 0,
        lease,
    });
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/plugins/{slug}/settings"),
        StatusCode::OK,
    )
    .await;
    let etag = HeaderValue::from_str(&format!("\"v{}\"", outcome.snapshot.version))
        .map_err(|_| ApiV1Error::from(ApiError::internal("Invalid ETag.")))?;
    Ok((
        StatusCode::OK,
        [
            (header::ETAG, etag),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        Json(outcome.snapshot),
    )
        .into_response())
}

async fn get_logs(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(query): Query<PluginLogsQuery>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(ApiV1Error::bad_request("limit must be between 1 and 100."));
    }
    let (plugin_id, _) = resolve_installed_plugin_id(&state, &slug).await?;
    let items = list_owner_logs(
        &state.db,
        opendash_core::hooks::ExtensionOwnerKind::Plugin,
        &plugin_id,
        limit,
    )
    .await?;
    Ok(Json(json!({ "plugin_id": plugin_id, "items": items })))
}

async fn get_jobs(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(query): Query<JobsListQuery>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let status_filter = match query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(s @ ("pending" | "running" | "succeeded" | "failed")) => Some(s),
        Some(_) => return Err(ApiV1Error::bad_request("Invalid job status filter.")),
    };
    let (plugin_id, _) = resolve_installed_plugin_id(&state, &slug).await?;
    let items = list_plugin_jobs(&state.db, &plugin_id, status_filter, 50)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Plugin not found."))?;
    Ok(Json(json!({ "plugin_id": plugin_id, "items": items })))
}

async fn retry_job(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Path((slug, job_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    ensure_not_safe_mode(&state)?;
    let (plugin_id, _) = resolve_installed_plugin_id(&state, &slug).await?;
    let now_iso = format_utc_rfc3339(current_utc_secs());
    let job = retry_plugin_job(&state.db, &plugin_id, &job_id, &now_iso).await?;
    state.plugin_manager.job_wakeup().notify_one();
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/plugins/{slug}/jobs/{job_id}/retry"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({ "ok": true, "job": job })))
}

async fn run_action(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    Path((slug, action)): Path<(String, String)>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Response, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await?;
    ensure_not_safe_mode(&state)?;
    let input_val: Value = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes)
            .map_err(|e| ApiV1Error::bad_request(format!("Invalid action input JSON: {e}")))?
    };
    let (plugin_id, enabled) = resolve_installed_plugin_id(&state, &slug).await?;
    if !enabled {
        return Err(ApiV1Error::from(ApiError::conflict(
            "Plugin must be enabled before executing actions.",
        )));
    }
    let manifest = get_plugin_manifest_for_settings(&state.db, &plugin_id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Plugin not found."))?;
    let action_decl = manifest
        .action(&action)
        .ok_or_else(|| ApiV1Error::not_found(format!("Plugin action '{action}' not found.")))?;
    if action_decl
        .capabilities
        .iter()
        .any(|c| is_restricted_lifecycle_capability(c))
    {
        return Err(ApiV1Error::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Destructive lifecycle actions (content_restore / content_purge) require interactive confirmation in Admin UI.",
        ));
    }

    let correlation_id = format!(
        "v1act-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let maint_epoch = lease.maintenance_epoch();
    match state
        .plugin_manager
        .execute_plugin_action(
            &plugin_id,
            &action,
            &actor,
            input_val,
            &state.content_registry,
            &state.hooks,
            correlation_id,
            crate::plugin::lifecycle_confirmation::LifecycleActionOrigin::Generic,
            maint_epoch,
        )
        .await
    {
        Ok(outcome) => {
            if outcome.response.confirmation.is_some() {
                return Err(ApiV1Error::new(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "Lifecycle confirmation actions cannot be invoked via API v1.",
                ));
            }
            let had_committed = outcome.committed.is_some();
            state.hooks.enqueue_plugin_action_hooks(
                principal_for_role(actor.user.role),
                outcome.committed.as_ref(),
                lease,
            );
            if had_committed {
                maybe_spawn_projection_recompute(
                    &state.db,
                    &state.plugin_manager,
                    &state.hooks,
                    &state.coordinator,
                    &plugin_id,
                )
                .await;
            }
            record_bearer_audit(
                &state.db,
                &actor,
                "POST",
                &format!("/api/v1/plugins/{slug}/actions/{action}"),
                StatusCode::OK,
            )
            .await;
            Ok((
                StatusCode::OK,
                [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
                Json(outcome.response),
            )
                .into_response())
        }
        Err((status, resp)) => Ok((
            status,
            [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
            Json(resp),
        )
            .into_response()),
    }
}
