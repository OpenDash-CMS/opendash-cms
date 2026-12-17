use axum::http::HeaderMap;
use opendash_core::commerce::{ActiveFlashSaleVariantDto, CurrencyConfig};
use serde::Serialize;

pub const CART_COOKIE_NAME: &str = "od_cart";
pub const RECEIPT_COOKIE_NAME: &str = "od_receipt";
pub const CART_TTL_SECS: i64 = 30 * 86_400;
pub const RECEIPT_TTL_SECS: i64 = 7_200;
pub const MAX_CART_LINES: usize = 50;

#[derive(Debug, Clone, Serialize)]
pub struct CartItemView {
    pub variant_id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub product_url: Option<String>,
    pub variant_title: String,
    pub sku: Option<String>,
    pub image_media_id: Option<String>,
    pub image_url: Option<String>,
    pub qty: i64,
    pub unit_price_minor: i64,
    #[serde(default)]
    pub regular_price_minor: Option<i64>,
    #[serde(default)]
    pub regular_price_formatted: Option<String>,
    pub line_discount_minor: i64,
    pub line_tax_minor: i64,
    pub line_total_minor: i64,
    pub in_stock: bool,
    pub available_qty: i64,
    #[serde(default)]
    pub active_flash_sale: Option<ActiveFlashSaleVariantDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CartView {
    pub items: Vec<CartItemView>,
    pub currency: CurrencyConfig,
    pub coupon_code: Option<String>,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub shipping_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub total_weight_grams: i64,
    pub requires_shipping: bool,
    pub item_count: i64,
}

#[derive(Debug, Clone)]
pub(in crate::storage::commerce) struct CartSnapshotRow {
    pub variant_id: i64,
    pub entry_id: i64,
    pub product_title: String,
    pub product_slug: String,
    pub variant_title: String,
    pub sku: Option<String>,
    pub image_media_id: Option<String>,
    pub qty: i64,
    pub unit_price_minor: i64,
    pub unit_regular_price_minor: i64,
    pub flash_sale_item_id: Option<i64>,
    pub active_flash_sale: Option<ActiveFlashSaleVariantDto>,
    pub weight_grams: i64,
    pub track_inventory: bool,
    pub stock_qty: i64,
    pub active_holds: i64,
    pub taxable: bool,
    pub requires_shipping: bool,
}

#[derive(Debug, Clone)]
pub(in crate::storage::commerce) struct LoadedCartState {
    pub cart_id: i64,
    pub customer_id: Option<i64>,
    pub coupon_code: Option<String>,
    pub currency_code: String,
    pub rows: Vec<CartSnapshotRow>,
}

pub fn extract_cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    for hdr in headers.get_all(axum::http::header::COOKIE) {
        let Ok(raw) = hdr.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let trimmed = pair.trim();
            if let Some((k, v)) = trimmed.split_once('=')
                && k.trim() == name
            {
                let val = v.trim();
                if !val.is_empty() && val.len() <= 256 {
                    return Some(val.to_owned());
                }
            }
        }
    }
    None
}

pub fn parse_receipt_cookie(headers: &HeaderMap) -> Option<(String, String)> {
    let raw = extract_cookie_value(headers, RECEIPT_COOKIE_NAME)?;
    let (order_number, token) = raw.split_once('.')?;
    if order_number.is_empty() || token.is_empty() {
        return None;
    }
    Some((order_number.to_owned(), token.to_owned()))
}

pub fn cart_cookie_header(token: &str, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{CART_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={CART_TTL_SECS}{sec}"
    )
}

pub fn clear_cart_cookie_header(secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{CART_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}")
}

pub fn receipt_cookie_header(order_number: &str, lookup_token: &str, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{RECEIPT_COOKIE_NAME}={order_number}.{lookup_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={RECEIPT_TTL_SECS}{sec}"
    )
}

pub fn clear_receipt_cookie_header(secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{RECEIPT_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}")
}

pub(in crate::storage::commerce) fn media_url_for_id(id: Option<&str>) -> Option<String> {
    id.filter(|s| crate::storage::media::valid_media_id(s))
        .map(|s| format!("/media/{s}/file"))
}
