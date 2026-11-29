//! Snapshot purge candidates in child-before-parent order; transitions recheck CAS.
use crate::error::ApiResult;
use sqlx::SqlitePool;
pub async fn empty_trash_candidates(
    db: &SqlitePool,
    type_key: &str,
    locale: Option<&str>,
) -> ApiResult<Vec<(i64, i64)>> {
    Ok(sqlx::query_as("WITH RECURSIVE tree(id, depth) AS (SELECT id, 0 FROM content_entries WHERE content_type_key = ? AND parent_id IS NULL UNION ALL SELECT e.id, tree.depth + 1 FROM content_entries e JOIN tree ON e.parent_id = tree.id WHERE e.content_type_key = ? AND tree.depth < 100) SELECT e.id, e.version FROM content_entries e LEFT JOIN tree ON tree.id = e.id WHERE e.content_type_key = ? AND e.trashed_at IS NOT NULL AND (? IS NULL OR e.locale = ?) ORDER BY COALESCE(tree.depth, 0) DESC, e.id DESC").bind(type_key).bind(type_key).bind(type_key).bind(locale).bind(locale).fetch_all(db).await?)
}
