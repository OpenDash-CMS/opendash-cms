use std::collections::HashMap;

use opendash_core::commerce::{
    ActiveFlashSaleVariantDto, CurrencyConfig, ProductKind, format_money,
};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};

use crate::{auth::current_time_secs, error::ApiResult};

use super::flash_sale_hydrate::{
    apply_flash_sales_to_product_view_in_conn, build_variant_view, load_card_products_in_conn,
};
use super::product_media::{
    active_id_set_from_map, collect_summary_row_media_candidates, extract_featured_image_id,
    load_active_media_map_in_conn, load_commerce_public_policy_in_conn, media_url_from_map,
    merge_product_media_ids, parse_gallery_media_ids,
};
pub use super::storefront_enrich::{
    ProductOptionView, ProductTermChip, format_decimal_price, format_price_range,
};
use super::storefront_enrich::{
    enrich_product_summaries_in_conn, enrich_product_view_reviews_in_conn,
    load_product_terms_in_conn, map_product_summary_row, plain_excerpt_from_values,
    resolve_product_urls_in_conn, summarize_variant_pricing,
};
pub use super::storefront_filters::ProductCatalogQuery;
use super::storefront_filters::{prepare_product_filters, push_product_order, push_product_where};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductVariantView {
    pub id: i64,
    pub sku: Option<String>,
    pub title: String,
    pub option1: Option<String>,
    pub option2: Option<String>,
    pub option3: Option<String>,
    pub price_minor: i64,
    pub price_formatted: String,
    #[serde(default)]
    pub regular_price_minor: Option<i64>,
    #[serde(default)]
    pub regular_price_formatted: Option<String>,
    pub compare_at_minor: Option<i64>,
    pub compare_at_formatted: Option<String>,
    #[serde(default)]
    pub discount_percent: Option<i64>,
    pub track_inventory: bool,
    pub in_stock: bool,
    pub available_qty: i64,
    pub image_media_id: Option<String>,
    pub image_url: Option<String>,
    pub is_default: bool,
    #[serde(default)]
    pub active_flash_sale: Option<ActiveFlashSaleVariantDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductView {
    pub entry_id: i64,
    pub locale: String,
    pub title: String,
    pub slug: String,
    pub url: Option<String>,
    pub excerpt: String,
    pub product_kind: ProductKind,
    pub currency: CurrencyConfig,
    pub price_min_minor: i64,
    pub price_max_minor: i64,
    pub price_formatted: String,
    #[serde(default)]
    pub regular_price_min_minor: Option<i64>,
    pub compare_at_min_minor: Option<i64>,
    pub compare_at_formatted: Option<String>,
    #[serde(default)]
    pub discount_percent: Option<i64>,
    #[serde(default)]
    pub rating_avg: Option<f64>,
    #[serde(default)]
    pub review_count: i64,
    pub in_stock: bool,
    pub total_stock: i64,
    #[serde(default)]
    pub sales_count: i64,
    pub gallery_urls: Vec<String>,
    pub thumbnail_url: Option<String>,
    pub options: Vec<ProductOptionView>,
    pub variants: Vec<ProductVariantView>,
    pub categories: Vec<ProductTermChip>,
    pub tags: Vec<ProductTermChip>,
    #[serde(default)]
    pub active_flash_sale: Option<ActiveFlashSaleVariantDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductSummaryView {
    pub entry_id: i64,
    pub locale: String,
    pub title: String,
    pub slug: String,
    pub url: Option<String>,
    pub excerpt: String,
    pub product_kind: ProductKind,
    pub currency: CurrencyConfig,
    pub price_min_minor: i64,
    pub price_max_minor: i64,
    pub price_formatted: String,
    #[serde(default)]
    pub regular_price_min_minor: Option<i64>,
    #[serde(default)]
    pub regular_price_min_formatted: Option<String>,
    pub compare_at_min_minor: Option<i64>,
    pub compare_at_formatted: Option<String>,
    #[serde(default)]
    pub discount_percent: Option<i64>,
    #[serde(default)]
    pub rating_avg: Option<f64>,
    #[serde(default)]
    pub review_count: i64,
    #[serde(default)]
    pub primary_category: Option<ProductTermChip>,
    pub in_stock: bool,
    pub total_stock: i64,
    pub sales_count: i64,
    pub thumbnail_url: Option<String>,
    pub default_variant_id: Option<i64>,
    pub variant_count: i64,
    #[serde(default)]
    pub active_flash_sale: Option<ActiveFlashSaleVariantDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductCatalogPage {
    pub items: Vec<ProductSummaryView>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
    pub total_pages: i64,
}

pub async fn query_public_products_in_conn(
    conn: &mut SqliteConnection,
    q: &ProductCatalogQuery,
) -> ApiResult<ProductCatalogPage> {
    query_public_products_with_preview_in_conn(conn, q, false).await
}

pub async fn query_public_products_with_preview_in_conn(
    conn: &mut SqliteConnection,
    q: &ProductCatalogQuery,
    is_preview: bool,
) -> ApiResult<ProductCatalogPage> {
    let page = q.page.unwrap_or(1).max(1);
    let limit = q.limit.unwrap_or(12).clamp(1, 48);
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(ProductCatalogPage {
            items: Vec::new(),
            total: 0,
            page,
            limit,
            total_pages: 1,
        });
    }
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let locale = if let Some(ref l) = q.locale {
        crate::storage::settings::resolve_requested_locale_in_conn(conn, Some(l)).await?
    } else {
        crate::storage::settings::get_default_locale_code_in_conn(conn).await?
    };

    let filters = prepare_product_filters(conn, q, &locale).await?;
    if filters.short_circuit_empty {
        return Ok(ProductCatalogPage {
            items: Vec::new(),
            total: 0,
            page,
            limit,
            total_pages: 1,
        });
    }

    let extra_offset = q.offset.unwrap_or(0).clamp(0, 200);
    let pinned_manual = filters.manual_mode
        && q.sort.is_none()
        && filters.include_ids.as_ref().is_some_and(|v| !v.is_empty());

    let (total, rows) = if pinned_manual {
        let mut list_qb = QueryBuilder::<Sqlite>::new(
            "SELECT e.id, e.locale, e.title, e.slug, e.values_json,
                    pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                    pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json,
                    (SELECT v.id FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_variant_id,
                    (SELECT v.image_media_id FROM commerce_variants v WHERE v.entry_id = e.id AND v.image_media_id IS NOT NULL ORDER BY v.is_default DESC, v.position ASC LIMIT 1) AS variant_thumb,
                    (SELECT COUNT(*) FROM commerce_variants v WHERE v.entry_id = e.id) AS variant_count
               FROM content_entries e
               JOIN commerce_product_meta pm ON pm.entry_id = e.id",
        );
        push_product_where(&mut list_qb, &filters);
        let mut all_rows = list_qb.build().fetch_all(&mut *conn).await?;
        let total = all_rows.len() as i64;
        if let Some(pinned) = filters.include_ids.as_deref() {
            let rank: HashMap<i64, usize> =
                pinned.iter().enumerate().map(|(i, &id)| (id, i)).collect();
            all_rows.sort_by_key(|r| {
                let id = r.try_get::<i64, _>("id").unwrap_or(0);
                rank.get(&id).copied().unwrap_or(usize::MAX)
            });
        }
        let start = ((page - 1) * limit + extra_offset).max(0) as usize;
        let sliced: Vec<_> = all_rows
            .into_iter()
            .skip(start)
            .take(limit as usize)
            .collect();
        (total, sliced)
    } else {
        let mut count_qb = QueryBuilder::<Sqlite>::new(
            "SELECT COUNT(*) FROM content_entries e JOIN commerce_product_meta pm ON pm.entry_id = e.id",
        );
        push_product_where(&mut count_qb, &filters);
        let total: i64 = count_qb.build_query_scalar().fetch_one(&mut *conn).await?;

        let mut list_qb = QueryBuilder::<Sqlite>::new(
            "SELECT e.id, e.locale, e.title, e.slug, e.values_json,
                    pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                    pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json,
                    (SELECT v.id FROM commerce_variants v WHERE v.entry_id = e.id ORDER BY v.is_default DESC, v.position ASC, v.id ASC LIMIT 1) AS default_variant_id,
                    (SELECT v.image_media_id FROM commerce_variants v WHERE v.entry_id = e.id AND v.image_media_id IS NOT NULL ORDER BY v.is_default DESC, v.position ASC LIMIT 1) AS variant_thumb,
                    (SELECT COUNT(*) FROM commerce_variants v WHERE v.entry_id = e.id) AS variant_count
               FROM content_entries e
               JOIN commerce_product_meta pm ON pm.entry_id = e.id",
        );
        push_product_where(&mut list_qb, &filters);
        push_product_order(&mut list_qb, q.sort.as_deref(), &filters.now_iso);
        list_qb
            .push(" LIMIT ")
            .push_bind(limit)
            .push(" OFFSET ")
            .push_bind((page - 1) * limit + extra_offset);

        let rows = list_qb.build().fetch_all(&mut *conn).await?;
        (total, rows)
    };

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
            is_preview,
            &settings.currency,
        )?);
    }
    enrich_product_summaries_in_conn(conn, &locale, &mut items).await?;
    let total_pages = ((total + limit - 1) / limit).max(1);
    Ok(ProductCatalogPage {
        items,
        total,
        page,
        limit,
        total_pages,
    })
}

pub async fn query_public_products(
    db: &SqlitePool,
    q: &ProductCatalogQuery,
) -> ApiResult<ProductCatalogPage> {
    let mut conn = db.acquire().await?;
    query_public_products_in_conn(&mut conn, q).await
}

pub async fn get_product_view_for_entry_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
    locale: &str,
    known_url: Option<&str>,
    include_drafts: bool,
) -> ApiResult<Option<ProductView>> {
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(None);
    }
    let allow_drafts = if include_drafts { 1_i64 } else { 0_i64 };
    let row = sqlx::query(
        "SELECT e.id, e.locale, e.title, e.slug, e.values_json,
                pm.product_kind, pm.price_min_minor, pm.price_max_minor, pm.compare_at_min_minor,
                pm.in_stock, pm.total_stock, pm.sales_count, pm.gallery_json
           FROM content_entries e
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
          WHERE e.id = ?
            AND e.locale = ?
            AND e.content_type_key = 'product'
            AND (? != 0 OR e.publication_status = 'published')
            AND e.trashed_at IS NULL",
    )
    .bind(entry_id)
    .bind(locale)
    .bind(allow_drafts)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let currency = settings.currency;
    let url = match known_url {
        Some(u) => Some(u.to_owned()),
        None => crate::storage::seo::resolve_public_entry_path_in_tx(conn, entry_id).await?,
    };
    let vals_json: String = r.try_get("values_json")?;
    let gallery_json: String = r.try_get("gallery_json")?;

    let opt_rows = sqlx::query(
        "SELECT name, position, values_json FROM commerce_product_options WHERE entry_id = ? ORDER BY position ASC, id ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;
    let options = opt_rows
        .into_iter()
        .map(|o| {
            let vals: String = o.try_get("values_json")?;
            Ok(ProductOptionView {
                name: o.try_get("name")?,
                position: o.try_get("position")?,
                values: serde_json::from_str(&vals).unwrap_or_default(),
            })
        })
        .collect::<ApiResult<Vec<_>>>()?;

    let now = current_time_secs();
    let var_rows = sqlx::query(
        "SELECT v.id, v.sku, v.title, v.option1, v.option2, v.option3,
                v.price_minor, v.compare_at_minor, v.track_inventory, v.stock_qty, v.image_media_id, v.is_default,
                COALESCE((
                    SELECT SUM(res.qty) FROM commerce_inventory_reservations res
                     WHERE res.variant_id = v.id AND res.order_id IS NULL AND res.expires_at > ?
                ), 0) AS active_holds
           FROM commerce_variants v
          WHERE v.entry_id = ?
          ORDER BY v.position ASC, v.id ASC",
    )
    .bind(now)
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;

    let featured = extract_featured_image_id(&vals_json);
    let gallery_ids = parse_gallery_media_ids(&gallery_json);
    let mut media_candidates = Vec::new();
    if let Some(ref fid) = featured {
        media_candidates.push(fid.clone());
    }
    media_candidates.extend(gallery_ids.iter().cloned());
    for vr in &var_rows {
        if let Ok(Some(img_id)) = vr.try_get::<Option<String>, _>("image_media_id") {
            media_candidates.push(img_id);
        }
    }
    let media_map = load_active_media_map_in_conn(conn, &media_candidates).await?;
    let active_media = active_id_set_from_map(&media_map);
    let policy = load_commerce_public_policy_in_conn(conn).await?;
    let allow_readable = policy.can_expose_product_locale(locale);

    let gallery_urls: Vec<String> =
        merge_product_media_ids(featured.as_deref(), &gallery_ids, &active_media)
            .into_iter()
            .filter_map(|id| {
                media_url_from_map(&media_map, Some(&id), allow_readable, include_drafts)
            })
            .collect();

    let mut variants = Vec::with_capacity(var_rows.len());
    for vr in var_rows {
        variants.push(build_variant_view(
            &vr,
            &currency,
            &media_map,
            allow_readable,
            include_drafts,
        )?);
    }

    let (categories, tags) = load_product_terms_in_conn(conn, entry_id).await?;

    let agg = if !variants.is_empty() {
        summarize_variant_pricing(variants.iter().map(|v| (v.price_minor, v.compare_at_minor)))
    } else {
        let pmin: i64 = r.try_get("price_min_minor")?;
        let pmax: i64 = r.try_get("price_max_minor")?;
        let cmp: Option<i64> = r.try_get("compare_at_min_minor")?;
        let valid_cmp = cmp
            .filter(|_| pmin == pmax)
            .filter(|&c| c > pmin && pmin > 0);
        summarize_variant_pricing([(pmin, valid_cmp), (pmax, valid_cmp)])
    };
    let kind_raw: String = r.try_get("product_kind")?;
    let thumbnail_url = gallery_urls
        .first()
        .cloned()
        .or_else(|| variants.iter().find_map(|v| v.image_url.clone()));

    let mut pv = ProductView {
        entry_id,
        locale: r.try_get("locale")?,
        title: r.try_get("title")?,
        slug: r.try_get("slug")?,
        url,
        excerpt: plain_excerpt_from_values(&vals_json),
        product_kind: ProductKind::from_db(&kind_raw).unwrap_or(ProductKind::Simple),
        price_formatted: format_price_range(agg.price_min_minor, agg.price_max_minor, &currency),
        regular_price_min_minor: None,
        compare_at_formatted: agg.compare_at_min_minor.map(|v| format_money(v, &currency)),
        discount_percent: agg.discount_percent,
        rating_avg: None,
        review_count: 0,
        currency,
        price_min_minor: agg.price_min_minor,
        price_max_minor: agg.price_max_minor,
        compare_at_min_minor: agg.compare_at_min_minor,
        in_stock: r.try_get::<i64, _>("in_stock")? != 0,
        total_stock: r.try_get("total_stock")?,
        sales_count: r.try_get("sales_count")?,
        gallery_urls,
        thumbnail_url,
        options,
        variants,
        categories,
        tags,
        active_flash_sale: None,
    };
    apply_flash_sales_to_product_view_in_conn(conn, &mut pv).await?;
    enrich_product_view_reviews_in_conn(conn, &mut pv).await?;
    Ok(Some(pv))
}

pub async fn get_public_product_view_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
    locale: &str,
    known_url: Option<&str>,
) -> ApiResult<Option<ProductView>> {
    get_product_view_for_entry_in_conn(conn, entry_id, locale, known_url, false).await
}

pub async fn get_public_product_by_slug_or_id(
    conn: &mut SqliteConnection,
    locale: &str,
    entry_id: Option<i64>,
    slug: Option<&str>,
) -> ApiResult<Option<ProductView>> {
    let target_id = if let Some(eid) = entry_id {
        Some(eid)
    } else if let Some(sl) = slug.map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query_scalar::<_, i64>(
            "SELECT id FROM content_entries
              WHERE content_type_key = 'product' AND locale = ? AND slug = ?
                AND publication_status = 'published' AND trashed_at IS NULL
              LIMIT 1",
        )
        .bind(locale)
        .bind(sl)
        .fetch_optional(&mut *conn)
        .await?
    } else {
        None
    };
    let Some(eid) = target_id else {
        return Ok(None);
    };
    get_public_product_view_in_conn(conn, eid, locale, None).await
}

pub(super) async fn load_card_products(
    conn: &mut SqliteConnection,
    summaries: &std::collections::BTreeMap<i64, &ProductSummaryView>,
    out: &mut std::collections::BTreeMap<i64, ProductView>,
    is_preview: bool,
) -> ApiResult<()> {
    load_card_products_in_conn(conn, summaries, out, is_preview).await
}
