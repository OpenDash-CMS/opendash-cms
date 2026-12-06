//! Persistent, disposable sitemap read model. Source transactions own invalidation.
use crate::error::ApiResult;
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

pub const INDEX_FORMAT: i64 = 1;
pub const XML_LIMIT: usize = 48 * 1024 * 1024;
pub const SOURCE_LIMIT: i64 = 512 * 1024;
pub const CHUNK_INPUT_LIMIT: i64 = 1024 * 1024;
pub const CHUNK_OUTPUT_LIMIT: usize = 2 * 1024 * 1024;
pub const FRAGMENT_LIMIT: usize = 512 * 1024;
// The same document envelope is used for byte accounting and delivery.
pub const XML_OPEN: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n";
pub const XML_CLOSE: &str = "</urlset>\n";
pub fn envelope_bytes() -> i64 {
    (XML_OPEN.len() + XML_CLOSE.len()) as i64
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct IndexRouteKey {
    pub kind: i64,
    pub entity_key: String,
    pub locale: String,
    pub numeric_id: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct IndexScope {
    pub kind: String,
    pub key: String,
}
impl IndexScope {
    pub fn new(kind: &str, key: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            key: key.into(),
        }
    }
}
pub fn group_key(kind: &str, group: &str) -> String {
    serde_json::json!([kind, group]).to_string()
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SitemapIndexState {
    pub format_version: i64,
    pub policy_revision: i64,
    pub source_revision: i64,
    pub phase: String,
    pub enum_kind: i64,
    pub enum_cursor: String,
    pub high_water: String,
    pub cutoff_revision: i64,
}
pub async fn sitemap_index_state(conn: &mut SqliteConnection) -> ApiResult<SitemapIndexState> {
    Ok(sqlx::query_as("SELECT format_version,policy_revision,source_revision,phase,enum_kind,enum_cursor,high_water,cutoff_revision FROM sitemap_index_state WHERE id=1").fetch_one(conn).await?)
}
#[derive(Debug, Clone, Serialize)]
pub struct SitemapIndexStatus {
    pub phase: String,
    pub ready_count: i64,
    pub dirty_count: i64,
    pub failed_count: i64,
    pub oldest_pending_age_seconds: i64,
    pub last_completed_at: Option<String>,
    pub error_codes: Vec<String>,
    pub enumeration_kind: i64,
}
pub async fn sitemap_index_status(db: &SqlitePool) -> ApiResult<SitemapIndexStatus> {
    let mut tx = db.begin().await?;
    let s = sitemap_index_state(&mut tx).await?;
    let (ready,failed):(i64,i64)=sqlx::query_as("SELECT COALESCE(SUM(row_state='ready' AND policy_revision=?),0),COALESCE(SUM(row_state='blocked' AND policy_revision=?),0) FROM sitemap_index_rows").bind(s.policy_revision).bind(s.policy_revision).fetch_one(&mut *tx).await?;
    let fenced:i64=sqlx::query_scalar("SELECT COUNT(*) FROM (SELECT DISTINCT d.route_kind,d.entity_key,d.locale FROM sitemap_dirty q JOIN sitemap_index_dependencies d ON d.scope_kind=q.scope_kind AND d.scope_key=q.scope_key JOIN sitemap_index_rows r ON r.route_kind=d.route_kind AND r.entity_key=d.entity_key AND r.locale=d.locale WHERE r.policy_revision=? AND r.row_state='ready')").bind(s.policy_revision).fetch_one(&mut *tx).await?;
    let ready = ready - fenced;
    let (dirty, age): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*),COALESCE(MAX(unixepoch()-created_at),0) FROM sitemap_dirty",
    )
    .fetch_one(&mut *tx)
    .await?;
    let last = sqlx::query_scalar("SELECT last_completed_at FROM sitemap_index_state WHERE id=1")
        .fetch_one(&mut *tx)
        .await?;
    let mut errors=sqlx::query_scalar("SELECT DISTINCT error_code FROM sitemap_index_rows WHERE row_state='blocked' AND policy_revision=? AND error_code IS NOT NULL UNION SELECT DISTINCT error_code FROM sitemap_dirty WHERE error_code IS NOT NULL LIMIT 20").bind(s.policy_revision).fetch_all(&mut *tx).await?;
    let infra: Option<String> =
        sqlx::query_scalar("SELECT last_error_code FROM sitemap_index_state WHERE id=1")
            .fetch_one(&mut *tx)
            .await?;
    if infra.is_some() && !errors.iter().any(|s| s == "sitemap_refresh_failed") {
        errors.push("sitemap_refresh_failed".to_string());
    }
    tx.commit().await?;
    Ok(SitemapIndexStatus {
        phase: s.phase,
        ready_count: ready,
        failed_count: failed,
        dirty_count: dirty,
        oldest_pending_age_seconds: age,
        last_completed_at: last,
        error_codes: errors,
        enumeration_kind: s.enum_kind,
    })
}
pub async fn request_sitemap_rebuild(db: &SqlitePool) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("UPDATE sitemap_index_state SET policy_revision=policy_revision+1,phase='unbuilt',last_error_code=NULL WHERE id=1").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
/// Only called on the isolated, authenticated restore copy, before activation.
pub async fn reset_sitemap_index_in_conn(conn: &mut SqliteConnection) -> ApiResult<()> {
    // Derived counters are untrusted on an isolated restore copy too. Removing
    // the singleton first prevents forged queue_count from breaking its delete
    // triggers. No source writes occur before the fresh singleton is installed.
    let old: Option<i64> =
        sqlx::query_scalar("SELECT policy_revision FROM sitemap_index_state WHERE id=1")
            .fetch_optional(&mut *conn)
            .await?;
    let policy = old
        .and_then(|v| v.checked_add(1))
        .filter(|v| *v > 0)
        .unwrap_or(1);
    sqlx::query("DELETE FROM sitemap_index_state")
        .execute(&mut *conn)
        .await?;
    for query in [
        "DELETE FROM sitemap_index_dependencies",
        "DELETE FROM sitemap_index_rows",
        "DELETE FROM sitemap_index_parts",
        "DELETE FROM sitemap_dirty",
        "DELETE FROM sitemap_source_versions",
    ] {
        sqlx::query(query).execute(&mut *conn).await?;
    }
    sqlx::query("INSERT INTO sitemap_index_state(id,format_version,policy_revision) VALUES(1,?,?)")
        .bind(INDEX_FORMAT)
        .bind(policy)
        .execute(conn)
        .await?;
    Ok(())
}
