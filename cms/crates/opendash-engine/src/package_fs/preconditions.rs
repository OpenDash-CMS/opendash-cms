use std::{fs, path::Path};

use axum::http::{HeaderMap, header};

use crate::{
    error::{ApiError, ApiResult},
    package_fs::hash_file,
};

pub fn header_etag_eq(raw: &str, expected_hex: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed == "*" {
        return true;
    }
    let inner = trimmed
        .strip_prefix("W/")
        .unwrap_or(trimmed)
        .trim()
        .trim_matches('"');
    inner.eq_ignore_ascii_case(expected_hex)
}

pub fn check_preconditions(headers: &HeaderMap, disk_file: &Path) -> ApiResult<Option<String>> {
    let exists = match fs::symlink_metadata(disk_file) {
        Ok(m) => {
            if m.file_type().is_symlink() || !m.is_file() {
                return Err(ApiError::bad_request(
                    "Đường dẫn file theme chứa symlink không hợp lệ.",
                ));
            }
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(ApiError::internal(format!("Lỗi đọc file theme: {e}"))),
    };
    let if_match = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok());
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok());

    if exists {
        let current_hex = hash_file(disk_file)?;
        if if_none_match.is_some() && if_match.is_none() {
            return Err(ApiError::precondition_failed(
                "Tệp theme đã tồn tại trên đĩa.",
            ));
        }
        let provided = if_match.ok_or_else(|| {
            ApiError::precondition_required("Cần header If-Match với ETag hiện tại.")
        })?;
        if !header_etag_eq(provided, &current_hex) {
            return Err(ApiError::precondition_failed(
                "Tệp trên đĩa đã thay đổi (ETag mismatch).",
            ));
        }
        Ok(Some(current_hex))
    } else {
        let inm = if_none_match.ok_or_else(|| {
            if if_match.is_some() {
                ApiError::precondition_failed("Tệp theme không còn tồn tại trên đĩa.")
            } else {
                ApiError::precondition_required("Cần header If-None-Match: * khi tạo tệp mới.")
            }
        })?;
        if inm.trim() != "*" {
            return Err(ApiError::precondition_failed(
                "If-None-Match phải là * khi tạo tệp mới.",
            ));
        }
        Ok(None)
    }
}
