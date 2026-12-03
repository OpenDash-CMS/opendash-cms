//! Numeric sitemap parts are persistent IDs, not positions in a cached plan.
pub use super::sitemap_index_read::{
    SitemapPreparedPlan as SitemapPlan, prepared_sitemap_part,
    prepared_sitemap_plan as sitemap_plan,
};

/// Compatibility for internal callers that already hold a root read snapshot.
/// Part requests still validate their own fresh snapshot and current fences.
pub async fn serialize_sitemap_part(
    db: &sqlx::SqlitePool,
    _plan: &SitemapPlan,
    id: usize,
) -> crate::error::ApiResult<String> {
    prepared_sitemap_part(db, id).await
}
