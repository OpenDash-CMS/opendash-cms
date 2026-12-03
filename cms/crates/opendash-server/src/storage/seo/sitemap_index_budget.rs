//! A cancelled/timed-out pooled connection is closed, never reused with a handler.
use crate::error::{ApiError, ApiResult};
use sqlx::{Sqlite, SqlitePool, pool::PoolConnection};
use std::time::Instant;
pub async fn sitemap_budget_connection<F>(
    db: &SqlitePool,
    deadline: Instant,
    mut allowed: F,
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
        handle.set_progress_handler(1000, move || Instant::now() < deadline && allowed());
    }
    sqlx::query("PRAGMA busy_timeout=100")
        .execute(&mut *conn)
        .await?;
    Ok(conn)
}
