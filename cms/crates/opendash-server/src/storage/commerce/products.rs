use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{
    ProductCommerceDetail, ProductCommerceInput, ProductCommerceMetaDto, ProductKind,
    ProductOptionDto, ProductVariantDto, VariantInput, normalize_product_commerce_input,
};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

#[derive(Debug, Clone, Deserialize)]
pub struct AdminCommerceProductQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub stock: Option<String>,
    pub locale: Option<String>,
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

pub async fn get_product_commerce_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<Option<ProductCommerceDetail>> {
    let meta_row = sqlx::query(
        "SELECT entry_id, product_kind, price_min_minor, price_max_minor, compare_at_min_minor,
                in_stock, total_stock, sales_count, gallery_json, taxable, requires_shipping,
                weight_grams, version
           FROM commerce_product_meta
          WHERE entry_id = ?",
    )
    .bind(entry_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(mr) = meta_row else {
        return Ok(None);
    };
    let kind_raw: String = mr.try_get("product_kind")?;
    let gallery_json: String = mr.try_get("gallery_json")?;
    let gallery_media_ids: Vec<String> = serde_json::from_str(&gallery_json).unwrap_or_default();
    let meta = ProductCommerceMetaDto {
        entry_id: mr.try_get("entry_id")?,
        product_kind: ProductKind::from_db(&kind_raw).map_err(ApiError::internal)?,
        price_min_minor: mr.try_get("price_min_minor")?,
        price_max_minor: mr.try_get("price_max_minor")?,
        compare_at_min_minor: mr.try_get("compare_at_min_minor")?,
        in_stock: mr.try_get::<i64, _>("in_stock")? != 0,
        total_stock: mr.try_get("total_stock")?,
        sales_count: mr.try_get("sales_count")?,
        gallery_media_ids,
        taxable: mr.try_get::<i64, _>("taxable")? != 0,
        requires_shipping: mr.try_get::<i64, _>("requires_shipping")? != 0,
        weight_grams: mr.try_get("weight_grams")?,
        version: mr.try_get("version")?,
    };

    let opt_rows = sqlx::query(
        "SELECT id, name, position, values_json
           FROM commerce_product_options
          WHERE entry_id = ?
          ORDER BY position ASC, id ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut options = Vec::with_capacity(opt_rows.len());
    for r in opt_rows {
        let vals_raw: String = r.try_get("values_json")?;
        options.push(ProductOptionDto {
            id: r.try_get("id")?,
            name: r.try_get("name")?,
            position: r.try_get("position")?,
            values: serde_json::from_str(&vals_raw).unwrap_or_default(),
        });
    }

    let var_rows = sqlx::query(
        "SELECT id, sku, title, option1, option2, option3, price_minor, compare_at_minor, cost_minor,
                track_inventory, stock_qty, weight_grams, image_media_id, is_default, position, version
           FROM commerce_variants
          WHERE entry_id = ?
          ORDER BY position ASC, id ASC",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut variants = Vec::with_capacity(var_rows.len());
    for r in var_rows {
        variants.push(ProductVariantDto {
            id: r.try_get("id")?,
            sku: r.try_get("sku")?,
            title: r.try_get("title")?,
            option1: r.try_get("option1")?,
            option2: r.try_get("option2")?,
            option3: r.try_get("option3")?,
            price_minor: r.try_get("price_minor")?,
            compare_at_minor: r.try_get("compare_at_minor")?,
            cost_minor: r.try_get("cost_minor")?,
            track_inventory: mr_bool(r.try_get::<i64, _>("track_inventory")?),
            stock_qty: r.try_get("stock_qty")?,
            weight_grams: r.try_get("weight_grams")?,
            image_media_id: r.try_get("image_media_id")?,
            is_default: mr_bool(r.try_get::<i64, _>("is_default")?),
            position: r.try_get("position")?,
            version: r.try_get("version")?,
        });
    }

    Ok(Some(ProductCommerceDetail {
        meta,
        options,
        variants,
    }))
}

fn mr_bool(v: i64) -> bool {
    v != 0
}

pub async fn get_product_commerce(
    db: &SqlitePool,
    entry_id: i64,
) -> ApiResult<Option<ProductCommerceDetail>> {
    let mut conn = db.acquire().await?;
    get_product_commerce_in_conn(&mut conn, entry_id).await
}

pub async fn ensure_default_product_commerce_in_tx(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<ProductCommerceDetail> {
    if let Some(existing) = get_product_commerce_in_conn(conn, entry_id).await? {
        return Ok(existing);
    }
    let def = ProductCommerceInput {
        expected_commerce_version: None,
        product_kind: ProductKind::Simple,
        gallery_media_ids: Vec::new(),
        taxable: true,
        requires_shipping: true,
        weight_grams: 0,
        options: Vec::new(),
        variants: vec![VariantInput {
            id: None,
            sku: None,
            title: Some("Default".to_owned()),
            option1: None,
            option2: None,
            option3: None,
            price_minor: 0,
            compare_at_minor: None,
            cost_minor: None,
            track_inventory: true,
            stock_qty: 0,
            weight_grams: 0,
            image_media_id: None,
            is_default: true,
        }],
    };
    upsert_product_commerce_in_tx(conn, entry_id, &def, None, None).await
}

fn map_sku_error(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(ref db_err) = err
        && db_err.is_unique_violation()
    {
        return ApiError::conflict(
            "duplicate_sku: Mã SKU đã được gán cho một biến thể sản phẩm khác.",
        );
    }
    ApiError::from(err)
}

pub async fn upsert_product_commerce_in_tx(
    conn: &mut SqliteConnection,
    entry_id: i64,
    raw_input: &ProductCommerceInput,
    expected_version_override: Option<i64>,
    actor_label: Option<&str>,
) -> ApiResult<ProductCommerceDetail> {
    let entry_row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT content_type_key, trashed_at FROM content_entries WHERE id = ?")
            .bind(entry_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((ct_key, trashed_at)) = entry_row else {
        return Err(ApiError::not_found("Không tìm thấy sản phẩm."));
    };
    if ct_key != "product" {
        return Err(ApiError::bad_request(
            "Chỉ áp dụng cấu hình thương mại cho CPT 'product'.",
        ));
    }
    if trashed_at.is_some() {
        return Err(ApiError::conflict(
            "entry_trashed: Sản phẩm đang trong Thùng rác.",
        ));
    }

    let clean =
        normalize_product_commerce_input(raw_input.clone()).map_err(ApiError::unprocessable)?;

    let existing_meta: Option<(i64, i64)> =
        sqlx::query_as("SELECT version, sales_count FROM commerce_product_meta WHERE entry_id = ?")
            .bind(entry_id)
            .fetch_optional(&mut *conn)
            .await?;
    let expected_ver = expected_version_override.or(clean.expected_commerce_version);
    if let Some((curr_ver, _)) = existing_meta
        && let Some(exp) = expected_ver
        && exp != curr_ver
    {
        return Err(ApiError::precondition_failed(
            "Phiên bản giá/biến thể sản phẩm đã thay đổi. Vui lòng tải lại.",
        ));
    }

    for mid in &clean.gallery_media_ids {
        crate::storage::media_refs::ensure_media_active_in_tx(conn, mid).await?;
    }
    for v in &clean.variants {
        if let Some(ref mid) = v.image_media_id {
            crate::storage::media_refs::ensure_media_active_in_tx(conn, mid).await?;
        }
    }

    sqlx::query("DELETE FROM commerce_product_options WHERE entry_id = ?")
        .bind(entry_id)
        .execute(&mut *conn)
        .await?;
    for (pos, opt) in clean.options.iter().enumerate() {
        let vals_json = serde_json::to_string(&opt.values)?;
        sqlx::query(
            "INSERT INTO commerce_product_options (entry_id, name, position, values_json)
             VALUES (?, ?, ?, ?)",
        )
        .bind(entry_id)
        .bind(&opt.name)
        .bind(pos as i64)
        .bind(vals_json)
        .execute(&mut *conn)
        .await?;
    }

    let prev_stock_map: BTreeMap<i64, (bool, i64)> = sqlx::query_as::<_, (i64, i64, i64)>(
        "SELECT id, track_inventory, stock_qty FROM commerce_variants WHERE entry_id = ?",
    )
    .bind(entry_id)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|(id, trk, qty)| (id, (trk != 0, qty)))
    .collect();
    let existing_ids: HashSet<i64> = prev_stock_map.keys().copied().collect();
    let keep_ids: HashSet<i64> = clean
        .variants
        .iter()
        .filter_map(|v| v.id.filter(|id| existing_ids.contains(id)))
        .collect();
    for old_id in existing_ids {
        if !keep_ids.contains(&old_id) {
            sqlx::query("DELETE FROM commerce_variants WHERE id = ? AND entry_id = ?")
                .bind(old_id)
                .bind(entry_id)
                .execute(&mut *conn)
                .await?;
        }
    }

    for (pos, v) in clean.variants.iter().enumerate() {
        let title = v.title.as_deref().unwrap_or("Default");
        if let Some(vid) = v.id.filter(|id| keep_ids.contains(id)) {
            sqlx::query(
                "UPDATE commerce_variants
                    SET sku = ?, title = ?, option1 = ?, option2 = ?, option3 = ?,
                        price_minor = ?, compare_at_minor = ?, cost_minor = ?,
                        track_inventory = ?, stock_qty = ?, weight_grams = ?,
                        image_media_id = ?, is_default = ?, position = ?, version = version + 1
                  WHERE id = ? AND entry_id = ?",
            )
            .bind(v.sku.as_deref())
            .bind(title)
            .bind(v.option1.as_deref())
            .bind(v.option2.as_deref())
            .bind(v.option3.as_deref())
            .bind(v.price_minor)
            .bind(v.compare_at_minor)
            .bind(v.cost_minor)
            .bind(i64::from(v.track_inventory))
            .bind(v.stock_qty)
            .bind(v.weight_grams)
            .bind(v.image_media_id.as_deref())
            .bind(i64::from(v.is_default))
            .bind(pos as i64)
            .bind(vid)
            .bind(entry_id)
            .execute(&mut *conn)
            .await
            .map_err(map_sku_error)?;
            if v.track_inventory {
                let (was_trk, prev_qty) = prev_stock_map.get(&vid).copied().unwrap_or((false, 0));
                let delta = if was_trk { v.stock_qty - prev_qty } else { v.stock_qty };
                super::record_variant_stock_delta_in_tx(conn, vid, delta, "admin_adjustment", actor_label).await?;
            }
        } else {
            let new_vid = sqlx::query(
                "INSERT INTO commerce_variants
                 (entry_id, sku, title, option1, option2, option3, price_minor, compare_at_minor,
                  cost_minor, track_inventory, stock_qty, weight_grams, image_media_id, is_default, position)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(entry_id)
            .bind(v.sku.as_deref())
            .bind(title)
            .bind(v.option1.as_deref())
            .bind(v.option2.as_deref())
            .bind(v.option3.as_deref())
            .bind(v.price_minor)
            .bind(v.compare_at_minor)
            .bind(v.cost_minor)
            .bind(i64::from(v.track_inventory))
            .bind(v.stock_qty)
            .bind(v.weight_grams)
            .bind(v.image_media_id.as_deref())
            .bind(i64::from(v.is_default))
            .bind(pos as i64)
            .execute(&mut *conn)
            .await
            .map_err(map_sku_error)?
            .last_insert_rowid();
            if v.track_inventory && v.stock_qty > 0 {
                super::record_variant_stock_delta_in_tx(conn, new_vid, v.stock_qty, "admin_adjustment", actor_label).await?;
            }
        }
    }

    let price_min_minor = clean
        .variants
        .iter()
        .map(|v| v.price_minor)
        .min()
        .unwrap_or(0);
    let price_max_minor = clean
        .variants
        .iter()
        .map(|v| v.price_minor)
        .max()
        .unwrap_or(0);
    let compare_at_min_minor = clean
        .variants
        .iter()
        .filter_map(|v| v.compare_at_minor)
        .min();
    let total_stock: i64 = clean
        .variants
        .iter()
        .filter(|v| v.track_inventory)
        .fold(0_i64, |acc, v| acc.saturating_add(v.stock_qty));
    let any_untracked = clean.variants.iter().any(|v| !v.track_inventory);
    let in_stock = any_untracked || total_stock > 0;
    let gallery_json = serde_json::to_string(&clean.gallery_media_ids)?;

    if existing_meta.is_some() {
        sqlx::query(
            "UPDATE commerce_product_meta
                SET product_kind = ?, price_min_minor = ?, price_max_minor = ?,
                    compare_at_min_minor = ?, in_stock = ?, total_stock = ?, gallery_json = ?,
                    taxable = ?, requires_shipping = ?, weight_grams = ?,
                    version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE entry_id = ?",
        )
        .bind(clean.product_kind.as_str())
        .bind(price_min_minor)
        .bind(price_max_minor)
        .bind(compare_at_min_minor)
        .bind(i64::from(in_stock))
        .bind(total_stock)
        .bind(gallery_json)
        .bind(i64::from(clean.taxable))
        .bind(i64::from(clean.requires_shipping))
        .bind(clean.weight_grams)
        .bind(entry_id)
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO commerce_product_meta
             (entry_id, product_kind, price_min_minor, price_max_minor, compare_at_min_minor,
              in_stock, total_stock, sales_count, gallery_json, taxable, requires_shipping, weight_grams)
             VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?)",
        )
        .bind(entry_id)
        .bind(clean.product_kind.as_str())
        .bind(price_min_minor)
        .bind(price_max_minor)
        .bind(compare_at_min_minor)
        .bind(i64::from(in_stock))
        .bind(total_stock)
        .bind(gallery_json)
        .bind(i64::from(clean.taxable))
        .bind(i64::from(clean.requires_shipping))
        .bind(clean.weight_grams)
        .execute(&mut *conn)
        .await?;
    }

    get_product_commerce_in_conn(conn, entry_id)
        .await?
        .ok_or_else(|| ApiError::internal("Không thể đọc lại dữ liệu sản phẩm sau khi lưu."))
}

pub async fn save_product_commerce(
    db: &SqlitePool,
    actor: &SessionContext,
    entry_id: i64,
    input: &ProductCommerceInput,
    expected_version_override: Option<i64>,
) -> ApiResult<ProductCommerceDetail> {
    let mut tx = crate::storage::entries::begin_entry_write(db, actor).await?;
    let detail = upsert_product_commerce_in_tx(
        &mut tx,
        entry_id,
        input,
        expected_version_override,
        Some(&actor.user.username),
    )
    .await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(detail)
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
    if let Some(ref raw_q) = filters.q {
        let q = raw_q.trim();
        if !q.is_empty() {
            let escaped = q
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

    let mut list_qb = QueryBuilder::<Sqlite>::new(
        "SELECT e.id, e.locale, e.title, e.slug, e.publication_status, e.values_json, e.updated_at,
                COALESCE(pm.product_kind, 'simple') AS product_kind,
                COALESCE(pm.price_min_minor, 0) AS price_min_minor,
                COALESCE(pm.price_max_minor, 0) AS price_max_minor,
                pm.compare_at_min_minor,
                COALESCE(pm.in_stock, 0) AS in_stock,
                COALESCE(pm.total_stock, 0) AS total_stock,
                COALESCE(pm.sales_count, 0) AS sales_count,
                COALESCE(pm.gallery_json, '[]') AS gallery_json,
                (SELECT COUNT(*) FROM commerce_variants cv WHERE cv.entry_id = e.id) AS variant_count,
                (SELECT cv.image_media_id FROM commerce_variants cv WHERE cv.entry_id = e.id AND cv.image_media_id IS NOT NULL ORDER BY cv.is_default DESC, cv.position ASC LIMIT 1) AS variant_thumb
           FROM content_entries e
           LEFT JOIN commerce_product_meta pm ON pm.entry_id = e.id",
    );
    push_product_filters(&mut list_qb, filters);
    list_qb
        .push(" ORDER BY e.id DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = list_qb.build().fetch_all(db).await?;
    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let vals_json: String = r.try_get("values_json")?;
        let gallery_json: String = r.try_get("gallery_json")?;
        let variant_thumb: Option<String> = r.try_get("variant_thumb")?;
        let gallery_thumb = serde_json::from_str::<Vec<String>>(&gallery_json)
            .ok()
            .and_then(|v| v.into_iter().next());
        let featured_thumb =
            serde_json::from_str::<BTreeMap<String, serde_json::Value>>(&vals_json)
                .ok()
                .and_then(|m| {
                    m.get("featured_image")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                });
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
            thumbnail_media_id: gallery_thumb.or(variant_thumb).or(featured_thumb),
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
