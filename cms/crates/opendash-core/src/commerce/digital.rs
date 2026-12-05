use core::net::IpAddr;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::order_rules::ShippingAddressInput;

pub const MAX_DIGITAL_FILE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_SITE_DIGITAL_BLOB_BYTES: i64 = 256 * 1024 * 1024;
pub const MAX_SAVED_CUSTOMER_ADDRESSES: usize = 10;
pub const MAX_SAVED_ADDRESSES_JSON_BYTES: usize = 12 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalDigitalFileInput {
    #[serde(default)]
    pub variant_id: Option<i64>,
    pub title: String,
    #[serde(default)]
    pub filename: Option<String>,
    pub external_url: String,
    #[serde(default)]
    pub max_downloads: Option<i64>,
    #[serde(default)]
    pub expires_days: Option<i64>,
}

impl ExternalDigitalFileInput {
    pub fn normalize_and_validate(&mut self) -> Result<(), &'static str> {
        self.title = self.title.trim().to_owned();
        if self.title.is_empty() || self.title.chars().count() > 160 {
            return Err("Tiêu đề tệp số phải từ 1..=160 ký tự.");
        }
        self.external_url = validate_external_download_url(&self.external_url)?;
        let derived = self
            .filename
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(sanitize_digital_filename)
            .unwrap_or_else(|| derive_filename_from_url(&self.external_url));
        if derived.is_empty() || derived.chars().count() > 180 {
            return Err("Tên tệp số không hợp lệ.");
        }
        self.filename = Some(derived);
        if self
            .max_downloads
            .is_some_and(|limit| !(1..=1000).contains(&limit))
        {
            return Err("Giới hạn lượt tải phải nằm trong khoảng 1..=1000.");
        }
        if self
            .expires_days
            .is_some_and(|days| !(1..=3650).contains(&days))
        {
            return Err("Thời hạn tải phải nằm trong khoảng 1..=3650 ngày.");
        }
        Ok(())
    }
}

fn is_forbidden_ip_literal(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || octets[0] == 0
                || (octets[0] == 100 && (octets[1] & 0xC0) == 64)
                || octets[0] >= 224
        }
        IpAddr::V6(v6) => {
            let segs = v6.segments();
            let is_nat64 = segs[0] == 0x0064 && segs[1] == 0xff9b;
            let is_v4_compat = segs[0..6] == [0; 6];
            let is_6to4 = segs[0] == 0x2002;
            let is_teredo = segs[0] == 0x2001 && segs[1] == 0x0000;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || is_nat64
                || is_v4_compat
                || is_6to4
                || is_teredo
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_forbidden_ip_literal(IpAddr::V4(v4)))
                || (segs[0] & 0xfe00) == 0xfc00
                || (segs[0] & 0xffc0) == 0xfe80
                || (segs[0] & 0xff00) == 0xff00
        }
    }
}

pub fn validate_external_download_url(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err("URL tải ngoài không hợp lệ.");
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| "URL tải ngoài không hợp lệ.")?;
    if parsed.scheme() != "https" {
        return Err("URL tải ngoài bắt buộc sử dụng https://.");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL tải ngoài không được chứa thông tin xác thực nhúng.");
    }
    match parsed.host() {
        Some(url::Host::Domain(domain)) => {
            let lower = domain.trim_end_matches('.').to_ascii_lowercase();
            if lower.is_empty()
                || lower == "localhost"
                || lower == "ip6-localhost"
                || lower.ends_with(".localhost")
                || lower.ends_with(".local")
                || lower.ends_with(".localdomain")
                || lower.ends_with(".internal")
            {
                return Err("URL tải ngoài không được trỏ tới host nội bộ.");
            }
            if let Ok(ip) = lower.parse::<IpAddr>() {
                if is_forbidden_ip_literal(ip) {
                    return Err("URL tải ngoài không được trỏ tới địa chỉ IP nội bộ.");
                }
            }
        }
        Some(url::Host::Ipv4(v4)) => {
            if is_forbidden_ip_literal(IpAddr::V4(v4)) {
                return Err("URL tải ngoài không được trỏ tới địa chỉ IP nội bộ.");
            }
        }
        Some(url::Host::Ipv6(v6)) => {
            if is_forbidden_ip_literal(IpAddr::V6(v6)) {
                return Err("URL tải ngoài không được trỏ tới địa chỉ IP nội bộ.");
            }
        }
        None => return Err("URL tải ngoài thiếu tên miền hợp lệ."),
    }
    Ok(parsed.to_string())
}

pub fn sanitize_digital_filename(raw: &str) -> String {
    let leaf = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = leaf
        .trim()
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != ';' && *c != '/' && *c != '\\')
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == ' ');
    let limited: String = trimmed.chars().take(180).collect();
    if limited.is_empty() {
        "download.bin".to_owned()
    } else {
        limited
    }
}

fn derive_filename_from_url(url_str: &str) -> String {
    url::Url::parse(url_str)
        .ok()
        .and_then(|u| {
            u.path_segments()
                .and_then(|mut s| s.next_back())
                .map(str::to_owned)
        })
        .map(|seg| sanitize_digital_filename(&seg))
        .unwrap_or_else(|| "download.bin".to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedCustomerAddressInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub is_default: bool,
    pub address: ShippingAddressInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCustomerAddress {
    pub id: String,
    pub label: String,
    pub is_default: bool,
    pub address: ShippingAddressInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateCustomerAddressesInput {
    pub addresses: Vec<SavedCustomerAddressInput>,
}

pub fn normalize_saved_customer_addresses(
    inputs: Vec<SavedCustomerAddressInput>,
    fallback_name: &str,
    fallback_phone: &str,
) -> Result<Vec<SavedCustomerAddress>, &'static str> {
    if inputs.len() > MAX_SAVED_CUSTOMER_ADDRESSES {
        return Err("Sổ địa chỉ chỉ lưu tối đa 10 địa chỉ.");
    }
    let default_count = inputs.iter().filter(|a| a.is_default).count();
    if default_count > 1 {
        return Err("Chỉ được chọn tối đa 1 địa chỉ mặc định.");
    }
    let mut seen_ids = BTreeSet::new();
    let mut normalized = Vec::with_capacity(inputs.len());
    for (idx, mut item) in inputs.into_iter().enumerate() {
        let label = item
            .label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Địa chỉ")
            .to_owned();
        if label.chars().count() > 64 {
            return Err("Nhãn địa chỉ tối đa 64 ký tự.");
        }
        let id = match item.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw_id) => {
                if raw_id.len() > 48
                    || !raw_id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return Err("Mã địa chỉ chỉ chấp nhận ký tự ASCII chữ, số, '-' hoặc '_'.");
                }
                raw_id.to_owned()
            }
            None => {
                let mut seq = idx + 1;
                loop {
                    let candidate = format!("addr_{seq}");
                    if !seen_ids.contains(&candidate) {
                        break candidate;
                    }
                    seq += 1;
                }
            }
        };
        if !seen_ids.insert(id.clone()) {
            return Err("Mã địa chỉ trong sổ địa chỉ bị trùng lặp.");
        }
        item.address
            .normalize_and_validate(fallback_name, fallback_phone)?;
        normalized.push(SavedCustomerAddress {
            id,
            label,
            is_default: item.is_default,
            address: item.address,
        });
    }
    let serialized =
        serde_json::to_vec(&normalized).map_err(|_| "Không thể tuần tự hóa sổ địa chỉ.")?;
    if serialized.len() > MAX_SAVED_ADDRESSES_JSON_BYTES {
        return Err("Tổng dung lượng sổ địa chỉ vượt quá giới hạn 12 KiB.");
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_external_download_url_security_boundaries() {
        assert_eq!(
            validate_external_download_url("https://cdn.example.com/files/ebook.pdf").unwrap(),
            "https://cdn.example.com/files/ebook.pdf"
        );
        assert!(validate_external_download_url("http://cdn.example.com/file.zip").is_err());
        assert!(validate_external_download_url("https://user:pass@cdn.example.com/a.zip").is_err());
        assert!(validate_external_download_url("https://localhost/secret.zip").is_err());
        assert!(validate_external_download_url("https://127.0.0.1/secret.zip").is_err());
        assert!(validate_external_download_url("https://169.254.169.254/latest").is_err());
        assert!(validate_external_download_url("https://192.168.1.5/file.zip").is_err());
        assert!(validate_external_download_url("https://[::1]/file.zip").is_err());
    }

    #[test]
    fn validates_saved_customer_addresses_limits() {
        let mk = |is_default| SavedCustomerAddressInput {
            id: None,
            label: Some("Home".to_owned()),
            is_default,
            address: ShippingAddressInput {
                recipient_name: "An".to_owned(),
                phone: "0901234567".to_owned(),
                address_line1: "123 Le Loi".to_owned(),
                address_line2: None,
                ward_or_district: Some("Ben Thanh".to_owned()),
                city_or_province: "Ho Chi Minh".to_owned(),
                country_code: "vn".to_owned(),
                postal_code: None,
            },
        };
        let ok = normalize_saved_customer_addresses(vec![mk(true), mk(false)], "", "").unwrap();
        assert_eq!(ok.len(), 2);
        assert_eq!(ok[0].address.country_code, "VN");
        assert!(normalize_saved_customer_addresses(vec![mk(true), mk(true)], "", "").is_err());
        let eleven: Vec<_> = (0..11).map(|_| mk(false)).collect();
        assert!(normalize_saved_customer_addresses(eleven, "", "").is_err());
    }
}
