use crate::{error::ApiResult, storage::settings};
use sqlx::SqlitePool;
#[derive(Debug)]
pub struct HtmlSitemapItem {
    pub path: String,
    pub label: String,
    pub group: String,
}
pub async fn html_sitemap_page(
    db: &SqlitePool,
    locale: &str,
    page: i64,
) -> ApiResult<Vec<HtmlSitemapItem>> {
    let mut tx = db.begin().await?;
    let settings = settings::get_public_in_conn(&mut tx).await?;
    if !settings.indexing_enabled {
        return Ok(Vec::new());
    }
    let sql = format!(
        "WITH {}, {} SELECT ix.canonical_path,CASE ix.route_kind WHEN 1 THEN COALESCE(e.title,'Home') WHEN 2 THEN e.title WHEN 3 THEN json_extract(t.definition_json,'$.label') ELSE tm.name END,CASE ix.route_kind WHEN 1 THEN 'Home' WHEN 2 THEN e.content_type_key WHEN 3 THEN ix.archive_key ELSE tm.kind END FROM indexable ix LEFT JOIN content_entries e ON ix.route_kind IN (1,2) AND e.id=ix.stable_id LEFT JOIN content_types t ON ix.route_kind=3 AND t.key=ix.archive_key LEFT JOIN taxonomy_terms tm ON ix.route_kind=4 AND tm.id=ix.stable_id WHERE ix.sitemap_included=1 AND ix.locale=?2 AND ix.canonical_path IS NOT NULL ORDER BY ix.route_kind,ix.stable_id,ix.locale LIMIT 101 OFFSET ?3",
        super::EFFECTIVE_POLICY_CTES,
        super::INDEXABLE_ROUTES_UNION
    );
    let rows: Vec<(String, String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(settings.public_origin.as_deref().unwrap_or(""))
        .bind(locale)
        .bind((page - 1) * 100)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(rows
        .into_iter()
        .map(|(path, label, group)| HtmlSitemapItem { path, label, group })
        .collect())
}
