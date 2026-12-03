//! Preflight relation/schema bytes BEFORE the existing hydrators allocate them.
use crate::{
    error::{ApiError, ApiResult},
    storage::sitemap::SitemapSourceRow,
};
use sqlx::SqliteConnection;
pub async fn preflight_annotations(
    conn: &mut SqliteConnection,
    rows: &[SitemapSourceRow],
) -> ApiResult<()> {
    let ids: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.0, 1 | 2) && r.1 > 0)
        .map(|r| r.1)
        .collect();
    let terms: Vec<_> = rows.iter().filter(|r| r.0 == 4).map(|r| r.1).collect();
    let ids = serde_json::to_string(&ids)?;
    let terms = serde_json::to_string(&terms)?;
    let (count,bytes):(i64,i64)=sqlx::query_as("SELECT COUNT(*),COALESCE(SUM(length(CAST(t.kind AS BLOB))+32),0) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id IN(SELECT value FROM json_each(?))").bind(&ids).fetch_one(&mut *conn).await?;
    if count > 8192 || bytes > 128 * 1024 {
        return Err(ApiError::service_unavailable("sitemap_split_batch"));
    }
    // Wildcard groups are charged once for EACH cached target schema, matching
    // actual loader multiplicity; inactive groups are still charged if loaded.
    let sql="WITH targets(kind,skey,domain) AS (
 SELECT DISTINCT 'content_type',content_type_key,'content' FROM content_entries WHERE id IN(SELECT value FROM json_each(?1))
 UNION SELECT DISTINCT 'taxonomy_term',kind,'term' FROM taxonomy_terms WHERE id IN(SELECT value FROM json_each(?2))
 ), payloads(bytes) AS (
 SELECT length(CAST(c.definition_json AS BLOB)) FROM targets t JOIN content_types c ON t.kind='content_type' AND c.key=t.skey
 UNION ALL SELECT length(CAST(d.settings_json AS BLOB))+length(CAST(d.label AS BLOB)) FROM targets t JOIN taxonomy_definitions d ON t.kind='taxonomy_term' AND d.key=t.skey
 UNION ALL SELECT length(CAST(g.fields_json AS BLOB))+length(CAST(g.location_rules_json AS BLOB))+length(CAST(g.presentation_json AS BLOB))+length(CAST(g.description AS BLOB))+length(CAST(g.title AS BLOB)) FROM targets t JOIN content_field_group_targets a ON a.target_kind=t.kind AND a.target_key IN(t.skey,'*') JOIN content_field_groups g ON g.group_id=a.group_id AND g.domain=t.domain
 ) SELECT COALESCE(SUM(bytes),0),COUNT(*) FROM payloads";
    let (schema_bytes, groups): (i64, i64) = sqlx::query_as(sql)
        .bind(ids)
        .bind(terms)
        .fetch_one(&mut *conn)
        .await?;
    if schema_bytes > 128 * 1024 || groups > 256 {
        return Err(ApiError::service_unavailable("sitemap_split_batch"));
    }
    Ok(())
}
pub async fn preflight_policy_sources(
    conn: &mut SqliteConnection,
    entries: &[i64],
    terms: &[i64],
) -> ApiResult<()> {
    let (metadata,projection):(i64,i64)=sqlx::query_as("SELECT (SELECT COALESCE(SUM(length(CAST(title AS BLOB))+length(CAST(content_type_key AS BLOB))+length(CAST(translation_group_id AS BLOB))+64),0) FROM content_entries WHERE id IN(SELECT value FROM json_each(?1)))+(SELECT COALESCE(SUM(length(CAST(name AS BLOB))+length(CAST(kind AS BLOB))+length(CAST(translation_group_id AS BLOB))+64),0) FROM taxonomy_terms WHERE id IN(SELECT value FROM json_each(?2))), (SELECT COALESCE(SUM(length(CAST(seo_json AS BLOB))),0) FROM plugin_entry_projections WHERE entry_id IN(SELECT value FROM json_each(?1)))").bind(serde_json::to_string(entries)?).bind(serde_json::to_string(terms)?).fetch_one(conn).await?;
    if metadata > 128 * 1024 || projection > 256 * 1024 {
        return Err(ApiError::service_unavailable("sitemap_split_batch"));
    }
    Ok(())
}

/// Count bounded JSON nodes in SQLite before serde can allocate a dense Value tree.
pub async fn preflight_value_nodes(
    conn: &mut SqliteConnection,
    rows: &[SitemapSourceRow],
) -> ApiResult<()> {
    let entries: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.0, 1 | 2) && r.1 > 0)
        .map(|r| r.1)
        .collect();
    let terms: Vec<_> = rows.iter().filter(|r| r.0 == 4).map(|r| r.1).collect();
    let nodes:i64=sqlx::query_scalar("SELECT COUNT(*) FROM (SELECT 1 FROM content_entries e,json_tree(e.values_json) j WHERE e.id IN(SELECT value FROM json_each(?1)) UNION ALL SELECT 1 FROM taxonomy_terms t,json_tree(t.values_json) j WHERE t.id IN(SELECT value FROM json_each(?2)) LIMIT 8193)").bind(serde_json::to_string(&entries)?).bind(serde_json::to_string(&terms)?).fetch_one(conn).await?;
    if nodes > 8192 {
        return Err(ApiError::service_unavailable("sitemap_split_batch"));
    }
    Ok(())
}
