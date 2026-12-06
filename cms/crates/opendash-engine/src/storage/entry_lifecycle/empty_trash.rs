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

/// Rechecks bulk-only exclusions under the same writer reservation as deletion.
pub async fn purge_empty_trash_entry(
    db: &SqlitePool,
    command: &super::LifecycleCommand,
    authority: &super::LifecycleAuthority<'_>,
    plugins: &crate::plugin::PluginManager,
) -> ApiResult<super::EntryCommitReceipt> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if bulk_purge_is_protected(
        &mut tx,
        command.entry_id,
        plugins.has_pending_lifecycle_entry(&command.type_key, command.entry_id),
    )
    .await?
    {
        return Err(crate::error::ApiError::conflict(
            "Entry protected by Reading Settings or a pending plugin confirmation.",
        ));
    }
    let receipt = super::apply_lifecycle_in_tx(&mut tx, command, authority).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(receipt)
}

pub(in crate::storage) async fn bulk_purge_is_protected(
    conn: &mut sqlx::SqliteConnection,
    entry_id: i64,
    pending: bool,
) -> ApiResult<bool> {
    let assigned: i64 = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM site_reading_settings WHERE homepage_page_id = ? OR posts_page_id = ?)").bind(entry_id).bind(entry_id).fetch_one(conn).await?;
    Ok(assigned != 0 || pending)
}
