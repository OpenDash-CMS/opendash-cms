use std::collections::{BTreeMap, BTreeSet};

use opendash_core::commerce::CurrencyConfig;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection};

use crate::error::ApiResult;

use super::{
    BuilderCommerceHydration, ProductSummaryView,
    product_media::{
        collect_summary_row_media_candidates, load_active_media_map_in_conn,
        load_commerce_public_policy_in_conn,
    },
    storefront_block_collectors::CollectedCommerceTargets,
    storefront_enrich::{
        enrich_product_summaries_in_conn, map_product_summary_row, resolve_product_urls_in_conn,
    },
};

pub type VariantSwatchMap = BTreeMap<i64, BTreeMap<String, String>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashSaleBlockItemView {
    pub summary: ProductSummaryView,
    pub quota_total: Option<i64>,
    pub quota_sold: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashSaleBlockView {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub starts_at: String,
    pub ends_at: String,
    pub items: Vec<FlashSaleBlockItemView>,
}

fn valid_swatch_hex(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    (s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| s.to_owned())
}

pub(super) fn has_extra_targets(targets: &CollectedCommerceTargets<'_>) -> bool {
    targets.needs_product_attrs
        || targets.needs_variant_swatches
        || targets.needs_product_field_attrs
        || targets.needs_free_shipping
        || !targets.flash_sale_nodes.is_empty()
}

pub async fn load_active_free_shipping_threshold_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<Option<i64>> {
    let min_minor: Option<i64> = sqlx::query_scalar(
        "SELECT MIN(r.min_subtotal_minor)
           FROM commerce_shipping_rates r
           JOIN commerce_shipping_zones z ON z.id = r.zone_id
          WHERE z.active = 1 AND r.active = 1
            AND r.kind = 'free_over_subtotal' AND r.min_subtotal_minor > 0",
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(min_minor.filter(|&v| v > 0))
}

pub async fn load_flash_sale_block_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    campaign_slug: Option<&str>,
    limit: i64,
    is_preview: bool,
) -> ApiResult<Option<FlashSaleBlockView>> {
    let now_iso = super::flash_sales::now_utc_iso_fixed();
    let camp_row = match campaign_slug.map(str::trim).filter(|s| !s.is_empty()) {
        Some(slug) => {
            sqlx::query(
                "SELECT id, name, slug, starts_at, ends_at FROM commerce_flash_sales
              WHERE slug = ? AND status = 'active' AND starts_at <= ? AND ends_at > ? LIMIT 1",
            )
            .bind(slug)
            .bind(&now_iso)
            .bind(&now_iso)
            .fetch_optional(&mut *conn)
            .await?
        }
        None => {
            sqlx::query(
                "SELECT id, name, slug, starts_at, ends_at FROM commerce_flash_sales
              WHERE status = 'active' AND starts_at <= ? AND ends_at > ?
              ORDER BY priority DESC, id ASC LIMIT 1",
            )
            .bind(&now_iso)
            .bind(&now_iso)
            .fetch_optional(&mut *conn)
            .await?
        }
    };
    let Some(camp) = camp_row else {
        return Ok(None);
    };
    let fs_id: i64 = camp.try_get("id")?;
    let lim = limit.clamp(1, 24);
    let allow_drafts = if is_preview { 1_i64 } else { 0_i64 };
    let rows = sqlx::query(
        "WITH agg AS (
            SELECT entry_id, SUM(quota_total) AS quota_total, SUM(quota_sold) AS quota_sold, MIN(position) AS min_pos
              FROM commerce_flash_sale_items WHERE flash_sale_id = ? GROUP BY entry_id
         )
         SELECT e.id, e.locale, e.title, e.slug, e.values_json,
                pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json,
                (SELECT v.id FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_variant_id,
                (SELECT v.image_media_id FROM commerce_variants v WHERE v.entry_id = e.id AND v.image_media_id IS NOT NULL ORDER BY v.is_default DESC, v.position ASC LIMIT 1) AS variant_thumb,
                (SELECT COUNT(*) FROM commerce_variants v WHERE v.entry_id = e.id) AS variant_count,
                agg.quota_total, agg.quota_sold
           FROM agg
           JOIN content_entries e ON e.id = agg.entry_id
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
          WHERE e.locale = ? AND e.content_type_key = 'product'
            AND (? != 0 OR e.publication_status = 'published') AND e.trashed_at IS NULL
          ORDER BY agg.min_pos ASC, e.id ASC LIMIT ?",
    )
    .bind(fs_id)
    .bind(locale)
    .bind(allow_drafts)
    .bind(lim)
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() {
        return Ok(None);
    }
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let ids: Vec<i64> = rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("id").ok())
        .collect();
    let url_map = resolve_product_urls_in_conn(conn, &ids).await;
    let candidates = collect_summary_row_media_candidates(&rows);
    let media_map = load_active_media_map_in_conn(conn, &candidates).await?;
    let policy = load_commerce_public_policy_in_conn(conn).await?;
    let mut summaries = Vec::with_capacity(rows.len());
    let mut quotas = Vec::with_capacity(rows.len());
    for r in &rows {
        summaries.push(map_product_summary_row(
            r,
            &url_map,
            &media_map,
            &policy,
            is_preview,
            &settings.currency,
        )?);
        let qt: Option<i64> = r.try_get("quota_total")?;
        let qs: i64 = r.try_get("quota_sold")?;
        quotas.push((qt.filter(|&v| v > 0), qs.max(0)));
    }
    enrich_product_summaries_in_conn(conn, locale, &mut summaries).await?;
    let items = summaries
        .into_iter()
        .zip(quotas)
        .map(
            |(summary, (quota_total, quota_sold))| FlashSaleBlockItemView {
                summary,
                quota_total,
                quota_sold,
            },
        )
        .collect();
    Ok(Some(FlashSaleBlockView {
        id: fs_id,
        name: camp.try_get("name")?,
        slug: camp.try_get("slug")?,
        starts_at: camp.try_get("starts_at")?,
        ends_at: camp.try_get("ends_at")?,
        items,
    }))
}

pub(super) async fn load_variant_swatches_for_entries_in_conn(
    conn: &mut SqliteConnection,
    entry_ids: &[i64],
    resolved_locale: &str,
    default_locale: &str,
) -> ApiResult<VariantSwatchMap> {
    let unique_ids: Vec<i64> = entry_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let ids_json = serde_json::to_string(&unique_ids)?;
    let rows = sqlx::query(
        "SELECT DISTINCT cv.entry_id, av.code, av.labels, av.color
           FROM commerce_variant_attributes va
           JOIN commerce_variants cv ON cv.id = va.variant_id
           JOIN commerce_attribute_values av ON av.id = va.value_id
          WHERE cv.entry_id IN (SELECT value FROM json_each(?))
            AND av.color IS NOT NULL
            AND av.color != ''",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut out: VariantSwatchMap = BTreeMap::new();
    for row in rows {
        let eid: i64 = row.try_get("entry_id")?;
        let Some(hex) = valid_swatch_hex(row.try_get::<Option<String>, _>("color")?.as_deref())
        else {
            continue;
        };
        let code: String = row.try_get("code")?;
        let labels_json: String = row.try_get("labels")?;
        let entry_map = out.entry(eid).or_default();
        let code_norm = code.trim().to_lowercase();
        if !code_norm.is_empty() {
            entry_map.entry(code_norm).or_insert_with(|| hex.clone());
        }
        let picked = super::public_batch_hydrate::pick_attribute_label(
            &labels_json,
            resolved_locale,
            default_locale,
            &code,
        );
        let picked_norm = picked.trim().to_lowercase();
        if !picked_norm.is_empty() {
            entry_map.insert(picked_norm, hex.clone());
        }
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&labels_json) {
            for val in map.values() {
                let norm = val.trim().to_lowercase();
                if !norm.is_empty() {
                    entry_map.entry(norm).or_insert_with(|| hex.clone());
                }
            }
        }
    }
    Ok(out)
}

pub(super) async fn hydrate_extras_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    currency: &CurrencyConfig,
    current_entry_id: Option<i64>,
    is_preview: bool,
    targets: &CollectedCommerceTargets<'_>,
    out: &mut BuilderCommerceHydration,
) -> ApiResult<()> {
    if !has_extra_targets(targets) {
        return Ok(());
    }
    if targets.needs_free_shipping {
        out.free_shipping_currency = Some(currency.clone());
        out.free_shipping_threshold_minor =
            load_active_free_shipping_threshold_in_conn(conn).await?;
    }
    if !targets.flash_sale_nodes.is_empty() {
        let mut cache: BTreeMap<(Option<String>, i64), Option<FlashSaleBlockView>> =
            BTreeMap::new();
        for (node_id, slug, limit) in &targets.flash_sale_nodes {
            if out.flash_sale_blocks.contains_key(*node_id) {
                continue;
            }
            let key = (slug.clone(), *limit);
            let loaded = if let Some(cached) = cache.get(&key) {
                cached.clone()
            } else {
                let res = load_flash_sale_block_in_conn(
                    conn,
                    locale,
                    slug.as_deref(),
                    *limit,
                    is_preview,
                )
                .await?;
                cache.insert(key, res.clone());
                res
            };
            out.flash_sale_blocks.insert((*node_id).to_owned(), loaded);
        }
    }
    if targets.needs_product_field_attrs && !out.products_by_id.is_empty() {
        let ids = serde_json::to_string(&out.products_by_id.keys().collect::<Vec<_>>())
            .unwrap_or_default();
        let rows = sqlx::query(
            "WITH links(pid,vid,val) AS (
                SELECT entry_id,0,value_id FROM commerce_product_attributes WHERE entry_id IN (SELECT value FROM json_each(?1))
                UNION ALL
                SELECT v.entry_id,v.id,l.value_id FROM commerce_variant_attributes l JOIN commerce_variants v ON v.id=l.variant_id WHERE v.entry_id IN (SELECT value FROM json_each(?1))
             )
             SELECT pid,vid,a.code,v.labels,v.code FROM links JOIN commerce_attribute_values v ON v.id=val JOIN commerce_attributes a ON a.id=v.attr_id WHERE a.filterable=1 ORDER BY v.position,v.id",
        )
        .bind(ids)
        .fetch_all(&mut *conn)
        .await?;
        for row in rows {
            let labels: serde_json::Value =
                serde_json::from_str(row.get::<&str, _>(3)).unwrap_or_default();
            let label = labels
                .get(locale)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| row.get(4));
            out.public_attributes
                .entry((row.get(0), row.get(1), row.get(2)))
                .or_default()
                .push(label.to_owned());
        }
    }

    let mut pids: BTreeSet<i64> = out.products_by_id.keys().copied().collect();
    if let Some(eid) = current_entry_id.filter(|&id| id > 0) {
        pids.insert(eid);
    }
    if pids.is_empty() {
        return Ok(());
    }
    let pid_list: Vec<i64> = pids.into_iter().collect();
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;

    if targets.needs_product_attrs {
        let rows = super::public_batch_hydrate::load_product_attributes_for_entries_in_conn(
            conn,
            &pid_list,
            locale,
            &default_locale,
        )
        .await?;
        for (eid, list) in rows {
            out.product_attr_rows.insert(eid, list);
        }
    }
    if targets.needs_variant_swatches {
        let swatches =
            load_variant_swatches_for_entries_in_conn(conn, &pid_list, locale, &default_locale)
                .await?;
        for (eid, map) in swatches {
            out.variant_swatches.insert(eid, map);
        }
    }
    Ok(())
}
