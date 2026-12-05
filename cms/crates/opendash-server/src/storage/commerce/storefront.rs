use std::collections::HashMap;

use opendash_core::commerce::{CurrencyConfig, ProductKind, format_money};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};

use crate::{auth::current_time_secs, error::ApiResult};

use super::media_url_for_id;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductOptionView {
    pub name: String,
    pub position: i64,
    pub values: Vec<String>,
}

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
    pub compare_at_minor: Option<i64>,
    pub compare_at_formatted: Option<String>,
    pub track_inventory: bool,
    pub in_stock: bool,
    pub available_qty: i64,
    pub image_media_id: Option<String>,
    pub image_url: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductTermChip {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub url: Option<String>,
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
    pub compare_at_min_minor: Option<i64>,
    pub compare_at_formatted: Option<String>,
    pub in_stock: bool,
    pub total_stock: i64,
    pub gallery_urls: Vec<String>,
    pub thumbnail_url: Option<String>,
    pub options: Vec<ProductOptionView>,
    pub variants: Vec<ProductVariantView>,
    pub categories: Vec<ProductTermChip>,
    pub tags: Vec<ProductTermChip>,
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
    pub compare_at_min_minor: Option<i64>,
    pub compare_at_formatted: Option<String>,
    pub in_stock: bool,
    pub total_stock: i64,
    pub sales_count: i64,
    pub thumbnail_url: Option<String>,
    pub default_variant_id: Option<i64>,
    pub variant_count: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProductCatalogQuery {
    pub locale: Option<String>,
    pub category: Option<String>,
    pub tag: Option<String>,
    pub q: Option<String>,
    pub min_price: Option<i64>,
    pub max_price: Option<i64>,
    pub in_stock: Option<bool>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductCatalogPage {
    pub items: Vec<ProductSummaryView>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
    pub total_pages: i64,
}

pub fn format_decimal_price(minor: i64, decimal_digits: u8) -> String {
    let digits = decimal_digits.min(4) as u32;
    if digits == 0 {
        return minor.max(0).to_string();
    }
    let scale = 10_i64.pow(digits);
    let whole = minor.max(0) / scale;
    let frac = minor.max(0) % scale;
    format!("{whole}.{frac:0width$}", width = digits as usize)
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

pub(super) fn first_media_from_gallery_or_values(
    gallery_json: &str,
    values_json: &str,
) -> Option<String> {
    if let Some(id) = serde_json::from_str::<Vec<String>>(gallery_json)
        .ok()
        .and_then(|v| v.into_iter().next())
    {
        return media_url_for_id(Some(&id));
    }
    serde_json::from_str::<Value>(values_json)
        .ok()
        .and_then(|v| {
            v.get("featured_image")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .and_then(|id| media_url_for_id(Some(&id)))
}

pub async fn query_public_products_in_conn(
    conn: &mut SqliteConnection,
    q: &ProductCatalogQuery,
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

    let push_where = |qb: &mut QueryBuilder<Sqlite>| {
        qb.push(
            " WHERE e.content_type_key = 'product'
                AND e.publication_status = 'published'
                AND e.trashed_at IS NULL
                AND e.locale = ",
        )
        .push_bind(locale.clone());
        if let Some(cat) = q
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            qb.push(
                " AND EXISTS (
                    WITH RECURSIVE cat_tree(id) AS (
                        SELECT id FROM taxonomy_terms WHERE kind = 'product_cat' AND slug = ",
            )
            .push_bind(cat.to_owned())
            .push(
                " AND locale = ",
            )
            .push_bind(locale.clone())
            .push(
                "
                        UNION ALL
                        SELECT tt.id FROM taxonomy_terms tt JOIN cat_tree ct ON tt.parent_id = ct.id WHERE tt.kind = 'product_cat'
                    )
                    SELECT 1 FROM entry_terms ett WHERE ett.entry_id = e.id AND ett.term_id IN (SELECT id FROM cat_tree)
                )",
            );
        }
        if q.in_stock == Some(true) {
            qb.push(" AND pm.in_stock = 1");
        } else if q.in_stock == Some(false) {
            qb.push(" AND pm.in_stock = 0");
        }
        if let Some(tag) = q.tag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(
                " AND EXISTS (
                    SELECT 1 FROM entry_terms ett
                    JOIN taxonomy_terms tt ON tt.id = ett.term_id
                   WHERE ett.entry_id = e.id AND tt.kind = 'product_tag' AND tt.slug = ",
            )
            .push_bind(tag.to_owned())
            .push(")");
        }
        if let Some(min_p) = q.min_price.filter(|&v| v >= 0) {
            qb.push(" AND pm.price_max_minor >= ").push_bind(min_p);
        }
        if let Some(max_p) = q.max_price.filter(|&v| v >= 0) {
            qb.push(" AND pm.price_min_minor <= ").push_bind(max_p);
        }
        if let Some(search) = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let escaped = search
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let pat = format!("%{escaped}%");
            qb.push(" AND (e.title LIKE ")
                .push_bind(pat.clone())
                .push(" ESCAPE '\\' OR e.slug LIKE ")
                .push_bind(pat)
                .push(" ESCAPE '\\')");
        }
    };

    let mut count_qb = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM content_entries e JOIN commerce_product_meta pm ON pm.entry_id = e.id",
    );
    push_where(&mut count_qb);
    let total: i64 = count_qb.build_query_scalar().fetch_one(&mut *conn).await?;

    let order_clause = match q.sort.as_deref() {
        Some("price_asc") => " ORDER BY pm.price_min_minor ASC, e.id DESC",
        Some("price_desc") => " ORDER BY pm.price_min_minor DESC, e.id DESC",
        Some("best_selling") => " ORDER BY pm.sales_count DESC, e.id DESC",
        _ => " ORDER BY COALESCE(e.published_at, e.created_at) DESC, e.id DESC",
    };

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
    push_where(&mut list_qb);
    list_qb
        .push(order_clause)
        .push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind((page - 1) * limit);

    let rows = list_qb.build().fetch_all(&mut *conn).await?;
    let ids: Vec<i64> = rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("id").ok())
        .collect();
    let mut url_map: HashMap<i64, String> = HashMap::new();
    for &eid in &ids {
        if let Ok(Some(path)) =
            crate::storage::seo::resolve_public_entry_path_in_tx(conn, eid).await
        {
            url_map.insert(eid, path);
        }
    }

    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let entry_id: i64 = r.try_get("id")?;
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
            entry_id,
            locale: r.try_get("locale")?,
            title: r.try_get("title")?,
            slug: r.try_get("slug")?,
            url: url_map.get(&entry_id).cloned(),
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
                pm.in_stock, pm.total_stock, pm.gallery_json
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
    let mut gallery_urls: Vec<String> = serde_json::from_str::<Vec<String>>(&gallery_json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| media_url_for_id(Some(&id)))
        .collect();
    if gallery_urls.is_empty()
        && let Some(u) = first_media_from_gallery_or_values(&gallery_json, &vals_json)
    {
        gallery_urls.push(u);
    }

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

    let mut variants = Vec::with_capacity(var_rows.len());
    for vr in var_rows {
        let track = vr.try_get::<i64, _>("track_inventory")? != 0;
        let avail =
            (vr.try_get::<i64, _>("stock_qty")? - vr.try_get::<i64, _>("active_holds")?).max(0);
        let p = vr.try_get("price_minor")?;
        let cmp: Option<i64> = vr.try_get("compare_at_minor")?;
        let img_id: Option<String> = vr.try_get("image_media_id")?;
        let img_url = media_url_for_id(img_id.as_deref());
        variants.push(ProductVariantView {
            id: vr.try_get("id")?,
            sku: vr.try_get("sku")?,
            title: vr.try_get("title")?,
            option1: vr.try_get("option1")?,
            option2: vr.try_get("option2")?,
            option3: vr.try_get("option3")?,
            price_minor: p,
            price_formatted: format_money(p, &currency),
            compare_at_minor: cmp,
            compare_at_formatted: cmp.map(|v| format_money(v, &currency)),
            track_inventory: track,
            in_stock: !track || avail > 0,
            available_qty: if track { avail } else { 999 },
            image_media_id: img_id,
            image_url: img_url,
            is_default: vr.try_get::<i64, _>("is_default")? != 0,
        });
    }

    let term_rows = sqlx::query(
        "SELECT tt.id, tt.kind, tt.name, tt.slug
           FROM entry_terms ett
           JOIN taxonomy_terms tt ON tt.id = ett.term_id
          WHERE ett.entry_id = ? AND tt.kind IN ('product_cat', 'product_tag')
          ORDER BY tt.name ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut categories = Vec::new();
    let mut tags = Vec::new();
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

    let pmin: i64 = r.try_get("price_min_minor")?;
    let pmax: i64 = r.try_get("price_max_minor")?;
    let cmp: Option<i64> = r.try_get("compare_at_min_minor")?;
    let kind_raw: String = r.try_get("product_kind")?;
    let thumbnail_url = gallery_urls
        .first()
        .cloned()
        .or_else(|| variants.iter().find_map(|v| v.image_url.clone()));

    Ok(Some(ProductView {
        entry_id,
        locale: r.try_get("locale")?,
        title: r.try_get("title")?,
        slug: r.try_get("slug")?,
        url,
        excerpt: plain_excerpt_from_values(&vals_json),
        product_kind: ProductKind::from_db(&kind_raw).unwrap_or(ProductKind::Simple),
        price_formatted: format_price_range(pmin, pmax, &currency),
        compare_at_formatted: cmp.map(|v| format_money(v, &currency)),
        currency,
        price_min_minor: pmin,
        price_max_minor: pmax,
        compare_at_min_minor: cmp,
        in_stock: r.try_get::<i64, _>("in_stock")? != 0,
        total_stock: r.try_get("total_stock")?,
        gallery_urls,
        thumbnail_url,
        options,
        variants,
        categories,
        tags,
    }))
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
