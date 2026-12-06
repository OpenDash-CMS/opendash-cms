use opendash_core::commerce::{
    CommerceSettingsV1, CurrencyConfig, FulfillmentStatus, PaymentStatus,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;

use crate::{
    error::{ApiError, ApiResult},
    smtp::CommerceOrderEmailJob,
};

use super::{DownloadGrantDto, PublicDownloadGrantView};

#[derive(Debug, Clone, Deserialize)]
pub struct AdminOrderQuery {
    pub q: Option<String>,
    pub payment_status: Option<String>,
    pub fulfillment_status: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderDto {
    pub id: i64,
    pub order_number: String,
    pub locale: String,
    pub customer_id: Option<i64>,
    pub customer_email: Option<String>,
    pub customer_phone: String,
    pub customer_name: String,
    pub shipping_address: Value,
    pub billing_address: Option<Value>,
    pub currency_code: String,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub shipping_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub coupon_code: Option<String>,
    pub shipping_method_label: String,
    pub payment_method: String,
    pub payment_status: PaymentStatus,
    pub fulfillment_status: FulfillmentStatus,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    pub customer_note: Option<String>,
    pub internal_note: Option<String>,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderItemDto {
    pub id: i64,
    pub entry_id: Option<i64>,
    pub variant_id: Option<i64>,
    pub product_title_snapshot: String,
    pub variant_title_snapshot: Option<String>,
    pub sku_snapshot: Option<String>,
    pub image_media_id_snapshot: Option<String>,
    pub image_url: Option<String>,
    pub qty: i64,
    pub unit_price_minor: i64,
    pub line_discount_minor: i64,
    pub line_tax_minor: i64,
    pub line_total_minor: i64,
    pub requires_shipping_snapshot: bool,
    pub restocked_qty: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderEventDto {
    pub id: i64,
    pub actor_kind: String,
    pub actor_label: String,
    pub event_type: String,
    pub message: String,
    pub meta_json: Option<Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderPaymentDto {
    pub id: i64,
    pub gateway_id: String,
    pub external_tx_id: Option<String>,
    pub amount_minor: i64,
    pub status: String,
    pub raw_meta_json: Option<Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankTransferInfo {
    pub bank_bin: String,
    pub bank_name: String,
    pub account_number: String,
    pub account_name: String,
    pub transfer_note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderDetail {
    pub order: OrderDto,
    pub items: Vec<OrderItemDto>,
    pub events: Vec<OrderEventDto>,
    pub payments: Vec<OrderPaymentDto>,
    pub refunded_minor: i64,
    pub digital_grants: Vec<DownloadGrantDto>,
    pub currency: CurrencyConfig,
    pub tax_label: String,
    pub vietqr_svg: Option<String>,
    pub bank_transfer: Option<BankTransferInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminOrderList {
    pub items: Vec<OrderDto>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FulfillmentTransitionInput {
    pub status: FulfillmentStatus,
    #[serde(default)]
    pub tracking_number: Option<String>,
    #[serde(default)]
    pub tracking_url: Option<String>,
    #[serde(default)]
    pub restock: Option<bool>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentAction {
    MarkPaid,
    MarkFailed,
    MarkRefunded,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestockItemInput {
    pub order_item_id: i64,
    pub qty: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentTransitionInput {
    pub action: PaymentAction,
    #[serde(default)]
    pub amount_minor: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub restock_items: Option<Vec<RestockItemInput>>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderNoteInput {
    #[serde(default)]
    pub internal_note: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct OrderTransitionOutcome {
    pub detail: OrderDetail,
    pub hook_event: Option<&'static str>,
    pub hook_payload: Value,
    pub email_job: Option<CommerceOrderEmailJob>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicOrderReceiptView {
    pub pii_masked: bool,
    pub order_number: String,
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
    pub digital_grants: Vec<PublicDownloadGrantView>,
    pub vietqr_svg: Option<String>,
    pub bank_transfer: Option<BankTransferInfo>,
}

pub(super) fn map_order_row(r: &sqlx::sqlite::SqliteRow) -> ApiResult<OrderDto> {
    let ship_raw: String = r.try_get("shipping_address_json")?;
    let bill_raw: Option<String> = r.try_get("billing_address_json")?;
    let pay_raw: String = r.try_get("payment_status")?;
    let ful_raw: String = r.try_get("fulfillment_status")?;
    Ok(OrderDto {
        id: r.try_get("id")?,
        order_number: r.try_get("order_number")?,
        locale: r.try_get("locale")?,
        customer_id: r.try_get("customer_id")?,
        customer_email: r.try_get("customer_email")?,
        customer_phone: r.try_get("customer_phone")?,
        customer_name: r.try_get("customer_name")?,
        shipping_address: serde_json::from_str(&ship_raw).unwrap_or_else(|_| json!({})),
        billing_address: bill_raw.and_then(|s| serde_json::from_str(&s).ok()),
        currency_code: r.try_get("currency_code")?,
        subtotal_minor: r.try_get("subtotal_minor")?,
        discount_minor: r.try_get("discount_minor")?,
        shipping_minor: r.try_get("shipping_minor")?,
        tax_minor: r.try_get("tax_minor")?,
        total_minor: r.try_get("total_minor")?,
        coupon_code: r.try_get("coupon_code")?,
        shipping_method_label: r.try_get("shipping_method_label")?,
        payment_method: r.try_get("payment_method")?,
        payment_status: PaymentStatus::from_db(&pay_raw).map_err(ApiError::internal)?,
        fulfillment_status: FulfillmentStatus::from_db(&ful_raw).map_err(ApiError::internal)?,
        tracking_number: r.try_get("tracking_number")?,
        tracking_url: r.try_get("tracking_url")?,
        customer_note: r.try_get("customer_note")?,
        internal_note: r.try_get("internal_note")?,
        version: r.try_get("version")?,
        created_at: r.try_get("created_at")?,
        updated_at: r.try_get("updated_at")?,
    })
}

pub(super) fn bank_transfer_info(
    settings: &CommerceSettingsV1,
    payment_method: &str,
    _currency_code: &str,
    total_minor: i64,
    order_number: &str,
) -> Option<BankTransferInfo> {
    if payment_method != "bank_vietqr"
        || settings.payments.account_number.trim().is_empty()
        || total_minor <= 0
    {
        return None;
    }
    let prefix = settings.payments.qr_note_prefix.trim();
    let transfer_note = if prefix.is_empty() {
        order_number.to_owned()
    } else {
        format!("{prefix} {order_number}")
    };
    Some(BankTransferInfo {
        bank_bin: settings.payments.bank_bin.clone(),
        bank_name: settings.payments.bank_name.clone(),
        account_number: settings.payments.account_number.clone(),
        account_name: settings.payments.account_name.clone(),
        transfer_note,
    })
}
