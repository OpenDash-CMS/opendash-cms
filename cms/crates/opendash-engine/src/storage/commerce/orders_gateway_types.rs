use opendash_core::commerce::{FulfillmentStatus, PaymentStatus};
use serde::Serialize;
use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use crate::smtp::CommerceOrderEmailJob;

/// Sanitized commerce order snapshot exposed to plugins via `od.commerce.*`.
/// Sensitive fields (`internal_note`, `public_lookup_token_hash`, `email_token_hash`)
/// and personal contact details are intentionally omitted.
#[derive(Debug, Clone, Serialize)]
pub struct PluginOrderView {
    pub id: i64,
    pub order_number: String,
    pub customer_id: Option<i64>,
    pub payment_status: PaymentStatus,
    pub fulfillment_status: FulfillmentStatus,
    pub currency_code: String,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub shipping_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub payment_method: String,
    pub gateway_id: Option<String>,
    pub paid_at: Option<String>,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginOrderItemView {
    pub id: i64,
    pub entry_id: Option<i64>,
    pub variant_id: Option<i64>,
    pub product_title: String,
    pub variant_title: Option<String>,
    pub sku: Option<String>,
    pub qty: i64,
    pub unit_price_minor: i64,
    pub line_discount_minor: i64,
    pub line_tax_minor: i64,
    pub line_total_minor: i64,
    pub requires_shipping: bool,
    pub restocked_qty: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginOrderBundle {
    pub order: PluginOrderView,
    pub items: Vec<PluginOrderItemView>,
}

pub struct GatewayMarkPaidInput {
    pub id: Option<i64>,
    pub order_number: Option<String>,
    pub expected_amount_minor: i64,
    pub currency_code: Option<String>,
    pub gateway_id: String,
    pub transaction_ref: String,
    pub note: Option<String>,
}

pub struct GatewayMarkPaidOutcome {
    pub idempotent: bool,
    pub order: PluginOrderView,
    pub items: Vec<PluginOrderItemView>,
    pub mail_job: Option<CommerceOrderEmailJob>,
    pub hook_payload: Option<Value>,
}

pub struct GatewayFulfillmentInput {
    pub id: Option<i64>,
    pub order_number: Option<String>,
    pub status: String,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    pub restock: Option<bool>,
    pub note: Option<String>,
}

pub struct GatewayFulfillmentOutcome {
    pub order: PluginOrderView,
    pub items: Vec<PluginOrderItemView>,
    pub restocked: bool,
    pub mail_job: Option<CommerceOrderEmailJob>,
    pub hook_event: Option<&'static str>,
    pub hook_payload: Value,
}

pub(super) fn db_err(err: sqlx::Error) -> String {
    format!("db_error: {err}")
}

pub fn validate_order_lookup_args(
    id: Option<i64>,
    order_number: Option<&str>,
) -> Result<(Option<i64>, Option<String>), &'static str> {
    let clean_num = order_number
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(oid) = id
        && oid <= 0
    {
        return Err("invalid_input: Order id must be positive.");
    }
    if let Some(ref num) = clean_num
        && (num.chars().count() > 64 || num.chars().any(char::is_control))
    {
        return Err("invalid_input: Invalid orderNumber format.");
    }
    if id.is_none() && clean_num.is_none() {
        return Err("invalid_input: Provide id or orderNumber.");
    }
    Ok((id, clean_num))
}

pub(super) fn normalize_gateway_id(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
    {
        return Err("invalid_input: gatewayId must be 1..=64 chars of [a-z0-9_-].");
    }
    Ok(trimmed.to_owned())
}

pub(super) fn normalize_tx_ref(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 120
        || !trimmed.bytes().all(|b| (0x20..=0x7e).contains(&b))
    {
        return Err("invalid_input: transactionRef must be 1..=120 printable ASCII characters.");
    }
    Ok(trimmed.to_owned())
}

pub(super) fn normalize_optional_note(raw: Option<&str>) -> Result<Option<String>, &'static str> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().count() > 500 || trimmed.chars().any(|c| c.is_control() && c != '\n') {
        return Err("invalid_input: Note must not exceed 500 characters or contain control chars.");
    }
    Ok(Some(trimmed.to_owned()))
}

pub(super) async fn ensure_commerce_enabled_in_conn(
    conn: &mut SqliteConnection,
) -> Result<(), String> {
    let enabled = crate::storage::settings::is_commerce_enabled_in_conn(conn)
        .await
        .map_err(|e| format!("db_error: {}", e.1))?;
    if !enabled {
        return Err("commerce_disabled: Commerce module is not enabled.".to_owned());
    }
    Ok(())
}

pub(super) async fn resolve_target_order_id(
    conn: &mut SqliteConnection,
    order_id: Option<i64>,
    order_number: Option<&str>,
) -> Result<i64, String> {
    if let Some(id) = order_id {
        let row = sqlx::query("SELECT order_number FROM commerce_orders WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(db_err)?;
        let Some(row) = row else {
            return Err("not_found: Order not found.".to_owned());
        };
        if let Some(num) = order_number {
            let existing_num: String = row.try_get("order_number").map_err(db_err)?;
            if !existing_num.eq_ignore_ascii_case(num) {
                return Err("not_found: Order not found.".to_owned());
            }
        }
        return Ok(id);
    }
    let Some(num) = order_number else {
        return Err("invalid_input: Provide id or orderNumber.".to_owned());
    };
    let id_opt: Option<i64> =
        sqlx::query_scalar("SELECT id FROM commerce_orders WHERE lower(order_number) = lower(?)")
            .bind(num)
            .fetch_optional(&mut *conn)
            .await
            .map_err(db_err)?;
    id_opt.ok_or_else(|| "not_found: Order not found.".to_owned())
}

pub(super) async fn load_plugin_order_bundle_in_conn(
    conn: &mut SqliteConnection,
    order_id: i64,
) -> Result<(PluginOrderView, Vec<PluginOrderItemView>), String> {
    let row = sqlx::query(
        "SELECT id, order_number, customer_id, payment_status, fulfillment_status,
                currency_code, subtotal_minor, discount_minor, shipping_minor, tax_minor,
                total_minor, payment_method, tracking_number, tracking_url, created_at, updated_at
           FROM commerce_orders
          WHERE id = ?",
    )
    .bind(order_id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db_err)?
    .ok_or_else(|| "not_found: Order not found.".to_owned())?;

    let pay_row = sqlx::query(
        "SELECT gateway_id, created_at
           FROM commerce_payments
          WHERE order_id = ? AND status = 'succeeded'
          ORDER BY id DESC LIMIT 1",
    )
    .bind(order_id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db_err)?;

    let (gateway_id, paid_at) = match pay_row {
        Some(pr) => (
            Some(pr.try_get::<String, _>("gateway_id").map_err(db_err)?),
            Some(pr.try_get::<String, _>("created_at").map_err(db_err)?),
        ),
        None => (None, None),
    };

    let pay_raw: String = row.try_get("payment_status").map_err(db_err)?;
    let ful_raw: String = row.try_get("fulfillment_status").map_err(db_err)?;
    let view = PluginOrderView {
        id: row.try_get("id").map_err(db_err)?,
        order_number: row.try_get("order_number").map_err(db_err)?,
        customer_id: row.try_get("customer_id").map_err(db_err)?,
        payment_status: PaymentStatus::from_db(&pay_raw).map_err(str::to_owned)?,
        fulfillment_status: FulfillmentStatus::from_db(&ful_raw).map_err(str::to_owned)?,
        currency_code: row.try_get("currency_code").map_err(db_err)?,
        subtotal_minor: row.try_get("subtotal_minor").map_err(db_err)?,
        discount_minor: row.try_get("discount_minor").map_err(db_err)?,
        shipping_minor: row.try_get("shipping_minor").map_err(db_err)?,
        tax_minor: row.try_get("tax_minor").map_err(db_err)?,
        total_minor: row.try_get("total_minor").map_err(db_err)?,
        payment_method: row.try_get("payment_method").map_err(db_err)?,
        gateway_id,
        paid_at,
        tracking_number: row.try_get("tracking_number").map_err(db_err)?,
        tracking_url: row.try_get("tracking_url").map_err(db_err)?,
        created_at: row.try_get("created_at").map_err(db_err)?,
        updated_at: row.try_get("updated_at").map_err(db_err)?,
    };

    let item_rows = sqlx::query(
        "SELECT id, entry_id, variant_id, product_title_snapshot, variant_title_snapshot,
                sku_snapshot, qty, unit_price_minor, line_discount_minor, line_tax_minor,
                line_total_minor, requires_shipping_snapshot, restocked_qty
           FROM commerce_order_items
          WHERE order_id = ?
          ORDER BY id ASC",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db_err)?;

    let mut items = Vec::with_capacity(item_rows.len());
    for r in item_rows {
        items.push(PluginOrderItemView {
            id: r.try_get("id").map_err(db_err)?,
            entry_id: r.try_get("entry_id").map_err(db_err)?,
            variant_id: r.try_get("variant_id").map_err(db_err)?,
            product_title: r.try_get("product_title_snapshot").map_err(db_err)?,
            variant_title: r.try_get("variant_title_snapshot").map_err(db_err)?,
            sku: r.try_get("sku_snapshot").map_err(db_err)?,
            qty: r.try_get("qty").map_err(db_err)?,
            unit_price_minor: r.try_get("unit_price_minor").map_err(db_err)?,
            line_discount_minor: r.try_get("line_discount_minor").map_err(db_err)?,
            line_tax_minor: r.try_get("line_tax_minor").map_err(db_err)?,
            line_total_minor: r.try_get("line_total_minor").map_err(db_err)?,
            requires_shipping: r
                .try_get::<i64, _>("requires_shipping_snapshot")
                .map_err(db_err)?
                != 0,
            restocked_qty: r.try_get("restocked_qty").map_err(db_err)?,
        });
    }
    Ok((view, items))
}
