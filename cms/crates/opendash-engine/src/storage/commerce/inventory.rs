use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};

use crate::{
    auth::{SessionContext, current_time_secs},
    error::{ApiError, ApiResult},
};

use super::recompute_product_meta_stock_in_conn;

#[derive(Debug, Clone, Deserialize)]
pub struct InventoryLedgerQuery {
    pub q: Option<String>,
    pub variant_id: Option<i64>,
    pub reason: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InventoryVariantStockDto {
    pub variant_id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub variant_title: String,
    pub sku: Option<String>,
    pub track_inventory: bool,
    pub stock_qty: i64,
    pub reserved_qty: i64,
    pub available_qty: i64,
    pub price_minor: i64,
    pub version: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct InventoryLedgerEntryDto {
    pub id: i64,
    pub variant_id: i64,
    pub order_id: Option<i64>,
    pub delta_qty: i64,
    pub reason: String,
    pub actor_label: String,
    pub created_at: String,
    pub sku: Option<String>,
    pub variant_title: String,
    pub product_title: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InventoryLedgerResponse {
    pub variants: Vec<InventoryVariantStockDto>,
    pub ledger: Vec<InventoryLedgerEntryDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustInventoryInput {
    pub variant_id: i64,
    pub delta_qty: Option<i64>,
    pub set_stock_qty: Option<i64>,
    pub note: Option<String>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdjustInventoryResponse {
    pub variant_id: i64,
    pub entry_id: i64,
    pub previous_stock: i64,
    pub stock_qty: i64,
    pub delta_qty: i64,
    pub version: i64,
    #[serde(skip_serializing)]
    pub low_stock_hook: Option<serde_json::Value>,
}

pub(crate) async fn record_variant_stock_delta_in_tx(
    conn: &mut SqliteConnection,
    variant_id: i64,
    delta_qty: i64,
    reason: &str,
    actor_label: Option<&str>,
) -> ApiResult<()> {
    if delta_qty == 0 {
        return Ok(());
    }
    let actor = actor_label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("system");
    sqlx::query(
        "INSERT INTO commerce_inventory_ledger (variant_id, order_id, delta_qty, reason, actor_label)
         VALUES (?, NULL, ?, ?, ?)",
    )
    .bind(variant_id)
    .bind(delta_qty)
    .bind(reason)
    .bind(actor)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn list_inventory_ledger(
    db: &SqlitePool,
    filters: &InventoryLedgerQuery,
) -> ApiResult<InventoryLedgerResponse> {
    let now = current_time_secs();
    let limit = filters.limit.unwrap_or(50).clamp(1, 200);
    let q_pat = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|q| {
            let esc = q
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{esc}%")
        });

    let mut var_qb = QueryBuilder::<Sqlite>::new(
        "SELECT v.id AS variant_id, v.entry_id, v.title AS variant_title, v.sku, v.track_inventory,
                v.stock_qty, v.price_minor, v.version, e.title AS product_title, e.slug AS product_slug,
                COALESCE((
                    SELECT SUM(r.qty) FROM commerce_inventory_reservations r
                     WHERE r.variant_id = v.id AND r.order_id IS NULL AND r.expires_at > ",
    );
    var_qb.push_bind(now).push(
        "), 0) AS reserved_qty
           FROM commerce_variants v
           JOIN content_entries e ON e.id = v.entry_id
          WHERE e.content_type_key = 'product' AND e.trashed_at IS NULL",
    );
    if let Some(vid) = filters.variant_id {
        var_qb.push(" AND v.id = ").push_bind(vid);
    }
    if let Some(ref pat) = q_pat {
        var_qb
            .push(" AND (e.title LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR COALESCE(v.sku, '') LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR v.title LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\')");
    }
    var_qb
        .push(" ORDER BY v.track_inventory DESC, v.stock_qty ASC, v.id DESC LIMIT ")
        .push_bind(limit);
    let var_rows = var_qb.build().fetch_all(db).await?;
    let mut variants = Vec::with_capacity(var_rows.len());
    for r in var_rows {
        let stock_qty: i64 = r.try_get("stock_qty")?;
        let reserved_qty: i64 = r.try_get("reserved_qty")?;
        variants.push(InventoryVariantStockDto {
            variant_id: r.try_get("variant_id")?,
            entry_id: r.try_get("entry_id")?,
            product_title: r.try_get("product_title")?,
            product_slug: r.try_get("product_slug")?,
            variant_title: r.try_get("variant_title")?,
            sku: r.try_get("sku")?,
            track_inventory: r.try_get::<i64, _>("track_inventory")? != 0,
            stock_qty,
            reserved_qty,
            available_qty: stock_qty.saturating_sub(reserved_qty).max(0),
            price_minor: r.try_get("price_minor")?,
            version: r.try_get("version")?,
        });
    }

    let mut led_qb = QueryBuilder::<Sqlite>::new(
        "SELECT l.id, l.variant_id, l.order_id, l.delta_qty, l.reason, l.actor_label, l.created_at,
                v.sku, v.title AS variant_title, e.title AS product_title
           FROM commerce_inventory_ledger l
           JOIN commerce_variants v ON v.id = l.variant_id
           JOIN content_entries e ON e.id = v.entry_id
          WHERE 1=1",
    );
    if let Some(vid) = filters.variant_id {
        led_qb.push(" AND l.variant_id = ").push_bind(vid);
    }
    if let Some(ref reason) = filters.reason
        && !reason.trim().is_empty()
    {
        led_qb
            .push(" AND l.reason = ")
            .push_bind(reason.trim().to_owned());
    }
    if let Some(ref pat) = q_pat {
        led_qb
            .push(" AND (e.title LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR COALESCE(v.sku, '') LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\' OR l.actor_label LIKE ")
            .push_bind(pat.clone())
            .push(" ESCAPE '\\')");
    }
    led_qb.push(" ORDER BY l.id DESC LIMIT ").push_bind(limit);
    let led_rows = led_qb.build().fetch_all(db).await?;
    let mut ledger = Vec::with_capacity(led_rows.len());
    for r in led_rows {
        ledger.push(InventoryLedgerEntryDto {
            id: r.try_get("id")?,
            variant_id: r.try_get("variant_id")?,
            order_id: r.try_get("order_id")?,
            delta_qty: r.try_get("delta_qty")?,
            reason: r.try_get("reason")?,
            actor_label: r.try_get("actor_label")?,
            created_at: r.try_get("created_at")?,
            sku: r.try_get("sku")?,
            variant_title: r.try_get("variant_title")?,
            product_title: r.try_get("product_title")?,
        });
    }
    Ok(InventoryLedgerResponse { variants, ledger })
}

pub async fn adjust_variant_stock(
    db: &SqlitePool,
    actor: &SessionContext,
    expected_version: i64,
    input: AdjustInventoryInput,
) -> ApiResult<AdjustInventoryResponse> {
    if input.delta_qty.is_some() && input.set_stock_qty.is_some()
        || (input.delta_qty.is_none() && input.set_stock_qty.is_none())
    {
        return Err(ApiError::unprocessable(
            "Cần truyền đúng một trong hai trường delta_qty hoặc set_stock_qty.",
        ));
    }
    let _note = input.note.as_deref().map(str::trim);

    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let row = sqlx::query(
        "SELECT entry_id, track_inventory, stock_qty, version FROM commerce_variants WHERE id = ?",
    )
    .bind(input.variant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy biến thể sản phẩm."))?;

    let entry_id: i64 = row.try_get("entry_id")?;
    let track_inventory: i64 = row.try_get("track_inventory")?;
    let prev_stock: i64 = row.try_get("stock_qty")?;
    let curr_ver: i64 = row.try_get("version")?;
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản tồn kho biến thể đã thay đổi. Vui lòng tải lại.",
        ));
    }
    if track_inventory == 0 {
        return Err(ApiError::unprocessable(
            "variant_inventory_untracked: Biến thể này không bật theo dõi tồn kho.",
        ));
    }
    let next_stock = match (input.delta_qty, input.set_stock_qty) {
        (Some(delta), None) => prev_stock.saturating_add(delta),
        (None, Some(set_qty)) => set_qty,
        _ => unreachable!(),
    };
    if next_stock < 0 {
        return Err(ApiError::conflict(
            "insufficient_stock: Tồn kho sau điều chỉnh không thể âm.",
        ));
    }
    let actual_delta = next_stock - prev_stock;
    let new_ver = sqlx::query_scalar::<_, i64>(
        "UPDATE commerce_variants SET stock_qty = ?, version = version + 1 WHERE id = ? RETURNING version",
    )
    .bind(next_stock)
    .bind(input.variant_id)
    .fetch_one(&mut *tx)
    .await?;

    record_variant_stock_delta_in_tx(
        &mut tx,
        input.variant_id,
        actual_delta,
        "admin_adjustment",
        Some(&actor.user.username),
    )
    .await?;

    let affected = HashSet::from([entry_id]);
    recompute_product_meta_stock_in_conn(&mut tx, &affected).await?;
    let low_stock_hook = super::wave3_hooks::load_variant_low_stock_payload_in_conn(
        &mut tx,
        input.variant_id,
        prev_stock,
        next_stock,
        "admin_adjustment",
        None,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(AdjustInventoryResponse {
        variant_id: input.variant_id,
        entry_id,
        previous_stock: prev_stock,
        stock_qty: next_stock,
        delta_qty: actual_delta,
        version: new_ver,
        low_stock_hook,
    })
}
