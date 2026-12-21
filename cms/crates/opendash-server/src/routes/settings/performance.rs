use super::*;
use crate::routes::contact::ExpectedListenerOrigin;
use axum::Extension;
use opendash_engine::{
    page_cache::policy::Snapshot,
    storage::settings::performance::{self, Change},
};

pub async fn private(mut resp: Response) -> Response {
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}
pub(crate) fn require_writable(state: &AppState) -> ApiResult<()> {
    if state.recovery.is_safe_mode()
        || state.coordinator.is_maintenance_active()
        || !state.full_page_cache.writable()
    {
        return Err(ApiError::service_unavailable(
            "Performance changes are paused.",
        ));
    }
    Ok(())
}
pub(crate) async fn snapshot(
    state: &AppState,
    listener: Option<&ExpectedListenerOrigin>,
) -> Snapshot {
    let cache = &state.full_page_cache;
    let mut reasons = Vec::new();
    if crate::dev_mode::DevOverlayConfig::global()
        .as_ref()
        .is_some_and(|d| d.is_dev_enabled())
    {
        reasons.push("dev");
    }
    if cache.status().is_ok() {
        if cache.observe(&state.db).await.is_err() {
            reasons.push("check_failed");
        }
        if let Err(reason) =
            crate::routes::public_content::page_cache::site_check(state, listener).await
        {
            reasons.push(reason);
        }
    }
    cache.maintenance(state.coordinator.current_maintenance_epoch());
    cache.snapshot(
        state.recovery.is_safe_mode(),
        state.coordinator.is_maintenance_active(),
        reasons,
    )
}
async fn response(
    state: &AppState,
    listener: Option<Extension<ExpectedListenerOrigin>>,
) -> Response {
    let snap = snapshot(state, listener.as_ref().map(|e| &e.0)).await;
    if snap.blocked_by.contains(&"config_unavailable") {
        return (StatusCode::SERVICE_UNAVAILABLE,Json(json!({"code":"performance.config_unavailable","can_edit":false,"can_clear":false,"blocked_by":snap.blocked_by}))).into_response();
    }
    let mut headers = no_store_headers(None);
    headers.insert(
        header::ETAG,
        HeaderValue::from_str(&format!("\"performance-{}\"", snap.revision)).unwrap(),
    );
    (headers, Json(snap)).into_response()
}
pub async fn get(
    State(state): State<AppState>,
    listener: Option<Extension<ExpectedListenerOrigin>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    Ok(response(&state, listener).await)
}
pub async fn put(
    State(state): State<AppState>,
    listener: Option<Extension<ExpectedListenerOrigin>>,
    headers: HeaderMap,
    input: Result<Json<Change>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    let Json(change) = input.map_err(|_| ApiError::bad_request("Invalid cache settings."))?;
    let raw = headers
        .get(header::IF_MATCH)
        .ok_or_else(|| ApiError::precondition_required("If-Match required."))?;
    let expected = raw
        .to_str()
        .ok()
        .and_then(|s| s.strip_prefix("\"performance-"))
        .and_then(|s| s.strip_suffix('"'))
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| ApiError::precondition_failed("Invalid configuration revision."))?;
    let lease = state.coordinator.admit_mutation()?;
    require_writable(&state)?;
    let worker = state.clone();
    tokio::spawn(async move {
        let _lease = lease;
        let _lock = worker.full_page_cache.writer.lock().await;
        require_writable(&worker)?;
        let (old, new) =
            performance::save(&worker.db, expected, change, &worker.full_page_cache).await?;
        if old != new {
            crate::updates::write_updates_activity_log(
                &worker,
                Some(&actor),
                None,
                "settings.performance_updated",
                "settings",
                Some("performance"),
                None,
                "ok",
                200,
                Some(json!({"before":old,"after":new}).to_string()),
            )
            .await;
        }
        Ok::<_, ApiError>(())
    })
    .await
    .map_err(|_| ApiError::internal("Performance write interrupted."))??;
    Ok(response(&state, listener).await)
}
