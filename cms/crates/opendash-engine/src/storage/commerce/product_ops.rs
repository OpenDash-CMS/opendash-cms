use std::collections::HashSet;

use opendash_core::commerce::ProductKind;
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

use super::{recompute_product_meta_stock_in_conn, record_variant_stock_delta_in_tx};

#[derive(Debug, Clone, Deserialize)]
pub struct AdminCommerceProductQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub stock: Option<String>,
    pub locale: Option<String>,
    pub category: Option<String>,
    pub kind: Option<String>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommerceProductSummaryRow {
    pub entry_id: i64,
    pub locale: String,
    pub title: String,
    pub slug: String,
    pub publication_status: String,
    pub product_kind: ProductKind,
    pub price_min_minor: i64,
    pub price_max_minor: i64,
    pub compare_at_min_minor: Option<i64>,
    pub in_stock: bool,
    pub total_stock: i64,
    pub sales_count: i64,
    pub variant_count: i64,
    pub default_variant_id: Option<i64>,
    pub default_sku: Option<String>,
    pub default_variant_version: Option<i64>,
    pub requires_shipping: bool,
    pub digital_file_count: i64,
    pub thumbnail_media_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminCommerceProductList {
    pub items: Vec<CommerceProductSummaryRow>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulkProductAction {
    Publish,
    Draft,
    Trash,
    SetTaxable,
    SetUntaxable,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkCommerceProductsInput {
    pub action: BulkProductAction,
    pub entry_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BulkCommerceProductsResult {
    pub ok: bool,
    pub affected_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickVariantUpdateInput {
    #[serde(default)]
    pub price_minor: Option<i64>,
    #[serde(default)]
    pub compare_at_minor: Option<Option<i64>>,
    #[serde(default)]
    pub stock_qty: Option<i64>,
    #[serde(default)]
    pub track_inventory: Option<bool>,
    #[serde(default)]
    pub sku: Option<Option<String>>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VariantQuickUpdateDto {
    pub variant_id: i64,
    pub entry_id: i64,
    pub sku: Option<String>,
    pub price_minor: i64,
    pub compare_at_minor: Option<i64>,
    pub track_inventory: bool,
    pub stock_qty: i64,
    pub version: i64,
    #[serde(skip_serializing)]
    pub low_stock_hook: Option<serde_json::Value>,
}

fn push_product_filters(qb: &mut QueryBuilder<Sqlite>, filters: &AdminCommerceProductQuery) {
    qb.push(" WHERE e.content_type_key = 'product' AND e.trashed_at IS NULL");
    if let Some(ref loc) = filters.locale
        && !loc.trim().is_empty()
    {
        qb.push(" AND e.locale = ").push_bind(loc.trim().to_owned());
    }
    if let Some(ref st) = filters.status
        && matches!(st.as_str(), "draft" | "published")
    {
        qb.push(" AND e.publication_status = ")
            .push_bind(st.clone());
    }
    if let Some(ref kind) = filters.kind {
        match kind.as_str() {
            "simple" | "variable" => {
                qb.push(" AND COALESCE(pm.product_kind, 'simple') = ")
                    .push_bind(kind.clone());
            }
            "digital" => {
                qb.push(" AND COALESCE(pm.requires_shipping, 1) = 0");
            }
            _ => {}
        }
    }
    if let Some(ref cat) = filters.category
        && !cat.trim().is_empty()
        && cat.trim() != "all"
    {
        let c = cat.trim().to_owned();
        qb.push(
            " AND EXISTS (
                WITH RECURSIVE cat_tree(id) AS (
                    SELECT id FROM taxonomy_terms WHERE kind = 'product_cat' AND (slug = ",
        )
        .push_bind(c.clone())
        .push(" OR CAST(id AS TEXT) = ")
        .push_bind(c)
        .push(
            ")
                    UNION ALL
                    SELECT tt.id FROM taxonomy_terms tt JOIN cat_tree ct ON tt.parent_id = ct.id WHERE tt.kind = 'product_cat'
                )
                SELECT 1 FROM entry_terms ett WHERE ett.entry_id = e.id AND ett.term_id IN (SELECT id FROM cat_tree)
            )",
        );
    }
    if let Some(ref stock) = filters.stock {
        match stock.as_str() {
            "in_stock" => {
                qb.push(" AND COALESCE(pm.in_stock, 0) = 1");
            }
            "low_stock" => {
                qb.push(" AND COALESCE(pm.in_stock, 0) = 1 AND COALESCE(pm.total_stock, 0) BETWEEN 1 AND 5");
            }
            "out_of_stock" => {
                qb.push(" AND COALESCE(pm.in_stock, 0) = 0");
            }
            _ => {}
        }
    }
    if let Some(ref raw_q) = filters.q
        && !raw_q.trim().is_empty()
    {
        let escaped = raw_q
            .trim()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pat = format!("%{escaped}%");
        qb.push(" AND (e.title LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR e.slug LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR EXISTS (SELECT 1 FROM commerce_variants cv WHERE cv.entry_id = e.id AND cv.sku LIKE ")
            .push_bind(pat)
            .push(" ESCAPE '\\'))");
    }
}

pub async fn list_admin_commerce_products(
    db: &SqlitePool,
    filters: &AdminCommerceProductQuery,
) -> ApiResult<AdminCommerceProductList> {
    let page = filters.page.unwrap_or(1).max(1);
    let limit = filters.limit.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * limit;

    let mut count_qb = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM content_entries e LEFT JOIN commerce_product_meta pm ON pm.entry_id = e.id",
    );
    push_product_filters(&mut count_qb, filters);
    let total: i64 = count_qb.build_query_scalar().fetch_one(db).await?;

    let order_clause = match filters.sort.as_deref() {
        Some("price_asc") => " ORDER BY COALESCE(pm.price_min_minor, 0) ASC, e.id DESC",
        Some("price_desc") => " ORDER BY COALESCE(pm.price_min_minor, 0) DESC, e.id DESC",
        Some("stock_asc") => " ORDER BY COALESCE(pm.total_stock, 0) ASC, e.id DESC",
        Some("sales_desc") => " ORDER BY COALESCE(pm.sales_count, 0) DESC, e.id DESC",
        _ => " ORDER BY e.updated_at DESC, e.id DESC",
    };

    let mut list_qb = QueryBuilder::<Sqlite>::new(
        "SELECT e.id, e.locale, e.title, e.slug, e.publication_status, e.values_json, e.updated_at,
                COALESCE(pm.product_kind, 'simple') AS product_kind,
                COALESCE(pm.price_min_minor, 0) AS price_min_minor,
                COALESCE(pm.price_max_minor, 0) AS price_max_minor,
                pm.compare_at_min_minor,
                COALESCE(pm.in_stock, 0) AS in_stock,
                COALESCE(pm.total_stock, 0) AS total_stock,
                COALESCE(pm.sales_count, 0) AS sales_count,
                COALESCE(pm.requires_shipping, 1) AS requires_shipping,
                COALESCE(pm.gallery_json, '[]') AS gallery_json,
                (SELECT COUNT(*) FROM commerce_variants cv WHERE cv.entry_id = e.id) AS variant_count,
                (SELECT cv.id FROM commerce_variants cv WHERE cv.entry_id = e.id ORDER BY cv.is_default DESC, cv.position ASC, cv.id ASC LIMIT 1) AS default_variant_id,
                (SELECT cv.sku FROM commerce_variants cv WHERE cv.entry_id = e.id ORDER BY cv.is_default DESC, cv.position ASC, cv.id ASC LIMIT 1) AS default_sku,
                (SELECT cv.version FROM commerce_variants cv WHERE cv.entry_id = e.id ORDER BY cv.is_default DESC, cv.position ASC, cv.id ASC LIMIT 1) AS default_variant_version,
                (SELECT COUNT(*) FROM commerce_digital_files df WHERE df.entry_id = e.id) AS digital_file_count,
                (SELECT cv.image_media_id FROM commerce_variants cv WHERE cv.entry_id = e.id AND cv.image_media_id IS NOT NULL ORDER BY cv.is_default DESC, cv.position ASC LIMIT 1) AS variant_thumb
           FROM content_entries e
           LEFT JOIN commerce_product_meta pm ON pm.entry_id = e.id",
    );
    push_product_filters(&mut list_qb, filters);
    list_qb
        .push(order_clause)
        .push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let mut conn = db.acquire().await?;
    let rows = list_qb.build().fetch_all(&mut *conn).await?;
    let candidates = super::product_media::collect_summary_row_media_candidates(&rows);
    let active_media =
        super::product_media::filter_active_media_ids_in_conn(&mut conn, &candidates).await?;
    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let vals_json: String = r.try_get("values_json")?;
        let gallery_json: String = r.try_get("gallery_json")?;
        let variant_thumb: Option<String> = r.try_get("variant_thumb")?;
        let kind_raw: String = r.try_get("product_kind")?;
        items.push(CommerceProductSummaryRow {
            entry_id: r.try_get("id")?,
            locale: r.try_get("locale")?,
            title: r.try_get("title")?,
            slug: r.try_get("slug")?,
            publication_status: r.try_get("publication_status")?,
            product_kind: ProductKind::from_db(&kind_raw).unwrap_or(ProductKind::Simple),
            price_min_minor: r.try_get("price_min_minor")?,
            price_max_minor: r.try_get("price_max_minor")?,
            compare_at_min_minor: r.try_get("compare_at_min_minor")?,
            in_stock: r.try_get::<i64, _>("in_stock")? != 0,
            total_stock: r.try_get("total_stock")?,
            sales_count: r.try_get("sales_count")?,
            variant_count: r.try_get("variant_count")?,
            default_variant_id: r.try_get("default_variant_id")?,
            default_sku: r.try_get("default_sku")?,
            default_variant_version: r.try_get("default_variant_version")?,
            requires_shipping: r.try_get::<i64, _>("requires_shipping")? != 0,
            digital_file_count: r.try_get("digital_file_count")?,
            thumbnail_media_id: super::product_media::resolve_summary_thumbnail_id(
                &vals_json,
                &gallery_json,
                variant_thumb.as_deref(),
                &active_media,
            ),
            updated_at: r.try_get("updated_at")?,
        });
    }
    Ok(AdminCommerceProductList {
        items,
        total,
        page,
        limit,
    })
}

pub async fn bulk_commerce_products(
    db: &SqlitePool,
    actor: &SessionContext,
    input: BulkCommerceProductsInput,
) -> ApiResult<BulkCommerceProductsResult> {
    if input.entry_ids.is_empty() || input.entry_ids.len() > 100 {
        return Err(ApiError::unprocessable(
            "bulk_ids_invalid: Cần truyền từ 1..=100 sản phẩm.",
        ));
    }
    let unique_ids: Vec<i64> = input
        .entry_ids
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut tx = crate::storage::entries::begin_entry_write(db, actor).await?;
    let mut affected = 0usize;
    for eid in &unique_ids {
        let row: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT content_type_key, trashed_at FROM content_entries WHERE id = ?")
                .bind(eid)
                .fetch_optional(&mut *tx)
                .await?;
        let Some((ct, trashed)) = row else {
            return Err(ApiError::not_found(
                "Một hoặc nhiều sản phẩm không tồn tại.",
            ));
        };
        if ct != "product" || trashed.is_some() {
            return Err(ApiError::conflict(
                "Thao tác hàng loạt chỉ áp dụng cho sản phẩm chưa xóa.",
            ));
        }
        match input.action {
            BulkProductAction::Publish => {
                sqlx::query(
                    "UPDATE content_entries
                        SET publication_status = 'published',
                            published_at = COALESCE(published_at, datetime('now')),
                            version = version + 1, updated_at = datetime('now')
                      WHERE id = ?",
                )
                .bind(eid)
                .execute(&mut *tx)
                .await?;
                crate::storage::search::sync_entry_search_index_in_conn(&mut *tx, *eid).await?;
            }
            BulkProductAction::Draft => {
                sqlx::query(
                    "UPDATE content_entries
                        SET publication_status = 'draft', version = version + 1, updated_at = datetime('now')
                      WHERE id = ?",
                )
                .bind(eid)
                .execute(&mut *tx)
                .await?;
                crate::storage::search::sync_entry_search_index_in_conn(&mut *tx, *eid).await?;
            }
            BulkProductAction::Trash => {
                sqlx::query(
                    "UPDATE content_entries
                        SET trashed_at = datetime('now'), version = version + 1, updated_at = datetime('now')
                      WHERE id = ?",
                )
                .bind(eid)
                .execute(&mut *tx)
                .await?;
                sqlx::query("DELETE FROM seo_public_media_refs WHERE source_kind = 'entry_seo' AND source_id = ?")
                    .bind(eid)
                    .execute(&mut *tx)
                    .await?;
                crate::storage::plugin_projections::delete_entry_projections_in_tx(&mut tx, *eid)
                    .await?;
                crate::storage::search::delete_entry_search_index_in_conn(&mut *tx, *eid).await?;
            }
            BulkProductAction::SetTaxable | BulkProductAction::SetUntaxable => {
                let tax_flag = i64::from(input.action == BulkProductAction::SetTaxable);
                sqlx::query(
                    "UPDATE commerce_product_meta
                        SET taxable = ?, version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                      WHERE entry_id = ?",
                )
                .bind(tax_flag)
                .bind(eid)
                .execute(&mut *tx)
                .await?;
            }
        }
        affected += 1;
    }
    if matches!(
        input.action,
        BulkProductAction::Publish | BulkProductAction::Draft | BulkProductAction::Trash
    ) {
        crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    }
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(BulkCommerceProductsResult {
        ok: true,
        affected_count: affected,
    })
}

pub async fn quick_update_variant(
    db: &SqlitePool,
    actor: &SessionContext,
    variant_id: i64,
    expected_version: i64,
    input: QuickVariantUpdateInput,
) -> ApiResult<VariantQuickUpdateDto> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let row = sqlx::query(
        "SELECT entry_id, sku, price_minor, compare_at_minor, track_inventory, stock_qty, version
           FROM commerce_variants WHERE id = ?",
    )
    .bind(variant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy biến thể sản phẩm."))?;
    let curr_ver: i64 = row.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản biến thể đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let entry_id: i64 = row.try_get("entry_id")?;
    let prev_stock: i64 = row.try_get("stock_qty")?;
    let prev_track = row.try_get::<i64, _>("track_inventory")? != 0;

    let price_minor = input
        .price_minor
        .unwrap_or_else(|| row.try_get("price_minor").unwrap_or(0));
    let compare_at_minor = match input.compare_at_minor {
        Some(v) => v,
        None => row.try_get("compare_at_minor")?,
    };
    let track_inventory = input.track_inventory.unwrap_or(prev_track);
    let stock_qty = input.stock_qty.unwrap_or(prev_stock);
    let sku = match input.sku {
        Some(opt) => opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        None => row.try_get("sku")?,
    };
    if price_minor < 0 || compare_at_minor.is_some_and(|c| c < 0) || stock_qty < 0 {
        return Err(ApiError::unprocessable("Giá và tồn kho không được âm."));
    }
    if sku.as_ref().is_some_and(|s| s.len() > 64) {
        return Err(ApiError::unprocessable("Mã SKU tối đa 64 ký tự."));
    }

    let new_ver = sqlx::query_scalar::<_, i64>(
        "UPDATE commerce_variants
            SET sku = ?, price_minor = ?, compare_at_minor = ?, track_inventory = ?, stock_qty = ?,
                version = version + 1
          WHERE id = ? RETURNING version",
    )
    .bind(sku.as_deref())
    .bind(price_minor)
    .bind(compare_at_minor)
    .bind(i64::from(track_inventory))
    .bind(stock_qty)
    .bind(variant_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref de) = e
            && de.is_unique_violation()
        {
            ApiError::conflict("duplicate_sku: Mã SKU đã được gán cho một biến thể sản phẩm khác.")
        } else {
            ApiError::from(e)
        }
    })?;

    if track_inventory {
        let delta = if prev_track {
            stock_qty - prev_stock
        } else {
            stock_qty
        };
        record_variant_stock_delta_in_tx(
            &mut tx,
            variant_id,
            delta,
            "admin_adjustment",
            Some(&actor.user.username),
        )
        .await?;
    }

    let agg = sqlx::query(
        "SELECT COALESCE(MIN(price_minor), 0) AS pmin,
                COALESCE(MAX(price_minor), 0) AS pmax,
                CASE
                    WHEN MIN(price_minor) = MAX(price_minor)
                    THEN MIN(CASE WHEN compare_at_minor IS NOT NULL AND compare_at_minor > price_minor AND price_minor > 0 THEN compare_at_minor END)
                    ELSE NULL
                END AS cmin
           FROM commerce_variants WHERE entry_id = ?",
    )
    .bind(entry_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE commerce_product_meta
            SET price_min_minor = ?, price_max_minor = ?, compare_at_min_minor = ?,
                version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE entry_id = ?",
    )
    .bind(agg.try_get::<i64, _>("pmin")?)
    .bind(agg.try_get::<i64, _>("pmax")?)
    .bind(agg.try_get::<Option<i64>, _>("cmin")?)
    .bind(entry_id)
    .execute(&mut *tx)
    .await?;

    let affected = HashSet::from([entry_id]);
    recompute_product_meta_stock_in_conn(&mut tx, &affected).await?;
    let low_stock_hook = if prev_track && track_inventory {
        super::wave3_hooks::load_variant_low_stock_payload_in_conn(
            &mut tx,
            variant_id,
            prev_stock,
            stock_qty,
            "quick_update",
            None,
            None,
        )
        .await?
    } else {
        None
    };
    tx.commit().await?;
    Ok(VariantQuickUpdateDto {
        variant_id,
        entry_id,
        sku,
        price_minor,
        compare_at_minor,
        track_inventory,
        stock_qty,
        version: new_ver,
        low_stock_hook,
    })
}

pub async fn find_product_entry_id_by_slug(
    db: &SqlitePool,
    slug: &str,
    locale: Option<&str>,
) -> ApiResult<Option<i64>> {
    let found = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM content_entries
          WHERE content_type_key = 'product' AND slug = ? AND (? IS NULL OR locale = ?)
            AND trashed_at IS NULL
          LIMIT 1",
    )
    .bind(slug)
    .bind(locale)
    .bind(locale)
    .fetch_optional(db)
    .await?;
    Ok(found)
}
