use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::valid_kebab_segment_with_limit;

pub const MAX_WISHLIST_ITEMS: usize = 100;
pub const MAX_COMPARE_ITEMS: usize = 4;
pub const MAX_BATCH_PRODUCT_IDS: usize = 24;
pub const MAX_BATCH_RAW_SEGMENTS: usize = 64;
pub const MAX_FLASH_SALE_NAME_CHARS: usize = 120;
pub const MAX_FLASH_SALE_SLUG_LEN: usize = 80;
pub const MAX_FLASH_SALE_ITEMS: usize = 200;
pub const MAX_FLASH_SALE_QUOTA: i64 = 1_000_000;
pub const FLASH_SALE_PRIORITY_MIN: i64 = -1000;
pub const FLASH_SALE_PRIORITY_MAX: i64 = 1000;
pub const FLASH_SALE_MIN_HOLD_TTL_SECS: i64 = 60;
pub const FLASH_SALE_MAX_HOLD_TTL_SECS: i64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlashSaleStatus {
    Draft,
    Active,
    Ended,
}

impl FlashSaleStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Active => "active",
            Self::Ended => "ended",
        }
    }

    pub fn from_db(raw: &str) -> Result<Self, &'static str> {
        match raw {
            "draft" => Ok(Self::Draft),
            "active" => Ok(Self::Active),
            "ended" => Ok(Self::Ended),
            _ => Err("invalid_flash_sale_status: Trạng thái Flash Sale không hợp lệ."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlashSaleItemInput {
    pub variant_id: i64,
    pub sale_price_minor: i64,
    pub quota_total: i64,
    #[serde(default)]
    pub per_customer_limit: Option<i64>,
    #[serde(default)]
    pub position: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlashSaleInput {
    pub name: String,
    pub slug: String,
    pub starts_at: String,
    pub ends_at: String,
    pub status: FlashSaleStatus,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub expected_version: Option<i64>,
    pub items: Vec<FlashSaleItemInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashSaleSummaryDto {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub starts_at: String,
    pub ends_at: String,
    pub status: String,
    pub priority: i64,
    pub version: i64,
    pub item_count: i64,
    pub total_quota: i64,
    pub total_sold: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashSaleItemDto {
    pub id: i64,
    pub flash_sale_id: i64,
    pub entry_id: i64,
    pub variant_id: i64,
    pub product_title: String,
    pub variant_title: String,
    pub sku: Option<String>,
    pub regular_price_minor: i64,
    pub regular_price_formatted: String,
    pub sale_price_minor: i64,
    pub sale_price_formatted: String,
    pub quota_total: i64,
    pub quota_sold: i64,
    pub quota_remaining: i64,
    pub per_customer_limit: Option<i64>,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashSaleDetailDto {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub starts_at: String,
    pub ends_at: String,
    pub status: String,
    pub priority: i64,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
    pub has_allocations: bool,
    pub items: Vec<FlashSaleItemDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveFlashSaleVariantDto {
    pub flash_sale_id: i64,
    pub flash_sale_item_id: i64,
    pub campaign_name: String,
    pub starts_at: String,
    pub ends_at: String,
    pub regular_price_minor: i64,
    pub regular_price_formatted: String,
    pub sale_price_minor: i64,
    pub sale_price_formatted: String,
    pub quota_total: i64,
    pub quota_sold: i64,
    pub quota_remaining: i64,
    pub per_customer_limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WishlistWriteInput {
    pub entry_id: i64,
    #[serde(default)]
    pub variant_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WishlistMergeInput {
    pub items: Vec<WishlistWriteInput>,
}

/// Normalizes campaign metadata and validates bounds without wall-clock dependencies.
pub fn validate_flash_sale_metadata(
    name: &str,
    slug: &str,
    priority: i64,
) -> Result<(String, String), &'static str> {
    let clean_name = name.trim().to_owned();
    let name_len = clean_name.chars().count();
    if name_len == 0 || name_len > MAX_FLASH_SALE_NAME_CHARS {
        return Err("invalid_flash_sale_name: Tên chiến dịch Flash Sale phải từ 1..=120 ký tự.");
    }
    let clean_slug = slug.trim().to_owned();
    if !valid_kebab_segment_with_limit(&clean_slug, MAX_FLASH_SALE_SLUG_LEN)
        || clean_slug.ends_with('-')
        || clean_slug.contains("--")
    {
        return Err(
            "invalid_flash_sale_slug: Slug Flash Sale chỉ gồm a-z, 0-9, '-' đơn và tối đa 80 ký tự.",
        );
    }
    if !(FLASH_SALE_PRIORITY_MIN..=FLASH_SALE_PRIORITY_MAX).contains(&priority) {
        return Err(
            "invalid_flash_sale_priority: Độ ưu tiên Flash Sale phải nằm trong -1000..=1000.",
        );
    }
    Ok((clean_name, clean_slug))
}

/// Validates Flash Sale line-item uniqueness, price, quota, and customer cap bounds.
pub fn validate_flash_sale_items(items: &[FlashSaleItemInput]) -> Result<(), &'static str> {
    if items.is_empty() || items.len() > MAX_FLASH_SALE_ITEMS {
        return Err("invalid_flash_sale_items: Chiến dịch cần từ 1..=200 biến thể sản phẩm.");
    }
    let mut seen = BTreeSet::new();
    for item in items {
        if item.variant_id <= 0 {
            return Err("invalid_flash_sale_variant: variant_id không hợp lệ.");
        }
        if !seen.insert(item.variant_id) {
            return Err(
                "duplicate_flash_sale_variant: Biến thể không được lặp lại trong cùng chiến dịch.",
            );
        }
        if item.sale_price_minor <= 0 {
            return Err("invalid_flash_sale_price: Giá Flash Sale phải lớn hơn 0.");
        }
        if !(1..=MAX_FLASH_SALE_QUOTA).contains(&item.quota_total) {
            return Err("invalid_flash_sale_quota: Số lượng suất Flash Sale phải từ 1..=1000000.");
        }
        if let Some(limit) = item.per_customer_limit
            && (limit <= 0 || limit > item.quota_total)
        {
            return Err(
                "invalid_flash_sale_customer_limit: Giới hạn mỗi khách phải nằm trong 1..=quota_total.",
            );
        }
        if item.position.is_some_and(|p| p < 0) {
            return Err("invalid_flash_sale_position: Thứ tự hiển thị không được âm.");
        }
    }
    Ok(())
}

/// Parses comma-separated product entry IDs while enforcing segment and unique ID limits.
pub fn parse_batch_product_ids(raw: &str) -> Result<Vec<i64>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("invalid_batch_ids: Danh sách ids không được để trống.");
    }
    let segments: Vec<&str> = trimmed.split(',').collect();
    if segments.len() > MAX_BATCH_RAW_SEGMENTS {
        return Err("invalid_batch_ids: Vượt quá 64 phân đoạn trong tham số ids.");
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for seg in segments {
        let clean = seg.trim();
        if clean.is_empty() {
            return Err("invalid_batch_ids: Tham số ids chứa phần tử rỗng.");
        }
        let Ok(id) = clean.parse::<i64>() else {
            return Err("invalid_batch_ids: Tham số ids chứa giá trị không phải số nguyên.");
        };
        if id <= 0 {
            return Err("invalid_batch_ids: Mỗi ID sản phẩm phải lớn hơn 0.");
        }
        if seen.insert(id) {
            out.push(id);
            if out.len() > MAX_BATCH_PRODUCT_IDS {
                return Err(
                    "invalid_batch_ids: Tối đa 24 ID sản phẩm duy nhất cho mỗi lượt batch.",
                );
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_flash_sale_metadata_items_and_batch_ids() {
        assert!(validate_flash_sale_metadata("Flash Weekend", "flash-weekend-2026", 10).is_ok());
        assert!(validate_flash_sale_metadata("", "flash-weekend", 0).is_err());
        assert!(validate_flash_sale_metadata("Sale", "Bad_Slug", 0).is_err());
        assert!(validate_flash_sale_metadata("Sale", "bad--slug", 0).is_err());
        assert!(validate_flash_sale_metadata("Sale", "ok-slug", 1001).is_err());

        assert_eq!(
            parse_batch_product_ids("12, 5, 12, 9").unwrap(),
            vec![12, 5, 9]
        );
        assert!(parse_batch_product_ids("").is_err());
        assert!(parse_batch_product_ids("1,,2").is_err());
        assert!(parse_batch_product_ids("0,2").is_err());
        let too_many_unique = (1..=25)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(",");
        assert!(parse_batch_product_ids(&too_many_unique).is_err());
        let too_many_segs = vec!["1"; 65].join(",");
        assert!(parse_batch_product_ids(&too_many_segs).is_err());
    }
}
