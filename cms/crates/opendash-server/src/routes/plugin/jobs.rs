use axum::{
    Json, Router,
    extract::{Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostPath,
    operations::AdmittedMutation,
    plugin::cron::{current_utc_secs, format_utc_rfc3339},
    storage::plugin::{list_plugin_jobs, retry_plugin_job},
};

#[derive(Debug, Deserialize)]
pub struct PluginJobsQuery {
    #[serde(default)]
    pub status: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/plugins/{id}/jobs", get(plugin_jobs_list))
        .route(
            "/api/admin/plugins/{id}/jobs/{job_id}/retry",
            post(plugin_job_retry),
        )
}

async fn plugin_jobs_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    Query(query): Query<PluginJobsQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let _admin = require_admin(&headers, &state.db).await?;
    let status_filter = match query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(s @ ("pending" | "running" | "succeeded" | "failed")) => Some(s),
        Some(_) => return Err(ApiError::bad_request("Invalid job status filter.")),
    };
    let items = list_plugin_jobs(&state.db, &id, status_filter, 50)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy plugin."))?;
    Ok(Json(json!({ "items": items })))
}

async fn plugin_job_retry(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath((id, job_id)): HostPath<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let _admin = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Hệ thống đang ở safe mode; không thể chạy lại job plugin.",
        ));
    }
    let now_iso = format_utc_rfc3339(current_utc_secs());
    let job = retry_plugin_job(&state.db, &id, &job_id, &now_iso).await?;
    state.plugin_manager.job_wakeup().notify_one();
    Ok(Json(json!({
        "ok": true,
        "job": job,
    })))
}
