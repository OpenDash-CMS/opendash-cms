use std::collections::{BTreeMap, HashSet};

use opendash_core::commerce::{ShippingAddressInput, normalize_phone, validate_tracking_url};
use serde::Deserialize;
use serde_json::json;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    smtp::{CommerceOrderEmailJob, ResendOrderEmailKind, build_commerce_resend_email},
};

use super::{
    OrderDetail, RestockItemInput, load_order_detail_in_conn, recompute_product_meta_stock_in_conn,
    rotate_active_grants_tokens_in_tx,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderShippingUpdateInput {
    pub customer_name: String,
    pub customer_phone: String,
    #[serde(default)]
    pub customer_email: Option<String>,
    pub shipping_address: ShippingAddressInput,
    #[serde(default)]
    pub tracking_number: Option<String>,
    #[serde(default)]
    pub tracking_url: Option<String>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResendOrderEmailInput {
    pub kind: ResendOrderEmailKind,
}

pub async fn update_order_shipping(
    db: &SqlitePool,
    actor: &SessionContext,
    order_id: i64,
    expected_version: i64,
    mut input: OrderShippingUpdateInput,
) -> ApiResult<OrderDetail> {
    let customer_name = input.customer_name.trim().to_owned();
    if customer_name.is_empty() || customer_name.chars().count() > 120 {
        return Err(ApiError::unprocessable(
            "Tên khách hàng phải từ 1..=120 ký tự.",
        ));
    }
    let customer_phone = normalize_phone(&input.customer_phone).map_err(ApiError::unprocessable)?;
    let customer_email = match input
        .customer_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(em) => Some(
            crate::storage::customers::normalize_and_validate_email(em)
                .map_err(ApiError::unprocessable)?,
        ),
        None => None,
    };
    input
        .shipping_address
        .normalize_optional_for_checkout(&customer_name, &customer_phone)
        .map_err(ApiError::unprocessable)?;
    let tracking_number = input
        .tracking_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if tracking_number.as_ref().is_some_and(|s| s.len() > 120) {
        return Err(ApiError::unprocessable("Mã vận đơn tối đa 120 ký tự."));
    }
    let tracking_url = match input
        .tracking_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(u) => Some(validate_tracking_url(u).map_err(ApiError::unprocessable)?),
        None => None,
    };
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let row: Option<(String, i64)> =
        sqlx::query_as("SELECT fulfillment_status, version FROM commerce_orders WHERE id = ?")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((ful_status, curr_ver)) = row else {
        return Err(ApiError::not_found("Không tìm thấy đơn hàng."));
    };
    if curr_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản đơn hàng đã thay đổi. Vui lòng tải lại.",
        ));
    }
    if ful_status == "cancelled" {
        return Err(ApiError::conflict(
            "invalid_order_transition: Không thể sửa thông tin giao hàng của đơn đã hủy.",
        ));
    }
    let requires_shipping: i64 = sqlx::query_scalar(
        "SELECT CASE WHEN EXISTS(SELECT 1 FROM commerce_order_items WHERE order_id = ? AND requires_shipping_snapshot = 1) THEN 1 ELSE 0 END",
    )
    .bind(order_id)
    .fetch_one(&mut *tx)
    .await?;
    if requires_shipping != 0 {
        input
            .shipping_address
            .require_physical_fields()
            .map_err(ApiError::unprocessable)?;
    }
    let ship_json = serde_json::to_string(&input.shipping_address)?;
    sqlx::query(
        "UPDATE commerce_orders
            SET customer_name = ?, customer_phone = ?, customer_email = ?,
                shipping_address_json = ?, tracking_number = ?, tracking_url = ?,
                version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(&customer_name)
    .bind(&customer_phone)
    .bind(&customer_email)
    .bind(&ship_json)
    .bind(&tracking_number)
    .bind(&tracking_url)
    .bind(order_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'admin', ?, 'shipping_updated', 'Đã cập nhật thông tin giao nhận và vận đơn.', ?)",
    )
    .bind(order_id)
    .bind(&actor.user.username)
    .bind(json!({ "tracking_number": tracking_number }).to_string())
    .execute(&mut *tx)
    .await?;

    let detail = load_order_detail_in_conn(&mut tx, order_id).await?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn queue_resend_order_email(
    db: &SqlitePool,
    actor: &SessionContext,
    order_id: i64,
    kind: ResendOrderEmailKind,
    public_origin: &str,
) -> ApiResult<(OrderDetail, CommerceOrderEmailJob)> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let detail = load_order_detail_in_conn(&mut tx, order_id).await?;
    let Some(ref to_email) = detail.order.customer_email else {
        return Err(ApiError::unprocessable(
            "missing_customer_email: Đơn hàng chưa có địa chỉ email khách hàng.",
        ));
    };
    let digital_links = if kind == ResendOrderEmailKind::DigitalDelivery {
        let rotated = rotate_active_grants_tokens_in_tx(&mut tx, order_id).await?;
        if rotated.is_empty() {
            return Err(ApiError::unprocessable(
                "no_active_digital_grants: Đơn hàng không có quyền tải tệp số đang hoạt động.",
            ));
        }
        rotated
    } else {
        Vec::new()
    };
    let job = build_commerce_resend_email(&detail, to_email, kind, &digital_links, public_origin);
    sqlx::query(
        "INSERT INTO commerce_order_events (order_id, actor_kind, actor_label, event_type, message, meta_json)
         VALUES (?, 'admin', ?, 'order_email_queued', ?, NULL)",
    )
    .bind(order_id)
    .bind(&actor.user.username)
    .bind(format!("Đã đưa email ({}) vào hàng đợi gửi tới {to_email}.", match kind {
        ResendOrderEmailKind::Confirmation => "confirmation",
        ResendOrderEmailKind::Shipped => "shipped",
        ResendOrderEmailKind::DigitalDelivery => "digital_delivery",
    }))
    .execute(&mut *tx)
    .await?;
    let refreshed = load_order_detail_in_conn(&mut tx, order_id).await?;
    tx.commit().await?;
    Ok((refreshed, job))
}

pub(super) async fn restock_order_items_in_tx(
    conn: &mut SqliteConnection,
    order_id: i64,
    reason: &str,
    actor_label: &str,
    explicit_items: Option<&[RestockItemInput]>,
) -> ApiResult<bool> {
    let mut affected_entries = HashSet::new();
    let mut restocked_by_entry: BTreeMap<i64, i64> = BTreeMap::new();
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
                ApiError::unprocessable(
                    "restock_item_not_found: Dòng sản phẩm không thuộc đơn hàng.",
                )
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

            let entry_id_opt: Option<i64> = row.try_get("entry_id")?;
            if let Some(eid) = entry_id_opt {
                *restocked_by_entry.entry(eid).or_insert(0) += item.qty;
            }
            if let Some(vid) = row.try_get::<Option<i64>, _>("variant_id")?
                && row.try_get::<i64, _>("track_inventory")? != 0
            {
                if let Some(eid) = entry_id_opt {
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
                *restocked_by_entry.entry(eid).or_insert(0) += remaining;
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
        recompute_product_meta_stock_in_conn(conn, &affected_entries).await?;
    }
    if !restocked_by_entry.is_empty() {
        super::adjust_sales_count_for_restock_in_tx(conn, order_id, &restocked_by_entry).await?;
    }
    Ok(restocked)
}
