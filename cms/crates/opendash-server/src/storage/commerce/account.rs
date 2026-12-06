use opendash_core::commerce::{
    CurrencyConfig, FulfillmentStatus, PaymentStatus, SavedCustomerAddress,
    SavedCustomerAddressInput, normalize_saved_customer_addresses,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::{
    auth::current_time_secs,
    error::{ApiError, ApiResult},
};

use super::{
    BankTransferInfo, OrderItemDto, PublicDownloadGrantView, bank_transfer_info,
    load_order_download_grants_in_conn, load_order_items_in_conn, map_order_row,
    to_public_download_grant_views, try_render_order_vietqr_svg,
};

#[derive(Debug, Clone, Serialize)]
pub struct CustomerOrderSummaryDto {
    pub id: i64,
    pub order_number: String,
    pub locale: String,
    pub total_minor: i64,
    pub refunded_minor: i64,
    pub currency_code: String,
    pub currency: CurrencyConfig,
    pub payment_method: String,
    pub payment_status: PaymentStatus,
    pub fulfillment_status: FulfillmentStatus,
    pub item_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomerSafeOrderEventDto {
    pub id: i64,
    pub actor_kind: String,
    pub event_type: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomerOrderDetailDto {
    pub id: i64,
    pub order_number: String,
    pub locale: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: Option<String>,
    pub shipping_address: Value,
    pub currency: CurrencyConfig,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub shipping_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub refunded_minor: i64,
    pub coupon_code: Option<String>,
    pub shipping_method_label: String,
    pub payment_method: String,
    pub payment_status: PaymentStatus,
    pub fulfillment_status: FulfillmentStatus,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    pub customer_note: Option<String>,
    pub created_at: String,
    pub items: Vec<OrderItemDto>,
    pub events: Vec<CustomerSafeOrderEventDto>,
    pub digital_grants: Vec<PublicDownloadGrantView>,
    pub vietqr_svg: Option<String>,
    pub bank_transfer: Option<BankTransferInfo>,
}

pub(crate) fn parse_addresses_from_meta_raw(meta_raw: &str) -> Vec<SavedCustomerAddress> {
    let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(meta_raw) else {
        return Vec::new();
    };
    let Some(Value::Array(items)) = obj.get("commerce_addresses") else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|v| serde_json::from_value::<SavedCustomerAddress>(v.clone()).ok())
        .take(opendash_core::commerce::MAX_SAVED_CUSTOMER_ADDRESSES)
        .collect()
}

pub async fn load_saved_customer_addresses_in_conn(
    conn: &mut SqliteConnection,
    customer_id: i64,
) -> ApiResult<Vec<SavedCustomerAddress>> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT meta_json FROM customers WHERE id = ? LIMIT 1")
            .bind(customer_id)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(raw
        .as_deref()
        .map(parse_addresses_from_meta_raw)
        .unwrap_or_default())
}

pub async fn load_saved_customer_addresses(
    db: &SqlitePool,
    customer_id: i64,
) -> ApiResult<Vec<SavedCustomerAddress>> {
    let mut conn = db.acquire().await?;
    load_saved_customer_addresses_in_conn(&mut conn, customer_id).await
}

pub async fn save_customer_addresses(
    db: &SqlitePool,
    customer_id: i64,
    inputs: Vec<SavedCustomerAddressInput>,
) -> ApiResult<Vec<SavedCustomerAddress>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT display_name, meta_json FROM customers WHERE id = ? LIMIT 1")
            .bind(customer_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((display_name, meta_raw)) = row else {
        return Err(ApiError::not_found("Customer not found."));
    };
    let normalized = normalize_saved_customer_addresses(inputs, &display_name, "")
        .map_err(ApiError::unprocessable)?;
    let mut obj: Map<String, Value> = match serde_json::from_str::<Value>(&meta_raw) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    obj.insert(
        "commerce_addresses".to_owned(),
        serde_json::to_value(&normalized)?,
    );
    let next_meta = Value::Object(obj);
    let encoded = crate::storage::customers::validate_and_serialize_meta(&next_meta)
        .map_err(ApiError::unprocessable)?;
    sqlx::query(
        "UPDATE customers SET meta_json = ?, version = version + 1, updated_at = datetime('now') WHERE id = ?",
    )
    .bind(&encoded)
    .bind(customer_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(normalized)
}

pub async fn list_customer_orders(
    db: &SqlitePool,
    customer_id: i64,
) -> ApiResult<Vec<CustomerOrderSummaryDto>> {
    let mut conn = db.acquire().await?;
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
    let rows = sqlx::query(
        "SELECT o.id, o.order_number, o.locale, o.total_minor, o.currency_code,
                o.payment_method, o.payment_status, o.fulfillment_status,
                o.created_at, o.updated_at,
                COALESCE((SELECT SUM(p.amount_minor) FROM commerce_payments p WHERE p.order_id = o.id AND p.status = 'refunded'), 0) AS refunded_minor,
                COALESCE((SELECT SUM(oi.qty) FROM commerce_order_items oi WHERE oi.order_id = o.id), 0) AS item_count
           FROM commerce_orders o
          WHERE o.customer_id = ?
          ORDER BY o.created_at DESC, o.id DESC
          LIMIT 50",
    )
    .bind(customer_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let pay_raw: String = r.try_get("payment_status")?;
        let ful_raw: String = r.try_get("fulfillment_status")?;
        out.push(CustomerOrderSummaryDto {
            id: r.try_get("id")?,
            order_number: r.try_get("order_number")?,
            locale: r.try_get("locale")?,
            total_minor: r.try_get("total_minor")?,
            refunded_minor: r.try_get("refunded_minor")?,
            currency_code: r.try_get("currency_code")?,
            currency: settings.currency.clone(),
            payment_method: r.try_get("payment_method")?,
            payment_status: PaymentStatus::from_db(&pay_raw).map_err(ApiError::internal)?,
            fulfillment_status: FulfillmentStatus::from_db(&ful_raw).map_err(ApiError::internal)?,
            item_count: r.try_get("item_count")?,
            created_at: r.try_get("created_at")?,
            updated_at: r.try_get("updated_at")?,
        });
    }
    Ok(out)
}

pub async fn get_customer_order_detail(
    db: &SqlitePool,
    customer_id: i64,
    order_number: &str,
) -> ApiResult<CustomerOrderDetailDto> {
    let ord_num = order_number.trim();
    if ord_num.is_empty() || ord_num.len() > 64 {
        return Err(ApiError::not_found(
            "order_not_found: Không tìm thấy đơn hàng.",
        ));
    }
    let mut conn = db.acquire().await?;
    let row = sqlx::query(
        "SELECT * FROM commerce_orders WHERE order_number = ? AND customer_id = ? LIMIT 1",
    )
    .bind(ord_num)
    .bind(customer_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::not_found("order_not_found: Không tìm thấy đơn hàng."))?;

    let order = map_order_row(&row)?;
    let items = load_order_items_in_conn(&mut conn, order.id).await?;
    let refunded_minor: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_minor), 0) FROM commerce_payments WHERE order_id = ? AND status = 'refunded'",
    )
    .bind(order.id)
    .fetch_one(&mut *conn)
    .await?;
    let ev_rows = sqlx::query(
        "SELECT id, actor_kind, event_type, message, created_at
           FROM commerce_order_events
          WHERE order_id = ? AND actor_kind != 'admin'
          ORDER BY created_at DESC, id DESC",
    )
    .bind(order.id)
    .fetch_all(&mut *conn)
    .await?;
    let mut events = Vec::with_capacity(ev_rows.len());
    for er in ev_rows {
        events.push(CustomerSafeOrderEventDto {
            id: er.try_get("id")?,
            actor_kind: er.try_get("actor_kind")?,
            event_type: er.try_get("event_type")?,
            message: er.try_get("message")?,
            created_at: er.try_get("created_at")?,
        });
    }
    let grants = load_order_download_grants_in_conn(&mut conn, order.id).await?;
    let digital_grants = to_public_download_grant_views(
        &grants,
        order.payment_status.as_str(),
        order.fulfillment_status.as_str(),
        current_time_secs(),
    );
    let (settings, _) = crate::storage::settings::get_commerce_settings_in_conn(&mut conn).await?;
    let awaiting_payment = matches!(
        order.payment_status,
        PaymentStatus::Unpaid | PaymentStatus::Pending
    );
    let vietqr_svg = if awaiting_payment {
        try_render_order_vietqr_svg(
            &settings,
            &order.payment_method,
            &order.currency_code,
            order.total_minor,
            &order.order_number,
        )
    } else {
        None
    };
    let bank_transfer = if awaiting_payment {
        bank_transfer_info(
            &settings,
            &order.payment_method,
            &order.currency_code,
            order.total_minor,
            &order.order_number,
        )
    } else {
        None
    };

    Ok(CustomerOrderDetailDto {
        id: order.id,
        order_number: order.order_number,
        locale: order.locale,
        customer_name: order.customer_name,
        customer_phone: order.customer_phone,
        customer_email: order.customer_email,
        shipping_address: order.shipping_address,
        currency: settings.currency,
        subtotal_minor: order.subtotal_minor,
        discount_minor: order.discount_minor,
        shipping_minor: order.shipping_minor,
        tax_minor: order.tax_minor,
        total_minor: order.total_minor,
        refunded_minor,
        coupon_code: order.coupon_code,
        shipping_method_label: order.shipping_method_label,
        payment_method: order.payment_method,
        payment_status: order.payment_status,
        fulfillment_status: order.fulfillment_status,
        tracking_number: order.tracking_number,
        tracking_url: order.tracking_url,
        customer_note: order.customer_note,
        created_at: order.created_at,
        items,
        events,
        digital_grants,
        vietqr_svg,
        bank_transfer,
    })
}
