use crate::error::ApiResult;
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
    super::sitemap_index_read::prepared_html_sitemap(db, locale, page).await
}
