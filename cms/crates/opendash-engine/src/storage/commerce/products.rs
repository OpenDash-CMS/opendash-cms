use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{
    ProductCommerceDetail, ProductCommerceInput, ProductCommerceMetaDto, ProductKind,
    ProductOptionDto, ProductVariantDto, VariantInput, normalize_product_commerce_input,
};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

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
        assignments: super::attributes::assignments(conn, entry_id).await?,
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
        attributes: None,
        axes: None,
        variant_attributes: None,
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
    upsert_product_commerce_in_tx_with_hooks(
        conn,
        entry_id,
        raw_input,
        expected_version_override,
        actor_label,
    )
    .await
    .map(|(detail, _)| detail)
}

pub async fn upsert_product_commerce_in_tx_with_hooks(
    conn: &mut SqliteConnection,
    entry_id: i64,
    raw_input: &ProductCommerceInput,
    expected_version_override: Option<i64>,
    actor_label: Option<&str>,
) -> ApiResult<(ProductCommerceDetail, Vec<serde_json::Value>)> {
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

    if clean.axes.is_none() && existing_meta.is_some() {
        let mapped: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM commerce_attribute_axes WHERE entry_id=?)",
        )
        .bind(entry_id)
        .fetch_one(&mut *conn)
        .await?;
        if mapped {
            let old = get_product_commerce_in_conn(conn, entry_id)
                .await?
                .ok_or_else(|| {
                    ApiError::conflict(
                        "Product attribute assignment conflicts with the current variants.",
                    )
                })?;
            if old.options.len() != clean.options.len()
                || old
                    .options
                    .iter()
                    .zip(&clean.options)
                    .any(|(a, b)| a.name != b.name)
                || old.variants.len() != clean.variants.len()
                || clean.variants.iter().any(|new| {
                    !old.variants.iter().any(|v| {
                        Some(v.id) == new.id
                            && v.sku == new.sku
                            && v.option1 == new.option1
                            && v.option2 == new.option2
                            && v.option3 == new.option3
                    })
                })
            {
                return Err(ApiError::conflict(
                    "Product attribute assignment conflicts with the current variants.",
                ));
            }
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
            let in_live_flash_sale: i64 = sqlx::query_scalar(
                "SELECT EXISTS(
                     SELECT 1
                       FROM commerce_flash_sale_items fsi
                       JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
                      WHERE fsi.variant_id = ?
                        AND fs.status IN ('draft', 'active')
                 )",
            )
            .bind(old_id)
            .fetch_one(&mut *conn)
            .await?;
            if in_live_flash_sale != 0 {
                return Err(ApiError::conflict(
                    "variant_in_active_flash_sale: Không thể xóa biến thể đang nằm trong chiến dịch Flash Sale nháp hoặc đang chạy.",
                ));
            }
            sqlx::query("DELETE FROM commerce_variants WHERE id = ? AND entry_id = ?")
                .bind(old_id)
                .bind(entry_id)
                .execute(&mut *conn)
                .await?;
        }
    }

    let mut low_stock_candidates: Vec<(i64, i64, i64)> = Vec::new();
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
                if was_trk
                    && v.stock_qty < prev_qty
                    && v.stock_qty <= super::wave3_hooks::LOW_STOCK_THRESHOLD
                {
                    low_stock_candidates.push((vid, prev_qty, v.stock_qty));
                }
                let delta = if was_trk {
                    v.stock_qty - prev_qty
                } else {
                    v.stock_qty
                };
                super::record_variant_stock_delta_in_tx(
                    conn,
                    vid,
                    delta,
                    "admin_adjustment",
                    actor_label,
                )
                .await?;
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
                super::record_variant_stock_delta_in_tx(
                    conn,
                    new_vid,
                    v.stock_qty,
                    "admin_adjustment",
                    actor_label,
                )
                .await?;
            }
        }
    }

    let agg = super::storefront_enrich::summarize_variant_pricing(
        clean
            .variants
            .iter()
            .map(|v| (v.price_minor, v.compare_at_minor)),
    );
    let price_min_minor = agg.price_min_minor;
    let price_max_minor = agg.price_max_minor;
    let compare_at_min_minor = agg.compare_at_min_minor;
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

    super::attributes::sync(conn, entry_id, &clean).await?;
    let detail = get_product_commerce_in_conn(conn, entry_id)
        .await?
        .ok_or_else(|| ApiError::internal("Không thể đọc lại dữ liệu sản phẩm sau khi lưu."))?;
    let mut low_stock_hooks = Vec::new();
    for (vid, prev_qty, next_qty) in low_stock_candidates {
        if let Some(payload) = super::wave3_hooks::load_variant_low_stock_payload_in_conn(
            conn,
            vid,
            prev_qty,
            next_qty,
            "product_save",
            None,
            None,
        )
        .await?
        {
            low_stock_hooks.push(payload);
        }
    }
    Ok((detail, low_stock_hooks))
}

pub async fn save_product_commerce(
    db: &SqlitePool,
    actor: &SessionContext,
    entry_id: i64,
    input: &ProductCommerceInput,
    expected_version_override: Option<i64>,
) -> ApiResult<ProductCommerceDetail> {
    save_product_commerce_with_hooks(db, actor, entry_id, input, expected_version_override)
        .await
        .map(|(detail, _)| detail)
}

pub async fn save_product_commerce_with_hooks(
    db: &SqlitePool,
    actor: &SessionContext,
    entry_id: i64,
    input: &ProductCommerceInput,
    expected_version_override: Option<i64>,
) -> ApiResult<(ProductCommerceDetail, Vec<serde_json::Value>)> {
    let mut tx = crate::storage::entries::begin_entry_write(db, actor).await?;
    let (detail, hooks) = upsert_product_commerce_in_tx_with_hooks(
        &mut tx,
        entry_id,
        input,
        expected_version_override,
        Some(&actor.user.username),
    )
    .await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((detail, hooks))
}
