//! In-process renders use the ordinary anonymous renderer and cache audit.
//! No client supplies a destination or the internal visit type.
use super::page_cache::{self, Visit};
use crate::{
    error::{ApiError, ApiResult},
    routes::{
        contact::ExpectedListenerOrigin, public, settings::performance, themes::ThemeStoreRoot,
    },
    state::AppState,
    storage,
};
use axum::{
    Extension, Json,
    extract::{FromRef, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use opendash_engine::{
    page_cache::{Key, Reason},
    storage::settings::performance_v11::{self, Options, Scope},
};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use tokio::time::{sleep, timeout};

#[derive(Clone, Copy)]
enum Change {
    Home,
    Entry(i64),
}
tokio::task_local! {static EVENT: Cell<Option<Change>>;}
pub fn home() {
    let _ = EVENT.try_with(|v| v.set(Some(Change::Home)));
}
pub fn entry(id: i64) {
    let _ = EVENT.try_with(|v| v.set(Some(Change::Entry(id))));
}
pub fn published(record: &storage::entries::ContentEntryRecord) {
    if record.publication_status == "published" {
        entry(record.id)
    }
}
pub async fn after_write(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let settings = req.method() == axum::http::Method::PUT
        && req
            .uri()
            .path()
            .starts_with("/api/admin/settings/performance");
    if !matches!(req.method().as_str(), "POST" | "PUT" | "PATCH" | "DELETE")
        || state.full_page_cache.status().is_err() && !settings
    {
        return next.run(req).await;
    }
    let listener = req.extensions().get::<ExpectedListenerOrigin>().cloned();
    let epoch = state.site_cache_epoch.current();
    EVENT
        .scope(Cell::new(None), async move {
            let resp = next.run(req).await;
            let mut event = EVENT.with(Cell::get);
            if settings && state.site_cache_epoch.current() != epoch {
                event = Some(Change::Home)
            }
            if resp.status().is_success()
                && let (Some(change), Some(listener)) = (event, listener)
                && state.full_page_cache.status().is_ok()
            {
                let _ = schedule(state, listener, Some(change)).await;
            }
            resp
        })
        .await
}
pub async fn get(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    crate::auth::require_admin(&headers, &state.db).await?;
    let guard = state.full_page_cache.warm.lock().await;
    Ok(Json(
        guard
            .status
            .clone()
            .unwrap_or_else(|| json!({"state":"idle"})),
    ))
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}
pub async fn post(
    State(state): State<AppState>,
    Extension(listener): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
    Json(_): Json<Empty>,
) -> ApiResult<Response> {
    crate::auth::require_admin_with_csrf(&headers, &state.db).await?;
    let _lease = state.coordinator.admit_mutation()?;
    performance::require_writable(&state)?;
    schedule(state, listener, None).await
}
async fn schedule(
    state: AppState,
    listener: ExpectedListenerOrigin,
    change: Option<Change>,
) -> ApiResult<Response> {
    let cache = &state.full_page_cache;
    if cache.status().is_err() {
        return Ok(StatusCode::CONFLICT.into_response());
    }
    let mut updated = None;
    let mut auto_revision = None;
    if let Some(change) = change {
        let (_, extra) = performance_v11::load(&state.db, "cache").await?;
        auto_revision = Some(extra.revision);
        let Options::Cache { warm: true, scope } = extra.options else {
            return Ok(StatusCode::NO_CONTENT.into_response());
        };
        if let Change::Entry(id) = change {
            if storage::public_content::get_published_by_id(&state.db, id)
                .await?
                .is_none()
            {
                return Ok(StatusCode::NO_CONTENT.into_response());
            }
            if scope == Scope::HomeUpdated {
                let mut conn = state.db.acquire().await?;
                updated = storage::permalinks::canonical_entry_path_in_tx(&mut conn, id)
                    .await?
                    .filter(|p| p != "/" && valid_path(p));
            }
        }
    }
    let generation = cache
        .generation
        .read(&state.db)
        .await
        .map_err(|_| ApiError::service_unavailable("Generation unavailable."))?
        .1;
    let stamp = (
        state.site_cache_epoch.current(),
        generation,
        state.coordinator.current_maintenance_epoch(),
    );
    let mut q = cache.warm.lock().await;
    let now = Instant::now();
    if change.is_none() {
        if q.running && q.stamp == stamp {
            return Ok((StatusCode::ACCEPTED, Json(q.status.clone())).into_response());
        }
        if q.manual
            .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
        {
            return Ok(
                (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "10")]).into_response(),
            );
        }
        q.manual = Some(now);
    }
    let total = 1 + usize::from(updated.is_some());
    q.id += 1;
    q.stamp = stamp;
    q.updated = updated;
    q.auto_revision = auto_revision;
    q.source_entry = match change {
        Some(Change::Entry(id)) => Some(id),
        _ => None,
    };
    q.retry_key = None;
    q.due = Some(if change.is_none() {
        now
    } else {
        (now + Duration::from_millis(500))
            .min(*q.deadline.get_or_insert(now + Duration::from_secs(2)))
    });
    let status = json!({"id":q.id,"state":"queued","done":0,"total":total,"results":[]});
    q.status = Some(status.clone());
    if !q.running {
        q.running = true;
        tokio::spawn(worker(state.clone(), listener));
    }
    Ok((StatusCode::ACCEPTED, Json(status)).into_response())
}
async fn worker(state: AppState, listener: ExpectedListenerOrigin) {
    let cache = &state.full_page_cache;
    loop {
        let (id, stamp, updated) = {
            let mut q = cache.warm.lock().await;
            if let Some(due) = q.due
                && due > Instant::now()
            {
                let wait = due.saturating_duration_since(Instant::now());
                drop(q);
                sleep(wait).await;
                continue;
            }
            // Resolve the automatic batch generation at dispatch. Sitemap writes
            // share the database with content, even when the public epoch is stable.
            if let Some(deadline) = q.deadline {
                let id = q.id;
                drop(q);
                if Instant::now() < deadline
                    && storage::page_generation::sitemap_pending(&state.db)
                        .await
                        .unwrap_or(false)
                {
                    sleep(
                        Duration::from_millis(100)
                            .min(deadline.saturating_duration_since(Instant::now())),
                    )
                    .await;
                    continue;
                }
                let version = cache.generation.read(&state.db).await;
                q = cache.warm.lock().await;
                if q.id != id {
                    continue;
                }
                if let Ok((_, version)) = version {
                    q.stamp.1 = version;
                }
            }
            q.deadline = None;
            if let Some(s) = q.status.as_mut() {
                s["state"] = json!("running");
            }
            (q.id, q.stamp, q.updated.clone())
        };
        let mut results = vec![];
        for path in std::iter::once("/").chain(updated.as_deref()) {
            if cache.warm.lock().await.id != id {
                break;
            }
            let outcome = timeout(
                Duration::from_secs(5),
                Box::pin(render(&state, &listener, path, stamp, id)),
            )
            .await
            .unwrap_or(Err(Reason::Timeout.into()));
            let label = if path == "/" { "home" } else { "updated" };
            let result = match outcome {
                Ok(hit) => json!({"target":label,"outcome":if hit{"cached"}else{"created"}}),
                Err(Failure { reason: r, detail }) => {
                    json!({"detail":detail,"target":label,"outcome":if matches!(r,Reason::Timeout|Reason::Error){"failed"}else{"skipped"},"reason":r})
                }
            };
            results.push(result);
            let mut q = cache.warm.lock().await;
            if q.id != id {
                break;
            }
            q.retry_key = None;
            if let Some(s) = q.status.as_mut() {
                s["done"] = json!(results.len());
                s["results"] = json!(results);
            }
        }
        let mut q = cache.warm.lock().await;
        if q.id == id {
            if let Some(s) = q.status.as_mut() {
                s["state"] = json!("done");
            }
            q.running = false;
            return;
        }
    }
}
pub fn valid_path(path: &str) -> bool {
    path.len() <= 2048
        && path.starts_with('/')
        && !path.contains("//")
        && !path.contains(['?', '#', '\\'])
        && !path.chars().any(char::is_control)
        && !path.split('/').any(|p| matches!(p, "." | ".."))
        && !["/admin", "/api", "/auth"]
            .iter()
            .any(|p| path == *p || path.starts_with(&format!("{p}/")))
        && !["%2f", "%5c", "%2e", "%00", "%25"]
            .iter()
            .any(|p| path.to_ascii_lowercase().contains(p))
}
#[derive(Debug)]
pub struct Failure {
    pub reason: Reason,
    pub detail: Option<&'static str>,
}
impl From<Reason> for Failure {
    fn from(reason: Reason) -> Self {
        Self {
            reason,
            detail: None,
        }
    }
}
pub async fn guest_key(
    state: &AppState,
    listener: &ExpectedListenerOrigin,
    path: &str,
) -> Result<Key, Failure> {
    use storage::permalinks::PublicRouteTarget;
    if !valid_path(path) {
        return Err(Reason::Route.into());
    }
    let cache = &state.full_page_cache;
    page_cache::mode(state)?;
    let epoch = state.site_cache_epoch.current();
    let maintenance = state.coordinator.current_maintenance_epoch();
    let generation = cache
        .generation
        .read(&state.db)
        .await
        .map_err(|_| Reason::Error)?
        .1;
    page_cache::site_check(state, Some(listener))
        .await
        .map_err(|s| Failure {
            detail: matches!(s, "commerce" | "extension" | "unsupported_theme").then_some(s),
            reason: match s {
                "commerce" => Reason::Commerce,
                "unsupported_theme" | "extension" => Reason::Extension,
                "check_failed" => Reason::Error,
                _ => Reason::Origin,
            },
        })?;
    let scope = storage::page_generation::read_page_scope(&state.db)
        .await
        .map_err(|_| Reason::Error)?
        .ok_or(Reason::Dynamic)?;
    let origin = page_cache::resolve_origin(
        Some(listener),
        state.runtime_config.trusted_origin_normalized().as_deref(),
    )?
    .origin()
    .ascii_serialization();
    let (locale, id, home) = if path == "/" {
        use storage::seo::ReadingPageState;
        let locale = storage::settings::get_default_locale_code(&state.db)
            .await
            .map_err(|_| Reason::Error)?;
        let id = match storage::seo::reading_page_state_for_locale(&state.db, Some(&locale), true)
            .await
            .map_err(|_| Reason::Error)?
        {
            ReadingPageState::Published(id) => Some(id),
            ReadingPageState::Unconfigured => None,
            _ => return Err(Reason::Route.into()),
        };
        (locale, id, true)
    } else {
        let route = storage::permalinks::resolve_public_path(&state.db, path)
            .await
            .map_err(|_| Reason::Error)?
            .ok_or(Reason::Route)?;
        if route.redirect || route.canonical_path != path {
            return Err(Reason::Route.into());
        }
        match route.target {
            PublicRouteTarget::Entry {
                id,
                locale,
                is_home,
            } => (locale, Some(id), is_home),
            _ => return Err(Reason::Route.into()),
        }
    };
    let target = if let Some(id) = id {
        let e = storage::public_content::get_published_by_id(&state.db, id)
            .await
            .map_err(|_| Reason::Error)?
            .ok_or(Reason::Route)?;
        if !matches!(e.content_type_key.as_str(), "page" | "post") || e.locale != locale {
            return Err(Reason::Route.into());
        }
        format!("{home}:{}:{id}", e.content_type_key)
    } else {
        "index".into()
    };
    Ok(Key {
        epoch,
        generation,
        maintenance,
        origin,
        path: path.into(),
        locale,
        theme: scope.digest,
        target,
    })
}
async fn render(
    state: &AppState,
    listener: &ExpectedListenerOrigin,
    path: &str,
    stamp: (u64, i64, u64),
    id: u64,
) -> Result<bool, Failure> {
    let mut key = guest_key(state, listener, path).await?;
    check_stamp(&key, stamp)?;
    let first = attempt(state, key.clone(), id).await;
    if !matches!(
        &first,
        Err(Failure {
            detail: Some("generation_changed"),
            ..
        })
    ) {
        return first;
    }
    let cache = &state.full_page_cache;
    let (revision, entry) = {
        let q = cache.warm.lock().await;
        let Some(revision) = q.auto_revision.filter(|_| q.id == id) else {
            return first;
        };
        (revision, q.source_entry)
    };
    let version = cache
        .generation
        .read(&state.db)
        .await
        .map_err(|_| Reason::Error)?
        .1;
    sleep(Duration::from_millis(200)).await;
    let (_, extra) = performance_v11::load(&state.db, "cache")
        .await
        .map_err(|_| Reason::Error)?;
    if extra.revision != revision || !matches!(extra.options, Options::Cache { warm: true, .. }) {
        return Err(Reason::Dynamic.into());
    }
    if let Some(entry) = entry {
        if storage::public_content::get_published_by_id(&state.db, entry)
            .await
            .map_err(|_| Reason::Error)?
            .is_none()
        {
            return Err(Reason::Route.into());
        }
    }
    let fresh = guest_key(state, listener, path).await?;
    key.generation = version;
    if fresh.generation != version {
        return first;
    }
    if key != fresh {
        return Err(Reason::Dynamic.into());
    }
    {
        let mut q = cache.warm.lock().await;
        if q.id != id {
            return Err(Reason::Dynamic.into());
        }
        q.retry_key = Some(fresh.clone());
    }
    attempt(state, fresh, id).await
}
fn changed() -> Failure {
    Failure {
        reason: Reason::Dynamic,
        detail: Some("generation_changed"),
    }
}
fn check_stamp(key: &Key, stamp: (u64, i64, u64)) -> Result<(), Failure> {
    if (key.epoch, key.maintenance) != (stamp.0, stamp.2) {
        return Err(Reason::Dynamic.into());
    }
    if key.generation != stamp.1 {
        return Err(changed());
    }
    Ok(())
}
async fn attempt(state: &AppState, key: Key, id: u64) -> Result<bool, Failure> {
    let path = key.path.as_str();
    if *state.coordinator.shutdown_rx().borrow() {
        return Err(Reason::Dynamic.into());
    }
    state.full_page_cache.maintenance(key.maintenance);
    let visit = Visit::warm(state, key.clone(), id);
    let root = state.coordinator.paths().themes_dir();
    let mut svc = super::build_public_render_services(
        &state.db,
        Some(&root),
        state.hooks.clone(),
        state.render_cache.clone(),
        public::PublicCspPolicy::from_ref(state),
        &HeaderMap::new(),
        None,
    )
    .await
    .map_err(|_| Reason::Error)?;
    svc.visit = Some(visit.clone());
    let themes = Some(Extension(ThemeStoreRoot(root.to_owned())));
    let handler = async {
        if path == "/" {
            return Box::pin(public::render_home_for_locale(
                &state.db,
                themes,
                &key.locale,
                "/".into(),
                None,
                Some(&svc),
                None,
                "warm",
            ))
            .await;
        }
        let id = key
            .target
            .rsplit(':')
            .next()
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or_else(|| ApiError::bad_request("Invalid target."))?;
        let entry = storage::public_content::get_published_by_id(&state.db, id)
            .await?
            .ok_or_else(|| ApiError::not_found("Not published."))?;
        Box::pin(super::render_single_entry_response_with_query(
            &state.db,
            themes,
            entry,
            Some(path.into()),
            None,
            Some(&svc),
        ))
        .await
    };
    opendash_engine::page_cache::audit::scope(opendash_engine::media_policy::POLICY.scope(
        Default::default(),
        async {
            let mut resp = Box::pin(handler).await.map_err(|_| Reason::Error)?;
            visit.finish(&mut resp).await.map_err(|r| {
                if visit.generation_changed() {
                    changed()
                } else {
                    r.into()
                }
            })
        },
    ))
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_second_target_is_not_a_render_retry() {
        let key = Key {
            epoch: 1,
            generation: 3,
            maintenance: 4,
            path: "/updated".into(),
            origin: String::new(),
            locale: String::new(),
            theme: String::new(),
            target: String::new(),
        };
        assert!(check_stamp(&key, (1, 3, 4)).is_ok());
        assert_eq!(
            check_stamp(&key, (1, 2, 4)).unwrap_err().detail,
            Some("generation_changed")
        );
        for stamp in [(0, 2, 4), (1, 2, 3)] {
            assert!(check_stamp(&key, stamp).unwrap_err().detail.is_none());
        }
    }
    #[test]
    fn only_local_canonical_paths() {
        for bad in [
            "//host",
            "/admin",
            "/api/x",
            "/auth",
            "/x%2Fy",
            "/?x",
            "/a/../b",
            "https://host",
            "/\\host",
        ] {
            assert!(!valid_path(bad), "{bad}");
        }
        for good in ["/", "/article", "/vi/bai-viet"] {
            assert!(valid_path(good));
        }
    }
    #[tokio::test]
    async fn events_are_scoped_to_one_write() {
        EVENT
            .scope(Cell::new(None), async {
                home();
                entry(4);
                assert!(matches!(EVENT.with(Cell::get), Some(Change::Entry(4))));
            })
            .await;
        assert!(EVENT.try_with(Cell::get).is_err());
    }
}
