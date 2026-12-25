//! Wave 3 standard public/storefront `od_hook` convention slot names
//! and extended Commerce custom bus event constants and DTOs.

use serde::{Deserialize, Serialize};

pub const SLOT_BODY_OPEN: &str = "body_open";
pub const SLOT_HEADER_AFTER: &str = "header_after";
pub const SLOT_FOOTER_BEFORE: &str = "footer_before";
pub const SLOT_ENTRY_BEFORE_CONTENT: &str = "entry_before_content";
pub const SLOT_ENTRY_AFTER_CONTENT: &str = "entry_after_content";
pub const SLOT_ARCHIVE_BEFORE_LOOP: &str = "archive_before_loop";
pub const SLOT_SHOP_BEFORE_LOOP: &str = "shop_before_loop";
pub const SLOT_SHOP_AFTER_LOOP: &str = "shop_after_loop";
pub const SLOT_PRODUCT_BEFORE_SUMMARY: &str = "product_before_summary";
pub const SLOT_PRODUCT_AFTER_PRICE: &str = "product_after_price";
pub const SLOT_PRODUCT_AFTER_ADD_TO_CART: &str = "product_after_add_to_cart";
pub const SLOT_PRODUCT_AFTER_SUMMARY: &str = "product_after_summary";
pub const SLOT_CART_BEFORE_ITEMS: &str = "cart_before_items";
pub const SLOT_CART_AFTER_TOTALS: &str = "cart_after_totals";
pub const SLOT_CHECKOUT_BEFORE_SUBMIT: &str = "checkout_before_submit";
pub const SLOT_ORDER_RECEIVED_AFTER: &str = "order_received_after";

pub const ALL_STANDARD_RENDER_SLOTS: [&str; 16] = [
    SLOT_BODY_OPEN,
    SLOT_HEADER_AFTER,
    SLOT_FOOTER_BEFORE,
    SLOT_ENTRY_BEFORE_CONTENT,
    SLOT_ENTRY_AFTER_CONTENT,
    SLOT_ARCHIVE_BEFORE_LOOP,
    SLOT_SHOP_BEFORE_LOOP,
    SLOT_SHOP_AFTER_LOOP,
    SLOT_PRODUCT_BEFORE_SUMMARY,
    SLOT_PRODUCT_AFTER_PRICE,
    SLOT_PRODUCT_AFTER_ADD_TO_CART,
    SLOT_PRODUCT_AFTER_SUMMARY,
    SLOT_CART_BEFORE_ITEMS,
    SLOT_CART_AFTER_TOTALS,
    SLOT_CHECKOUT_BEFORE_SUBMIT,
    SLOT_ORDER_RECEIVED_AFTER,
];

pub const FILTER_COMMERCE_CART_VALIDATION: &str = "filter:commerce/cart_validation";
pub const EVENT_COMMERCE_ORDER_REFUNDED: &str = "commerce/order_refunded";
pub const EVENT_COMMERCE_LOW_STOCK: &str = "commerce/low_stock";
pub const EVENT_COMMERCE_REVIEW_SUBMITTED: &str = "commerce/review_submitted";
pub const EVENT_COMMERCE_REVIEW_APPROVED: &str = "commerce/review_approved";

pub const LOW_STOCK_THRESHOLD: i64 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartValidationItem {
    pub entry_id: i64,
    pub product_slug: String,
    pub product_title: String,
    pub variant_id: i64,
    pub variant_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sku: Option<String>,
    pub unit_price_minor: i64,
    pub track_inventory: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_qty: Option<i64>,
    pub existing_qty: i64,
    pub requested_qty: i64,
    pub proposed_qty: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartValidationSummary {
    pub line_count: i64,
    pub total_items: i64,
    pub subtotal_minor: i64,
    pub currency_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartValidationContext {
    pub operation: String,
    pub locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<i64>,
    pub cart_exists: bool,
    pub item: CartValidationItem,
    pub cart: CartValidationSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartValidationDecision {
    pub valid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl Default for CartValidationDecision {
    fn default() -> Self {
        Self {
            valid: true,
            decision: None,
            code: None,
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderRefundedPayload {
    pub order_id: i64,
    pub order_number: String,
    pub locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<i64>,
    pub currency_code: String,
    pub total_minor: i64,
    pub refunded_amount_minor: i64,
    pub cumulative_refunded_minor: i64,
    pub is_full_refund: bool,
    pub payment_method: String,
    pub payment_status: String,
    pub fulfillment_status: String,
    pub restocked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emitter_plugin_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LowStockPayload {
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub locale: String,
    pub variant_id: i64,
    pub variant_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sku: Option<String>,
    pub previous_stock: i64,
    pub stock_qty: i64,
    pub threshold: i64,
    pub crossed_threshold: bool,
    pub out_of_stock: bool,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emitter_plugin_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommerceReviewHookPayload {
    pub review_id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_id: Option<i64>,
    pub rating: i64,
    pub author_name: String,
    pub title: String,
    pub body: String,
    pub verified_purchase: bool,
    pub status: String,
    pub auto_approved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_reply: Option<String>,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emitter_plugin_id: Option<String>,
}
