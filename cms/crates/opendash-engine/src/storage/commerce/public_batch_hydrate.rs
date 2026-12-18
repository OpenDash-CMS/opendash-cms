use std::collections::{BTreeMap, BTreeSet, HashMap};

use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

use super::{
    ProductAttributeRow, ProductBatchItemDto, ProductOptionView, ProductTermChip, ProductView,
    product_media::{
        collect_summary_row_media_candidates, load_active_media_map_in_conn,
        load_commerce_public_policy_in_conn,
    },
    storefront_enrich::{
        enrich_product_summaries_in_conn, fallback_product_category_url, map_product_summary_row,
        resolve_product_urls_in_conn,
    },
};

pub(crate) fn pick_attribute_label(
    labels_json: &str,
    resolved_locale: &str,
    default_locale: &str,
    fallback_code: &str,
) -> String {
    let map: BTreeMap<String, String> = serde_json::from_str(labels_json).unwrap_or_default();
    for cand in [resolved_locale, default_locale, "en"] {
        if let Some(val) = map.get(cand) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
    }
    if let Some(first) = map.values().map(|s| s.trim()).find(|s| !s.is_empty()) {
        return first.to_owned();
    }
    fallback_code.to_owned()
}

pub async fn load_product_attributes_for_entries_in_conn(
    conn: &mut SqliteConnection,
    entry_ids: &[i64],
    resolved_locale: &str,
    default_locale: &str,
) -> ApiResult<HashMap<i64, Vec<ProductAttributeRow>>> {
    let unique_ids: Vec<i64> = entry_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let ids_json = serde_json::to_string(&unique_ids)?;

    let prod_rows = sqlx::query(
        "SELECT pa.entry_id, a.code AS attr_code, a.labels AS attr_labels, a.unit,
                av.labels AS val_labels, av.code AS val_code
           FROM commerce_product_attributes pa
           JOIN commerce_attributes a ON a.id = pa.attr_id
           JOIN commerce_attribute_values av ON av.id = pa.value_id
          WHERE pa.entry_id IN (SELECT value FROM json_each(?))
          ORDER BY pa.entry_id ASC, a.position ASC, a.code ASC, av.position ASC, av.code ASC",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let var_rows = sqlx::query(
        "SELECT DISTINCT cv.entry_id, a.position AS attr_pos, a.code AS attr_code,
                a.labels AS attr_labels, a.unit, av.position AS val_pos,
                av.labels AS val_labels, av.code AS val_code
           FROM commerce_variant_attributes va
           JOIN commerce_variants cv ON cv.id = va.variant_id
           JOIN commerce_attributes a ON a.id = va.attr_id
           JOIN commerce_attribute_values av ON av.id = va.value_id
          WHERE cv.entry_id IN (SELECT value FROM json_each(?))
          ORDER BY cv.entry_id ASC, attr_pos ASC, attr_code ASC, val_pos ASC, val_code ASC",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut per_entry: HashMap<i64, Vec<ProductAttributeRow>> = HashMap::new();
    let mut index_map: HashMap<(i64, String), usize> = HashMap::new();

    for row in prod_rows.into_iter().chain(var_rows.into_iter()) {
        let eid: i64 = row.try_get("entry_id")?;
        let attr_code: String = row.try_get("attr_code")?;
        let attr_labels: String = row.try_get("attr_labels")?;
        let unit: Option<String> = row.try_get("unit")?;
        let val_labels: String = row.try_get("val_labels")?;
        let val_code: String = row.try_get("val_code")?;

        let attr_name =
            pick_attribute_label(&attr_labels, resolved_locale, default_locale, &attr_code);
        let val_name =
            pick_attribute_label(&val_labels, resolved_locale, default_locale, &val_code);

        let rows = per_entry.entry(eid).or_default();
        if let Some(&idx) = index_map.get(&(eid, attr_code.clone())) {
            if !rows[idx].values.iter().any(|v| v == &val_name) {
                rows[idx].values.push(val_name);
            }
        } else {
            let idx = rows.len();
            index_map.insert((eid, attr_code.clone()), idx);
            rows.push(ProductAttributeRow {
                code: attr_code,
                name: attr_name,
                unit,
                values: vec![val_name],
            });
        }
    }
    Ok(per_entry)
}

pub async fn load_public_product_detail(
    db: &SqlitePool,
    entry_id: i64,
    locale_opt: Option<&str>,
) -> ApiResult<Option<(ProductView, Vec<ProductAttributeRow>)>> {
    if entry_id <= 0 {
        return Ok(None);
    }
    let mut conn = db.acquire().await?;
    if !crate::storage::settings::is_commerce_enabled_in_conn(&mut conn).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    let default_locale =
        crate::storage::settings::get_default_locale_code_in_conn(&mut conn).await?;
    let target_locale = match locale_opt.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => {
            crate::storage::settings::resolve_requested_locale_in_conn(&mut conn, Some(l)).await?
        }
        None => {
            let Some(entry_loc) = sqlx::query_scalar::<_, String>(
                "SELECT e.locale
                   FROM content_entries e
                   JOIN commerce_product_meta pm ON pm.entry_id = e.id
                  WHERE e.id = ?
                    AND e.content_type_key = 'product'
                    AND e.publication_status = 'published'
                    AND e.trashed_at IS NULL
                  LIMIT 1",
            )
            .bind(entry_id)
            .fetch_optional(&mut *conn)
            .await?
            else {
                return Ok(None);
            };
            entry_loc
        }
    };
    let Some(pv) = super::storefront::get_public_product_view_in_conn(
        &mut conn,
        entry_id,
        &target_locale,
        None,
    )
    .await?
    else {
        return Ok(None);
    };
    let mut attrs_map = load_product_attributes_for_entries_in_conn(
        &mut conn,
        &[entry_id],
        &target_locale,
        &default_locale,
    )
    .await?;
    let attrs = attrs_map.remove(&entry_id).unwrap_or_default();
    Ok(Some((pv, attrs)))
}

pub async fn load_public_products_batch(
    db: &SqlitePool,
    entry_ids: &[i64],
    locale_opt: Option<&str>,
) -> ApiResult<Vec<ProductBatchItemDto>> {
    let mut conn = db.acquire().await?;
    if !crate::storage::settings::is_commerce_enabled_in_conn(&mut conn).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    if entry_ids.is_empty() {
        return Ok(Vec::new());
    }
    let default_locale =
        crate::storage::settings::get_default_locale_code_in_conn(&mut conn).await?;
    let resolved_locale = match locale_opt.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => {
            crate::storage::settings::resolve_requested_locale_in_conn(&mut conn, Some(l)).await?
        }
        None => default_locale.clone(),
    };
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
    let ids_json = serde_json::to_string(entry_ids)?;

    let rows = sqlx::query(
        "SELECT e.id, e.locale, e.title, e.slug, e.values_json,
                pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json,
                (SELECT v.id FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_variant_id,
                (SELECT v.sku FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_sku,
                (SELECT v.image_media_id FROM commerce_variants v WHERE v.entry_id = e.id AND v.image_media_id IS NOT NULL ORDER BY v.is_default DESC, v.position ASC LIMIT 1) AS variant_thumb,
                (SELECT COUNT(*) FROM commerce_variants v WHERE v.entry_id = e.id) AS variant_count
           FROM content_entries e
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
          WHERE e.id IN (SELECT value FROM json_each(?))
            AND e.locale = ?
            AND e.content_type_key = 'product'
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL",
    )
    .bind(&ids_json)
    .bind(&resolved_locale)
    .fetch_all(&mut *conn)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let order_rank: HashMap<i64, usize> = entry_ids
        .iter()
        .enumerate()
        .map(|(i, &id)| (id, i))
        .collect();
    let mut ordered_rows = rows;
    ordered_rows.sort_by_key(|r| {
        let eid = r.try_get::<i64, _>("id").unwrap_or(0);
        order_rank.get(&eid).copied().unwrap_or(usize::MAX)
    });

    let found_ids: Vec<i64> = ordered_rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("id").ok())
        .collect();
    let url_map = resolve_product_urls_in_conn(&mut conn, &found_ids).await;
    let candidates = collect_summary_row_media_candidates(&ordered_rows);
    let media_map = load_active_media_map_in_conn(&mut conn, &candidates).await?;
    let policy = load_commerce_public_policy_in_conn(&mut conn).await?;

    let mut summaries = Vec::with_capacity(ordered_rows.len());
    let mut default_sku_by_id = HashMap::new();
    for r in &ordered_rows {
        let eid: i64 = r.try_get("id")?;
        let sku: Option<String> = r.try_get("default_sku")?;
        default_sku_by_id.insert(eid, sku);
        summaries.push(map_product_summary_row(
            r,
            &url_map,
            &media_map,
            &policy,
            false,
            &settings.currency,
        )?);
    }
    enrich_product_summaries_in_conn(&mut conn, &resolved_locale, &mut summaries).await?;

    let found_ids_json = serde_json::to_string(&found_ids)?;
    let cat_rows = sqlx::query(
        "SELECT ett.entry_id, tt.id, tt.name, tt.slug
           FROM entry_terms ett
           JOIN taxonomy_terms tt ON tt.id = ett.term_id
          WHERE ett.entry_id IN (SELECT value FROM json_each(?))
            AND tt.kind = 'product_cat'
            AND tt.locale = ?
          ORDER BY ett.entry_id ASC, tt.name ASC, tt.id ASC",
    )
    .bind(&found_ids_json)
    .bind(&resolved_locale)
    .fetch_all(&mut *conn)
    .await?;

    let term_ids: Vec<i64> = cat_rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("id").ok())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let term_urls = crate::storage::permalinks::batch_canonical_term_paths_for_locale_in_tx(
        &mut conn,
        &term_ids,
        Some(&resolved_locale),
    )
    .await?;
    let mut categories_by_entry: HashMap<i64, Vec<ProductTermChip>> = HashMap::new();
    for tr in cat_rows {
        let eid: i64 = tr.try_get("entry_id")?;
        let tid: i64 = tr.try_get("id")?;
        let slug: String = tr.try_get("slug")?;
        let url = term_urls.get(&tid).cloned().unwrap_or_else(|| {
            fallback_product_category_url(&slug, &resolved_locale, &default_locale)
        });
        categories_by_entry
            .entry(eid)
            .or_default()
            .push(ProductTermChip {
                id: tid,
                name: tr.try_get("name")?,
                slug,
                url: Some(url),
            });
    }

    let opt_rows = sqlx::query(
        "SELECT entry_id, name, position, values_json
           FROM commerce_product_options
          WHERE entry_id IN (SELECT value FROM json_each(?))
          ORDER BY entry_id ASC, position ASC, id ASC",
    )
    .bind(&found_ids_json)
    .fetch_all(&mut *conn)
    .await?;
    let mut options_by_entry: HashMap<i64, Vec<ProductOptionView>> = HashMap::new();
    for orow in opt_rows {
        let eid: i64 = orow.try_get("entry_id")?;
        let vals_raw: String = orow.try_get("values_json")?;
        options_by_entry
            .entry(eid)
            .or_default()
            .push(ProductOptionView {
                name: orow.try_get("name")?,
                position: orow.try_get("position")?,
                values: serde_json::from_str(&vals_raw).unwrap_or_default(),
            });
    }

    let mut attrs_by_entry = load_product_attributes_for_entries_in_conn(
        &mut conn,
        &found_ids,
        &resolved_locale,
        &default_locale,
    )
    .await?;

    let mut out = Vec::with_capacity(summaries.len());
    for summary in summaries {
        let eid = summary.entry_id;
        out.push(ProductBatchItemDto {
            summary,
            default_sku: default_sku_by_id.remove(&eid).flatten(),
            categories: categories_by_entry.remove(&eid).unwrap_or_default(),
            attributes: attrs_by_entry.remove(&eid).unwrap_or_default(),
            options: options_by_entry.remove(&eid).unwrap_or_default(),
        });
    }
    Ok(out)
}
