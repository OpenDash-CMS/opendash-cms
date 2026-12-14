use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const MAX_STOREFRONT_SUBPATH_BYTES: usize = 96;
pub const MAX_STOREFRONT_SEGMENT_BYTES: usize = 64;

fn default_shop_slug() -> String {
    "shop".to_owned()
}
fn default_cart_slug() -> String {
    "cart".to_owned()
}
fn default_checkout_slug() -> String {
    "checkout".to_owned()
}
fn default_order_received_slug() -> String {
    "order-received".to_owned()
}
fn default_orders_lookup_slug() -> String {
    "orders/lookup".to_owned()
}
fn default_account_slug() -> String {
    "account".to_owned()
}
fn default_downloads_claim_slug() -> String {
    "downloads/claim".to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorefrontSlugRole {
    Shop,
    Cart,
    Checkout,
    OrderReceived,
    OrdersLookup,
    Account,
    AccountOrders,
    DownloadsClaim,
}

impl StorefrontSlugRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shop => "shop",
            Self::Cart => "cart",
            Self::Checkout => "checkout",
            Self::OrderReceived => "order_received",
            Self::OrdersLookup => "orders_lookup",
            Self::Account => "account",
            Self::AccountOrders => "account_orders",
            Self::DownloadsClaim => "downloads_claim",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorefrontSlugsV1 {
    #[serde(default = "default_shop_slug")]
    pub shop: String,
    #[serde(default = "default_cart_slug")]
    pub cart: String,
    #[serde(default = "default_checkout_slug")]
    pub checkout: String,
    #[serde(default = "default_order_received_slug")]
    pub order_received: String,
    #[serde(default = "default_orders_lookup_slug")]
    pub orders_lookup: String,
    #[serde(default = "default_account_slug")]
    pub account: String,
    #[serde(default = "default_downloads_claim_slug")]
    pub downloads_claim: String,
}

impl Default for StorefrontSlugsV1 {
    fn default() -> Self {
        Self {
            shop: default_shop_slug(),
            cart: default_cart_slug(),
            checkout: default_checkout_slug(),
            order_received: default_order_received_slug(),
            orders_lookup: default_orders_lookup_slug(),
            account: default_account_slug(),
            downloads_claim: default_downloads_claim_slug(),
        }
    }
}

fn valid_slug_segment(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_STOREFRONT_SEGMENT_BYTES {
        return false;
    }
    let valid_edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    if !valid_edge(bytes[0]) || !valid_edge(*bytes.last().unwrap()) {
        return false;
    }
    !seg.contains("--")
        && bytes
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn normalize_and_check_field(raw: &str) -> Result<String, &'static str> {
    let clean = raw.trim().trim_matches('/');
    if clean.is_empty() {
        return Err("Đường dẫn storefront không được để trống hoặc trỏ về '/'.");
    }
    if clean.len() > MAX_STOREFRONT_SUBPATH_BYTES {
        return Err("Đường dẫn storefront vượt quá giới hạn 96 ký tự.");
    }
    let segments: Vec<&str> = clean.split('/').collect();
    if !(1..=2).contains(&segments.len()) {
        return Err("Đường dẫn storefront chỉ hỗ trợ 1 đến 2 phân đoạn cách nhau bởi '/'.");
    }
    for &seg in &segments {
        if !valid_slug_segment(seg) {
            return Err("Mỗi phân đoạn đường dẫn chỉ chấp nhận chữ thường a-z, số 0-9 và dấu '-'.");
        }
    }
    if crate::id::is_reserved_system_root(segments[0]) {
        return Err("Đường dẫn storefront trùng với tiền tố hệ thống được bảo vệ.");
    }
    Ok(clean.to_owned())
}

impl StorefrontSlugsV1 {
    pub fn normalize_and_validate(&mut self) -> Result<(), &'static str> {
        self.shop = normalize_and_check_field(&self.shop)?;
        self.cart = normalize_and_check_field(&self.cart)?;
        self.checkout = normalize_and_check_field(&self.checkout)?;
        self.order_received = normalize_and_check_field(&self.order_received)?;
        self.orders_lookup = normalize_and_check_field(&self.orders_lookup)?;
        self.account = normalize_and_check_field(&self.account)?;
        self.downloads_claim = normalize_and_check_field(&self.downloads_claim)?;

        let all = self.all_subpaths();
        let mut seen = BTreeSet::new();
        for (_, path) in &all {
            if !seen.insert(path.as_str()) {
                return Err("Các đường dẫn storefront không được trùng nhau.");
            }
        }
        Ok(())
    }

    pub fn raw_for(&self, role: StorefrontSlugRole) -> String {
        match role {
            StorefrontSlugRole::Shop => self.shop.clone(),
            StorefrontSlugRole::Cart => self.cart.clone(),
            StorefrontSlugRole::Checkout => self.checkout.clone(),
            StorefrontSlugRole::OrderReceived => self.order_received.clone(),
            StorefrontSlugRole::OrdersLookup => self.orders_lookup.clone(),
            StorefrontSlugRole::Account => self.account.clone(),
            StorefrontSlugRole::AccountOrders => {
                format!("{}/orders", self.account.trim_matches('/'))
            }
            StorefrontSlugRole::DownloadsClaim => self.downloads_claim.clone(),
        }
    }

    pub fn subpath_for(&self, role: StorefrontSlugRole) -> String {
        format!("/{}", self.raw_for(role))
    }

    pub fn url_for(&self, locale_prefix: &str, role: StorefrontSlugRole) -> String {
        let pfx = locale_prefix.trim_end_matches('/');
        format!("{pfx}{}", self.subpath_for(role))
    }

    pub fn all_subpaths(&self) -> [(StorefrontSlugRole, String); 8] {
        [
            (
                StorefrontSlugRole::Shop,
                self.subpath_for(StorefrontSlugRole::Shop),
            ),
            (
                StorefrontSlugRole::Cart,
                self.subpath_for(StorefrontSlugRole::Cart),
            ),
            (
                StorefrontSlugRole::Checkout,
                self.subpath_for(StorefrontSlugRole::Checkout),
            ),
            (
                StorefrontSlugRole::OrderReceived,
                self.subpath_for(StorefrontSlugRole::OrderReceived),
            ),
            (
                StorefrontSlugRole::OrdersLookup,
                self.subpath_for(StorefrontSlugRole::OrdersLookup),
            ),
            (
                StorefrontSlugRole::Account,
                self.subpath_for(StorefrontSlugRole::Account),
            ),
            (
                StorefrontSlugRole::AccountOrders,
                self.subpath_for(StorefrontSlugRole::AccountOrders),
            ),
            (
                StorefrontSlugRole::DownloadsClaim,
                self.subpath_for(StorefrontSlugRole::DownloadsClaim),
            ),
        ]
    }

    pub fn match_subpath(&self, clean_subpath: &str) -> Option<StorefrontSlugRole> {
        let normalized = clean_subpath.trim_end_matches('/');
        if normalized.is_empty() {
            return None;
        }
        for (role, path) in self.all_subpaths() {
            if path == normalized {
                return Some(role);
            }
        }
        None
    }

    pub fn first_segments(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (_, path) in self.all_subpaths() {
            if let Some(seg) = path.trim_start_matches('/').split('/').next()
                && !seg.is_empty()
            {
                out.insert(seg.to_owned());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_defaults_trimming_and_disallowed_cases() {
        let mut slugs = StorefrontSlugsV1::default();
        assert!(slugs.normalize_and_validate().is_ok());
        assert_eq!(slugs.subpath_for(StorefrontSlugRole::Shop), "/shop");
        assert_eq!(
            slugs.subpath_for(StorefrontSlugRole::AccountOrders),
            "/account/orders"
        );
        assert_eq!(slugs.url_for("/en", StorefrontSlugRole::Cart), "/en/cart");

        slugs.shop = " /cua-hang/ ".to_owned();
        slugs.cart = "gio-hang".to_owned();
        slugs.account = "orders".to_owned();
        assert!(slugs.normalize_and_validate().is_ok());
        assert_eq!(slugs.subpath_for(StorefrontSlugRole::Shop), "/cua-hang");
        assert_eq!(
            slugs.match_subpath("/orders/orders"),
            Some(StorefrontSlugRole::AccountOrders)
        );
        assert_eq!(
            slugs.match_subpath("/orders/lookup"),
            Some(StorefrontSlugRole::OrdersLookup)
        );

        let mut dup = StorefrontSlugsV1::default();
        dup.orders_lookup = "account/orders".to_owned();
        assert!(dup.normalize_and_validate().is_err());

        let mut reserved = StorefrontSlugsV1::default();
        reserved.shop = "admin/shop".to_owned();
        assert!(reserved.normalize_and_validate().is_err());

        let mut deep = StorefrontSlugsV1::default();
        deep.shop = "a/b/c".to_owned();
        assert!(deep.normalize_and_validate().is_err());
    }
}
