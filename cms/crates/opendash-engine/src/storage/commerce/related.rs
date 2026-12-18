use sqlx::{Row, SqliteConnection};

use crate::error::ApiResult;

use super::{
    ProductSummaryView,
    product_media::{
        collect_summary_row_media_candidates, load_active_media_map_in_conn,
        load_commerce_public_policy_in_conn,
    },
    storefront_enrich::{
        enrich_product_summaries_in_conn, map_product_summary_row, resolve_product_urls_in_conn,
    },
};

pub async fn query_related_products_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
    locale: &str,
    limit: i64,
    include_drafts: bool,
) -> ApiResult<Vec<ProductSummaryView>> {
    let lim = limit.clamp(1, 12);
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(Vec::new());
    }
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let allow_drafts = if include_drafts { 1_i64 } else { 0_i64 };

    let rows = sqlx::query(
        "SELECT e.id, e.locale, e.title, e.slug, e.values_json,
                pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json,
                (SELECT v.id FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_variant_id,
                (SELECT v.image_media_id FROM commerce_variants v WHERE v.entry_id = e.id AND v.image_media_id IS NOT NULL ORDER BY v.is_default DESC, v.position ASC LIMIT 1) AS variant_thumb,
                (SELECT COUNT(*) FROM commerce_variants v WHERE v.entry_id = e.id) AS variant_count,
                COALESCE((
                    SELECT SUM(CASE tt.kind WHEN 'product_cat' THEN 3 WHEN 'product_tag' THEN 1 ELSE 0 END)
                      FROM entry_terms et_cand
                      JOIN entry_terms et_src ON et_src.term_id = et_cand.term_id AND et_src.entry_id = ?
                      JOIN taxonomy_terms tt ON tt.id = et_cand.term_id
                     WHERE et_cand.entry_id = e.id AND tt.kind IN ('product_cat', 'product_tag')
                ), 0) AS affinity_score
           FROM content_entries e
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
          WHERE e.id != ?
            AND e.locale = ?
            AND e.content_type_key = 'product'
            AND (? != 0 OR e.publication_status = 'published')
            AND e.trashed_at IS NULL
          ORDER BY affinity_score DESC, pm.in_stock DESC, COALESCE(e.published_at, e.created_at) DESC, e.id DESC
          LIMIT ?",
    )
    .bind(entry_id)
    .bind(entry_id)
    .bind(locale)
    .bind(allow_drafts)
    .bind(lim)
    .fetch_all(&mut *conn)
    .await?;

    let ids: Vec<i64> = rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("id").ok())
        .collect();
    let url_map = resolve_product_urls_in_conn(conn, &ids).await;
    let candidates = collect_summary_row_media_candidates(&rows);
    let media_map = load_active_media_map_in_conn(conn, &candidates).await?;
    let policy = load_commerce_public_policy_in_conn(conn).await?;

    let mut items = Vec::with_capacity(rows.len());
    for r in &rows {
        items.push(map_product_summary_row(
            r,
            &url_map,
            &media_map,
            &policy,
            include_drafts,
            &settings.currency,
        )?);
    }
    enrich_product_summaries_in_conn(conn, locale, &mut items).await?;
    Ok(items)
}
