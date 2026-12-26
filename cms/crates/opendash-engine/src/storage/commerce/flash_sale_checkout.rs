use std::collections::BTreeMap;

use opendash_core::commerce::{
    CalculatedLine, CurrencyConfig, FLASH_SALE_MAX_HOLD_TTL_SECS, FLASH_SALE_MIN_HOLD_TTL_SECS,
    canonical_phone_key, format_money,
};
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection};

use crate::error::{ApiError, ApiResult};

use super::CartSnapshotRow;

pub(super) fn flash_sale_customer_key(customer_id: Option<i64>, cart_token_hash: &str) -> String {
    customer_id
        .map(|id| format!("c:{id}"))
        .unwrap_or_else(|| format!("cart:{cart_token_hash}"))
}

pub(super) async fn cleanup_caller_checkout_reservations_in_tx(
    conn: &mut SqliteConnection,
    now: i64,
    cart_token_hash: &str,
    checkout_token: Option<&str>,
) -> ApiResult<()> {
    sqlx::query(
        "DELETE FROM commerce_inventory_reservations WHERE order_id IS NULL AND expires_at <= ?",
    )
    .bind(now)
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM commerce_flash_sale_reservations WHERE expires_at <= ?")
        .bind(now)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "DELETE FROM commerce_inventory_reservations
          WHERE order_id IS NULL
            AND (cart_token_hash = ? OR (? IS NOT NULL AND checkout_token = ?))",
    )
    .bind(cart_token_hash)
    .bind(checkout_token)
    .bind(checkout_token)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "DELETE FROM commerce_flash_sale_reservations
          WHERE cart_token_hash = ? OR (? IS NOT NULL AND checkout_token = ?)",
    )
    .bind(cart_token_hash)
    .bind(checkout_token)
    .bind(checkout_token)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub(super) async fn reserve_flash_sale_in_tx(
    conn: &mut SqliteConnection,
    cart_token_hash: &str,
    checkout_token: &str,
    customer_id: Option<i64>,
    rows: &[CartSnapshotRow],
    now: i64,
    ttl_secs: i64,
) -> ApiResult<()> {
    sqlx::query("DELETE FROM commerce_flash_sale_reservations WHERE expires_at <= ?")
        .bind(now)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "DELETE FROM commerce_flash_sale_reservations
          WHERE checkout_token = ? OR cart_token_hash = ?",
    )
    .bind(checkout_token)
    .bind(cart_token_hash)
    .execute(&mut *conn)
    .await?;

    let mut qty_by_item: BTreeMap<i64, i64> = BTreeMap::new();
    for r in rows {
        if let Some(fsi_id) = r.flash_sale_item_id {
            *qty_by_item.entry(fsi_id).or_default() += r.qty;
        }
    }
    if qty_by_item.is_empty() {
        return Ok(());
    }

    let now_iso = super::flash_sales::now_utc_iso_fixed();
    let cust_key = flash_sale_customer_key(customer_id, cart_token_hash);
    let hold_ttl = ttl_secs.clamp(FLASH_SALE_MIN_HOLD_TTL_SECS, FLASH_SALE_MAX_HOLD_TTL_SECS);
    let expires_at = now + hold_ttl;

    for (fsi_id, qty) in qty_by_item {
        let item_row = sqlx::query(
            "SELECT fsi.quota_total, fsi.quota_sold, fsi.per_customer_limit,
                    fs.status, fs.starts_at, fs.ends_at
               FROM commerce_flash_sale_items fsi
               JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
              WHERE fsi.id = ?",
        )
        .bind(fsi_id)
        .fetch_optional(&mut *conn)
        .await?;
        let Some(ir) = item_row else {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        };
        let status: String = ir.try_get("status")?;
        let starts_at: String = ir.try_get("starts_at")?;
        let ends_at: String = ir.try_get("ends_at")?;
        if status != "active" || starts_at > now_iso || ends_at <= now_iso {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        }
        let quota_total: i64 = ir.try_get("quota_total")?;
        let quota_sold: i64 = ir.try_get("quota_sold")?;
        let per_customer_limit: Option<i64> = ir.try_get("per_customer_limit")?;

        let held_by_others: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(qty), 0)
               FROM commerce_flash_sale_reservations
              WHERE flash_sale_item_id = ?
                AND expires_at > ?
                AND checkout_token != ?
                AND cart_token_hash != ?",
        )
        .bind(fsi_id)
        .bind(now)
        .bind(checkout_token)
        .bind(cart_token_hash)
        .fetch_one(&mut *conn)
        .await?;

        if quota_sold
            .saturating_add(held_by_others)
            .saturating_add(qty)
            > quota_total
        {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        }

        if let Some(limit) = per_customer_limit {
            let customer_used: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(qty - released_qty), 0)
                   FROM commerce_flash_sale_allocations
                  WHERE flash_sale_item_id = ?
                    AND released_qty < qty
                    AND (? IS NOT NULL AND customer_id = ?)",
            )
            .bind(fsi_id)
            .bind(customer_id)
            .bind(customer_id)
            .fetch_one(&mut *conn)
            .await?;

            let held_same_customer: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(qty), 0)
                   FROM commerce_flash_sale_reservations
                  WHERE flash_sale_item_id = ?
                    AND expires_at > ?
                    AND customer_key = ?",
            )
            .bind(fsi_id)
            .bind(now)
            .bind(&cust_key)
            .fetch_one(&mut *conn)
            .await?;

            if customer_used
                .saturating_add(held_same_customer)
                .saturating_add(qty)
                > limit
            {
                return Err(ApiError::unprocessable(
                    "flash_sale_customer_limit_exceeded: Bạn đã vượt giới hạn mua tối đa cho sản phẩm Flash Sale này.",
                ));
            }
        }

        sqlx::query(
            "INSERT INTO commerce_flash_sale_reservations (
                checkout_token, cart_token_hash, flash_sale_item_id, customer_key, qty, expires_at
             ) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(checkout_token)
        .bind(cart_token_hash)
        .bind(fsi_id)
        .bind(&cust_key)
        .bind(qty)
        .bind(expires_at)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn lock_flash_sale_quota_in_tx(
    conn: &mut SqliteConnection,
    cart_token_hash: &str,
    checkout_token: Option<&str>,
    customer_id: Option<i64>,
    customer_phone: &str,
    customer_email: Option<&str>,
    rows: &[CartSnapshotRow],
    now: i64,
) -> ApiResult<()> {
    let mut qty_by_item: BTreeMap<i64, i64> = BTreeMap::new();
    for r in rows {
        if let Some(fsi_id) = r.flash_sale_item_id {
            *qty_by_item.entry(fsi_id).or_default() += r.qty;
        }
    }
    if qty_by_item.is_empty() {
        return Ok(());
    }

    let phone_key = canonical_phone_key(customer_phone);
    let email_norm = customer_email
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let cust_key = flash_sale_customer_key(customer_id, cart_token_hash);
    let tok_excl = checkout_token.unwrap_or("");
    let now_iso = super::flash_sales::now_utc_iso_fixed();

    for (fsi_id, qty) in qty_by_item {
        let item_row = sqlx::query(
            "SELECT fsi.quota_total, fsi.quota_sold, fsi.per_customer_limit,
                    fs.status, fs.starts_at, fs.ends_at
               FROM commerce_flash_sale_items fsi
               JOIN commerce_flash_sales fs ON fs.id = fsi.flash_sale_id
              WHERE fsi.id = ?",
        )
        .bind(fsi_id)
        .fetch_optional(&mut *conn)
        .await?;
        let Some(ir) = item_row else {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        };
        let status: String = ir.try_get("status")?;
        let starts_at: String = ir.try_get("starts_at")?;
        let ends_at: String = ir.try_get("ends_at")?;
        if status != "active" || starts_at > now_iso || ends_at <= now_iso {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        }
        let quota_total: i64 = ir.try_get("quota_total")?;
        let quota_sold: i64 = ir.try_get("quota_sold")?;
        let per_customer_limit: Option<i64> = ir.try_get("per_customer_limit")?;

        let held_by_others: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(qty), 0)
               FROM commerce_flash_sale_reservations
              WHERE flash_sale_item_id = ?
                AND expires_at > ?
                AND (? = '' OR checkout_token != ?)
                AND cart_token_hash != ?",
        )
        .bind(fsi_id)
        .bind(now)
        .bind(tok_excl)
        .bind(tok_excl)
        .bind(cart_token_hash)
        .fetch_one(&mut *conn)
        .await?;

        if quota_sold
            .saturating_add(held_by_others)
            .saturating_add(qty)
            > quota_total
        {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        }

        if let Some(limit) = per_customer_limit {
            let customer_used: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(qty - released_qty), 0)
                   FROM commerce_flash_sale_allocations
                  WHERE flash_sale_item_id = ?
                    AND released_qty < qty
                    AND (
                        (? IS NOT NULL AND customer_id = ?)
                        OR (? != '' AND buyer_phone_key = ?)
                        OR (? != '' AND buyer_email IS NOT NULL AND buyer_email = ?)
                    )",
            )
            .bind(fsi_id)
            .bind(customer_id)
            .bind(customer_id)
            .bind(&phone_key)
            .bind(&phone_key)
            .bind(&email_norm)
            .bind(&email_norm)
            .fetch_one(&mut *conn)
            .await?;

            let held_same_customer: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(qty), 0)
                   FROM commerce_flash_sale_reservations
                  WHERE flash_sale_item_id = ?
                    AND expires_at > ?
                    AND customer_key = ?
                    AND (? = '' OR checkout_token != ?)
                    AND cart_token_hash != ?",
            )
            .bind(fsi_id)
            .bind(now)
            .bind(&cust_key)
            .bind(tok_excl)
            .bind(tok_excl)
            .bind(cart_token_hash)
            .fetch_one(&mut *conn)
            .await?;

            if customer_used
                .saturating_add(held_same_customer)
                .saturating_add(qty)
                > limit
            {
                return Err(ApiError::unprocessable(
                    "flash_sale_customer_limit_exceeded: Bạn đã vượt giới hạn mua tối đa cho sản phẩm Flash Sale này.",
                ));
            }
        }

        let upd = sqlx::query(
            "UPDATE commerce_flash_sale_items
                SET quota_sold = quota_sold + ?
              WHERE id = ?
                AND quota_sold + ? + ? <= quota_total",
        )
        .bind(qty)
        .bind(fsi_id)
        .bind(qty)
        .bind(held_by_others)
        .execute(&mut *conn)
        .await?;
        if upd.rows_affected() != 1 {
            return Err(ApiError::conflict(
                "flash_sale_quota_exhausted: Sản phẩm Flash Sale không đủ suất hoặc đang được giữ cho đơn khác.",
            ));
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn write_checkout_order_items_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
    order_number: &str,
    customer_id: Option<i64>,
    customer_phone: &str,
    customer_email: Option<&str>,
    rows: &[CartSnapshotRow],
    calc_lines: &[CalculatedLine],
    currency: &CurrencyConfig,
) -> ApiResult<(Vec<Value>, Vec<String>)> {
    let mut hook_items = Vec::with_capacity(rows.len());
    let mut item_text_lines = Vec::with_capacity(rows.len());
    let mut allocated_pairs = Vec::with_capacity(rows.len());
    for (row, cl) in rows.iter().zip(calc_lines.iter()) {
        let order_item_id = sqlx::query(
            "INSERT INTO commerce_order_items (
                order_id, entry_id, variant_id, product_title_snapshot, variant_title_snapshot,
                sku_snapshot, image_media_id_snapshot, qty, unit_price_minor,
                line_discount_minor, line_tax_minor, line_total_minor, requires_shipping_snapshot
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(order_id)
        .bind(row.entry_id)
        .bind(row.variant_id)
        .bind(&row.product_title)
        .bind(&row.variant_title)
        .bind(&row.sku)
        .bind(&row.image_media_id)
        .bind(row.qty)
        .bind(row.unit_price_minor)
        .bind(cl.line_discount_minor)
        .bind(cl.line_tax_minor)
        .bind(cl.line_total_minor)
        .bind(i64::from(row.requires_shipping))
        .execute(&mut *conn)
        .await?
        .last_insert_rowid();
        allocated_pairs.push((row, order_item_id));
        if row.track_inventory {
            sqlx::query(
                "INSERT INTO commerce_inventory_ledger (variant_id, order_id, delta_qty, reason, actor_label)
                 VALUES (?, ?, ?, 'checkout', ?)",
            )
            .bind(row.variant_id)
            .bind(order_id)
            .bind(-row.qty)
            .bind(order_number)
            .execute(&mut *conn)
            .await?;
        }
        hook_items.push(json!({
            "entry_id": row.entry_id,
            "variant_id": row.variant_id,
            "sku": row.sku,
            "product_title": row.product_title,
            "variant_title": row.variant_title,
            "qty": row.qty,
            "unit_price_minor": row.unit_price_minor,
            "line_total_minor": cl.line_total_minor,
        }));
        item_text_lines.push(format!(
            "- {} ({}) x{} = {}",
            row.product_title,
            row.variant_title,
            row.qty,
            format_money(cl.line_total_minor, currency)
        ));
    }
    commit_flash_sale_allocations_in_tx(
        conn,
        order_id,
        customer_id,
        customer_phone,
        customer_email,
        &allocated_pairs,
    )
    .await?;
    Ok((hook_items, item_text_lines))
}

pub(super) async fn commit_flash_sale_allocations_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
    customer_id: Option<i64>,
    customer_phone: &str,
    customer_email: Option<&str>,
    item_pairs: &[(&CartSnapshotRow, i64)],
) -> ApiResult<()> {
    let phone_key = canonical_phone_key(customer_phone);
    let email_norm = customer_email
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    for (row, order_item_id) in item_pairs {
        let Some(ref fs) = row.active_flash_sale else {
            continue;
        };
        sqlx::query(
            "INSERT INTO commerce_flash_sale_allocations (
                order_id, order_item_id, flash_sale_id, flash_sale_item_id, variant_id,
                customer_id, buyer_phone_key, buyer_email, qty, released_qty,
                unit_regular_price_minor, unit_sale_price_minor
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
        )
        .bind(order_id)
        .bind(order_item_id)
        .bind(fs.flash_sale_id)
        .bind(fs.flash_sale_item_id)
        .bind(row.variant_id)
        .bind(customer_id)
        .bind(&phone_key)
        .bind(&email_norm)
        .bind(row.qty)
        .bind(row.unit_regular_price_minor)
        .bind(row.unit_price_minor)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn release_order_flash_sale_allocations_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<()> {
    let allocs = sqlx::query(
        "SELECT id, flash_sale_item_id, (qty - released_qty) AS remaining
           FROM commerce_flash_sale_allocations
          WHERE order_id = ? AND released_qty < qty",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;

    for row in allocs {
        let alloc_id: i64 = row.try_get("id")?;
        let fsi_id: Option<i64> = row.try_get("flash_sale_item_id")?;
        let remaining: i64 = row.try_get("remaining")?;
        if remaining <= 0 {
            continue;
        }
        let upd = sqlx::query(
            "UPDATE commerce_flash_sale_allocations
                SET released_qty = qty
              WHERE id = ? AND released_qty < qty",
        )
        .bind(alloc_id)
        .execute(&mut *conn)
        .await?;
        if upd.rows_affected() == 1
            && let Some(item_id) = fsi_id
        {
            sqlx::query(
                "UPDATE commerce_flash_sale_items
                    SET quota_sold = MAX(0, quota_sold - ?)
                  WHERE id = ?",
            )
            .bind(remaining)
            .bind(item_id)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}
