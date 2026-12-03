//! A cancelled/timed-out pooled connection is closed, never reused with a handler.
use crate::error::{ApiError, ApiResult};
use sqlx::{Sqlite, SqlitePool, pool::PoolConnection};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
pub async fn sitemap_budget_connection<F>(
    db: &SqlitePool,
    deadline: Instant,
    allowed: F,
) -> ApiResult<PoolConnection<Sqlite>>
where
    F: FnMut() -> bool + Send + 'static,
{
    sitemap_budget_connection_with_signal(db, deadline, allowed, Arc::new(AtomicBool::new(false)))
        .await
}
pub async fn sitemap_budget_connection_with_signal<F>(
    db: &SqlitePool,
    deadline: Instant,
    mut allowed: F,
    stopped: Arc<AtomicBool>,
) -> ApiResult<PoolConnection<Sqlite>>
where
    F: FnMut() -> bool + Send + 'static,
{
    let mut conn = tokio::time::timeout_at(deadline.into(), db.acquire())
        .await
        .map_err(|_| ApiError::service_unavailable("sitemap_busy"))??;
    conn.close_on_drop();
    {
        let mut handle = tokio::time::timeout_at(deadline.into(), conn.lock_handle())
            .await
            .map_err(|_| ApiError::service_unavailable("sitemap_busy"))??;
        handle.set_progress_handler(1000, move || {
            let running = Instant::now() < deadline && allowed();
            if !running {
                stopped.store(true, Ordering::SeqCst);
            }
            running
        });
    }
    sqlx::query("PRAGMA busy_timeout=100")
        .execute(&mut *conn)
        .await?;
    Ok(conn)
}

/// Expected lock contention yields without infrastructure backoff. This mapper
/// is used at writer reservation, before any derived writes have happened.
pub fn sitemap_write_error(error: sqlx::Error) -> ApiError {
    let contention = error
        .as_database_error()
        .and_then(|e| e.code())
        .and_then(|c| c.parse::<u32>().ok())
        .is_some_and(|code| matches!(code & 255, 5 | 6));
    if contention {
        ApiError::service_unavailable("sitemap_writer_busy")
    } else {
        ApiError::from(error)
    }
}
