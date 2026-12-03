//! Bounded, generation-specific sitemap planning. Plans contain boundaries only.
use crate::{
    cache::SiteCacheEpoch,
    error::{ApiError, ApiResult},
    seo::render_sitemap_part,
    storage::{
        settings,
        sitemap::{SitemapCursor, SitemapRouteList, list_indexable_routes_after_in_tx},
    },
};
use sqlx::SqlitePool;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;

#[derive(Debug, Clone)]
pub struct SitemapPartBoundary {
    pub after: Option<SitemapCursor>,
    pub count: i64,
}
#[derive(Debug, Clone)]
pub struct SitemapPlan {
    pub epoch: u64,
    pub settings_version: i64,
    pub public_version: i64,
    pub origin: String,
    pub parts: Vec<SitemapPartBoundary>,
    created: Instant,
}
struct SitePlanner {
    builder: Semaphore,
    waiters: Semaphore,
    serializer: Semaphore,
    serial_waiters: Semaphore,
    cached: Mutex<Option<Arc<SitemapPlan>>>,
}
fn site_planner(db: &SqlitePool) -> Arc<SitePlanner> {
    static SITES: OnceLock<Mutex<BTreeMap<String, Arc<SitePlanner>>>> = OnceLock::new();
    let key = db
        .connect_options()
        .get_filename()
        .to_string_lossy()
        .into_owned();
    let mut sites = SITES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    sites
        .entry(key)
        .or_insert_with(|| {
            Arc::new(SitePlanner {
                builder: Semaphore::new(1),
                waiters: Semaphore::new(16),
                serializer: Semaphore::new(1),
                serial_waiters: Semaphore::new(8),
                cached: Mutex::new(None),
            })
        })
        .clone()
}
fn unavailable(reason: &'static str) -> ApiError {
    ApiError::service_unavailable(reason)
}
fn cached(site: &SitePlanner, epoch: u64) -> Option<Arc<SitemapPlan>> {
    site.cached
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|p| p.epoch == epoch && p.created.elapsed() < Duration::from_secs(1800))
        .cloned()
}
fn generation_changed(site: &SitePlanner, plan: &SitemapPlan, stage: &'static str) -> ApiError {
    let mut cached = site.cached.lock().unwrap_or_else(|e| e.into_inner());
    if cached
        .as_ref()
        .is_some_and(|p| std::ptr::eq(p.as_ref(), plan))
    {
        *cached = None;
    }
    // No paths, URLs, body or credentials in cache diagnostics.
    eprintln!("sitemap_generation_changed stage={stage}");
    unavailable("sitemap_generation_changed")
}
async fn current_cached(
    db: &SqlitePool,
    site: &SitePlanner,
) -> ApiResult<Option<Arc<SitemapPlan>>> {
    let epoch = SiteCacheEpoch::global().current();
    let Some(plan) = cached(site, epoch) else {
        return Ok(None);
    };
    let mut tx = db.begin().await?;
    let public = settings::get_public_in_conn(&mut tx).await?;
    let settings_version = super::settings_version_in_conn(&mut tx).await?;
    tx.commit().await?;
    if public.version != plan.public_version
        || public.public_origin.as_deref() != Some(&plan.origin)
        || settings_version != plan.settings_version
        || SiteCacheEpoch::global().current() != epoch
    {
        let _ = generation_changed(site, &plan, "cache_key");
        return Ok(None);
    }
    Ok(Some(plan))
}

#[cfg(test)]
#[path = "sitemap_cache_tests.rs"]
mod tests;

pub async fn sitemap_plan(db: &SqlitePool) -> ApiResult<Arc<SitemapPlan>> {
    let site = site_planner(db);
    if let Some(plan) = current_cached(db, &site).await? {
        return Ok(plan);
    }
    let _waiter = site
        .waiters
        .try_acquire()
        .map_err(|_| unavailable("sitemap_busy"))?;
    let _builder = tokio::time::timeout(Duration::from_secs(2), site.builder.acquire())
        .await
        .map_err(|_| unavailable("sitemap_busy"))?
        .map_err(|_| unavailable("sitemap_busy"))?;
    if let Some(plan) = current_cached(db, &site).await? {
        return Ok(plan);
    }
    for _ in 0..2 {
        let epoch = SiteCacheEpoch::global().current();
        let plan = tokio::time::timeout(Duration::from_secs(3), build_plan(db, epoch))
            .await
            .map_err(|_| unavailable("sitemap_plan_budget_exceeded"))??;
        if SiteCacheEpoch::global().current() != epoch {
            continue;
        }
        let plan = Arc::new(plan);
        *site.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(plan.clone());
        return Ok(plan);
    }
    Err(unavailable("sitemap_generation_changed"))
}
async fn build_plan(db: &SqlitePool, epoch: u64) -> ApiResult<SitemapPlan> {
    let mut tx = db.begin().await?;
    let settings = settings::get_public_in_conn(&mut tx).await?;
    let origin = settings
        .public_origin
        .clone()
        .ok_or_else(|| unavailable("missing_public_origin"))?;
    let version = super::settings_version_in_conn(&mut tx).await?;
    let mut plan = SitemapPlan {
        epoch,
        settings_version: version,
        public_version: settings.version,
        origin: origin.clone(),
        parts: Vec::new(),
        created: Instant::now(),
    };
    if !settings.indexing_enabled {
        return Ok(plan);
    }
    let mut cursor = None;
    let mut part_after = None;
    let mut part_count = 0i64;
    let mut part_bytes = 512usize;
    let mut total = 0i64;
    let mut decoded = 0usize;
    loop {
        let batch =
            list_indexable_routes_after_in_tx(&mut tx, &origin, cursor.as_ref(), 0, 256).await?;
        if batch.routes.is_empty() {
            break;
        }
        decoded += batch.decoded_bytes;
        if decoded > 64 * 1024 * 1024 {
            return Err(unavailable("sitemap_plan_budget_exceeded"));
        }
        for route in batch.routes {
            let bytes = render_sitemap_part(
                &settings,
                &SitemapRouteList {
                    routes: vec![route.clone()],
                    decoded_bytes: 0,
                },
            )?
            .len();
            if part_count > 0 && (part_count >= 5000 || part_bytes + bytes > 48 * 1024 * 1024) {
                plan.parts.push(SitemapPartBoundary {
                    after: part_after,
                    count: part_count,
                });
                part_after = cursor.clone();
                part_count = 0;
                part_bytes = 512;
            }
            total += 1;
            part_count += 1;
            part_bytes += bytes;
            cursor = Some(route.cursor);
            if total > 1_000_000 || plan.parts.len() >= 200 {
                return Err(unavailable("sitemap_capacity_exceeded"));
            }
        }
    }
    if part_count > 0 {
        plan.parts.push(SitemapPartBoundary {
            after: part_after,
            count: part_count,
        });
    }
    tx.commit().await?;
    Ok(plan)
}
pub async fn serialize_sitemap_part(
    db: &SqlitePool,
    plan: &SitemapPlan,
    page: usize,
) -> ApiResult<String> {
    let part = plan
        .parts
        .get(
            page.checked_sub(1)
                .ok_or_else(|| ApiError::not_found("Sitemap part not found."))?,
        )
        .ok_or_else(|| ApiError::not_found("Sitemap part not found."))?;
    let site = site_planner(db);
    let _waiter = site
        .serial_waiters
        .try_acquire()
        .map_err(|_| unavailable("sitemap_busy"))?;
    let _serializer = tokio::time::timeout(Duration::from_secs(2), site.serializer.acquire())
        .await
        .map_err(|_| unavailable("sitemap_busy"))?
        .map_err(|_| unavailable("sitemap_busy"))?;
    if SiteCacheEpoch::global().current() != plan.epoch {
        return Err(generation_changed(&site, plan, "before_serialize"));
    }
    let mut tx = db.begin().await?;
    let settings = settings::get_public_in_conn(&mut tx).await?;
    if settings.version != plan.public_version
        || !settings.indexing_enabled
        || settings.public_origin.as_deref() != Some(&plan.origin)
        || super::settings_version_in_conn(&mut tx).await? != plan.settings_version
    {
        return Err(generation_changed(&site, plan, "settings"));
    }
    let mut cursor = part.after.clone();
    let mut remaining = part.count;
    let mut xml = String::new();
    while remaining > 0 {
        let batch = list_indexable_routes_after_in_tx(
            &mut tx,
            &plan.origin,
            cursor.as_ref(),
            0,
            remaining.min(256),
        )
        .await?;
        if batch.routes.is_empty() {
            return Err(generation_changed(&site, plan, "empty_batch"));
        }
        remaining -= batch.routes.len() as i64;
        cursor = batch.routes.last().map(|r| r.cursor.clone());
        let serialized = render_sitemap_part(&settings, &batch)?;
        let start = serialized.find("  <url>").unwrap_or(serialized.len());
        let end = serialized.rfind("</urlset>").unwrap_or(serialized.len());
        if xml.is_empty() {
            xml.push_str(&serialized[..start]);
        }
        xml.push_str(&serialized[start..end]);
        if xml.len() > 48 * 1024 * 1024 - 10 {
            return Err(unavailable("sitemap_plan_budget_exceeded"));
        }
    }
    xml.push_str("</urlset>\n");
    tx.commit().await?;
    if SiteCacheEpoch::global().current() != plan.epoch {
        return Err(generation_changed(&site, plan, "after_serialize"));
    }
    Ok(xml)
}
