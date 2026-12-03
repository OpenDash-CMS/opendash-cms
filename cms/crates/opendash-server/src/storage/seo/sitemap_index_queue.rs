//! Persistent scopes and their monotonic versions; no global-counter CAS.
use super::sitemap_index::{IndexScope, SitemapIndexState};
use crate::error::ApiResult;
use sqlx::{SqliteConnection, SqlitePool};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SitemapDirtyClaim {
    pub scope_kind: String,
    pub scope_key: String,
    pub revision: i64,
    pub expansion_cursor: String,
}
impl SitemapDirtyClaim {
    pub fn scope(&self) -> IndexScope {
        IndexScope::new(&self.scope_kind, self.scope_key.clone())
    }
}
pub async fn next_sitemap_dirty(
    conn: &mut SqliteConnection,
) -> ApiResult<Option<SitemapDirtyClaim>> {
    Ok(sqlx::query_as("SELECT scope_kind,scope_key,revision,expansion_cursor FROM sitemap_dirty WHERE next_attempt_at<=unixepoch() ORDER BY next_attempt_at,revision LIMIT 1").fetch_optional(conn).await?)
}
pub async fn dependency_versions(
    conn: &mut SqliteConnection,
    scopes: &[IndexScope],
) -> ApiResult<Vec<(IndexScope, i64)>> {
    let raw = serde_json::to_string(scopes)?;
    let rows:Vec<(String,String,i64)>=sqlx::query_as("SELECT json_extract(j.value,'$.kind'),json_extract(j.value,'$.key'),COALESCE(v.revision,0) FROM json_each(?) j LEFT JOIN sitemap_source_versions v ON v.scope_kind=json_extract(j.value,'$.kind') AND v.scope_key=json_extract(j.value,'$.key') ORDER BY 1,2").bind(raw).fetch_all(conn).await?;
    Ok(rows
        .into_iter()
        .map(|(k, s, v)| (IndexScope::new(&k, s), v))
        .collect())
}
pub async fn versions_match(
    conn: &mut SqliteConnection,
    expected: &[(IndexScope, i64)],
) -> ApiResult<bool> {
    let scopes: Vec<_> = expected.iter().map(|(k, _)| k.clone()).collect();
    Ok(dependency_versions(conn, &scopes).await? == expected)
}
pub async fn claim_matches(
    conn: &mut SqliteConnection,
    claim: &SitemapDirtyClaim,
) -> ApiResult<bool> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM sitemap_dirty WHERE scope_kind=? AND scope_key=? AND revision=?",
    )
    .bind(&claim.scope_kind)
    .bind(&claim.scope_key)
    .bind(claim.revision)
    .fetch_one(conn)
    .await?
        == 1)
}
pub async fn acknowledge_scope(
    conn: &mut SqliteConnection,
    claim: &SitemapDirtyClaim,
) -> ApiResult<()> {
    sqlx::query("DELETE FROM sitemap_dirty WHERE scope_kind=? AND scope_key=? AND revision=?")
        .bind(&claim.scope_kind)
        .bind(&claim.scope_key)
        .bind(claim.revision)
        .execute(conn)
        .await?;
    Ok(())
}
pub async fn defer_sitemap_scope(db: &SqlitePool, claim: &SitemapDirtyClaim) -> ApiResult<()> {
    sqlx::query("UPDATE sitemap_dirty SET attempts=attempts+1,next_attempt_at=unixepoch()+CASE attempts WHEN 0 THEN 1 WHEN 1 THEN 5 WHEN 2 THEN 30 ELSE 300 END,error_code='sitemap_refresh_failed' WHERE scope_kind=? AND scope_key=? AND revision=?").bind(&claim.scope_kind).bind(&claim.scope_key).bind(claim.revision).execute(db).await?;
    Ok(())
}
pub async fn start_sitemap_enumeration(
    conn: &mut SqliteConnection,
    state: &SitemapIndexState,
) -> ApiResult<()> {
    let entries: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id),0) FROM content_entries")
        .fetch_one(&mut *conn)
        .await?;
    let terms: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id),0) FROM taxonomy_terms")
        .fetch_one(&mut *conn)
        .await?;
    let locale: String = sqlx::query_scalar("SELECT COALESCE(MAX(code),'') FROM site_locales")
        .fetch_one(&mut *conn)
        .await?;
    let kind: String = sqlx::query_scalar("SELECT COALESCE(MAX(key),'') FROM content_types")
        .fetch_one(&mut *conn)
        .await?;
    let high =
        serde_json::json!({"entry":entries,"term":terms,"locale":locale,"type":kind}).to_string();
    sqlx::query("UPDATE sitemap_index_state SET phase='building',enum_kind=1,enum_cursor='null',high_water=?,cutoff_revision=?,last_error_code=NULL WHERE id=1 AND policy_revision=?").bind(high).bind(state.source_revision).bind(state.policy_revision).execute(&mut *conn).await?;
    // The current high-water snapshot covers pre-existing events. New events
    // committed after this transaction remain and are never erased by progress.
    sqlx::query("DELETE FROM sitemap_dirty WHERE revision<=?")
        .bind(state.source_revision)
        .execute(conn)
        .await?;
    Ok(())
}
