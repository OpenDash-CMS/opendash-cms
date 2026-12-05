use serde::{Deserialize, Serialize};

use super::money::clamp_i128_non_negative;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaxMode {
    None,
    Exclusive,
    Inclusive,
}

impl Default for TaxMode {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxConfig {
    #[serde(default)]
    pub mode: TaxMode,
    #[serde(default)]
    pub default_rate_bps: u32,
    #[serde(default = "default_tax_label")]
    pub label: String,
}

fn default_tax_label() -> String {
    "VAT".to_owned()
}

impl Default for TaxConfig {
    fn default() -> Self {
        Self {
            mode: TaxMode::None,
            default_rate_bps: 0,
            label: default_tax_label(),
        }
    }
}

impl TaxConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.default_rate_bps > 10_000 {
            return Err("Thuế suất mặc định không được vượt quá 100% (10000 bps).");
        }
        let lbl = self.label.trim();
        if lbl.is_empty() || lbl.chars().count() > 32 {
            return Err("Nhãn thuế phải từ 1..=32 ký tự.");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscountKind {
    Percentage,
    FixedAmount,
    FreeShipping,
}

impl DiscountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Percentage => "percentage",
            Self::FixedAmount => "fixed_amount",
            Self::FreeShipping => "free_shipping",
        }
    }

    pub fn from_db(raw: &str) -> Result<Self, &'static str> {
        match raw {
            "percentage" => Ok(Self::Percentage),
            "fixed_amount" => Ok(Self::FixedAmount),
            "free_shipping" => Ok(Self::FreeShipping),
            _ => Err("Loại mã giảm giá không hợp lệ."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscountSpec {
    pub code: String,
    pub kind: DiscountKind,
    pub value_minor: i64,
    pub min_subtotal_minor: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShippingRateKind {
    Flat,
    FreeOverSubtotal,
    LocalPickup,
    WeightTier,
}

impl ShippingRateKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::FreeOverSubtotal => "free_over_subtotal",
            Self::LocalPickup => "local_pickup",
            Self::WeightTier => "weight_tier",
        }
    }

    pub fn from_db(raw: &str) -> Result<Self, &'static str> {
        match raw {
            "flat" => Ok(Self::Flat),
            "free_over_subtotal" => Ok(Self::FreeOverSubtotal),
            "local_pickup" => Ok(Self::LocalPickup),
            "weight_tier" => Ok(Self::WeightTier),
            _ => Err("Loại phí vận chuyển không hợp lệ."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShippingRateSpec {
    pub id: i64,
    pub label: String,
    pub kind: ShippingRateKind,
    pub amount_minor: i64,
    pub min_subtotal_minor: i64,
    pub min_weight_grams: i64,
    pub max_weight_grams: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartLineInput {
    pub variant_id: i64,
    pub qty: i64,
    pub unit_price_minor: i64,
    pub weight_grams: i64,
    pub taxable: bool,
    pub requires_shipping: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalculatedLine {
    pub variant_id: i64,
    pub qty: i64,
    pub unit_price_minor: i64,
    pub line_subtotal_minor: i64,
    pub line_discount_minor: i64,
    pub line_tax_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartCalculation {
    pub lines: Vec<CalculatedLine>,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub shipping_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub total_weight_grams: i64,
    pub requires_shipping: bool,
}

pub fn evaluate_shipping_rate_cost(
    rate: &ShippingRateSpec,
    subtotal_after_discount_minor: i64,
    total_weight_grams: i64,
    free_shipping_coupon: bool,
) -> Option<i64> {
    if free_shipping_coupon {
        return Some(0);
    }
    match rate.kind {
        ShippingRateKind::Flat => Some(rate.amount_minor.max(0)),
        ShippingRateKind::FreeOverSubtotal => {
            if subtotal_after_discount_minor >= rate.min_subtotal_minor {
                Some(0)
            } else {
                Some(rate.amount_minor.max(0))
            }
        }
        ShippingRateKind::LocalPickup => Some(0),
        ShippingRateKind::WeightTier => {
            let matches_min = total_weight_grams >= rate.min_weight_grams;
            let matches_max = rate
                .max_weight_grams
                .is_none_or(|max_w| total_weight_grams <= max_w);
            (matches_min && matches_max).then_some(rate.amount_minor.max(0))
        }
    }
}

pub fn calculate_cart_totals(
    items: &[CartLineInput],
    discount: Option<&DiscountSpec>,
    shipping_rate: Option<&ShippingRateSpec>,
    tax_cfg: &TaxConfig,
) -> Result<CartCalculation, &'static str> {
    if items.is_empty() {
        return Ok(CartCalculation {
            lines: Vec::new(),
            subtotal_minor: 0,
            discount_minor: 0,
            shipping_minor: 0,
            tax_minor: 0,
            total_minor: 0,
            total_weight_grams: 0,
            requires_shipping: false,
        });
    }

    let mut subtotal_i128: i128 = 0;
    let mut total_weight_i128: i128 = 0;
    let mut requires_shipping = false;
    let mut line_subtotals: Vec<i128> = Vec::with_capacity(items.len());

    for item in items {
        if item.qty <= 0 || item.unit_price_minor < 0 || item.weight_grams < 0 {
            return Err("Dữ liệu dòng sản phẩm trong giỏ hàng không hợp lệ.");
        }
        let line_sub = (item.qty as i128) * (item.unit_price_minor as i128);
        let line_weight = (item.qty as i128) * (item.weight_grams as i128);
        subtotal_i128 = subtotal_i128
            .checked_add(line_sub)
            .ok_or("commerce_amount_overflow")?;
        total_weight_i128 = total_weight_i128
            .checked_add(line_weight)
            .ok_or("commerce_amount_overflow")?;
        if item.requires_shipping {
            requires_shipping = true;
        }
        line_subtotals.push(line_sub);
    }

    let subtotal_minor = clamp_i128_non_negative(subtotal_i128)?;
    let total_weight_grams = clamp_i128_non_negative(total_weight_i128)?;

    let mut free_shipping_coupon = false;
    let discount_i128: i128 = if let Some(disc) = discount {
        if subtotal_i128 < disc.min_subtotal_minor as i128 {
            return Err("coupon_min_subtotal_not_met");
        }
        match disc.kind {
            DiscountKind::Percentage => {
                let bps = disc.value_minor.clamp(0, 10_000) as i128;
                ((subtotal_i128 * bps + 5_000) / 10_000).min(subtotal_i128)
            }
            DiscountKind::FixedAmount => (disc.value_minor.max(0) as i128).min(subtotal_i128),
            DiscountKind::FreeShipping => {
                free_shipping_coupon = true;
                0
            }
        }
    } else {
        0
    };
    let discount_minor = clamp_i128_non_negative(discount_i128)?;

    let mut line_discounts = vec![0_i128; items.len()];
    if discount_i128 > 0 && subtotal_i128 > 0 {
        let mut assigned: i128 = 0;
        let mut first_nonzero: Option<usize> = None;
        for (idx, &line_sub) in line_subtotals.iter().enumerate() {
            if line_sub > 0 && first_nonzero.is_none() {
                first_nonzero = Some(idx);
            }
            let d = (line_sub * discount_i128) / subtotal_i128;
            line_discounts[idx] = d;
            assigned += d;
        }
        let remainder = discount_i128 - assigned;
        if remainder > 0
            && let Some(idx) = first_nonzero
        {
            line_discounts[idx] = (line_discounts[idx] + remainder).min(line_subtotals[idx]);
        }
    }

    let shipping_minor: i64 = if !requires_shipping || free_shipping_coupon {
        0
    } else if let Some(rate) = shipping_rate {
        let after_disc = clamp_i128_non_negative(subtotal_i128 - discount_i128)?;
        evaluate_shipping_rate_cost(rate, after_disc, total_weight_grams, false)
            .ok_or("invalid_shipping_rate: Gói vận chuyển không phù hợp trọng lượng giỏ hàng.")?
    } else {
        0
    };

    let rate_bps = tax_cfg.default_rate_bps.min(10_000) as i128;
    let mut tax_total_i128: i128 = 0;
    let mut out_lines = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let sub = line_subtotals[idx];
        let disc = line_discounts[idx];
        let net = (sub - disc).max(0);
        let line_tax = if !item.taxable || rate_bps == 0 {
            0
        } else {
            match tax_cfg.mode {
                TaxMode::None => 0,
                TaxMode::Exclusive => (net * rate_bps + 5_000) / 10_000,
                TaxMode::Inclusive => {
                    (net * rate_bps + (10_000 + rate_bps) / 2) / (10_000 + rate_bps)
                }
            }
        };
        let line_total = match tax_cfg.mode {
            TaxMode::Exclusive => net + line_tax,
            TaxMode::None | TaxMode::Inclusive => net,
        };
        tax_total_i128 += line_tax;
        out_lines.push(CalculatedLine {
            variant_id: item.variant_id,
            qty: item.qty,
            unit_price_minor: item.unit_price_minor,
            line_subtotal_minor: clamp_i128_non_negative(sub)?,
            line_discount_minor: clamp_i128_non_negative(disc)?,
            line_tax_minor: clamp_i128_non_negative(line_tax)?,
            line_total_minor: clamp_i128_non_negative(line_total)?,
        });
    }

    let tax_minor = clamp_i128_non_negative(tax_total_i128)?;
    let total_i128 = match tax_cfg.mode {
        TaxMode::Exclusive => {
            (subtotal_i128 - discount_i128) + (shipping_minor as i128) + tax_total_i128
        }
        TaxMode::None | TaxMode::Inclusive => {
            (subtotal_i128 - discount_i128) + (shipping_minor as i128)
        }
    };
    let total_minor = clamp_i128_non_negative(total_i128)?;

    Ok(CartCalculation {
        lines: out_lines,
        subtotal_minor,
        discount_minor,
        shipping_minor,
        tax_minor,
        total_minor,
        total_weight_grams,
        requires_shipping,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_taxable_exclusive_and_percentage_remainder() {
        let items = vec![
            CartLineInput {
                variant_id: 1,
                qty: 1,
                unit_price_minor: 100,
                weight_grams: 200,
                taxable: true,
                requires_shipping: true,
            },
            CartLineInput {
                variant_id: 2,
                qty: 1,
                unit_price_minor: 200,
                weight_grams: 100,
                taxable: false,
                requires_shipping: true,
            },
        ];
        let disc = DiscountSpec {
            code: "SAVE".into(),
            kind: DiscountKind::Percentage,
            value_minor: 1000, // 10% of 300 = 30 -> 10 + 20 exact
            min_subtotal_minor: 0,
        };
        let ship = ShippingRateSpec {
            id: 1,
            label: "Std".into(),
            kind: ShippingRateKind::Flat,
            amount_minor: 25_000,
            min_subtotal_minor: 0,
            min_weight_grams: 0,
            max_weight_grams: None,
        };
        let tax = TaxConfig {
            mode: TaxMode::Exclusive,
            default_rate_bps: 1000,
            label: "VAT".into(),
        };
        let calc = calculate_cart_totals(&items, Some(&disc), Some(&ship), &tax).unwrap();
        assert_eq!(calc.subtotal_minor, 300);
        assert_eq!(calc.discount_minor, 30);
        assert_eq!(calc.lines[0].line_discount_minor, 10);
        assert_eq!(calc.lines[1].line_discount_minor, 20);
        assert_eq!(calc.lines[0].line_tax_minor, 9);
        assert_eq!(calc.lines[1].line_tax_minor, 0);
        assert_eq!(calc.tax_minor, 9);
        assert_eq!(calc.shipping_minor, 25_000);
        assert_eq!(calc.total_minor, 270 + 25_000 + 9);
    }

    #[test]
    fn inclusive_tax_extracts_without_double_adding() {
        let items = vec![CartLineInput {
            variant_id: 1,
            qty: 1,
            unit_price_minor: 110_000,
            weight_grams: 0,
            taxable: true,
            requires_shipping: false,
        }];
        let tax = TaxConfig {
            mode: TaxMode::Inclusive,
            default_rate_bps: 1000,
            label: "VAT".into(),
        };
        let calc = calculate_cart_totals(&items, None, None, &tax).unwrap();
        assert_eq!(calc.tax_minor, 10_000);
        assert_eq!(calc.total_minor, 110_000);
    }
}
