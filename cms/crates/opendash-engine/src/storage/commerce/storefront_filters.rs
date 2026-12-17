use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite, SqliteConnection};

use crate::error::ApiResult;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProductCatalogQuery {
    #[serde(skip)]
    pub selection: super::attribute_filters::Selection,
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
    #[serde(default)]
    pub query_mode: Option<String>,
    #[serde(default)]
    pub include_ids: Option<Vec<i64>>,
    #[serde(default)]
    pub category_ids: Option<Vec<i64>>,
    #[serde(default)]
    pub tag_ids: Option<Vec<i64>>,
    #[serde(default)]
    pub exclude_ids: Option<Vec<i64>>,
    #[serde(default)]
    pub on_sale: Option<bool>,
    #[serde(default)]
    pub flash_sale_only: Option<bool>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Clone)]
pub(super) struct PreparedProductFilters {
    pub facet_variant: bool,
    pub resolved: super::attribute_filters::Resolved,
    pub selection: super::attribute_filters::Selection,
    pub manual_mode: bool,
    pub short_circuit_empty: bool,
    pub include_ids: Option<Vec<i64>>,
    pub category: Option<String>,
    pub tag: Option<String>,
    pub category_ids: Option<Vec<i64>>,
    pub tag_ids: Option<Vec<i64>>,
    pub exclude_ids: Option<Vec<i64>>,
    pub search_pat: Option<String>,
    pub in_stock: Option<bool>,
    pub on_sale: Option<bool>,
    pub flash_sale_only: Option<bool>,
    pub min_price: Option<i64>,
    pub max_price: Option<i64>,
    pub now_iso: String,
    pub locale: String,
}

pub(super) fn sanitize_positive_ids(raw: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for &id in raw {
        if id > 0 && seen.insert(id) {
            out.push(id);
            if out.len() >= 200 {
                break;
            }
        }
    }
    out
}

pub(super) async fn resolve_product_entry_ids_for_locale_in_conn(
    conn: &mut SqliteConnection,
    raw_ids: &[i64],
    locale: &str,
) -> ApiResult<Vec<i64>> {
    let cleaned = sanitize_positive_ids(raw_ids);
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    let ids_json = serde_json::to_string(&cleaned)?;
    let rows: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT id, locale, translation_group_id, publication_status
           FROM content_entries
          WHERE id IN (SELECT value FROM json_each(?))
            AND content_type_key = 'product'
            AND trashed_at IS NULL",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut by_id: HashMap<i64, (String, String, String)> = HashMap::new();
    for (id, row_loc, grp, status) in rows {
        by_id.insert(id, (row_loc, grp, status));
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw_id in cleaned {
        let Some((row_loc, grp, status)) = by_id.get(&raw_id) else {
            continue;
        };
        let resolved_id = if row_loc == locale {
            (status == "published").then_some(raw_id)
        } else {
            sqlx::query_scalar::<_, i64>(
                "SELECT id FROM content_entries
                  WHERE translation_group_id = ?
                    AND locale = ?
                    AND content_type_key = 'product'
                    AND publication_status = 'published'
                    AND trashed_at IS NULL
                  LIMIT 1",
            )
            .bind(grp)
            .bind(locale)
            .fetch_optional(&mut *conn)
            .await?
        };
        if let Some(id) = resolved_id
            && seen.insert(id)
        {
            out.push(id);
        }
    }
    Ok(out)
}

pub(super) async fn resolve_commerce_term_ids_for_locale_in_conn(
    conn: &mut SqliteConnection,
    raw_ids: &[i64],
    expected_kind: &str,
    locale: &str,
) -> ApiResult<Vec<i64>> {
    let cleaned = sanitize_positive_ids(raw_ids);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw_id in cleaned {
        let same_locale: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM taxonomy_terms WHERE id = ? AND kind = ? AND locale = ? LIMIT 1",
        )
        .bind(raw_id)
        .bind(expected_kind)
        .bind(locale)
        .fetch_optional(&mut *conn)
        .await?;
        let resolved = match same_locale {
            Some(id) => Some(id),
            None => {
                crate::storage::builder::resolve_term_id_for_locale_in_conn(
                    conn,
                    raw_id,
                    expected_kind,
                    locale,
                )
                .await?
            }
        };
        if let Some(id) = resolved
            && seen.insert(id)
        {
            out.push(id);
        }
    }
    Ok(out)
}

pub(super) async fn prepare_product_filters(
    conn: &mut SqliteConnection,
    q: &ProductCatalogQuery,
    locale: &str,
) -> ApiResult<PreparedProductFilters> {
    let manual_mode = q.query_mode.as_deref().map(str::trim) == Some("manual");
    let mut short_circuit_empty = false;

    let include_ids = match q.include_ids.as_deref() {
        Some([]) => {
            short_circuit_empty = true;
            Some(Vec::new())
        }
        Some(raw) => {
            let resolved = resolve_product_entry_ids_for_locale_in_conn(conn, raw, locale).await?;
            if resolved.is_empty() {
                short_circuit_empty = true;
            }
            Some(resolved)
        }
        None => {
            if manual_mode {
                short_circuit_empty = true;
            }
            None
        }
    };

    let category_ids = match q.category_ids.as_deref() {
        Some([]) | None => None,
        Some(raw) => {
            let resolved =
                resolve_commerce_term_ids_for_locale_in_conn(conn, raw, "product_cat", locale)
                    .await?;
            if resolved.is_empty() {
                short_circuit_empty = true;
            }
            Some(resolved)
        }
    };

    let tag_ids = match q.tag_ids.as_deref() {
        Some([]) | None => None,
        Some(raw) => {
            let resolved =
                resolve_commerce_term_ids_for_locale_in_conn(conn, raw, "product_tag", locale)
                    .await?;
            if resolved.is_empty() {
                short_circuit_empty = true;
            }
            Some(resolved)
        }
    };

    let exclude_ids = q
        .exclude_ids
        .as_deref()
        .map(sanitize_positive_ids)
        .filter(|v| !v.is_empty());

    let category = q
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let tag = q
        .tag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let search_pat =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                format!("%{escaped}%")
            });

    Ok(PreparedProductFilters {
        facet_variant: false,
        resolved: super::attribute_filters::resolve(conn, &q.selection).await?,
        selection: q.selection.clone(),
        manual_mode,
        short_circuit_empty,
        include_ids,
        category,
        tag,
        category_ids,
        tag_ids,
        exclude_ids,
        search_pat,
        in_stock: q.in_stock,
        on_sale: q.on_sale,
        flash_sale_only: q.flash_sale_only,
        min_price: q.min_price.filter(|&v| v >= 0),
        max_price: q.max_price.filter(|&v| v >= 0),
        now_iso: super::flash_sales::now_utc_iso_fixed(),
        locale: locale.to_owned(),
    })
}

pub(super) fn push_product_where(qb: &mut QueryBuilder<Sqlite>, f: &PreparedProductFilters) {
    qb.push(
        " WHERE e.content_type_key = 'product'
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL
            AND e.locale = ",
    )
    .push_bind(f.locale.clone());

    if let Some(ref include_ids) = f.include_ids {
        let ids_json = serde_json::to_string(include_ids).unwrap_or_else(|_| "[]".to_owned());
        qb.push(" AND e.id IN (SELECT value FROM json_each(")
            .push_bind(ids_json)
            .push("))");
    }
    if let Some(ref exclude_ids) = f.exclude_ids {
        let ids_json = serde_json::to_string(exclude_ids).unwrap_or_else(|_| "[]".to_owned());
        qb.push(" AND e.id NOT IN (SELECT value FROM json_each(")
            .push_bind(ids_json)
            .push("))");
    }
    if let Some(ref cat) = f.category {
        qb.push(
            " AND EXISTS (
                WITH RECURSIVE cat_tree(id, depth) AS (
                    SELECT id, 0 FROM taxonomy_terms WHERE kind = 'product_cat' AND slug = ",
        )
        .push_bind(cat.clone())
        .push(" AND locale = ")
        .push_bind(f.locale.clone())
        .push(
            " UNION ALL
              SELECT tt.id, ct.depth + 1 FROM taxonomy_terms tt
              JOIN cat_tree ct ON tt.parent_id = ct.id
             WHERE tt.kind = 'product_cat' AND tt.locale = ",
        )
        .push_bind(f.locale.clone())
        .push(
            " AND ct.depth < 32
                )
                SELECT 1 FROM entry_terms ett WHERE ett.entry_id = e.id AND ett.term_id IN (SELECT id FROM cat_tree)
            )",
        );
    }
    if let Some(ref cat_ids) = f.category_ids {
        let ids_json = serde_json::to_string(cat_ids).unwrap_or_else(|_| "[]".to_owned());
        qb.push(
            " AND EXISTS (
                WITH RECURSIVE cat_tree(id, depth) AS (
                    SELECT id, 0 FROM taxonomy_terms
                     WHERE kind = 'product_cat' AND locale = ",
        )
        .push_bind(f.locale.clone())
        .push(" AND id IN (SELECT value FROM json_each(")
        .push_bind(ids_json)
        .push(
            "))
                    UNION ALL
                    SELECT tt.id, ct.depth + 1 FROM taxonomy_terms tt
                    JOIN cat_tree ct ON tt.parent_id = ct.id
                   WHERE tt.kind = 'product_cat' AND tt.locale = ",
        )
        .push_bind(f.locale.clone())
        .push(
            " AND ct.depth < 32
                )
                SELECT 1 FROM entry_terms ett WHERE ett.entry_id = e.id AND ett.term_id IN (SELECT id FROM cat_tree)
            )",
        );
    }
    if let Some(ref tag) = f.tag {
        qb.push(
            " AND EXISTS (
                SELECT 1 FROM entry_terms ett
                JOIN taxonomy_terms tt ON tt.id = ett.term_id
               WHERE ett.entry_id = e.id AND tt.kind = 'product_tag' AND tt.slug = ",
        )
        .push_bind(tag.clone())
        .push(" AND tt.locale = ")
        .push_bind(f.locale.clone())
        .push(")");
    }
    if let Some(ref tag_ids) = f.tag_ids {
        let ids_json = serde_json::to_string(tag_ids).unwrap_or_else(|_| "[]".to_owned());
        qb.push(
            " AND EXISTS (
                SELECT 1 FROM entry_terms ett
                JOIN taxonomy_terms tt ON tt.id = ett.term_id
               WHERE ett.entry_id = e.id AND tt.kind = 'product_tag' AND tt.locale = ",
        )
        .push_bind(f.locale.clone())
        .push(" AND tt.id IN (SELECT value FROM json_each(")
        .push_bind(ids_json)
        .push(")))");
    }
    super::attribute_filters::apply(qb, f);
    if f.flash_sale_only == Some(true) {
        qb.push(
            " AND EXISTS (SELECT 1 FROM commerce_variants cv_fs WHERE cv_fs.entry_id = e.id AND ",
        );
        push_active_flash_sale_exists_for_variant(qb, "cv_fs", &f.now_iso);
        qb.push(")");
    }
    if !f.facet_variant && f.selection.attrs.is_empty() {
        if f.in_stock == Some(true) {
            qb.push(" AND pm.in_stock = 1");
        } else if f.in_stock == Some(false) {
            qb.push(" AND pm.in_stock = 0");
        }
        if f.on_sale == Some(true) {
            qb.push(" AND EXISTS (SELECT 1 FROM commerce_variants v WHERE v.entry_id = e.id AND v.price_minor > 0 AND ((v.compare_at_minor IS NOT NULL AND v.compare_at_minor > v.price_minor) OR (");
            push_effective_variant_price(qb, "v", &f.now_iso);
            qb.push(" < v.price_minor)))");
        }
        if f.min_price.is_some() || f.max_price.is_some() {
            qb.push(" AND EXISTS (SELECT 1 FROM commerce_variants v WHERE v.entry_id = e.id");
            if let Some(min_p) = f.min_price {
                qb.push(" AND ");
                push_effective_variant_price(qb, "v", &f.now_iso);
                qb.push(" >= ").push_bind(min_p);
            }
            if let Some(max_p) = f.max_price {
                qb.push(" AND ");
                push_effective_variant_price(qb, "v", &f.now_iso);
                qb.push(" <= ").push_bind(max_p);
            }
            qb.push(")");
        }
    }
    if let Some(ref pat) = f.search_pat {
        qb.push(" AND (e.title LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR e.slug LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\')");
    }
}

pub(super) fn push_active_flash_sale_exists_for_variant(
    qb: &mut QueryBuilder<Sqlite>,
    variant_alias: &str,
    now_iso: &str,
) {
    qb.push(
        "EXISTS (
            SELECT 1
              FROM commerce_flash_sale_items fsi
              JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
             WHERE fsi.variant_id = ",
    )
    .push(variant_alias)
    .push(".id AND fs.status = 'active' AND fs.starts_at <= ")
    .push_bind(now_iso.to_owned())
    .push(" AND fs.ends_at > ")
    .push_bind(now_iso.to_owned())
    .push(" AND fsi.quota_sold < fsi.quota_total)");
}

pub(super) fn push_effective_variant_price(
    qb: &mut QueryBuilder<Sqlite>,
    variant_alias: &str,
    now_iso: &str,
) {
    qb.push("MIN(")
        .push(variant_alias)
        .push(
            ".price_minor, COALESCE((
                SELECT fsi.sale_price_minor
                  FROM commerce_flash_sale_items fsi
                  JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
                 WHERE fsi.variant_id = ",
        )
        .push(variant_alias)
        .push(".id AND fs.status = 'active' AND fs.starts_at <= ")
        .push_bind(now_iso.to_owned())
        .push(" AND fs.ends_at > ")
        .push_bind(now_iso.to_owned())
        .push(
            " AND fsi.quota_sold < fsi.quota_total
                 ORDER BY fs.priority DESC, fsi.sale_price_minor ASC, fs.id ASC
                 LIMIT 1), ",
        )
        .push(variant_alias)
        .push(".price_minor))");
}

pub(super) fn push_product_order(qb: &mut QueryBuilder<Sqlite>, sort: Option<&str>, now_iso: &str) {
    match sort {
        Some("price_asc") => {
            qb.push(" ORDER BY (SELECT MIN(");
            push_effective_variant_price(qb, "cv_s", now_iso);
            qb.push(") FROM commerce_variants cv_s WHERE cv_s.entry_id = e.id) ASC, e.id DESC");
        }
        Some("price_desc") => {
            qb.push(" ORDER BY (SELECT MIN(");
            push_effective_variant_price(qb, "cv_s", now_iso);
            qb.push(") FROM commerce_variants cv_s WHERE cv_s.entry_id = e.id) DESC, e.id DESC");
        }
        Some("best_selling") => {
            qb.push(" ORDER BY pm.sales_count DESC, e.id DESC");
        }
        Some("rating_desc") => {
            qb.push(" ORDER BY COALESCE((SELECT AVG(CAST(r.rating AS REAL)) FROM commerce_product_reviews r WHERE r.entry_id = e.id AND r.status = 'approved'), 0.0) DESC, (SELECT COUNT(*) FROM commerce_product_reviews r WHERE r.entry_id = e.id AND r.status = 'approved') DESC, e.id DESC");
        }
        Some("title_asc") => {
            qb.push(" ORDER BY e.title ASC, e.id DESC");
        }
        Some("menu_order_asc") => {
            qb.push(" ORDER BY e.menu_order ASC, e.id DESC");
        }
        _ => {
            qb.push(" ORDER BY COALESCE(e.published_at, e.created_at) DESC, e.id DESC");
        }
    }
}
