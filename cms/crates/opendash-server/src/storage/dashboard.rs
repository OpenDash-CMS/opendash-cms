//! Read-only M3 Dashboard counts. One SQLite SELECT gives one consistent snapshot.
use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::ApiResult;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct PublicationCounts {
    pub draft: i64,
    pub published: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DashboardCounts {
    pub post: PublicationCounts,
    pub page: PublicationCounts,
    pub cpt_counts: std::collections::BTreeMap<String, PublicationCounts>,
    pub recent_entries: Vec<RecentEntry>,
    pub recent_contact_count: Option<i64>,
    pub recent_404_count: Option<i64>,
}

pub async fn get_counts(db: &SqlitePool) -> ApiResult<DashboardCounts> {
    // CASE returns 0 for all nonmatching rows. The aggregate has exactly
    // one output row even when content_entries is empty. CPTs are excluded
    // at the SQL boundary; pagination cannot affect any of these counts.
    let (post_draft, post_published, page_draft, page_published): (i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT
                COUNT(CASE WHEN content_type_key = 'post' AND publication_status = 'draft' THEN 1 END),
                COUNT(CASE WHEN content_type_key = 'post' AND publication_status = 'published' THEN 1 END),
                COUNT(CASE WHEN content_type_key = 'page' AND publication_status = 'draft' THEN 1 END),
                COUNT(CASE WHEN content_type_key = 'page' AND publication_status = 'published' THEN 1 END)
             FROM content_entries
             WHERE content_type_key IN ('post', 'page')
               AND trashed_at IS NULL
               AND EXISTS (SELECT 1 FROM site_locales sl WHERE sl.code = content_entries.locale AND sl.deleted_at IS NULL)",
        )
        .fetch_one(db)
        .await?;

    Ok(DashboardCounts {
        cpt_counts: Default::default(),
        recent_entries: Vec::new(),
        recent_contact_count: None,
        recent_404_count: None,
        post: PublicationCounts {
            draft: post_draft,
            published: post_published,
        },
        page: PublicationCounts {
            draft: page_draft,
            published: page_published,
        },
    })
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, sqlx::FromRow)]
pub struct RecentEntry {
    pub id: i64,
    pub content_type_key: String,
    pub title: String,
    pub publication_status: String,
    pub locale: String,
    pub updated_at: String,
}

pub async fn get_dashboard(db: &SqlitePool, is_admin: bool) -> ApiResult<DashboardCounts> {
    let mut counts = get_counts(db).await?;
    counts.recent_entries = sqlx::query_as("SELECT e.id, e.content_type_key, e.title, e.publication_status, e.locale, e.updated_at FROM content_entries e JOIN content_types t ON t.key = e.content_type_key JOIN site_locales sl ON sl.code = e.locale WHERE e.trashed_at IS NULL AND sl.deleted_at IS NULL AND sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1) AND t.provider_status = 'active' AND t.declaration_state = 'declared' AND e.content_type_key NOT IN ('pattern', 'section') ORDER BY e.updated_at DESC, e.id DESC LIMIT 8").fetch_all(db).await?;
    let rows: Vec<(String, i64, i64)> = sqlx::query_as("SELECT e.content_type_key, SUM(e.publication_status = 'draft'), SUM(e.publication_status = 'published') FROM content_entries e JOIN content_types t ON t.key = e.content_type_key JOIN site_locales sl ON sl.code = e.locale WHERE e.trashed_at IS NULL AND sl.deleted_at IS NULL AND sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1) AND t.provider_status = 'active' AND t.declaration_state = 'declared' AND e.content_type_key NOT IN ('post', 'page', 'pattern', 'section') GROUP BY e.content_type_key").fetch_all(db).await?;
    counts.cpt_counts = rows
        .into_iter()
        .map(|(key, draft, published)| (key, PublicationCounts { draft, published }))
        .collect();
    if is_admin {
        counts.recent_contact_count = Some(
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM contact_submissions WHERE triage_status = 'unread'",
            )
            .fetch_one(db)
            .await?,
        );
        counts.recent_404_count = Some(sqlx::query_scalar("SELECT COUNT(*) FROM not_found_logs WHERE last_seen_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-7 days')").fetch_one(db).await?);
    }
    Ok(counts)
}
