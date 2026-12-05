use std::collections::{BTreeMap, HashSet};

use sqlx::{Row, SqliteConnection};

use crate::error::{ApiError, ApiResult};

use super::{RestockItemInput, recompute_product_meta_stock_in_conn};

pub(super) async fn restock_order_items_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
    reason: &str,
    actor_label: &str,
    explicit_items: Option<&[RestockItemInput]>,
) -> ApiResult<bool> {
    let mut affected_entries = HashSet::new();
    let mut restocked = false;

    if let Some(req_items) = explicit_items {
        if req_items.is_empty() {
            return Ok(false);
        }
        let mut seen_ids = HashSet::new();
        for item in req_items {
            if item.qty <= 0 || !seen_ids.insert(item.order_item_id) {
                return Err(ApiError::unprocessable(
                    "restock_invalid_item: Số lượng hoàn kho phải dương và không lặp order_item_id.",
                ));
            }
            let row = sqlx::query(
                "SELECT oi.entry_id, oi.variant_id, oi.qty, oi.restocked_qty,
                        COALESCE(v.track_inventory, 0) AS track_inventory
                   FROM commerce_order_items oi
                   LEFT JOIN commerce_variants v ON v.id = oi.variant_id
                  WHERE oi.id = ? AND oi.order_id = ?",
            )
            .bind(item.order_item_id)
            .bind(order_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(|| {
                ApiError::unprocessable("restock_item_not_found: Dòng sản phẩm không thuộc đơn hàng.")
            })?;

            let line_qty: i64 = row.try_get("qty")?;
            let already_restocked: i64 = row.try_get("restocked_qty")?;
            let remaining = line_qty.saturating_sub(already_restocked);
            if item.qty > remaining {
                return Err(ApiError::unprocessable(
                    "restock_exceeds_order_qty: Số lượng hoàn kho vượt quá số lượng còn lại của dòng đơn.",
                ));
            }
            sqlx::query(
                "UPDATE commerce_order_items SET restocked_qty = restocked_qty + ? WHERE id = ?",
            )
            .bind(item.qty)
            .bind(item.order_item_id)
            .execute(&mut *conn)
            .await?;

            if let Some(vid) = row.try_get::<Option<i64>, _>("variant_id")?
                && row.try_get::<i64, _>("track_inventory")? != 0
            {
                if let Some(eid) = row.try_get::<Option<i64>, _>("entry_id")? {
                    affected_entries.insert(eid);
                }
                sqlx::query(
                    "UPDATE commerce_variants SET stock_qty = stock_qty + ?, version = version + 1 WHERE id = ?",
                )
                .bind(item.qty)
                .bind(vid)
                .execute(&mut *conn)
                .await?;
                sqlx::query(
                    "INSERT INTO commerce_inventory_ledger (variant_id, order_id, delta_qty, reason, actor_label)
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(vid)
                .bind(order_id)
                .bind(item.qty)
                .bind(reason)
                .bind(actor_label)
                .execute(&mut *conn)
                .await?;
                restocked = true;
            }
        }
    } else {
        let rows = sqlx::query(
            "SELECT oi.id, oi.entry_id, oi.variant_id, oi.qty, oi.restocked_qty, v.track_inventory
               FROM commerce_order_items oi
               JOIN commerce_variants v ON v.id = oi.variant_id
              WHERE oi.order_id = ? AND oi.variant_id IS NOT NULL",
        )
        .bind(order_id)
        .fetch_all(&mut *conn)
        .await?;
        for r in rows {
            if r.try_get::<i64, _>("track_inventory")? == 0 {
                continue;
            }
            let item_id: i64 = r.try_get("id")?;
            let line_qty: i64 = r.try_get("qty")?;
            let already_restocked: i64 = r.try_get("restocked_qty")?;
            let remaining = line_qty.saturating_sub(already_restocked);
            if remaining <= 0 {
                continue;
            }
            let vid: i64 = r.try_get("variant_id")?;
            if let Some(eid) = r.try_get::<Option<i64>, _>("entry_id")? {
                affected_entries.insert(eid);
            }
            sqlx::query(
                "UPDATE commerce_order_items SET restocked_qty = restocked_qty + ? WHERE id = ?",
            )
            .bind(remaining)
            .bind(item_id)
            .execute(&mut *conn)
            .await?;
            sqlx::query(
                "UPDATE commerce_variants SET stock_qty = stock_qty + ?, version = version + 1 WHERE id = ?",
            )
            .bind(remaining)
            .bind(vid)
            .execute(&mut *conn)
            .await?;
            sqlx::query(
                "INSERT INTO commerce_inventory_ledger (variant_id, order_id, delta_qty, reason, actor_label)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(vid)
            .bind(order_id)
            .bind(remaining)
            .bind(reason)
            .bind(actor_label)
            .execute(&mut *conn)
            .await?;
            restocked = true;
        }
    }

    if !affected_entries.is_empty() {
        recompute_product_meta_stock_in_conn(conn, &affected_entries, &BTreeMap::new()).await?;
    }
    Ok(restocked)
}
