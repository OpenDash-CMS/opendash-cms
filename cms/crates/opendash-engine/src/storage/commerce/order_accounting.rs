use std::collections::BTreeMap;

use sqlx::{Row, SqliteConnection};

use crate::error::ApiResult;

/// Synchronizes `commerce_orders.sales_counted` and net product `sales_count` deltas inside an active transaction.
pub(crate) async fn sync_order_sales_count_in_tx(
    tx: &mut SqliteConnection,
    order_id: i64,
) -> ApiResult<()> {
    let Some(row) = sqlx::query(
        "SELECT payment_status, fulfillment_status, sales_counted
           FROM commerce_orders
          WHERE id = ?",
    )
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(());
    };

    let payment_status: String = row.try_get("payment_status")?;
    let fulfillment_status: String = row.try_get("fulfillment_status")?;
    let sales_counted: i64 = row.try_get("sales_counted")?;
    let should_count = matches!(payment_status.as_str(), "paid" | "partially_refunded")
        && !matches!(fulfillment_status.as_str(), "cancelled" | "returned");
    let target = i64::from(should_count);
    if target == sales_counted {
        return Ok(());
    }

    let upd = sqlx::query(
        "UPDATE commerce_orders
            SET sales_counted = ?
          WHERE id = ? AND sales_counted = ?",
    )
    .bind(target)
    .bind(order_id)
    .bind(sales_counted)
    .execute(&mut *tx)
    .await?;
    if upd.rows_affected() != 1 {
        return Ok(());
    }

    let rows = sqlx::query(
        "SELECT entry_id, SUM(MAX(0, qty - restocked_qty)) AS net_qty
           FROM commerce_order_items
          WHERE order_id = ? AND entry_id IS NOT NULL
          GROUP BY entry_id",
    )
    .bind(order_id)
    .fetch_all(&mut *tx)
    .await?;

    for r in rows {
        let entry_id: i64 = r.try_get("entry_id")?;
        let net_qty: i64 = r.try_get("net_qty")?;
        if net_qty <= 0 {
            continue;
        }
        if target == 1 {
            sqlx::query(
                "UPDATE commerce_product_meta
                    SET sales_count = sales_count + ?,
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                  WHERE entry_id = ?",
            )
            .bind(net_qty)
            .bind(entry_id)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                "UPDATE commerce_product_meta
                    SET sales_count = MAX(0, sales_count - ?),
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                  WHERE entry_id = ?",
            )
            .bind(net_qty)
            .bind(entry_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    Ok(())
}

/// Decrements `commerce_product_meta.sales_count` in lockstep when an already-counted order restocks items.
pub(crate) async fn adjust_sales_count_for_restock_in_tx(
    tx: &mut SqliteConnection,
    order_id: i64,
    restocked_by_entry: &BTreeMap<i64, i64>,
) -> ApiResult<()> {
    if restocked_by_entry.is_empty() {
        return Ok(());
    }
    let counted: Option<i64> =
        sqlx::query_scalar("SELECT sales_counted FROM commerce_orders WHERE id = ?")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await?;
    if counted != Some(1) {
        return Ok(());
    }
    for (&entry_id, &delta) in restocked_by_entry {
        if delta <= 0 {
            continue;
        }
        sqlx::query(
            "UPDATE commerce_product_meta
                SET sales_count = MAX(0, sales_count - ?),
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE entry_id = ?",
        )
        .bind(delta)
        .bind(entry_id)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}
