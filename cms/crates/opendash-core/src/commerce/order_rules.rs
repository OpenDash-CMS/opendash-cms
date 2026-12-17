use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Unpaid,
    Pending,
    Paid,
    PartiallyRefunded,
    Refunded,
    Failed,
}

impl PaymentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpaid => "unpaid",
            Self::Pending => "pending",
            Self::Paid => "paid",
            Self::PartiallyRefunded => "partially_refunded",
            Self::Refunded => "refunded",
            Self::Failed => "failed",
        }
    }

    pub fn from_db(raw: &str) -> Result<Self, &'static str> {
        match raw {
            "unpaid" => Ok(Self::Unpaid),
            "pending" => Ok(Self::Pending),
            "paid" => Ok(Self::Paid),
            "partially_refunded" => Ok(Self::PartiallyRefunded),
            "refunded" => Ok(Self::Refunded),
            "failed" => Ok(Self::Failed),
            _ => Err("Trạng thái thanh toán không hợp lệ."),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FulfillmentStatus {
    Unfulfilled,
    Processing,
    Shipped,
    Delivered,
    Cancelled,
    Returned,
}

impl FulfillmentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unfulfilled => "unfulfilled",
            Self::Processing => "processing",
            Self::Shipped => "shipped",
            Self::Delivered => "delivered",
            Self::Cancelled => "cancelled",
            Self::Returned => "returned",
        }
    }

    pub fn from_db(raw: &str) -> Result<Self, &'static str> {
        match raw {
            "unfulfilled" => Ok(Self::Unfulfilled),
            "processing" => Ok(Self::Processing),
            "shipped" => Ok(Self::Shipped),
            "delivered" => Ok(Self::Delivered),
            "cancelled" => Ok(Self::Cancelled),
            "returned" => Ok(Self::Returned),
            _ => Err("Trạng thái giao vận không hợp lệ."),
        }
    }
}

pub fn validate_payment_transition(
    from: PaymentStatus,
    to: PaymentStatus,
) -> Result<(), &'static str> {
    let ok = matches!(
        (from, to),
        (
            PaymentStatus::Unpaid,
            PaymentStatus::Pending | PaymentStatus::Paid | PaymentStatus::Failed
        ) | (
            PaymentStatus::Pending,
            PaymentStatus::Paid | PaymentStatus::Failed
        ) | (
            PaymentStatus::Failed,
            PaymentStatus::Pending | PaymentStatus::Paid
        ) | (
            PaymentStatus::Paid,
            PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded
        ) | (
            PaymentStatus::PartiallyRefunded,
            PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded
        )
    );
    if ok {
        Ok(())
    } else {
        Err("invalid_payment_transition: Chuyển trạng thái thanh toán không hợp lệ.")
    }
}

pub fn validate_fulfillment_transition(
    from: FulfillmentStatus,
    to: FulfillmentStatus,
) -> Result<(), &'static str> {
    let ok = matches!(
        (from, to),
        (
            FulfillmentStatus::Unfulfilled,
            FulfillmentStatus::Processing
                | FulfillmentStatus::Shipped
                | FulfillmentStatus::Cancelled
        ) | (
            FulfillmentStatus::Processing,
            FulfillmentStatus::Shipped | FulfillmentStatus::Cancelled
        ) | (
            FulfillmentStatus::Shipped,
            FulfillmentStatus::Delivered | FulfillmentStatus::Returned
        ) | (FulfillmentStatus::Delivered, FulfillmentStatus::Returned)
    );
    if ok {
        Ok(())
    } else {
        Err("invalid_order_transition: Chuyển trạng thái giao vận không hợp lệ.")
    }
}

pub fn can_restock_on_transition(
    from: FulfillmentStatus,
    to: FulfillmentStatus,
) -> Option<&'static str> {
    match (from, to) {
        (
            FulfillmentStatus::Unfulfilled | FulfillmentStatus::Processing,
            FulfillmentStatus::Cancelled,
        ) => Some("cancel_restock"),
        (
            FulfillmentStatus::Shipped | FulfillmentStatus::Delivered,
            FulfillmentStatus::Returned,
        ) => Some("return_restock"),
        _ => None,
    }
}

pub fn normalize_phone(raw: &str) -> Result<String, &'static str> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    let digit_count = clean.bytes().filter(|b| b.is_ascii_digit()).count();
    if !(7..=16).contains(&digit_count) {
        return Err("Số điện thoại phải gồm 7..=16 chữ số.");
    }
    Ok(clean)
}

/// Normalizes buyer phone input into a canonical digit key (`84...` for VN mobile prefixes)
/// so `+8490...`, `008490...`, `8490...`, and `090...` map to the same customer cap key.
pub fn canonical_phone_key(raw: &str) -> String {
    let digits: String = raw
        .trim()
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(char::from)
        .collect();
    if digits.is_empty() {
        return String::new();
    }
    let stripped = if digits.starts_with("00") && digits.len() > 8 {
        &digits[2..]
    } else {
        digits.as_str()
    };
    let bytes = stripped.as_bytes();
    if bytes.len() == 10
        && bytes[0] == b'0'
        && matches!(bytes[1], b'3' | b'5' | b'7' | b'8' | b'9')
    {
        return format!("84{}", &stripped[1..]);
    }
    if bytes.len() == 12
        && stripped.starts_with("840")
        && matches!(bytes[3], b'3' | b'5' | b'7' | b'8' | b'9')
    {
        return format!("84{}", &stripped[3..]);
    }
    stripped.to_owned()
}

pub fn validate_tracking_url(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).map_err(|_| "URL theo dõi vận đơn không hợp lệ.")?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("URL theo dõi vận đơn chỉ chấp nhận http:// hoặc https://.");
    }
    Ok(parsed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShippingAddressInput {
    #[serde(default)]
    pub recipient_name: String,
    #[serde(default)]
    pub phone: String,
    pub address_line1: String,
    #[serde(default)]
    pub address_line2: Option<String>,
    #[serde(default)]
    pub ward_or_district: Option<String>,
    pub city_or_province: String,
    #[serde(default = "default_country_vn")]
    pub country_code: String,
    #[serde(default)]
    pub postal_code: Option<String>,
}

fn default_country_vn() -> String {
    "VN".to_owned()
}

impl ShippingAddressInput {
    pub fn normalize_and_validate(
        &mut self,
        fallback_name: &str,
        fallback_phone: &str,
    ) -> Result<(), &'static str> {
        self.normalize_optional_for_checkout(fallback_name, fallback_phone)?;
        self.require_physical_fields()
    }

    pub fn normalize_optional_for_checkout(
        &mut self,
        fallback_name: &str,
        fallback_phone: &str,
    ) -> Result<(), &'static str> {
        self.recipient_name = if self.recipient_name.trim().is_empty() {
            fallback_name.trim().to_owned()
        } else {
            self.recipient_name.trim().to_owned()
        };
        if self.recipient_name.is_empty() || self.recipient_name.chars().count() > 120 {
            return Err("Tên người nhận không hợp lệ.");
        }
        let raw_phone = if self.phone.trim().is_empty() {
            fallback_phone
        } else {
            &self.phone
        };
        self.phone = normalize_phone(raw_phone)?;
        self.address_line1 = self.address_line1.trim().to_owned();
        if self.address_line1.chars().count() > 200 {
            return Err("Địa chỉ giao hàng tối đa 200 ký tự.");
        }
        self.city_or_province = self.city_or_province.trim().to_owned();
        if self.city_or_province.chars().count() > 120 {
            return Err("Tỉnh/Thành phố tối đa 120 ký tự.");
        }
        let cc_raw = self.country_code.trim();
        let cc = if cc_raw.is_empty() {
            "VN".to_owned()
        } else {
            cc_raw.to_ascii_uppercase()
        };
        if cc.len() != 2 || !cc.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("Mã quốc gia ISO 2 ký tự không hợp lệ.");
        }
        self.country_code = cc;
        self.address_line2 = self
            .address_line2
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        self.ward_or_district = self
            .ward_or_district
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        self.postal_code = self
            .postal_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        Ok(())
    }

    pub fn require_physical_fields(&self) -> Result<(), &'static str> {
        if self.address_line1.is_empty() || self.address_line1.chars().count() > 200 {
            return Err("Địa chỉ giao hàng bắt buộc (tối đa 200 ký tự).");
        }
        if self.city_or_province.is_empty() || self.city_or_province.chars().count() > 120 {
            return Err("Tỉnh/Thành phố bắt buộc (tối đa 120 ký tự).");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_state_machines_and_restock() {
        assert!(validate_payment_transition(PaymentStatus::Pending, PaymentStatus::Paid).is_ok());
        assert!(
            validate_payment_transition(
                PaymentStatus::PartiallyRefunded,
                PaymentStatus::PartiallyRefunded
            )
            .is_ok()
        );
        assert!(
            validate_payment_transition(PaymentStatus::PartiallyRefunded, PaymentStatus::Refunded)
                .is_ok()
        );
        assert!(validate_payment_transition(PaymentStatus::Paid, PaymentStatus::Paid).is_err());
        assert!(
            validate_fulfillment_transition(
                FulfillmentStatus::Unfulfilled,
                FulfillmentStatus::Cancelled
            )
            .is_ok()
        );
        assert_eq!(
            can_restock_on_transition(FulfillmentStatus::Unfulfilled, FulfillmentStatus::Cancelled),
            Some("cancel_restock")
        );
        assert_eq!(
            can_restock_on_transition(FulfillmentStatus::Shipped, FulfillmentStatus::Delivered),
            None
        );
        assert!(validate_tracking_url("javascript:alert(1)").is_err());
        assert!(validate_tracking_url("https://track.example.com/123").is_ok());
        assert_eq!(canonical_phone_key("0901 234 567"), "84901234567");
        assert_eq!(canonical_phone_key("+84 901-234-567"), "84901234567");
        assert_eq!(canonical_phone_key("0084901234567"), "84901234567");
        assert_eq!(canonical_phone_key("+84 0901 234 567"), "84901234567");
        assert_eq!(canonical_phone_key("+1 (415) 555-0100"), "14155550100");
        assert_eq!(canonical_phone_key("   "), "");
    }
}
