use crate::l10n::host_extractors::HostPath;
use std::sync::{Arc, OnceLock};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use opendash_core::plugin::PluginManifest;
use serde_json::json;
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    plugin::{
        PluginManager,
        cron::{InFlightCronGuard, execute_cron_job_with_lease},
    },
    storage::plugin::{get_plugin_cron_manifest, list_plugin_cron_status},
};

static CRON_GUARD: OnceLock<InFlightCronGuard> = OnceLock::new();

pub fn global_cron_guard() -> InFlightCronGuard {
    CRON_GUARD.get_or_init(InFlightCronGuard::default).clone()
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/plugins/{id}/cron", get(plugin_cron_list))
        .route(
            "/api/admin/plugins/{id}/cron/{job_id}/run",
            post(plugin_cron_run),
        )
}

async fn plugin_cron_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let _admin = require_admin(&headers, &db).await?;
    let items = list_plugin_cron_status(&db, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy plugin."))?;
    Ok(Json(json!({ "items": items })))
}

async fn plugin_cron_run(
    AdmittedMutation(lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    headers: HeaderMap,
    HostPath((id, job_id)): HostPath<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let _admin = require_admin_with_csrf(&headers, &db).await?;
    let row = get_plugin_cron_manifest(&db, &id).await?;
    let Some((enabled, manifest_json)) = row else {
        return Err(ApiError::not_found("Không tìm thấy plugin."));
    };
    if !enabled {
        return Err(ApiError::conflict("The plugin is disabled."));
    }
    let manifest = PluginManifest::from_json_str(&manifest_json)
        .map_err(|e| ApiError::internal(format!("Manifest không hợp lệ: {e}")))?;
    let Some(job) = manifest.cron.into_iter().find(|j| j.id == job_id) else {
        return Err(ApiError::not_found("The cron job was not found."));
    };

    let guard = global_cron_guard();
    let Some(_token) = guard.try_acquire(&id, &job.id).await else {
        return Err(ApiError::conflict("This cron job is already running."));
    };

    match execute_cron_job_with_lease(&db, &plugins, &lease, &id, &job.id, &job.schedule).await {
        Ok(resp) => Ok(Json(json!({
            "ok": resp.success,
            "job_id": job.id,
            "data": resp.data,
            "error": resp.error,
            "correlation_id": resp.correlation_id,
        }))),
        Err(err) => Err(ApiError::unprocessable(err)),
    }
}
