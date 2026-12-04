//! Pure Google Apps Script Web App validation, redirect host classification,
//! response parsing, and spreadsheet formula-injection neutralization.

use serde_json::Value;
use url::Url;

pub const MAX_APPS_SCRIPT_URL_BYTES: usize = 512;
pub const MAX_APPS_SCRIPT_REDIRECT_URL_BYTES: usize = 4096;
pub const MAX_SHEET_NAME_CHARS: usize = 100;
pub const MAX_SHEET_SHARED_SECRET_BYTES: usize = 1024;
pub const MAX_SHEET_ATTEMPTS: i64 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppsScriptRedirectTarget {
    /// Official Apps Script `ContentService` echo host; safe for 1 bounded GET without secrets.
    ContentEcho(String),
    /// Google authentication redirect; deployment likely lacks "Who has access: Anyone".
    AuthWall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsScriptResponseClass {
    Ok,
    InvalidSecret,
    Rejected,
    HtmlOrNonJsonError,
}

/// Validates and canonicalizes a Google Apps Script Web App URL:
/// strictly `https://script.google.com/macros/s/<deployment_id>/exec`.
pub fn validate_apps_script_webhook_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_APPS_SCRIPT_URL_BYTES
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b < 0x20 || b == 0x7f)
    {
        return Err("URL Google Apps Script Web App không hợp lệ.".to_string());
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| "URL Google Apps Script Web App không hợp lệ.".to_string())?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(
            "URL Web App phải dùng https://script.google.com/macros/s/<ID>/exec và không chứa query/fragment/credentials."
                .to_string(),
        );
    }
    let Some(host) = parsed.host_str() else {
        return Err("URL Google Apps Script thiếu tên miền.".to_string());
    };
    if !host.eq_ignore_ascii_case("script.google.com") {
        return Err("Chỉ chấp nhận URL thuộc tên miền script.google.com.".to_string());
    }
    let path = parsed.path();
    let Some(middle) = path
        .strip_prefix("/macros/s/")
        .and_then(|rest| rest.strip_suffix("/exec"))
    else {
        return Err("Đường dẫn Web App phải có dạng /macros/s/<deployment_id>/exec.".to_string());
    };
    if !(20..=200).contains(&middle.len())
        || !middle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("Mã triển khai Google Apps Script không hợp lệ.".to_string());
    }
    Ok(format!("https://script.google.com/macros/s/{middle}/exec"))
}

/// Validates an HTTP `Location` redirect header returned by `script.google.com`.
pub fn validate_apps_script_redirect_url(raw: &str) -> Result<AppsScriptRedirectTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_APPS_SCRIPT_REDIRECT_URL_BYTES
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b < 0x20 || b == 0x7f)
    {
        return Err("Header Location chuyển hướng không hợp lệ.".to_string());
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| "URL chuyển hướng của Google Apps Script không hợp lệ.".to_string())?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || parsed.fragment().is_some()
    {
        return Err("URL chuyển hướng của Google Apps Script không an toàn.".to_string());
    }
    let Some(host) = parsed.host_str() else {
        return Err("URL chuyển hướng thiếu tên miền.".to_string());
    };
    if host.eq_ignore_ascii_case("script.googleusercontent.com") {
        return Ok(AppsScriptRedirectTarget::ContentEcho(parsed.into()));
    }
    if host.eq_ignore_ascii_case("accounts.google.com") {
        return Ok(AppsScriptRedirectTarget::AuthWall);
    }
    Err("Host chuyển hướng của Google Apps Script không hợp lệ.".to_string())
}

/// Validates an optional Google Sheet tab name (`""` selects the first active tab).
pub fn validate_sheet_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_SHEET_NAME_CHARS {
        return Err("Tên tab Google Sheet tối đa 100 ký tự.".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
    {
        return Err("Tên tab Google Sheet chứa ký tự không hợp lệ (\\ / ? * [ ] :).".to_string());
    }
    Ok(trimmed.to_string())
}

/// Validates a Google Apps Script shared secret (untrimmed, bounded UTF-8 without control chars).
pub fn validate_sheet_shared_secret(raw: &str) -> Result<String, String> {
    if raw.is_empty()
        || raw.len() > MAX_SHEET_SHARED_SECRET_BYTES
        || raw.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err(
            "Shared secret không hợp lệ (1..=1024 byte, không chứa ký tự điều khiển).".to_string(),
        );
    }
    Ok(raw.to_string())
}

/// Shared predicate for CSV and Google Sheets spreadsheet formula neutralization.
pub fn needs_formula_prefix(val: &str) -> bool {
    val.starts_with(['\t', '\r', '\n'])
        || val
            .trim_start()
            .starts_with(['=', '+', '-', '@', '\t', '\r', '\n'])
}

/// Neutralizes spreadsheet formula evaluation triggers without adding CSV quote wrapping.
pub fn neutralize_spreadsheet_cell(val: &str) -> String {
    if needs_formula_prefix(val) {
        format!("'{val}")
    } else {
        val.to_string()
    }
}

/// Classifies the bounded HTTP 200 response body returned by Apps Script `ContentService`.
pub fn parse_apps_script_json_outcome(body: &[u8]) -> AppsScriptResponseClass {
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(body) else {
        return AppsScriptResponseClass::HtmlOrNonJsonError;
    };
    match map.get("ok").and_then(Value::as_bool) {
        Some(true) => AppsScriptResponseClass::Ok,
        Some(false) => {
            let err = map.get("error").and_then(Value::as_str).unwrap_or("");
            if matches!(err, "unauthorized" | "invalid_secret") {
                AppsScriptResponseClass::InvalidSecret
            } else {
                AppsScriptResponseClass::Rejected
            }
        }
        None => AppsScriptResponseClass::Rejected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_url_validation_and_normalization() {
        let ok = validate_apps_script_webhook_url(
            "  HTTPS://Script.Google.COM/macros/s/AKfycbz1234567890_abc-DEF/exec  ",
        )
        .unwrap();
        assert_eq!(
            ok,
            "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec"
        );

        for bad in [
            "",
            "http://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec",
            "https://evil.example.com/macros/s/AKfycbz1234567890_abc-DEF/exec",
            "https://user:pass@script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec",
            "https://script.google.com:8443/macros/s/AKfycbz1234567890_abc-DEF/exec",
            "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec?secret=1",
            "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec#frag",
            "https://script.google.com/macros/s/short/exec",
            "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/dev",
            "https://script.google.com/a/macros/example.com/s/AKfycbz1234567890_abc-DEF/exec",
        ] {
            assert!(validate_apps_script_webhook_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn redirect_validation_cases() {
        let echo = validate_apps_script_redirect_url(
            "https://script.googleusercontent.com/macros/echo?user_content_key=abc&lib=xyz",
        )
        .unwrap();
        assert!(matches!(echo, AppsScriptRedirectTarget::ContentEcho(_)));

        let auth = validate_apps_script_redirect_url(
            "https://accounts.google.com/ServiceLogin?continue=https://script.google.com",
        )
        .unwrap();
        assert_eq!(auth, AppsScriptRedirectTarget::AuthWall);

        for bad in [
            "",
            "http://script.googleusercontent.com/macros/echo?a=1",
            "https://script.googleusercontent.com:444/macros/echo",
            "https://script.googleusercontent.com/macros/echo#frag",
            "https://127.0.0.1/steal",
            "https://evil.example.com/echo",
        ] {
            assert!(validate_apps_script_redirect_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sheet_name_secret_and_formula_neutralization() {
        assert_eq!(validate_sheet_name("  Leads  ").unwrap(), "Leads");
        assert_eq!(validate_sheet_name("").unwrap(), "");
        for bad_tab in [
            "Lead/1", "Lead\\1", "Lead?1", "Lead*1", "Lead[1]", "Lead:1", "a\nb",
        ] {
            assert!(validate_sheet_name(bad_tab).is_err(), "{bad_tab}");
        }

        assert_eq!(
            validate_sheet_shared_secret(" s3cr3t ").unwrap(),
            " s3cr3t "
        );
        assert!(validate_sheet_shared_secret("").is_err());
        assert!(validate_sheet_shared_secret("bad\nline").is_err());
        assert!(validate_sheet_shared_secret(&"a".repeat(1025)).is_err());

        assert_eq!(neutralize_spreadsheet_cell("=SUM(1,2)"), "'=SUM(1,2)");
        assert_eq!(neutralize_spreadsheet_cell(" +1-2"), "' +1-2");
        assert_eq!(neutralize_spreadsheet_cell("@cmd"), "'@cmd");
        assert_eq!(neutralize_spreadsheet_cell("-100"), "'-100");
        assert_eq!(neutralize_spreadsheet_cell("\t=1"), "'\t=1");
        assert_eq!(neutralize_spreadsheet_cell("Normal, text"), "Normal, text");
    }

    #[test]
    fn json_response_classification() {
        assert_eq!(
            parse_apps_script_json_outcome(br#"{"ok":true,"submission_id":1}"#),
            AppsScriptResponseClass::Ok
        );
        assert_eq!(
            parse_apps_script_json_outcome(br#"{"ok":false,"error":"invalid_secret"}"#),
            AppsScriptResponseClass::InvalidSecret
        );
        assert_eq!(
            parse_apps_script_json_outcome(br#"{"ok":false,"error":"unauthorized"}"#),
            AppsScriptResponseClass::InvalidSecret
        );
        assert_eq!(
            parse_apps_script_json_outcome(br#"{"ok":false,"error":"sheet_not_found"}"#),
            AppsScriptResponseClass::Rejected
        );
        assert_eq!(
            parse_apps_script_json_outcome(br#"{"status":"unknown"}"#),
            AppsScriptResponseClass::Rejected
        );
        assert_eq!(
            parse_apps_script_json_outcome(b"<!DOCTYPE html><html>Sign in</html>"),
            AppsScriptResponseClass::HtmlOrNonJsonError
        );
    }
}
