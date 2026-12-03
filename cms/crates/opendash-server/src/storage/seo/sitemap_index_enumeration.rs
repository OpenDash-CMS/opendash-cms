//! Durable base enumeration and indexed reverse dependency expansion.
use super::{sitemap_index::*, sitemap_index_queue::SitemapDirtyClaim};
use crate::error::ApiResult;
use serde_json::{Value, json};
use sqlx::SqliteConnection;

pub async fn enumerate_sitemap_keys(
    conn: &mut SqliteConnection,
    state: &SitemapIndexState,
) -> ApiResult<Vec<IndexRouteKey>> {
    let high: Value = serde_json::from_str(&state.high_water)?;
    let cursor: Value = serde_json::from_str(&state.enum_cursor)?;
    let rows:Vec<(i64,String,String,i64)>=match state.enum_kind {
        1=>sqlx::query_as("SELECT 1,'home',code,0 FROM site_locales WHERE code>? AND code<=? ORDER BY code LIMIT 128").bind(cursor.as_str().unwrap_or("")).bind(high["locale"].as_str().unwrap_or("")).fetch_all(conn).await?,
        2=>sqlx::query_as("SELECT 2,CAST(id AS TEXT),locale,id FROM content_entries WHERE id>? AND id<=? ORDER BY id LIMIT 128").bind(cursor.as_i64().unwrap_or(0)).bind(high["entry"].as_i64().unwrap_or(0)).fetch_all(conn).await?,
        3=>sqlx::query_as("SELECT 3,t.key,l.code,0 FROM content_types t CROSS JOIN site_locales l WHERE t.key<=? AND l.code<=? AND (t.key,l.code)>(?,?) ORDER BY t.key,l.code LIMIT 128").bind(high["type"].as_str().unwrap_or("")).bind(high["locale"].as_str().unwrap_or("")).bind(cursor[0].as_str().unwrap_or("")).bind(cursor[1].as_str().unwrap_or("")).fetch_all(conn).await?,
        4=>sqlx::query_as("SELECT 4,CAST(id AS TEXT),locale,id FROM taxonomy_terms WHERE id>? AND id<=? ORDER BY id LIMIT 128").bind(cursor.as_i64().unwrap_or(0)).bind(high["term"].as_i64().unwrap_or(0)).fetch_all(conn).await?,
        _=>vec![],
    };
    Ok(rows
        .into_iter()
        .map(|(kind, entity_key, locale, numeric_id)| IndexRouteKey {
            kind,
            entity_key,
            locale,
            numeric_id,
        })
        .collect())
}
pub fn enumeration_cursor(key: &IndexRouteKey) -> String {
    match key.kind {
        1 => json!(key.locale),
        3 => json!([key.entity_key, key.locale]),
        _ => json!(key.numeric_id),
    }
    .to_string()
}
pub async fn expand_sitemap_scope(
    conn: &mut SqliteConnection,
    claim: &SitemapDirtyClaim,
) -> ApiResult<Vec<IndexRouteKey>> {
    let cursor: Option<IndexRouteKey> = serde_json::from_str(&claim.expansion_cursor)?;
    let after = cursor.unwrap_or(IndexRouteKey {
        kind: 0,
        entity_key: String::new(),
        locale: String::new(),
        numeric_id: 0,
    });
    // The expensive reverse fanout is keyset-limited BEFORE joining/merging
    // direct identities. This is also what discovers tombstones/blocked rows.
    let query="WITH reverse_keys AS MATERIALIZED (
      SELECT d.route_kind,d.entity_key,d.locale FROM sitemap_index_dependencies d
      WHERE d.scope_kind=?1 AND d.scope_key=?2 AND (d.route_kind,d.entity_key,d.locale)>(?3,?4,?5)
      ORDER BY d.route_kind,d.entity_key,d.locale LIMIT 128
    ), impacted AS (
      SELECT d.route_kind AS kind,d.entity_key,d.locale,r.numeric_id FROM reverse_keys d JOIN sitemap_index_rows r USING(route_kind,entity_key,locale)
      UNION SELECT 2,CAST(id AS TEXT),locale,id FROM content_entries WHERE ?1='entry' AND id=CAST(?2 AS INTEGER)
      UNION SELECT 2,CAST(id AS TEXT),locale,id FROM content_entries WHERE ?1='translation_group' AND content_type_key=CASE WHEN ?1='translation_group' THEN json_extract(?2,'$[0]') END AND translation_group_id=CASE WHEN ?1='translation_group' THEN json_extract(?2,'$[1]') END
      UNION SELECT 4,CAST(id AS TEXT),locale,id FROM taxonomy_terms WHERE ?1='term' AND id=CAST(?2 AS INTEGER)
      UNION SELECT 4,CAST(id AS TEXT),locale,id FROM taxonomy_terms WHERE ?1='term_group' AND kind=CASE WHEN ?1='term_group' THEN json_extract(?2,'$[0]') END AND translation_group_id=CASE WHEN ?1='term_group' THEN json_extract(?2,'$[1]') END
      UNION SELECT 3,key,CASE WHEN ?1='archive' THEN json_extract(?2,'$[1]') END,0 FROM content_types WHERE ?1='archive' AND key=CASE WHEN ?1='archive' THEN json_extract(?2,'$[0]') END
      UNION SELECT 1,'home',locale,0 FROM site_reading_settings WHERE ?1='entry' AND (homepage_page_id=CAST(?2 AS INTEGER) OR posts_page_id=CAST(?2 AS INTEGER))
    ) SELECT kind,entity_key,locale,numeric_id FROM impacted WHERE (kind,entity_key,locale)>(?3,?4,?5) ORDER BY kind,entity_key,locale LIMIT 128";
    let rows: Vec<(i64, String, String, i64)> = sqlx::query_as(query)
        .bind(&claim.scope_kind)
        .bind(&claim.scope_key)
        .bind(after.kind)
        .bind(after.entity_key)
        .bind(after.locale)
        .fetch_all(conn)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(kind, entity_key, locale, numeric_id)| IndexRouteKey {
            kind,
            entity_key,
            locale,
            numeric_id,
        })
        .collect())
}
