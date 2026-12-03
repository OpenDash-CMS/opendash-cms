//! Prepared readers: visibility is decided in SQL before fetching any fragment.
use super::{sitemap_index::*, sitemap_index_budget::sitemap_budget_connection};
use crate::{
    error::{ApiError, ApiResult},
    storage::settings,
};
use sqlx::{Connection, SqliteConnection, SqlitePool};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

pub const SITEMAP_VISIBLE: &str = "r.row_state='ready' AND r.policy_revision=(SELECT policy_revision FROM sitemap_index_state WHERE id=1) AND NOT EXISTS(SELECT 1 FROM sitemap_index_dependencies d JOIN sitemap_dirty q ON q.scope_kind=d.scope_kind AND q.scope_key=d.scope_key WHERE d.route_kind=r.route_kind AND d.entity_key=r.entity_key AND d.locale=r.locale)";
struct Readers {
    active: Arc<Semaphore>,
    waiters: Arc<Semaphore>,
}
async fn admission(
    db: &SqlitePool,
    deadline: Instant,
) -> ApiResult<(OwnedSemaphorePermit, OwnedSemaphorePermit)> {
    static SITES: OnceLock<Mutex<BTreeMap<String, Arc<Readers>>>> = OnceLock::new();
    let key = db
        .connect_options()
        .get_filename()
        .to_string_lossy()
        .into_owned();
    let site = SITES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_insert_with(|| {
            Arc::new(Readers {
                active: Arc::new(Semaphore::new(1)),
                waiters: Arc::new(Semaphore::new(8)),
            })
        })
        .clone();
    let waiter = site
        .waiters
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::service_unavailable("sitemap_busy"))?;
    let active = tokio::time::timeout_at(deadline.into(), site.active.clone().acquire_owned())
        .await
        .map_err(|_| ApiError::service_unavailable("sitemap_busy"))?
        .map_err(|_| ApiError::service_unavailable("sitemap_busy"))?;
    Ok((waiter, active))
}
fn check_deadline(deadline: Instant) -> ApiResult<()> {
    if Instant::now() >= deadline {
        Err(ApiError::service_unavailable("sitemap_busy"))
    } else {
        Ok(())
    }
}
pub async fn require_prepared(
    conn: &mut SqliteConnection,
) -> ApiResult<settings::PublicSiteSettings> {
    let public = settings::get_public_in_conn(conn).await?;
    if !public.indexing_enabled {
        return Ok(public);
    }
    if public.public_origin.as_deref().is_none_or(|v| v.is_empty()) {
        return Err(ApiError::service_unavailable("missing_public_origin"));
    }
    let state = sitemap_index_state(conn).await?;
    if state.format_version != INDEX_FORMAT || state.phase != "ready" {
        return Err(ApiError::service_unavailable("sitemap_refreshing"));
    }
    Ok(public)
}
#[derive(Debug, Clone)]
pub struct SitemapPreparedPart {
    pub id: usize,
    pub count: i64,
}
#[derive(Debug, Clone)]
pub struct SitemapPreparedPlan {
    pub settings: settings::PublicSiteSettings,
    pub parts: Vec<SitemapPreparedPart>,
}
async fn deadline_result<T>(
    deadline: Instant,
    future: impl std::future::Future<Output = ApiResult<T>>,
) -> ApiResult<T> {
    match tokio::time::timeout_at(deadline.into(), future).await {
        Ok(result) if Instant::now() < deadline => result,
        _ => Err(ApiError::service_unavailable("sitemap_busy")),
    }
}
pub async fn prepared_sitemap_plan(db: &SqlitePool) -> ApiResult<Arc<SitemapPreparedPlan>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    deadline_result(deadline, plan_in_budget(db, deadline)).await
}
pub async fn prepared_sitemap_part(db: &SqlitePool, id: usize) -> ApiResult<String> {
    let deadline = Instant::now() + Duration::from_secs(3);
    deadline_result(deadline, part_in_budget(db, id, deadline)).await
}
pub async fn prepared_html_sitemap(
    db: &SqlitePool,
    locale: &str,
    page: i64,
) -> ApiResult<Vec<super::HtmlSitemapItem>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    deadline_result(deadline, html_in_budget(db, locale, page, deadline)).await
}
async fn plan_in_budget(db: &SqlitePool, deadline: Instant) -> ApiResult<Arc<SitemapPreparedPlan>> {
    let _permits = admission(db, deadline).await?;
    let mut conn = sitemap_budget_connection(db, deadline, || true).await?;
    let mut tx = conn.begin().await?;
    let public = require_prepared(&mut tx).await?;
    let rows: Vec<(i64, i64)> = if public.indexing_enabled {
        sqlx::query_as("SELECT id,stored_count FROM sitemap_index_parts WHERE stored_count>0 ORDER BY id LIMIT 201").fetch_all(&mut *tx).await?
    } else {
        vec![]
    };
    if rows.len() > 200 {
        return Err(ApiError::service_unavailable("sitemap_capacity_exceeded"));
    }
    tx.commit().await?;
    check_deadline(deadline)?;
    Ok(Arc::new(SitemapPreparedPlan {
        settings: public,
        parts: rows
            .into_iter()
            .map(|(id, count)| SitemapPreparedPart {
                id: id as usize,
                count,
            })
            .collect(),
    }))
}
async fn part_in_budget(db: &SqlitePool, id: usize, deadline: Instant) -> ApiResult<String> {
    let _permits = admission(db, deadline).await?;
    let mut conn = sitemap_budget_connection(db, deadline, || true).await?;
    let mut tx = conn.begin().await?;
    let public = require_prepared(&mut tx).await?;
    if !public.indexing_enabled {
        return Err(ApiError::not_found("Sitemap part not found."));
    }
    let stored: Option<(i64, i64)> = sqlx::query_as(
        "SELECT stored_count,stored_bytes FROM sitemap_index_parts WHERE id=? AND stored_count>0",
    )
    .bind(id as i64)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((count, bytes)) = stored else {
        return Err(ApiError::not_found("Sitemap part not found."));
    };
    if count > 5000 || bytes > XML_LIMIT as i64 {
        return Err(ApiError::service_unavailable("sitemap_capacity_exceeded"));
    }
    let sql = format!(
        "SELECT COUNT(*),COALESCE(SUM(fragment_bytes),0),COALESCE(MAX(length(CAST(xml_fragment AS BLOB))),0) FROM sitemap_index_rows r WHERE r.part_id=? AND {SITEMAP_VISIBLE}"
    );
    let (visible, input, max): (i64, i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id as i64)
        .fetch_one(&mut *tx)
        .await?;
    if visible == 0 {
        return Err(ApiError::service_unavailable("sitemap_refreshing"));
    }
    if visible > 5000 || input + envelope_bytes() > XML_LIMIT as i64 || max > FRAGMENT_LIMIT as i64
    {
        return Err(ApiError::service_unavailable("sitemap_capacity_exceeded"));
    }
    let sql = format!(
        "SELECT xml_fragment FROM sitemap_index_rows r WHERE r.part_id=? AND {SITEMAP_VISIBLE} ORDER BY r.route_kind,r.numeric_id,r.entity_key,r.locale LIMIT 5001"
    );
    let rows: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(id as i64)
        .fetch_all(&mut *tx)
        .await?;
    let mut xml = String::with_capacity(input as usize + envelope_bytes() as usize);
    xml.push_str(XML_OPEN);
    for fragment in rows {
        check_deadline(deadline)?;
        if fragment.len() > FRAGMENT_LIMIT
            || xml.len() + fragment.len() + XML_CLOSE.len() > XML_LIMIT
        {
            return Err(ApiError::service_unavailable("sitemap_capacity_exceeded"));
        }
        xml.push_str(&fragment);
    }
    xml.push_str(XML_CLOSE);
    tx.commit().await?;
    check_deadline(deadline)?;
    Ok(xml)
}
async fn html_in_budget(
    db: &SqlitePool,
    locale: &str,
    page: i64,
    deadline: Instant,
) -> ApiResult<Vec<super::HtmlSitemapItem>> {
    let _permits = admission(db, deadline).await?;
    let mut conn = sitemap_budget_connection(db, deadline, || true).await?;
    let mut tx = conn.begin().await?;
    let public = require_prepared(&mut tx).await?;
    if !public.indexing_enabled {
        return Ok(vec![]);
    }
    let sql = format!(
        "SELECT canonical_path,public_label,public_group FROM sitemap_index_rows r WHERE r.locale=? AND {SITEMAP_VISIBLE} ORDER BY r.route_kind,r.numeric_id,r.entity_key LIMIT 101 OFFSET ?"
    );
    let rows: Vec<(String, String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(locale)
        .bind((page - 1).max(0) * 100)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    check_deadline(deadline)?;
    Ok(rows
        .into_iter()
        .map(|(path, label, group)| super::HtmlSitemapItem { path, label, group })
        .collect())
}
