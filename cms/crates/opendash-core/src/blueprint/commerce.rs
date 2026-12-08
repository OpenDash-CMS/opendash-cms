use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::commerce::{
    CommerceSettingsV1, DiscountKind, ProductCommerceInput, ShippingRateKind,
    normalize_product_commerce_input,
};

use super::BlueprintFieldError;

fn default_true_commerce() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintShippingRateSpec {
    pub label: String,
    pub kind: ShippingRateKind,
    #[serde(default)]
    pub amount_minor: i64,
    #[serde(default)]
    pub min_subtotal_minor: i64,
    #[serde(default)]
    pub min_weight_grams: i64,
    #[serde(default)]
    pub max_weight_grams: Option<i64>,
    #[serde(default = "default_true_commerce")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintShippingZoneSpec {
    pub name: String,
    pub countries: Vec<String>,
    #[serde(default)]
    pub rates: Vec<BlueprintShippingRateSpec>,
    #[serde(default = "default_true_commerce")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintDiscountSpec {
    pub code: String,
    pub kind: DiscountKind,
    #[serde(default)]
    pub value_minor: i64,
    #[serde(default)]
    pub min_subtotal_minor: i64,
    #[serde(default)]
    pub max_uses: Option<i64>,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default = "default_true_commerce")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintProductSpec {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub excerpt: Option<String>,
    #[serde(default)]
    pub fields: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub builder_blocks: Option<Vec<Value>>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub commerce: ProductCommerceInput,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlueprintCommerceSpec {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub settings: Option<CommerceSettingsV1>,
    #[serde(default)]
    pub shipping_zones: Option<Vec<BlueprintShippingZoneSpec>>,
    #[serde(default)]
    pub discounts: Option<Vec<BlueprintDiscountSpec>>,
    #[serde(default)]
    pub products: Vec<BlueprintProductSpec>,
}

pub(super) fn validate_commerce_spec(
    spec: &BlueprintCommerceSpec,
    errors: &mut Vec<BlueprintFieldError>,
) {
    if let Some(settings) = &spec.settings {
        let mut clean = settings.clone();
        if let Err(msg) = clean.validate() {
            errors.push(BlueprintFieldError {
                path: "commerce.settings".into(),
                message: msg.into(),
            });
        }
    }
    if let Some(zones) = &spec.shipping_zones {
        if zones.len() > 64 {
            errors.push(BlueprintFieldError {
                path: "commerce.shipping_zones".into(),
                message: "maximum 64 shipping zones".into(),
            });
        }
        for (zi, zone) in zones.iter().enumerate() {
            if zone.name.trim().is_empty() || zone.name.chars().count() > 120 {
                errors.push(BlueprintFieldError {
                    path: format!("commerce.shipping_zones[{zi}].name"),
                    message: "zone name must be 1..=120 chars".into(),
                });
            }
            if zone.countries.is_empty() || zone.countries.len() > 260 {
                errors.push(BlueprintFieldError {
                    path: format!("commerce.shipping_zones[{zi}].countries"),
                    message: "zone must declare 1..=260 country codes or '*'".into(),
                });
            }
            for (ri, rate) in zone.rates.iter().enumerate() {
                if rate.label.trim().is_empty() || rate.label.chars().count() > 120 {
                    errors.push(BlueprintFieldError {
                        path: format!("commerce.shipping_zones[{zi}].rates[{ri}].label"),
                        message: "rate label must be 1..=120 chars".into(),
                    });
                }
                if rate.amount_minor < 0
                    || rate.min_subtotal_minor < 0
                    || rate.min_weight_grams < 0
                    || rate
                        .max_weight_grams
                        .is_some_and(|m| m < rate.min_weight_grams)
                {
                    errors.push(BlueprintFieldError {
                        path: format!("commerce.shipping_zones[{zi}].rates[{ri}]"),
                        message: "invalid rate numeric bounds".into(),
                    });
                }
            }
        }
    }
    if let Some(discounts) = &spec.discounts {
        if discounts.len() > 128 {
            errors.push(BlueprintFieldError {
                path: "commerce.discounts".into(),
                message: "maximum 128 discounts".into(),
            });
        }
        let mut seen_codes = BTreeSet::new();
        for (di, d) in discounts.iter().enumerate() {
            let code = d.code.trim().to_ascii_uppercase();
            let valid_code = !code.is_empty()
                && code.len() <= 64
                && code
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if !valid_code || !seen_codes.insert(code) {
                errors.push(BlueprintFieldError {
                    path: format!("commerce.discounts[{di}].code"),
                    message: "discount code must be unique [A-Za-z0-9_-] <= 64 chars".into(),
                });
            }
            let invalid_val = match d.kind {
                DiscountKind::Percentage => !(1..=10_000).contains(&d.value_minor),
                DiscountKind::FixedAmount => d.value_minor <= 0,
                DiscountKind::FreeShipping => d.value_minor < 0,
            };
            if invalid_val || d.min_subtotal_minor < 0 {
                errors.push(BlueprintFieldError {
                    path: format!("commerce.discounts[{di}].value_minor"),
                    message: "invalid discount value".into(),
                });
            }
        }
    }
    for (pi, prod) in spec.products.iter().enumerate() {
        if prod.slug.trim().is_empty()
            || prod.slug.chars().any(char::is_control)
            || prod.title.trim().is_empty()
        {
            errors.push(BlueprintFieldError {
                path: format!("commerce.products[{pi}]"),
                message: "product slug and title must be valid non-empty strings".into(),
            });
        }
        if let Some(st) = prod.status.as_deref()
            && !matches!(st, "draft" | "published")
        {
            errors.push(BlueprintFieldError {
                path: format!("commerce.products[{pi}].status"),
                message: "status must be 'draft' or 'published'".into(),
            });
        }
        if let Some(ex) = prod.excerpt.as_deref()
            && (ex.chars().count() > 2000
                || ex
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
        {
            errors.push(BlueprintFieldError {
                path: format!("commerce.products[{pi}].excerpt"),
                message: "excerpt contains control characters or exceeds 2000 chars".into(),
            });
        }
        if let Err(msg) = normalize_product_commerce_input(prod.commerce.clone()) {
            errors.push(BlueprintFieldError {
                path: format!("commerce.products[{pi}].commerce"),
                message: msg.to_owned(),
            });
        }
    }
}
