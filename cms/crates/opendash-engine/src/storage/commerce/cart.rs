use opendash_core::commerce::{CartLineInput, DiscountKind, calculate_cart_totals, format_money};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::{current_time_secs, generate_random_token, hash_token},
    error::{ApiError, ApiResult},
};

use super::cart_cookies::{
    CART_TTL_SECS, CartItemView, CartSnapshotRow, CartView, LoadedCartState, MAX_CART_LINES,
};

pub(super) async fn load_cart_snapshot_in_conn(
    conn: &mut SqliteConnection,
    token_hash: &str,
    now_secs: i64,
    exclude_checkout_token: Option<&str>,
) -> ApiResult<Option<LoadedCartState>> {
    let cart_row = sqlx::query(
        "SELECT id, customer_id, coupon_code, currency_code
           FROM commerce_carts
          WHERE cart_token_hash = ? AND expires_at > ?",
    )
    .bind(token_hash)
    .bind(now_secs)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(cart) = cart_row else {
        return Ok(None);
    };
    let cart_id: i64 = cart.try_get("id")?;
    let customer_id: Option<i64> = cart.try_get("customer_id")?;
    let coupon_code: Option<String> = cart.try_get("coupon_code")?;
    let currency_code: String = cart.try_get("currency_code")?;

    let excl = exclude_checkout_token.unwrap_or("");
    let rows = sqlx::query(
        "SELECT ci.variant_id, ci.qty,
                v.entry_id, v.title AS variant_title, v.sku, v.price_minor,
                v.track_inventory, v.stock_qty, v.weight_grams AS variant_weight, v.image_media_id AS variant_image,
                e.title AS product_title, e.slug AS product_slug, e.values_json,
                pm.taxable, pm.requires_shipping, pm.weight_grams AS product_weight, pm.gallery_json,
                COALESCE((
                    SELECT SUM(r.qty)
                      FROM commerce_inventory_reservations r
                     WHERE r.variant_id = v.id
                       AND r.order_id IS NULL
                       AND r.expires_at > ?
                       AND (? = '' OR r.checkout_token != ?)
                       AND (r.cart_token_hash IS NULL OR r.cart_token_hash != ?)
                ), 0) AS active_holds
           FROM commerce_cart_items ci
           JOIN commerce_variants v ON v.id = ci.variant_id
           JOIN content_entries e ON e.id = v.entry_id
           JOIN commerce_product_meta pm ON pm.entry_id = e.id
          WHERE ci.cart_id = ?
            AND e.content_type_key = 'product'
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL
          ORDER BY ci.variant_id ASC",
    )
    .bind(now_secs)
    .bind(excl)
    .bind(excl)
    .bind(token_hash)
    .bind(cart_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut media_candidates = Vec::new();
    for r in &rows {
        if let Ok(Some(vi)) = r.try_get::<Option<String>, _>("variant_image") {
            media_candidates.push(vi);
        }
        if let Ok(gal) = r.try_get::<String, _>("gallery_json") {
            media_candidates.extend(super::product_media::parse_gallery_media_ids(&gal));
        }
        if let Ok(vals) = r.try_get::<String, _>("values_json")
            && let Some(fid) = super::product_media::extract_featured_image_id(&vals)
        {
            media_candidates.push(fid);
        }
    }
    let active_media =
        super::product_media::filter_active_media_ids_in_conn(conn, &media_candidates).await?;
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let variant_ids: Vec<i64> = rows
        .iter()
        .filter_map(|r| r.try_get::<i64, _>("variant_id").ok())
        .collect();
    let flash_map = super::flash_sale_hydrate::load_active_flash_sales_by_variant_ids(
        conn,
        &variant_ids,
        &settings.currency,
    )
    .await?;

    let mut out_rows = Vec::with_capacity(rows.len());
    for r in rows {
        let var_weight: i64 = r.try_get("variant_weight")?;
        let prod_weight: i64 = r.try_get("product_weight")?;
        let var_img: Option<String> = r.try_get("variant_image")?;
        let gallery_json: String = r.try_get("gallery_json")?;
        let vals_json: String = r.try_get("values_json")?;
        let active_var_img = var_img
            .map(|s| s.trim().to_owned())
            .filter(|id| crate::storage::media::valid_media_id(id) && active_media.contains(id));
        let featured = super::product_media::extract_featured_image_id(&vals_json);
        let gallery = super::product_media::parse_gallery_media_ids(&gallery_json);
        let fallback_img = super::product_media::merge_product_media_ids(
            featured.as_deref(),
            &gallery,
            &active_media,
        )
        .into_iter()
        .next();
        let vid: i64 = r.try_get("variant_id")?;
        let reg_price: i64 = r.try_get("price_minor")?;
        let fs_dto = flash_map.get(&vid).cloned();
        let eff_price = fs_dto
            .as_ref()
            .map_or(reg_price, |fs| reg_price.min(fs.sale_price_minor));
        let fs_item_id = fs_dto.as_ref().map(|fs| fs.flash_sale_item_id);
        out_rows.push(CartSnapshotRow {
            variant_id: vid,
            entry_id: r.try_get("entry_id")?,
            product_title: r.try_get("product_title")?,
            product_slug: r.try_get("product_slug")?,
            variant_title: r.try_get("variant_title")?,
            sku: r.try_get("sku")?,
            image_media_id: active_var_img.or(fallback_img),
            qty: r.try_get("qty")?,
            unit_price_minor: eff_price,
            unit_regular_price_minor: reg_price,
            flash_sale_item_id: fs_item_id,
            active_flash_sale: fs_dto,
            weight_grams: if var_weight > 0 {
                var_weight
            } else {
                prod_weight
            },
            track_inventory: r.try_get::<i64, _>("track_inventory")? != 0,
            stock_qty: r.try_get("stock_qty")?,
            active_holds: r.try_get("active_holds")?,
            taxable: r.try_get::<i64, _>("taxable")? != 0,
            requires_shipping: r.try_get::<i64, _>("requires_shipping")? != 0,
        });
    }

    Ok(Some(LoadedCartState {
        cart_id,
        customer_id,
        coupon_code,
        currency_code,
        rows: out_rows,
    }))
}

pub(super) async fn build_cart_view_in_conn(
    conn: &mut SqliteConnection,
    token_hash: Option<&str>,
    shipping_rate_id: Option<i64>,
    country_code: Option<&str>,
) -> ApiResult<CartView> {
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let empty_view = CartView {
        items: Vec::new(),
        currency: settings.currency.clone(),
        coupon_code: None,
        subtotal_minor: 0,
        discount_minor: 0,
        shipping_minor: 0,
        tax_minor: 0,
        total_minor: 0,
        total_weight_grams: 0,
        requires_shipping: false,
        item_count: 0,
    };
    let Some(th) = token_hash else {
        return Ok(empty_view);
    };
    let Some(state) = load_cart_snapshot_in_conn(conn, th, current_time_secs(), None).await? else {
        return Ok(empty_view);
    };
    if state.rows.is_empty() {
        return Ok(empty_view);
    }

    let line_inputs: Vec<CartLineInput> = state
        .rows
        .iter()
        .map(|r| CartLineInput {
            variant_id: r.variant_id,
            qty: r.qty,
            unit_price_minor: r.unit_price_minor,
            weight_grams: r.weight_grams,
            taxable: r.taxable,
            requires_shipping: r.requires_shipping,
        })
        .collect();
    let subtotal_raw: i64 = state.rows.iter().fold(0_i64, |acc, r| {
        acc.saturating_add(r.qty.saturating_mul(r.unit_price_minor))
    });

    let valid_discount = if let Some(ref code) = state.coupon_code {
        super::validate_active_discount_in_conn(conn, code, subtotal_raw)
            .await
            .ok()
            .map(|(_, spec)| spec)
    } else {
        None
    };

    let selected_shipping_spec = if let Some(rid) = shipping_rate_id {
        let zones = super::list_shipping_zones_in_conn(conn).await?;
        let cc = country_code.unwrap_or("VN").trim().to_ascii_uppercase();
        zones
            .into_iter()
            .find(|z| {
                z.active
                    && (z.countries.iter().any(|c| c == &cc)
                        || z.countries.iter().any(|c| c == "*"))
            })
            .and_then(|z| {
                z.rates
                    .into_iter()
                    .find(|r| r.active && r.id == rid)
                    .map(|r| opendash_core::commerce::ShippingRateSpec {
                        id: r.id,
                        label: r.label,
                        kind: r.kind,
                        amount_minor: r.amount_minor,
                        min_subtotal_minor: r.min_subtotal_minor,
                        min_weight_grams: r.min_weight_grams,
                        max_weight_grams: r.max_weight_grams,
                    })
            })
    } else {
        None
    };

    let calc = calculate_cart_totals(
        &line_inputs,
        valid_discount.as_ref(),
        selected_shipping_spec.as_ref(),
        &settings.tax,
    )
    .unwrap_or_else(|_| {
        calculate_cart_totals(
            &line_inputs,
            None,
            selected_shipping_spec.as_ref(),
            &settings.tax,
        )
        .expect("valid lines")
    });

    let applied_coupon = valid_discount
        .as_ref()
        .filter(|d| calc.discount_minor > 0 || d.kind == DiscountKind::FreeShipping)
        .map(|d| d.code.clone());

    let entry_ids: Vec<i64> = state.rows.iter().map(|r| r.entry_id).collect();
    let url_map = if entry_ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        super::resolve_product_urls_in_conn(conn, &entry_ids).await
    };

    let cart_media_pairs: Vec<(i64, String)> = state
        .rows
        .iter()
        .filter_map(|r| {
            r.image_media_id
                .as_ref()
                .map(|mid| (r.entry_id, mid.clone()))
        })
        .collect();
    let cart_img_urls =
        super::product_media::resolve_cart_entry_media_urls_in_conn(conn, &cart_media_pairs)
            .await?;

    let mut items = Vec::with_capacity(state.rows.len());
    let mut item_count: i64 = 0;
    for (row, calc_line) in state.rows.into_iter().zip(calc.lines.into_iter()) {
        item_count = item_count.saturating_add(row.qty);
        let available_qty = if row.track_inventory {
            (row.stock_qty - row.active_holds).max(0)
        } else {
            999
        };
        let product_url = url_map.get(&row.entry_id).cloned();
        let regular_price_minor = row
            .active_flash_sale
            .as_ref()
            .map(|_| row.unit_regular_price_minor);
        let regular_price_formatted =
            regular_price_minor.map(|p| format_money(p, &settings.currency));
        let image_url = row
            .image_media_id
            .as_ref()
            .and_then(|mid| cart_img_urls.get(&(row.entry_id, mid.clone())).cloned());
        items.push(CartItemView {
            variant_id: row.variant_id,
            entry_id: row.entry_id,
            product_title: row.product_title,
            product_slug: row.product_slug,
            product_url,
            variant_title: row.variant_title,
            sku: row.sku,
            image_url,
            image_media_id: row.image_media_id,
            qty: row.qty,
            unit_price_minor: row.unit_price_minor,
            regular_price_minor,
            regular_price_formatted,
            line_discount_minor: calc_line.line_discount_minor,
            line_tax_minor: calc_line.line_tax_minor,
            line_total_minor: calc_line.line_total_minor,
            in_stock: !row.track_inventory || available_qty > 0,
            available_qty,
            active_flash_sale: row.active_flash_sale,
        });
    }

    Ok(CartView {
        items,
        currency: settings.currency,
        coupon_code: applied_coupon,
        subtotal_minor: calc.subtotal_minor,
        discount_minor: calc.discount_minor,
        shipping_minor: calc.shipping_minor,
        tax_minor: calc.tax_minor,
        total_minor: calc.total_minor,
        total_weight_grams: calc.total_weight_grams,
        requires_shipping: calc.requires_shipping,
        item_count,
    })
}

pub async fn load_cart_view_by_token_hash(
    db: &SqlitePool,
    token_hash: Option<&str>,
    shipping_rate_id: Option<i64>,
    country_code: Option<&str>,
) -> ApiResult<CartView> {
    let mut conn = db.acquire().await?;
    build_cart_view_in_conn(&mut conn, token_hash, shipping_rate_id, country_code).await
}

pub async fn upsert_cart_item(
    db: &SqlitePool,
    raw_cart_token: Option<&str>,
    customer_id: Option<i64>,
    variant_id: i64,
    qty: i64,
    is_delta: bool,
) -> ApiResult<(Option<String>, CartView)> {
    if !is_delta && qty == 0 {
        if let Some(raw) = raw_cart_token {
            let view = remove_cart_item(db, &hash_token(raw), variant_id).await?;
            return Ok((None, view));
        }
        return Ok((
            None,
            load_cart_view_by_token_hash(db, None, None, None).await?,
        ));
    }
    if !(1..=999).contains(&qty) {
        return Err(ApiError::unprocessable(
            "Số lượng sản phẩm phải từ 1..=999.",
        ));
    }

    let now = current_time_secs();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut tx).await?;

    let var_row = sqlx::query(
        "SELECT v.id, v.track_inventory, v.stock_qty,
                COALESCE((
                    SELECT SUM(r.qty)
                      FROM commerce_inventory_reservations r
                     WHERE r.variant_id = v.id AND r.order_id IS NULL AND r.expires_at > ?
                ), 0) AS active_holds
           FROM commerce_variants v
           JOIN content_entries e ON e.id = v.entry_id
          WHERE v.id = ? AND e.content_type_key = 'product' AND e.publication_status = 'published' AND e.trashed_at IS NULL",
    )
    .bind(now)
    .bind(variant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy biến thể sản phẩm đang bán."))?;

    let track_inv = var_row.try_get::<i64, _>("track_inventory")? != 0;
    let available = (var_row.try_get::<i64, _>("stock_qty")?
        - var_row.try_get::<i64, _>("active_holds")?)
    .max(0);

    let existing_cart = if let Some(raw) = raw_cart_token {
        let th = hash_token(raw);
        sqlx::query("SELECT id, currency_code FROM commerce_carts WHERE cart_token_hash = ? AND expires_at > ?")
            .bind(&th)
            .bind(now)
            .fetch_optional(&mut *tx)
            .await?
            .map(|r| -> ApiResult<(String, i64, String)> { Ok((th, r.try_get("id")?, r.try_get("currency_code")?)) })
            .transpose()?
    } else {
        None
    };

    let (issued_raw, token_hash, cart_id) = match existing_cart {
        Some((th, cid, curr_code)) => {
            if curr_code != settings.currency.code {
                let cnt: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM commerce_cart_items WHERE cart_id = ?",
                )
                .bind(cid)
                .fetch_one(&mut *tx)
                .await?;
                if cnt > 0 {
                    return Err(ApiError::conflict(
                        "currency_mismatch: Tiền tệ cửa hàng đã thay đổi; vui lòng xóa giỏ hàng cũ trước.",
                    ));
                }
            }
            sqlx::query("UPDATE commerce_carts SET currency_code = ?, customer_id = COALESCE(?, customer_id), expires_at = ?, updated_at = datetime('now') WHERE id = ?")
                .bind(&settings.currency.code)
                .bind(customer_id)
                .bind(now + CART_TTL_SECS)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
            (None, th, cid)
        }
        None => {
            let new_raw = generate_random_token();
            let th = hash_token(&new_raw);
            let cid = sqlx::query("INSERT INTO commerce_carts (cart_token_hash, customer_id, currency_code, expires_at) VALUES (?, ?, ?, ?)")
                .bind(&th)
                .bind(customer_id)
                .bind(&settings.currency.code)
                .bind(now + CART_TTL_SECS)
                .execute(&mut *tx)
                .await?
                .last_insert_rowid();
            (Some(new_raw), th, cid)
        }
    };

    let existing_qty: Option<i64> = sqlx::query_scalar(
        "SELECT qty FROM commerce_cart_items WHERE cart_id = ? AND variant_id = ?",
    )
    .bind(cart_id)
    .bind(variant_id)
    .fetch_optional(&mut *tx)
    .await?;
    if existing_qty.is_none() {
        let line_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM commerce_cart_items WHERE cart_id = ?")
                .bind(cart_id)
                .fetch_one(&mut *tx)
                .await?;
        if line_count >= MAX_CART_LINES as i64 {
            return Err(ApiError::unprocessable(
                "Giỏ hàng chỉ chứa tối đa 50 dòng sản phẩm khác nhau.",
            ));
        }
    }

    let next_qty = if is_delta {
        existing_qty.unwrap_or(0).saturating_add(qty)
    } else {
        qty
    };
    if next_qty > 999 {
        return Err(ApiError::unprocessable("Số lượng mỗi dòng tối đa là 999."));
    }
    if track_inv && next_qty > available {
        return Err(ApiError::conflict(
            "out_of_stock: Số lượng sản phẩm trong kho không đủ.",
        ));
    }

    sqlx::query(
        "INSERT INTO commerce_cart_items (cart_id, variant_id, qty) VALUES (?, ?, ?)
         ON CONFLICT(cart_id, variant_id) DO UPDATE SET qty = excluded.qty",
    )
    .bind(cart_id)
    .bind(variant_id)
    .bind(next_qty)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM commerce_flash_sale_reservations WHERE cart_token_hash = ?")
        .bind(&token_hash)
        .execute(&mut *tx)
        .await?;

    let view = build_cart_view_in_conn(&mut tx, Some(&token_hash), None, None).await?;
    tx.commit().await?;
    Ok((issued_raw, view))
}

pub async fn remove_cart_item(
    db: &SqlitePool,
    token_hash: &str,
    variant_id: i64,
) -> ApiResult<CartView> {
    let now = current_time_secs();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if let Some(cid) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM commerce_carts WHERE cart_token_hash = ? AND expires_at > ?",
    )
    .bind(token_hash)
    .bind(now)
    .fetch_optional(&mut *tx)
    .await?
    {
        sqlx::query("DELETE FROM commerce_cart_items WHERE cart_id = ? AND variant_id = ?")
            .bind(cid)
            .bind(variant_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE commerce_carts SET expires_at = ?, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(now + CART_TTL_SECS)
        .bind(cid)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM commerce_flash_sale_reservations WHERE cart_token_hash = ?")
        .bind(token_hash)
        .execute(&mut *tx)
        .await?;

    let view = build_cart_view_in_conn(&mut tx, Some(token_hash), None, None).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn apply_or_clear_cart_coupon(
    db: &SqlitePool,
    token_hash: &str,
    code: Option<&str>,
) -> ApiResult<CartView> {
    let now = current_time_secs();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(state) = load_cart_snapshot_in_conn(&mut tx, token_hash, now, None).await? else {
        return Err(ApiError::unprocessable(
            "invalid_coupon: Giỏ hàng trống hoặc đã hết hạn.",
        ));
    };
    if let Some(raw_code) = code.map(str::trim).filter(|s| !s.is_empty()) {
        if state.rows.is_empty() {
            return Err(ApiError::unprocessable(
                "invalid_coupon: Cần có sản phẩm trong giỏ trước khi áp mã.",
            ));
        }
        let subtotal: i64 = state.rows.iter().fold(0_i64, |acc, r| {
            acc.saturating_add(r.qty.saturating_mul(r.unit_price_minor))
        });
        let (_, spec) =
            super::validate_active_discount_in_conn(&mut tx, raw_code, subtotal).await?;
        sqlx::query("UPDATE commerce_carts SET coupon_code = ?, expires_at = ?, updated_at = datetime('now') WHERE id = ?")
            .bind(&spec.code)
            .bind(now + CART_TTL_SECS)
            .bind(state.cart_id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("UPDATE commerce_carts SET coupon_code = NULL, expires_at = ?, updated_at = datetime('now') WHERE id = ?")
            .bind(now + CART_TTL_SECS)
            .bind(state.cart_id)
            .execute(&mut *tx)
            .await?;
    }
    let view = build_cart_view_in_conn(&mut tx, Some(token_hash), None, None).await?;
    tx.commit().await?;
    Ok(view)
}
