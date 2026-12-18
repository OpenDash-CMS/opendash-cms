use std::collections::{BTreeSet, HashMap};

use opendash_core::commerce::{ActiveFlashSaleVariantDto, CurrencyConfig, format_money};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection};

use crate::{auth::current_time_secs, error::ApiResult};

use super::{
    ProductSummaryView, ProductTermChip, ProductVariantView, ProductView,
    product_media::{
        ActiveCommerceMedia, active_id_set_from_map, extract_featured_image_id,
        load_active_media_map_in_conn, load_commerce_public_policy_in_conn, media_url_from_map,
        merge_product_media_ids, parse_gallery_media_ids,
    },
    storefront_enrich::{ProductOptionView, compute_discount_percent, format_price_range},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductAttributeRow {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub unit: Option<String>,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductBatchItemDto {
    #[serde(flatten)]
    pub summary: ProductSummaryView,
    #[serde(default)]
    pub default_sku: Option<String>,
    #[serde(default)]
    pub categories: Vec<ProductTermChip>,
    #[serde(default)]
    pub attributes: Vec<ProductAttributeRow>,
    #[serde(default)]
    pub options: Vec<ProductOptionView>,
}

pub(crate) async fn load_active_flash_sales_by_variant_ids(
    conn: &mut SqliteConnection,
    variant_ids: &[i64],
    currency: &CurrencyConfig,
) -> ApiResult<HashMap<i64, ActiveFlashSaleVariantDto>> {
    let unique: Vec<i64> = variant_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique.is_empty() {
        return Ok(HashMap::new());
    }
    let now_iso = super::flash_sales::now_utc_iso_fixed();
    let ids_json = serde_json::to_string(&unique)?;
    let rows = sqlx::query(
        "SELECT fsi.id AS flash_sale_item_id, fsi.flash_sale_id, fsi.variant_id,
                fs.name AS campaign_name, fs.starts_at, fs.ends_at,
                v.price_minor AS regular_price_minor, fsi.sale_price_minor,
                fsi.quota_total, fsi.quota_sold, fsi.per_customer_limit
           FROM commerce_flash_sale_items fsi
           JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
           JOIN commerce_variants v ON v.id = fsi.variant_id
          WHERE fs.status = 'active'
            AND fs.starts_at <= ?
            AND fs.ends_at > ?
            AND fsi.quota_sold < fsi.quota_total
            AND fsi.variant_id IN (SELECT value FROM json_each(?))
          ORDER BY fs.priority DESC, fsi.sale_price_minor ASC, fs.id ASC",
    )
    .bind(&now_iso)
    .bind(&now_iso)
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut out = HashMap::new();
    for r in rows {
        let vid: i64 = r.try_get("variant_id")?;
        if out.contains_key(&vid) {
            continue;
        }
        let regular_price_minor: i64 = r.try_get("regular_price_minor")?;
        let sale_price_minor: i64 = r.try_get("sale_price_minor")?;
        let quota_total: i64 = r.try_get("quota_total")?;
        let quota_sold: i64 = r.try_get("quota_sold")?;
        out.insert(
            vid,
            ActiveFlashSaleVariantDto {
                flash_sale_id: r.try_get("flash_sale_id")?,
                flash_sale_item_id: r.try_get("flash_sale_item_id")?,
                campaign_name: r.try_get("campaign_name")?,
                starts_at: r.try_get("starts_at")?,
                ends_at: r.try_get("ends_at")?,
                regular_price_minor,
                regular_price_formatted: format_money(regular_price_minor, currency),
                sale_price_minor,
                sale_price_formatted: format_money(sale_price_minor, currency),
                quota_total,
                quota_sold,
                quota_remaining: (quota_total - quota_sold).max(0),
                per_customer_limit: r.try_get("per_customer_limit")?,
            },
        );
    }
    Ok(out)
}

pub(super) fn apply_flash_sales_to_variant(
    v: &mut ProductVariantView,
    fs: &ActiveFlashSaleVariantDto,
    currency: &CurrencyConfig,
) {
    let reg = v.price_minor;
    let eff = reg.min(fs.sale_price_minor);
    v.regular_price_minor = Some(reg);
    v.regular_price_formatted = Some(format_money(reg, currency));
    v.active_flash_sale = Some(fs.clone());
    if eff < reg {
        let eff_cmp = v.compare_at_minor.map(|c| c.max(reg)).or(Some(reg));
        v.price_minor = eff;
        v.price_formatted = format_money(eff, currency);
        v.compare_at_minor = eff_cmp;
        v.compare_at_formatted = eff_cmp.map(|c| format_money(c, currency));
        v.discount_percent = compute_discount_percent(eff, eff_cmp);
    }
}

pub(super) fn roll_up_product_flash_sale(pv: &mut ProductView) {
    if pv.variants.is_empty() || !pv.variants.iter().any(|v| v.active_flash_sale.is_some()) {
        return;
    }
    let eff_min = pv
        .variants
        .iter()
        .map(|v| v.price_minor)
        .min()
        .unwrap_or(pv.price_min_minor);
    let eff_max = pv
        .variants
        .iter()
        .map(|v| v.price_minor)
        .max()
        .unwrap_or(pv.price_max_minor);
    let reg_min = pv
        .variants
        .iter()
        .map(|v| v.regular_price_minor.unwrap_or(v.price_minor))
        .min()
        .unwrap_or(pv.price_min_minor);
    let eff_cmp = pv.variants.iter().filter_map(|v| v.compare_at_minor).min();
    let chosen_fs = pv
        .variants
        .iter()
        .find(|v| v.is_default && v.active_flash_sale.is_some())
        .or_else(|| {
            pv.variants
                .iter()
                .filter(|v| v.active_flash_sale.is_some())
                .min_by_key(|v| {
                    v.active_flash_sale
                        .as_ref()
                        .map_or(i64::MAX, |f| f.sale_price_minor)
                })
        })
        .and_then(|v| v.active_flash_sale.clone());

    pv.regular_price_min_minor = Some(reg_min);
    pv.price_min_minor = eff_min;
    pv.price_max_minor = eff_max;
    pv.price_formatted = format_price_range(eff_min, eff_max, &pv.currency);
    pv.compare_at_min_minor = eff_cmp;
    pv.compare_at_formatted = eff_cmp.map(|c| format_money(c, &pv.currency));
    pv.discount_percent = compute_discount_percent(eff_min, eff_cmp);
    pv.active_flash_sale = chosen_fs;
}

pub(super) async fn apply_flash_sales_to_product_view_in_conn(
    conn: &mut SqliteConnection,
    pv: &mut ProductView,
) -> ApiResult<()> {
    let vids: Vec<i64> = pv.variants.iter().map(|v| v.id).collect();
    let map = load_active_flash_sales_by_variant_ids(conn, &vids, &pv.currency).await?;
    if map.is_empty() {
        return Ok(());
    }
    let currency = pv.currency.clone();
    for v in &mut pv.variants {
        if let Some(fs) = map.get(&v.id) {
            apply_flash_sales_to_variant(v, fs, &currency);
        }
    }
    roll_up_product_flash_sale(pv);
    Ok(())
}

pub(super) async fn apply_flash_sales_to_summaries_in_conn(
    conn: &mut SqliteConnection,
    items: &mut [ProductSummaryView],
) -> ApiResult<()> {
    let entry_ids: Vec<i64> = items
        .iter()
        .map(|i| i.entry_id)
        .filter(|&id| id > 0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if entry_ids.is_empty() {
        return Ok(());
    }
    let now_iso = super::flash_sales::now_utc_iso_fixed();
    let ids_json = serde_json::to_string(&entry_ids)?;

    let active_entry_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
           FROM commerce_flash_sale_items fsi
           JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
          WHERE fs.status = 'active'
            AND fs.starts_at <= ?
            AND fs.ends_at > ?
            AND fsi.quota_sold < fsi.quota_total
            AND fsi.entry_id IN (SELECT value FROM json_each(?))",
    )
    .bind(&now_iso)
    .bind(&now_iso)
    .bind(&ids_json)
    .fetch_one(&mut *conn)
    .await?;
    if active_entry_count == 0 {
        return Ok(());
    }

    let var_rows = sqlx::query(
        "SELECT id, entry_id, price_minor, compare_at_minor, is_default
           FROM commerce_variants
          WHERE entry_id IN (SELECT value FROM json_each(?))
          ORDER BY entry_id ASC, position ASC, id ASC",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut variants_by_entry: HashMap<i64, Vec<(i64, i64, Option<i64>, bool)>> = HashMap::new();
    let mut all_vids = Vec::with_capacity(var_rows.len());
    for r in var_rows {
        let vid: i64 = r.try_get("id")?;
        let eid: i64 = r.try_get("entry_id")?;
        let price: i64 = r.try_get("price_minor")?;
        let cmp: Option<i64> = r.try_get("compare_at_minor")?;
        let is_def: bool = r.try_get::<i64, _>("is_default")? != 0;
        all_vids.push(vid);
        variants_by_entry
            .entry(eid)
            .or_default()
            .push((vid, price, cmp, is_def));
    }

    let currency = items[0].currency.clone();
    let flash_by_var = load_active_flash_sales_by_variant_ids(conn, &all_vids, &currency).await?;
    if flash_by_var.is_empty() {
        return Ok(());
    }

    for summary in items.iter_mut() {
        let Some(entry_vars) = variants_by_entry.get(&summary.entry_id) else {
            continue;
        };
        if !entry_vars
            .iter()
            .any(|(vid, _, _, _)| flash_by_var.contains_key(vid))
        {
            continue;
        }
        let mut eff_min = i64::MAX;
        let mut eff_max = i64::MIN;
        let mut reg_min = i64::MAX;
        let mut cmp_eff: Option<i64> = None;
        let mut def_fs: Option<&ActiveFlashSaleVariantDto> = None;
        let mut best_fs: Option<&ActiveFlashSaleVariantDto> = None;

        for &(vid, price, cmp, is_def) in entry_vars {
            reg_min = reg_min.min(price);
            if let Some(fs) = flash_by_var.get(&vid) {
                let eff = price.min(fs.sale_price_minor);
                eff_min = eff_min.min(eff);
                eff_max = eff_max.max(eff);
                let v_cmp = if eff < price {
                    cmp.map(|c| c.max(price)).or(Some(price))
                } else {
                    cmp
                };
                if let Some(vc) = v_cmp {
                    cmp_eff = Some(cmp_eff.map_or(vc, |cur| cur.min(vc)));
                }
                if is_def {
                    def_fs = Some(fs);
                }
                if best_fs.is_none_or(|b| fs.sale_price_minor < b.sale_price_minor) {
                    best_fs = Some(fs);
                }
            } else {
                eff_min = eff_min.min(price);
                eff_max = eff_max.max(price);
                if let Some(vc) = cmp {
                    cmp_eff = Some(cmp_eff.map_or(vc, |cur| cur.min(vc)));
                }
            }
        }
        if eff_min == i64::MAX {
            continue;
        }
        summary.regular_price_min_minor = Some(reg_min);
        summary.regular_price_min_formatted = Some(format_money(reg_min, &summary.currency));
        summary.price_min_minor = eff_min;
        summary.price_max_minor = eff_max;
        summary.price_formatted = format_price_range(eff_min, eff_max, &summary.currency);
        summary.compare_at_min_minor = cmp_eff;
        summary.compare_at_formatted = cmp_eff.map(|c| format_money(c, &summary.currency));
        summary.discount_percent = compute_discount_percent(eff_min, cmp_eff);
        summary.active_flash_sale = def_fs.or(best_fs).cloned();
    }
    Ok(())
}

pub(super) fn build_variant_view(
    vr: &sqlx::sqlite::SqliteRow,
    currency: &CurrencyConfig,
    media_map: &HashMap<String, ActiveCommerceMedia>,
    allow_readable: bool,
    is_preview: bool,
) -> ApiResult<ProductVariantView> {
    let track = vr.try_get::<i64, _>("track_inventory")? != 0;
    let avail = (vr.try_get::<i64, _>("stock_qty")? - vr.try_get::<i64, _>("active_holds")?).max(0);
    let p = vr.try_get("price_minor")?;
    let cmp: Option<i64> = vr.try_get("compare_at_minor")?;
    let raw_img_id: Option<String> = vr.try_get("image_media_id")?;
    let img_id = raw_img_id.and_then(|s| {
        let trimmed = s.trim();
        (crate::storage::media::valid_media_id(trimmed) && media_map.contains_key(trimmed))
            .then(|| trimmed.to_owned())
    });
    let img_url = media_url_from_map(media_map, img_id.as_deref(), allow_readable, is_preview);
    Ok(ProductVariantView {
        id: vr.try_get("id")?,
        sku: vr.try_get("sku")?,
        title: vr.try_get("title")?,
        option1: vr.try_get("option1")?,
        option2: vr.try_get("option2")?,
        option3: vr.try_get("option3")?,
        price_minor: p,
        price_formatted: format_money(p, currency),
        regular_price_minor: None,
        regular_price_formatted: None,
        compare_at_minor: cmp,
        compare_at_formatted: cmp.map(|v| format_money(v, currency)),
        discount_percent: compute_discount_percent(p, cmp),
        track_inventory: track,
        in_stock: !track || avail > 0,
        available_qty: if track { avail } else { 999 },
        image_media_id: img_id,
        image_url: img_url,
        is_default: vr.try_get::<i64, _>("is_default")? != 0,
        active_flash_sale: None,
    })
}

pub(super) async fn load_card_products_in_conn(
    conn: &mut SqliteConnection,
    summaries: &std::collections::BTreeMap<i64, &ProductSummaryView>,
    out: &mut std::collections::BTreeMap<i64, ProductView>,
    is_preview: bool,
) -> ApiResult<()> {
    if summaries.is_empty() {
        return Ok(());
    }
    let mut sql = QueryBuilder::<Sqlite>::new(
        "SELECT v.*,pm.gallery_json,e.values_json, COALESCE((SELECT SUM(r.qty) FROM commerce_inventory_reservations r WHERE r.variant_id=v.id AND r.order_id IS NULL AND r.expires_at > ",
    );
    sql.push_bind(current_time_secs()).push("),0) AS active_holds FROM commerce_variants v JOIN commerce_product_meta pm ON pm.entry_id=v.entry_id JOIN content_entries e ON e.id=v.entry_id WHERE v.entry_id IN (");
    let mut list = sql.separated(",");
    for id in summaries.keys() {
        list.push_bind(*id);
    }
    sql.push(") ORDER BY v.entry_id,v.position,v.id");
    let rows = sql.build().fetch_all(&mut *conn).await?;
    let mut media_candidates = Vec::new();
    for row in &rows {
        if let Ok(vals) = row.try_get::<String, _>("values_json")
            && let Some(id) = extract_featured_image_id(&vals)
        {
            media_candidates.push(id);
        }
        if let Ok(gal) = row.try_get::<String, _>("gallery_json") {
            media_candidates.extend(parse_gallery_media_ids(&gal));
        }
        if let Ok(Some(vid_img)) = row.try_get::<Option<String>, _>("image_media_id") {
            media_candidates.push(vid_img);
        }
    }
    let media_map = load_active_media_map_in_conn(conn, &media_candidates).await?;
    let active_media = active_id_set_from_map(&media_map);
    let policy = load_commerce_public_policy_in_conn(conn).await?;

    let mut all_vids = Vec::with_capacity(rows.len());
    for row in &rows {
        if let Ok(vid) = row.try_get::<i64, _>("id") {
            all_vids.push(vid);
        }
    }
    let first_currency = summaries
        .values()
        .next()
        .map(|s| s.currency.clone())
        .unwrap_or_default();
    let flash_by_var =
        load_active_flash_sales_by_variant_ids(conn, &all_vids, &first_currency).await?;

    let mut products = std::collections::BTreeMap::new();
    for row in rows {
        let id: i64 = row.try_get("entry_id")?;
        let Some(item) = summaries.get(&id) else {
            continue;
        };
        let allow_readable = policy.can_expose_product_locale(&item.locale);
        let mut v =
            build_variant_view(&row, &item.currency, &media_map, allow_readable, is_preview)?;
        if let Some(fs) = flash_by_var.get(&v.id) {
            apply_flash_sales_to_variant(&mut v, fs, &item.currency);
        }
        let initial_media = if !products.contains_key(&id) {
            let gallery = parse_gallery_media_ids(row.try_get::<&str, _>("gallery_json")?);
            let featured = extract_featured_image_id(row.try_get::<&str, _>("values_json")?);
            let gallery_urls: Vec<String> =
                merge_product_media_ids(featured.as_deref(), &gallery, &active_media)
                    .into_iter()
                    .filter_map(|x| {
                        media_url_from_map(&media_map, Some(&x), allow_readable, is_preview)
                    })
                    .collect();
            let thumbnail_url = gallery_urls
                .first()
                .cloned()
                .or_else(|| item.thumbnail_url.clone());
            Some((gallery_urls, thumbnail_url))
        } else {
            None
        };
        let product = products.entry(id).or_insert_with(|| {
            let (gallery_urls, thumbnail_url) = initial_media.expect("initialized");
            ProductView {
                entry_id: id,
                locale: item.locale.clone(),
                title: item.title.clone(),
                slug: item.slug.clone(),
                url: item.url.clone(),
                excerpt: item.excerpt.clone(),
                product_kind: item.product_kind.clone(),
                currency: item.currency.clone(),
                price_min_minor: item.price_min_minor,
                price_max_minor: item.price_max_minor,
                price_formatted: item.price_formatted.clone(),
                regular_price_min_minor: item.regular_price_min_minor,
                compare_at_min_minor: item.compare_at_min_minor,
                compare_at_formatted: item.compare_at_formatted.clone(),
                discount_percent: item.discount_percent,
                rating_avg: item.rating_avg,
                review_count: item.review_count,
                in_stock: item.in_stock,
                total_stock: item.total_stock,
                sales_count: item.sales_count,
                gallery_urls,
                thumbnail_url,
                options: vec![],
                variants: vec![],
                categories: vec![],
                tags: vec![],
                active_flash_sale: item.active_flash_sale.clone(),
            }
        });
        product.variants.push(v);
    }
    let mut sql = QueryBuilder::<Sqlite>::new(
        "SELECT entry_id,name,position,values_json FROM commerce_product_options WHERE entry_id IN (",
    );
    let mut list = sql.separated(",");
    for id in summaries.keys() {
        list.push_bind(*id);
    }
    sql.push(") ORDER BY entry_id,position");
    for row in sql.build().fetch_all(&mut *conn).await? {
        let id: i64 = row.try_get("entry_id")?;
        if let Some(p) = products.get_mut(&id) {
            p.options.push(ProductOptionView {
                name: row.try_get("name")?,
                position: row.try_get("position")?,
                values: serde_json::from_str(row.try_get("values_json")?).unwrap_or_default(),
            });
        }
    }
    for (id, mut p) in products {
        roll_up_product_flash_sale(&mut p);
        out.entry(id).or_insert(p);
    }
    Ok(())
}
