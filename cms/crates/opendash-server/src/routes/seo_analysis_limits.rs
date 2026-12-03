//! One bounded quota across session, REST, HTTP MCP and forwarded stdio analysis.
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};
use sqlx::SqlitePool;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
pub fn check_analysis_limit(db: &SqlitePool, actor: &SessionContext) -> ApiResult<()> {
    static KEYS: OnceLock<Mutex<BTreeMap<(String, String), VecDeque<Instant>>>> = OnceLock::new();
    let now = Instant::now();
    let window = Duration::from_secs(60);
    let site = db
        .connect_options()
        .get_filename()
        .to_string_lossy()
        .into_owned();
    let identity = actor
        .token_id
        .clone()
        .unwrap_or_else(|| actor.token_hash.clone());
    let mut keys = KEYS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // At most 1,024 keys: cleanup scans are themselves bounded.
    keys.retain(|_, hits| {
        hits.back()
            .is_some_and(|last| now.duration_since(*last) < window)
    });
    if keys.len() >= 1024 && !keys.contains_key(&(site.clone(), identity.clone())) {
        return Err(ApiError::too_many_requests(
            "SEO analysis is busy. Retry later.",
        ));
    }
    let hits = keys.entry((site, identity)).or_default();
    while hits
        .front()
        .is_some_and(|hit| now.duration_since(*hit) >= window)
    {
        hits.pop_front();
    }
    if hits.len() >= 30 {
        return Err(ApiError::too_many_requests(
            "SEO analysis limit is 30 requests per minute.",
        ));
    }
    hits.push_back(now);
    Ok(())
}
