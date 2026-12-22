use super::*;
use crate::routes::{contact::ExpectedListenerOrigin, public_content::warm};
use axum::Extension;
use opendash_engine::page_cache::Reason;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    path: String,
}

pub async fn get(
    State(state): State<AppState>,
    Extension(listener): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
    HostQuery(target): HostQuery<Target>,
) -> ApiResult<Json<serde_json::Value>> {
    require_admin(&headers, &state.db).await?;
    if !warm::valid_path(&target.path) {
        return Err(ApiError::bad_request("Invalid path."));
    }
    let cache = &state.full_page_cache;
    let key = match warm::guest_key(&state, &listener, &target.path).await {
        Ok(k) => k,
        Err(warm::Failure { reason, detail, .. }) => {
            return Ok(Json(
                json!({"state":match reason{Reason::Disabled=>"disabled",Reason::Error=>"unavailable",_=>"bypass"},"reason":reason,"detail":detail}),
            ));
        }
    };
    let warming = {
        let q = cache.warm.lock().await;
        q.running
            && match &q.retry_key {
                Some(retry) => retry == &key,
                None => {
                    q.stamp == (key.epoch, key.generation, key.maintenance)
                        && (key.path == "/" || q.updated.as_ref() == Some(&key.path))
                }
            }
    };
    let cached = cache.peek(&key);
    let current = cache.generation.read(&state.db).await.ok().map(|(_, v)| v)
        == Some(key.generation)
        && state.coordinator.current_maintenance_epoch() == key.maintenance
        && state.site_cache_epoch.current() == key.epoch
        && cache.status().is_ok();
    let result = if !current {
        "unavailable"
    } else if cached {
        "cached"
    } else if warming {
        "warming"
    } else {
        "not_cached"
    };
    Ok(Json(json!({"state":result})))
}
