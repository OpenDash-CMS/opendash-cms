use super::*;
use opendash_engine::storage::settings::media_performance::{self as store, Record, Settings};

pub async fn private(mut resp: Response) -> Response {
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    resp
}
fn response(state: &AppState, tab: &str, r: Record) -> ApiResult<Response> {
    let mut h = no_store_headers(None);
    h.insert(
        header::ETAG,
        HeaderValue::from_str(&format!("\"media-{tab}-{}\"", r.revision))
            .map_err(|_| ApiError::internal("Invalid revision."))?,
    );
    let mut value =
        serde_json::to_value(&r).map_err(|_| ApiError::internal("Invalid configuration."))?;
    let snap = state.full_page_cache.snapshot(
        state.recovery.is_safe_mode(),
        state.coordinator.is_maintenance_active(),
        vec![],
    );
    value["defaults"] = json!(Settings::defaults(tab)?);
    value["source"] = json!(if r.revision == 0 { "default" } else { "site" });
    value["can_edit"] = json!(snap.can_edit);
    value["blocked_by"] = json!(snap.blocked_by);
    Ok((h, Json(value)).into_response())
}
pub async fn get(
    State(state): State<AppState>,
    HostPath(tab): HostPath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    response(&state, &tab, store::load(&state.db, &tab).await?)
}
pub async fn put(
    State(state): State<AppState>,
    HostPath(tab): HostPath<String>,
    headers: HeaderMap,
    input: Result<Json<Settings>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    let settings = match input {
        Ok(Json(v)) => v,
        Err(e) if e.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return Ok((
                e.status(),
                Json(json!({"code":"performance.payload_too_large"})),
            )
                .into_response());
        }
        _ => return Err(ApiError::bad_request("Invalid media settings.")),
    };
    let raw = headers
        .get(header::IF_MATCH)
        .ok_or_else(|| ApiError::precondition_required("If-Match required."))?;
    let expected = raw
        .to_str()
        .ok()
        .and_then(|s| s.strip_prefix(&format!("\"media-{tab}-")))
        .and_then(|s| s.strip_suffix('"'))
        .filter(|s| {
            s.bytes().all(|b| b.is_ascii_digit())
                && headers.get_all(header::IF_MATCH).iter().count() == 1
        })
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| ApiError::bad_request("Invalid media revision."))?;
    let lease = state.coordinator.admit_mutation()?;
    performance::require_writable(&state)?;
    tokio::spawn(async move {
        let _lease = lease;
        let _lock = state.full_page_cache.writer.lock().await;
        performance::require_writable(&state)?;
        let (r, fields) =
            store::save(&state.db, &tab, expected, settings, &state.full_page_cache).await?;
        if !fields.is_empty() {
            crate::updates::write_updates_activity_log(
                &state,
                Some(&actor),
                None,
                "settings.performance_updated",
                "settings",
                Some("performance"),
                None,
                "ok",
                200,
                Some(json!({"tab":tab,"revision":r.revision,"fields":fields}).to_string()),
            )
            .await;
        }
        response(&state, &tab, r)
    })
    .await
    .map_err(|_| ApiError::internal("Media write interrupted."))?
}
