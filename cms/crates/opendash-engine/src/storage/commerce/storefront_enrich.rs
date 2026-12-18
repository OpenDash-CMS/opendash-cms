use std::collections::{BTreeSet, HashMap};

use opendash_core::commerce::{CurrencyConfig, ProductKind, format_money};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use crate::error::ApiResult;

use super::{
    ProductSummaryView, ProductView,
    product_media::{
        ActiveCommerceMedia, CommercePublicPolicy, resolve_summary_thumbnail_url_from_map,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductOptionView {
    pub name: String,
    pub position: i64,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductTermChip {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub url: Option<String>,
}

pub fn format_decimal_price(minor: i64, decimal_digits: u8) -> String {
    let digits = decimal_digits.min(4) as u32;
    if digits == 0 {
        return minor.max(0).to_string();
    }
    let scale = 10_i64.pow(digits);
    let clamped = minor.max(0);
    format!(
        "{}.{:0width$}",
        clamped / scale,
        clamped % scale,
        width = digits as usize
    )
}

pub fn format_price_range(min_minor: i64, max_minor: i64, currency: &CurrencyConfig) -> String {
    if min_minor == max_minor {
        format_money(min_minor, currency)
    } else {
        format!(
            "{} - {}",
            format_money(min_minor, currency),
            format_money(max_minor, currency)
        )
    }
}

pub(super) fn plain_excerpt_from_values(values_json: &str) -> String {
    let Ok(val) = serde_json::from_str::<Value>(values_json) else {
        return String::new();
    };
    val.get("excerpt")
        .or_else(|| val.get("summary"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// Computes an integer `[1, 99]` discount percentage safely in `i128`.
pub fn compute_discount_percent(price_minor: i64, compare_at_minor: Option<i64>) -> Option<i64> {
    let cmp = compare_at_minor.filter(|&c| c > price_minor && price_minor > 0)?;
    Some((((cmp as i128 - price_minor as i128) * 100) / cmp as i128).clamp(1, 99) as i64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VariantPriceAggregate {
    pub price_min_minor: i64,
    pub price_max_minor: i64,
    pub compare_at_min_minor: Option<i64>,
    pub discount_percent: Option<i64>,
}

/// Computes catalog/summary pricing from per-variant `(price_minor, compare_at_minor)` pairs
/// without cross-pairing `MIN(price)` with an unrelated variant's `compare_at_minor`.
pub(super) fn summarize_variant_pricing<I>(variants: I) -> VariantPriceAggregate
where
    I: IntoIterator<Item = (i64, Option<i64>)>,
{
    let mut pmin = i64::MAX;
    let mut pmax = i64::MIN;
    let mut uniform_cmp_min: Option<i64> = None;
    let mut max_discount: Option<i64> = None;
    for (price, cmp) in variants {
        pmin = pmin.min(price);
        pmax = pmax.max(price);
        if let Some(valid_cmp) = cmp.filter(|&c| c > price && price > 0) {
            uniform_cmp_min = Some(uniform_cmp_min.map_or(valid_cmp, |cur| cur.min(valid_cmp)));
            if let Some(pct) = compute_discount_percent(price, Some(valid_cmp)) {
                max_discount = Some(max_discount.map_or(pct, |cur| cur.max(pct)));
            }
        }
    }
    if pmin == i64::MAX {
        return VariantPriceAggregate {
            price_min_minor: 0,
            price_max_minor: 0,
            compare_at_min_minor: None,
            discount_percent: None,
        };
    }
    if pmin == pmax {
        VariantPriceAggregate {
            price_min_minor: pmin,
            price_max_minor: pmax,
            compare_at_min_minor: uniform_cmp_min,
            discount_percent: compute_discount_percent(pmin, uniform_cmp_min),
        }
    } else {
        VariantPriceAggregate {
            price_min_minor: pmin,
            price_max_minor: pmax,
            compare_at_min_minor: None,
            discount_percent: max_discount,
        }
    }
}

/// Maps a catalog SQL row (`storefront.rs` & `related.rs`) into `ProductSummaryView`.
pub(super) fn map_product_summary_row(
    r: &sqlx::sqlite::SqliteRow,
    url_map: &HashMap<i64, String>,
    media_map: &HashMap<String, ActiveCommerceMedia>,
    policy: &CommercePublicPolicy,
    is_preview: bool,
    currency: &CurrencyConfig,
) -> ApiResult<ProductSummaryView> {
    let entry_id: i64 = r.try_get("id")?;
    let locale: String = r.try_get("locale")?;
    let vals_json: String = r.try_get("values_json")?;
    let gallery_json: String = r.try_get("gallery_json")?;
    let var_thumb: Option<String> = r.try_get("variant_thumb")?;
    let thumb = resolve_summary_thumbnail_url_from_map(
        &vals_json,
        &gallery_json,
        var_thumb.as_deref(),
        media_map,
        policy.can_expose_product_locale(&locale),
        is_preview,
    );
    let (pmin, pmax, cmp): (i64, i64, Option<i64>) = (
        r.try_get("price_min_minor")?,
        r.try_get("price_max_minor")?,
        r.try_get("compare_at_min_minor")?,
    );
    let valid_cmp = cmp
        .filter(|_| pmin == pmax)
        .filter(|&c| c > pmin && pmin > 0);
    let kind_raw: String = r.try_get("product_kind")?;
    Ok(ProductSummaryView {
        entry_id,
        locale,
        title: r.try_get("title")?,
        slug: r.try_get("slug")?,
        url: url_map.get(&entry_id).cloned(),
        excerpt: plain_excerpt_from_values(&vals_json),
        product_kind: ProductKind::from_db(&kind_raw).unwrap_or(ProductKind::Simple),
        currency: currency.clone(),
        price_min_minor: pmin,
        price_max_minor: pmax,
        price_formatted: format_price_range(pmin, pmax, currency),
        regular_price_min_minor: None,
        regular_price_min_formatted: None,
        compare_at_min_minor: valid_cmp,
        compare_at_formatted: valid_cmp.map(|v| format_money(v, currency)),
        discount_percent: compute_discount_percent(pmin, valid_cmp),
        rating_avg: None,
        review_count: 0,
        primary_category: None,
        in_stock: r.try_get::<i64, _>("in_stock")? != 0,
        total_stock: r.try_get("total_stock")?,
        sales_count: r.try_get("sales_count")?,
        thumbnail_url: thumb,
        default_variant_id: r.try_get("default_variant_id")?,
        variant_count: r.try_get("variant_count")?,
        active_flash_sale: None,
    })
}

pub(super) async fn load_product_terms_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<(Vec<ProductTermChip>, Vec<ProductTermChip>)> {
    let term_rows = sqlx::query(
        "SELECT tt.id, tt.kind, tt.name, tt.slug FROM entry_terms ett JOIN taxonomy_terms tt ON tt.id = ett.term_id WHERE ett.entry_id = ? AND tt.kind IN ('product_cat', 'product_tag') ORDER BY tt.name ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;
    let (mut categories, mut tags) = (Vec::new(), Vec::new());
    for tr in term_rows {
        let tid: i64 = tr.try_get("id")?;
        let kind: String = tr.try_get("kind")?;
        let chip = ProductTermChip {
            id: tid,
            name: tr.try_get("name")?,
            slug: tr.try_get("slug")?,
            url: crate::storage::permalinks::canonical_term_path_in_tx(conn, tid).await?,
        };
        if kind == "product_cat" {
            categories.push(chip);
        } else {
            tags.push(chip);
        }
    }
    Ok((categories, tags))
}

pub(super) async fn resolve_product_urls_in_conn(
    conn: &mut SqliteConnection,
    entry_ids: &[i64],
) -> HashMap<i64, String> {
    if let Ok(paths) =
        crate::storage::seo::resolve_public_entry_paths_by_entry_ids_in_conn(conn, entry_ids).await
    {
        return paths.into_iter().collect();
    }

    // A failed chunk discards the entire batch. Retry every ID separately so
    // a damaged record cannot suppress links for the rest of the catalog.
    let mut url_map = HashMap::with_capacity(entry_ids.len());
    for &eid in entry_ids {
        if let Ok(Some(path)) =
            crate::storage::seo::resolve_public_entry_path_in_tx(conn, eid).await
        {
            url_map.insert(eid, path);
        }
    }
    url_map
}

pub(super) fn fallback_product_taxonomy_url(
    taxonomy: &str,
    slug: &str,
    locale: &str,
    default_locale: &str,
) -> String {
    let prefix = match taxonomy {
        "product_brand" => "product-brand",
        "product_collection" => "product-collection",
        _ => "product-category",
    };
    if locale == default_locale {
        format!("/{prefix}/{slug}")
    } else {
        format!("/{locale}/{prefix}/{slug}")
    }
}

pub(super) fn fallback_product_category_url(
    slug: &str,
    locale: &str,
    default_locale: &str,
) -> String {
    fallback_product_taxonomy_url("product_cat", slug, locale, default_locale)
}

/// Enriches product card summaries in two grouped queries plus one batched permalink lookup (0 N+1).
pub async fn enrich_product_summaries_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    items: &mut [ProductSummaryView],
) -> ApiResult<()> {
    if items.is_empty() {
        return Ok(());
    }
    super::flash_sale_hydrate::apply_flash_sales_to_summaries_in_conn(conn, items).await?;
    let multi_ids: Vec<i64> = items
        .iter()
        .filter(|i| {
            i.active_flash_sale.is_none()
                && (i.variant_count > 1 || i.price_min_minor != i.price_max_minor)
        })
        .map(|i| i.entry_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !multi_ids.is_empty() {
        let multi_json = serde_json::to_string(&multi_ids)?;
        let var_rows = sqlx::query(
            "SELECT entry_id, price_minor, compare_at_minor
               FROM commerce_variants
              WHERE entry_id IN (SELECT value FROM json_each(?))
              ORDER BY entry_id ASC, position ASC, id ASC",
        )
        .bind(&multi_json)
        .fetch_all(&mut *conn)
        .await?;
        let mut by_entry: HashMap<i64, Vec<(i64, Option<i64>)>> = HashMap::new();
        for vr in var_rows {
            let eid: i64 = vr.try_get("entry_id")?;
            let price: i64 = vr.try_get("price_minor")?;
            let cmp: Option<i64> = vr.try_get("compare_at_minor")?;
            by_entry.entry(eid).or_default().push((price, cmp));
        }
        for item in items.iter_mut() {
            if item.active_flash_sale.is_some() {
                continue;
            }
            let Some(vars) = by_entry.get(&item.entry_id) else {
                continue;
            };
            if vars.is_empty() {
                continue;
            }
            let agg = summarize_variant_pricing(vars.iter().copied());
            item.price_min_minor = agg.price_min_minor;
            item.price_max_minor = agg.price_max_minor;
            item.price_formatted =
                format_price_range(agg.price_min_minor, agg.price_max_minor, &item.currency);
            item.compare_at_min_minor = agg.compare_at_min_minor;
            item.compare_at_formatted = agg
                .compare_at_min_minor
                .map(|c| format_money(c, &item.currency));
            item.discount_percent = agg.discount_percent;
        }
    }
    let ids: Vec<i64> = items
        .iter()
        .map(|i| i.entry_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids_json = serde_json::to_string(&ids)?;

    let review_rows = sqlx::query(
        "SELECT entry_id, COUNT(*) AS review_count, AVG(CAST(rating AS REAL)) AS rating_avg
           FROM commerce_product_reviews
          WHERE status = 'approved'
            AND entry_id IN (SELECT value FROM json_each(?))
          GROUP BY entry_id",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut reviews_by_entry: HashMap<i64, (i64, Option<f64>)> = HashMap::new();
    for r in review_rows {
        let count: i64 = r.try_get("review_count")?;
        let avg: Option<f64> = r.try_get("rating_avg")?;
        reviews_by_entry.insert(
            r.try_get("entry_id")?,
            (count, avg.map(|v| (v * 10.0).round() / 10.0)),
        );
    }

    let term_rows = sqlx::query(
        "SELECT ett.entry_id, tt.id, tt.name, tt.slug
           FROM entry_terms ett JOIN taxonomy_terms tt ON tt.id = ett.term_id
          WHERE ett.entry_id IN (SELECT value FROM json_each(?))
            AND tt.kind = 'product_cat' AND tt.locale = ?
          ORDER BY ett.entry_id ASC, tt.name ASC, tt.id ASC",
    )
    .bind(&ids_json)
    .bind(locale)
    .fetch_all(&mut *conn)
    .await?;

    let mut primary_by_entry: HashMap<i64, (i64, String, String)> = HashMap::new();
    let mut term_ids_set = BTreeSet::new();
    for tr in term_rows {
        let eid: i64 = tr.try_get("entry_id")?;
        if primary_by_entry.contains_key(&eid) {
            continue;
        }
        let tid: i64 = tr.try_get("id")?;
        term_ids_set.insert(tid);
        primary_by_entry.insert(eid, (tid, tr.try_get("name")?, tr.try_get("slug")?));
    }
    let term_ids: Vec<i64> = term_ids_set.into_iter().collect();
    let term_urls = crate::storage::permalinks::batch_canonical_term_paths_for_locale_in_tx(
        conn,
        &term_ids,
        Some(locale),
    )
    .await?;
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;

    for item in items.iter_mut() {
        let (cnt, avg) = reviews_by_entry
            .get(&item.entry_id)
            .copied()
            .unwrap_or((0, None));
        item.review_count = cnt;
        item.rating_avg = avg;
        item.primary_category = primary_by_entry
            .get(&item.entry_id)
            .map(|(tid, name, slug)| {
                let url = term_urls.get(tid).cloned().unwrap_or_else(|| {
                    fallback_product_category_url(slug, locale, &default_locale)
                });
                ProductTermChip {
                    id: *tid,
                    name: name.clone(),
                    slug: slug.clone(),
                    url: Some(url),
                }
            });
    }
    Ok(())
}

pub(super) async fn enrich_product_view_reviews_in_conn(
    conn: &mut SqliteConnection,
    pv: &mut ProductView,
) -> ApiResult<()> {
    if !pv.variants.is_empty() {
        let agg = summarize_variant_pricing(
            pv.variants
                .iter()
                .map(|v| (v.price_minor, v.compare_at_minor)),
        );
        pv.compare_at_min_minor = agg.compare_at_min_minor;
        pv.compare_at_formatted = agg
            .compare_at_min_minor
            .map(|c| format_money(c, &pv.currency));
        pv.discount_percent = agg.discount_percent;
    } else {
        pv.discount_percent = compute_discount_percent(pv.price_min_minor, pv.compare_at_min_minor);
    }
    let row = sqlx::query(
        "SELECT COUNT(*) AS review_count, AVG(CAST(rating AS REAL)) AS rating_avg
           FROM commerce_product_reviews
          WHERE status = 'approved' AND entry_id = ?",
    )
    .bind(pv.entry_id)
    .fetch_one(&mut *conn)
    .await?;
    pv.review_count = row.try_get("review_count")?;
    let avg: Option<f64> = row.try_get("rating_avg")?;
    pv.rating_avg = if pv.review_count > 0 {
        avg.map(|v| (v * 10.0).round() / 10.0)
    } else {
        None
    };
    Ok(())
}

#[cfg(test)]
mod url_tests;
