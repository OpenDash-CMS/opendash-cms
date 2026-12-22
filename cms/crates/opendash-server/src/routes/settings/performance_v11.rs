use super::*;
use crate::routes::contact::ExpectedListenerOrigin;
use axum::Extension;
use opendash_engine::storage::settings::{
    media_performance::Settings, performance::unavailable, performance_v11 as store,
};

async fn response(
    state: &AppState,
    tab: &str,
    listener: Option<&ExpectedListenerOrigin>,
) -> ApiResult<Response> {
    let (media, extra) = store::load(&state.db, tab).await?;
    let snap = performance::snapshot(state, listener).await;
    let mut v = if let Some(record) = media {
        let mut v = serde_json::to_value(&record)?;
        v["defaults"] = json!(Settings::defaults(tab)?);
        v["source"] = json!(if record.revision == 0 {
            "default"
        } else {
            "site"
        });
        v["can_edit"] = json!(snap.can_edit);
        v["blocked_by"] = json!(snap.blocked_by);
        v
    } else {
        if snap.blocked_by.contains(&"config_unavailable") {
            return Err(unavailable());
        }
        json!(snap)
    };
    let rev = v["revision"].as_u64().ok_or_else(unavailable)?;
    v["options"] = json!(extra.options);
    v["option_defaults"] = json!(store::Options::defaults(tab)?);
    v["option_revision"] = json!(extra.revision);
    let mut h = no_store_headers(None);
    h.insert(
        header::ETAG,
        HeaderValue::from_str(&format!("\"p11-{tab}-{rev}-{}\"", extra.revision))
            .map_err(|_| unavailable())?,
    );
    Ok((h, Json(v)).into_response())
}
pub async fn get(
    State(state): State<AppState>,
    HostPath(tab): HostPath<String>,
    listener: Option<Extension<ExpectedListenerOrigin>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let _lock = state.full_page_cache.writer.lock().await;
    response(&state, &tab, listener.as_ref().map(|l| &l.0)).await
}
pub async fn put(
    State(state): State<AppState>,
    HostPath(tab): HostPath<String>,
    listener: Option<Extension<ExpectedListenerOrigin>>,
    headers: HeaderMap,
    input: Result<Json<store::Update>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    let input = match input {
        Ok(Json(v)) => v,
        Err(e) if e.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return Ok((
                e.status(),
                Json(json!({"code":"performance.payload_too_large"})),
            )
                .into_response());
        }
        _ => return Err(ApiError::bad_request("Invalid performance update.")),
    };
    let raw = headers
        .get(header::IF_MATCH)
        .ok_or_else(|| ApiError::precondition_required("If-Match required."))?;
    let expected = raw
        .to_str()
        .ok()
        .and_then(|s| s.strip_prefix(&format!("\"p11-{tab}-")))
        .and_then(|s| s.strip_suffix('"'))
        .and_then(|s| s.split_once('-'))
        .filter(|(a, b)| {
            headers.get_all(header::IF_MATCH).iter().count() == 1
                && a.bytes().chain(b.bytes()).all(|x| x.is_ascii_digit())
        })
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .ok_or_else(|| ApiError::bad_request("Invalid revision."))?;
    let lease = state.coordinator.admit_mutation()?;
    performance::require_writable(&state)?;
    tokio::spawn(async move {
        let _lease = lease;
        let _lock = state.full_page_cache.writer.lock().await;
        performance::require_writable(&state)?;
        let (changed, _invalidate) =
            store::save(&state.db, &tab, expected, input, &state.full_page_cache).await?;
        if changed {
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
                Some(json!({"tab":tab,"previous":expected}).to_string()),
            )
            .await;
        }
        response(&state, &tab, listener.as_ref().map(|l| &l.0)).await
    })
    .await
    .map_err(|_| ApiError::internal("Performance write interrupted."))?
}
