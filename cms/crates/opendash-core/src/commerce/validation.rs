use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{CurrencyConfig, TaxConfig};

pub const MAX_GALLERY_MEDIA: usize = 24;
pub const MAX_PRODUCT_OPTIONS: usize = 3;
pub const MAX_OPTION_VALUES: usize = 30;
pub const MAX_PRODUCT_VARIANTS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckoutSettings {
    #[serde(default)]
    pub require_email: bool,
    #[serde(default = "default_true")]
    pub require_phone: bool,
    #[serde(default = "default_true")]
    pub allow_guest_checkout: bool,
    #[serde(default = "default_order_prefix")]
    pub order_prefix: String,
    #[serde(default = "default_reservation_ttl")]
    pub reservation_ttl_secs: i64,
}

fn default_true() -> bool {
    true
}
fn default_order_prefix() -> String {
    "OD-".to_owned()
}
fn default_reservation_ttl() -> i64 {
    900
}

impl Default for CheckoutSettings {
    fn default() -> Self {
        Self {
            require_email: false,
            require_phone: true,
            allow_guest_checkout: true,
            order_prefix: default_order_prefix(),
            reservation_ttl_secs: default_reservation_ttl(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentSettings {
    #[serde(default = "default_true")]
    pub cod_enabled: bool,
    #[serde(default = "default_cod_label")]
    pub cod_label: String,
    #[serde(default = "default_true")]
    pub bank_transfer_enabled: bool,
    #[serde(default = "default_bank_label")]
    pub bank_transfer_label: String,
    #[serde(default)]
    pub bank_bin: String,
    #[serde(default)]
    pub bank_name: String,
    #[serde(default)]
    pub account_number: String,
    #[serde(default)]
    pub account_name: String,
    #[serde(default)]
    pub qr_note_prefix: String,
}

fn default_cod_label() -> String {
    "Cash on delivery".to_owned()
}
fn default_bank_label() -> String {
    "Bank transfer (VietQR)".to_owned()
}

impl Default for PaymentSettings {
    fn default() -> Self {
        Self {
            cod_enabled: true,
            cod_label: default_cod_label(),
            bank_transfer_enabled: true,
            bank_transfer_label: default_bank_label(),
            bank_bin: String::new(),
            bank_name: String::new(),
            account_number: String::new(),
            account_name: String::new(),
            qr_note_prefix: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewsSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub require_verified_purchase: bool,
    #[serde(default)]
    pub auto_approve_verified: bool,
}

impl Default for ReviewsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            require_verified_purchase: false,
            auto_approve_verified: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommerceSettingsV1 {
    #[serde(default)]
    pub currency: CurrencyConfig,
    #[serde(default)]
    pub tax: TaxConfig,
    #[serde(default)]
    pub checkout: CheckoutSettings,
    #[serde(default)]
    pub payments: PaymentSettings,
    #[serde(default)]
    pub reviews: ReviewsSettings,
    #[serde(default)]
    pub slugs: super::StorefrontSlugsV1,
}

impl CommerceSettingsV1 {
    pub fn validate(&mut self) -> Result<(), &'static str> {
        self.currency.validate()?;
        self.tax.validate()?;
        let pfx = self.checkout.order_prefix.trim();
        if pfx.is_empty()
            || pfx.len() > 10
            || !pfx.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err("Tiền tố mã đơn hàng phải 1..=10 ký tự ASCII chữ/số/gạch ngang.");
        }
        self.checkout.order_prefix = pfx.to_owned();
        if !(60..=3600).contains(&self.checkout.reservation_ttl_secs) {
            return Err("Thời gian giữ kho phải trong khoảng 60..=3600 giây.");
        }
        self.payments.bank_bin = self.payments.bank_bin.trim().to_owned();
        self.payments.account_number = self.payments.account_number.trim().to_owned();
        self.payments.bank_name = self.payments.bank_name.trim().to_owned();
        self.payments.account_name = self.payments.account_name.trim().to_owned();
        self.payments.qr_note_prefix = self.payments.qr_note_prefix.trim().to_owned();
        if !self.payments.bank_bin.is_empty()
            && (self.payments.bank_bin.len() != 6
                || !self.payments.bank_bin.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("Mã BIN ngân hàng VietQR phải gồm đúng 6 chữ số.");
        }
        if !self.payments.account_number.is_empty()
            && (!(1..=19).contains(&self.payments.account_number.len())
                || !self
                    .payments
                    .account_number
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric()))
        {
            return Err("Số tài khoản VietQR phải gồm 1..=19 ký tự ASCII chữ/số.");
        }
        self.slugs.normalize_and_validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductKind {
    Simple,
    Variable,
}

impl ProductKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Variable => "variable",
        }
    }

    pub fn from_db(raw: &str) -> Result<Self, &'static str> {
        match raw {
            "simple" => Ok(Self::Simple),
            "variable" => Ok(Self::Variable),
            _ => Err("Loại sản phẩm không hợp lệ."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductOptionInput {
    pub name: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantInput {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub sku: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub option1: Option<String>,
    #[serde(default)]
    pub option2: Option<String>,
    #[serde(default)]
    pub option3: Option<String>,
    pub price_minor: i64,
    #[serde(default)]
    pub compare_at_minor: Option<i64>,
    #[serde(default)]
    pub cost_minor: Option<i64>,
    #[serde(default = "default_true")]
    pub track_inventory: bool,
    #[serde(default)]
    pub stock_qty: i64,
    #[serde(default)]
    pub weight_grams: i64,
    #[serde(default)]
    pub image_media_id: Option<String>,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductCommerceInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<std::collections::BTreeMap<String, Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axes: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_attributes:
        Option<std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>>,
    #[serde(default)]
    pub expected_commerce_version: Option<i64>,
    pub product_kind: ProductKind,
    #[serde(default)]
    pub gallery_media_ids: Vec<String>,
    #[serde(default = "default_true")]
    pub taxable: bool,
    #[serde(default = "default_true")]
    pub requires_shipping: bool,
    #[serde(default)]
    pub weight_grams: i64,
    #[serde(default)]
    pub options: Vec<ProductOptionInput>,
    #[serde(default)]
    pub variants: Vec<VariantInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductCommerceMetaDto {
    pub entry_id: i64,
    pub product_kind: ProductKind,
    pub price_min_minor: i64,
    pub price_max_minor: i64,
    pub compare_at_min_minor: Option<i64>,
    pub in_stock: bool,
    pub total_stock: i64,
    pub sales_count: i64,
    pub gallery_media_ids: Vec<String>,
    pub taxable: bool,
    pub requires_shipping: bool,
    pub weight_grams: i64,
    pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductOptionDto {
    pub id: i64,
    pub name: String,
    pub position: i64,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductVariantDto {
    pub id: i64,
    pub sku: Option<String>,
    pub title: String,
    pub option1: Option<String>,
    pub option2: Option<String>,
    pub option3: Option<String>,
    pub price_minor: i64,
    pub compare_at_minor: Option<i64>,
    pub cost_minor: Option<i64>,
    pub track_inventory: bool,
    pub stock_qty: i64,
    pub weight_grams: i64,
    pub image_media_id: Option<String>,
    pub is_default: bool,
    pub position: i64,
    pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductCommerceDetail {
    #[serde(default)]
    pub assignments: serde_json::Value,
    pub meta: ProductCommerceMetaDto,
    pub options: Vec<ProductOptionDto>,
    pub variants: Vec<ProductVariantDto>,
}

pub fn normalize_product_commerce_input(
    mut input: ProductCommerceInput,
) -> Result<ProductCommerceInput, &'static str> {
    if input.weight_grams < 0 {
        return Err("Trọng lượng sản phẩm không được âm.");
    }
    if input.gallery_media_ids.len() > MAX_GALLERY_MEDIA {
        return Err("Thư viện ảnh sản phẩm tối đa 24 ảnh.");
    }
    let mut seen_gallery = BTreeSet::new();
    input.gallery_media_ids.retain(|id| {
        let trimmed = id.trim();
        !trimmed.is_empty() && seen_gallery.insert(trimmed.to_owned())
    });
    for id in &mut input.gallery_media_ids {
        *id = id.trim().to_owned();
    }

    match input.product_kind {
        ProductKind::Simple => {
            if !input.options.is_empty() {
                return Err("Sản phẩm đơn giản không được khai báo trục biến thể.");
            }
            if input.variants.len() != 1 {
                return Err("Sản phẩm đơn giản phải có đúng 1 biến thể mặc định.");
            }
            let v = &mut input.variants[0];
            v.option1 = None;
            v.option2 = None;
            v.option3 = None;
            v.title = Some(
                v.title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Default")
                    .to_owned(),
            );
            v.is_default = true;
        }
        ProductKind::Variable => {
            if !(1..=MAX_PRODUCT_OPTIONS).contains(&input.options.len()) {
                return Err("Sản phẩm có biến thể phải khai báo 1..=3 thuộc tính.");
            }
            if !(1..=MAX_PRODUCT_VARIANTS).contains(&input.variants.len()) {
                return Err("Sản phẩm có biến thể phải có từ 1..=100 biến thể.");
            }
            let mut opt_names = BTreeSet::new();
            for opt in &mut input.options {
                let name = opt.name.trim().to_owned();
                if name.is_empty() || name.chars().count() > 64 {
                    return Err("Tên thuộc tính phải từ 1..=64 ký tự.");
                }
                if !opt_names.insert(name.to_ascii_lowercase()) {
                    return Err("Tên các thuộc tính biến thể không được trùng lặp.");
                }
                opt.name = name;
                let mut seen_vals = BTreeSet::new();
                let mut clean_vals = Vec::new();
                for val in &opt.values {
                    let v = val.trim();
                    if v.is_empty() || v.chars().count() > 64 {
                        return Err("Giá trị thuộc tính phải từ 1..=64 ký tự.");
                    }
                    if seen_vals.insert(v.to_owned()) {
                        clean_vals.push(v.to_owned());
                    }
                }
                if clean_vals.is_empty() || clean_vals.len() > MAX_OPTION_VALUES {
                    return Err("Mỗi thuộc tính phải có 1..=30 giá trị.");
                }
                opt.values = clean_vals;
            }
            let mut tuples = BTreeSet::new();
            for v in &mut input.variants {
                let o1 = v
                    .option1
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let o2 = v
                    .option2
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let o3 = v
                    .option3
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                if o1.is_none()
                    || (input.options.len() >= 2 && o2.is_none())
                    || (input.options.len() >= 3 && o3.is_none())
                    || (input.options.len() < 2 && o2.is_some())
                    || (input.options.len() < 3 && o3.is_some())
                {
                    return Err(
                        "Tổ hợp option1/option2/option3 của biến thể không khớp số thuộc tính.",
                    );
                }
                v.option1 = o1;
                v.option2 = o2;
                v.option3 = o3;
                let key = (v.option1.clone(), v.option2.clone(), v.option3.clone());
                if !tuples.insert(key) {
                    return Err("Tổ hợp biến thể bị trùng lặp.");
                }
                let built_title = [
                    v.option1.as_deref(),
                    v.option2.as_deref(),
                    v.option3.as_deref(),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" / ");
                let custom = v.title.as_deref().map(str::trim).filter(|s| !s.is_empty());
                v.title = Some(custom.map(str::to_owned).unwrap_or(built_title));
            }
            let mut found_default = false;
            for v in &mut input.variants {
                if v.is_default {
                    if !found_default {
                        found_default = true;
                    } else {
                        v.is_default = false;
                    }
                }
            }
            if !found_default {
                input.variants[0].is_default = true;
            }
        }
    }

    for v in &mut input.variants {
        if v.price_minor < 0
            || v.compare_at_minor.is_some_and(|c| c < 0)
            || v.cost_minor.is_some_and(|c| c < 0)
            || v.stock_qty < 0
            || v.weight_grams < 0
        {
            return Err("Giá và tồn kho biến thể không được âm.");
        }
        v.sku = v
            .sku
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if v.sku.as_ref().is_some_and(|s| s.len() > 64) {
            return Err("Mã SKU tối đa 64 ký tự.");
        }
        v.image_media_id = v
            .image_media_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if v.title.as_deref().is_none_or(|t| t.chars().count() > 180) {
            return Err("Tên biến thể tối đa 180 ký tự.");
        }
    }
    Ok(input)
}

/// Validates a URL returned by `filter:commerce/checkout_redirect` against open-redirect vectors.
pub fn validate_checkout_redirect_url(raw: &str) -> Result<String, &'static str> {
    if raw.is_empty() || raw.len() > 2048 {
        return Err("invalid_redirect_url: Redirect URL must be 1..=2048 bytes.");
    }
    if raw != raw.trim()
        || raw
            .chars()
            .any(|c| c.is_control() || c == '\\' || c.is_whitespace())
    {
        return Err(
            "invalid_redirect_url: Redirect URL contains whitespace, backslash, or control characters.",
        );
    }
    if raw.starts_with('/') {
        if raw.starts_with("//") {
            return Err("invalid_redirect_url: Protocol-relative redirects ('//') are forbidden.");
        }
        return Ok(raw.to_owned());
    }
    let parsed = url::Url::parse(raw)
        .map_err(|_| "invalid_redirect_url: Malformed checkout redirect URL.")?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none_or(str::is_empty)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(
            "invalid_redirect_url: External checkout redirects must use clean https:// URLs.",
        );
    }
    Ok(raw.to_owned())
}

#[cfg(test)]
mod redirect_tests {
    use super::validate_checkout_redirect_url;

    #[test]
    fn checkout_redirect_rejects_open_redirects_and_allows_https_or_relative() {
        assert!(validate_checkout_redirect_url("/order-received?order=OD-1").is_ok());
        assert!(validate_checkout_redirect_url("https://pay.example.vn/v2/pay?tx=1").is_ok());
        assert!(validate_checkout_redirect_url("//evil.example/phish").is_err());
        assert!(validate_checkout_redirect_url("/\\evil.example").is_err());
        assert!(validate_checkout_redirect_url("javascript:alert(1)").is_err());
        assert!(validate_checkout_redirect_url("http://insecure.example/pay").is_err());
        assert!(validate_checkout_redirect_url("https://user:pass@pay.example/").is_err());
        assert!(validate_checkout_redirect_url(" /order-received").is_err());
    }
}
