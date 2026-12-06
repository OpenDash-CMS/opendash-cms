use std::collections::HashMap;

use opendash_core::commerce::{ProductKind, format_money};
use sqlx::{Row, SqliteConnection};

use crate::error::ApiResult;

use super::{
    ProductSummaryView, format_price_range, media_url_for_id,
    storefront::{first_media_from_gallery_or_values, plain_excerpt_from_values},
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

    let mut url_map = HashMap::new();
    for r in &rows {
        if let Ok(eid) = r.try_get::<i64, _>("id")
            && let Ok(Some(path)) =
                crate::storage::seo::resolve_public_entry_path_in_tx(conn, eid).await
        {
            url_map.insert(eid, path);
        }
    }

    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let eid: i64 = r.try_get("id")?;
        let vals_json: String = r.try_get("values_json")?;
        let gallery_json: String = r.try_get("gallery_json")?;
        let var_thumb: Option<String> = r.try_get("variant_thumb")?;
        let thumb = first_media_from_gallery_or_values(&gallery_json, &vals_json)
            .or_else(|| media_url_for_id(var_thumb.as_deref()));
        let pmin: i64 = r.try_get("price_min_minor")?;
        let pmax: i64 = r.try_get("price_max_minor")?;
        let cmp: Option<i64> = r.try_get("compare_at_min_minor")?;
        let kind_raw: String = r.try_get("product_kind")?;
        items.push(ProductSummaryView {
            entry_id: eid,
            locale: r.try_get("locale")?,
            title: r.try_get("title")?,
            slug: r.try_get("slug")?,
            url: url_map.get(&eid).cloned(),
            excerpt: plain_excerpt_from_values(&vals_json),
            product_kind: ProductKind::from_db(&kind_raw).unwrap_or(ProductKind::Simple),
            currency: settings.currency.clone(),
            price_min_minor: pmin,
            price_max_minor: pmax,
            price_formatted: format_price_range(pmin, pmax, &settings.currency),
            compare_at_min_minor: cmp,
            compare_at_formatted: cmp.map(|v| format_money(v, &settings.currency)),
            in_stock: r.try_get::<i64, _>("in_stock")? != 0,
            total_stock: r.try_get("total_stock")?,
            sales_count: r.try_get("sales_count")?,
            thumbnail_url: thumb,
            default_variant_id: r.try_get("default_variant_id")?,
            variant_count: r.try_get("variant_count")?,
        });
    }
    Ok(items)
}
