use axum::http::header::{HeaderName, HeaderValue};

use super::*;
use crate::routes::extensions::handlers::render_trusted_layout_doc;

pub const MAX_EXTENSION_BINARY_BYTES: usize = 3 * 1024 * 1024;
const MAX_CUSTOM_HEADERS: usize = 16;
const MAX_CUSTOM_COOKIES: usize = 8;

fn is_forbidden_response_header(lower_name: &str) -> bool {
    matches!(
        lower_name,
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailers"
            | "transfer-encoding"
            | "upgrade"
            | "set-cookie"
            | "content-length"
            | "host"
            | "content-encoding"
            | "content-security-policy"
            | "content-security-policy-report-only"
    )
}

pub(super) fn is_reserved_auth_cookie(lower_name: &str) -> bool {
    let bare = lower_name
        .strip_prefix("__host-")
        .or_else(|| lower_name.strip_prefix("__secure-"))
        .unwrap_or(lower_name);
    matches!(
        bare,
        "session"
            | "od_session"
            | "opendash_session"
            | "od_csrf"
            | "od_customer_session"
            | "od_cart"
            | "od_receipt"
    )
}

fn is_forbidden_cookie_name(lower_name: &str) -> bool {
    is_reserved_auth_cookie(lower_name)
}

fn sanitize_header_value(raw: &str) -> Option<HeaderValue> {
    if raw.len() > 4096 || raw.bytes().any(|b| b < 0x20 && b != b'\t' || b == 0x7f) {
        return None;
    }
    HeaderValue::from_str(raw).ok()
}

fn apply_custom_headers(
    obj: &serde_json::Map<String, Value>,
    target: &mut HeaderMap,
) -> Result<(), Response> {
    let Some(hdr_val) = obj.get("headers") else {
        return Ok(());
    };
    let Some(hdr_map) = hdr_val.as_object() else {
        return Err(json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_headers",
            "Response headers from extension route must be a JSON object.",
        ));
    };
    if hdr_map.len() > MAX_CUSTOM_HEADERS {
        return Err(json_error_response(
            StatusCode::BAD_GATEWAY,
            "too_many_headers",
            "Extension route returned more than 16 custom headers.",
        ));
    }
    for (k, v) in hdr_map {
        let lower = k.trim().to_ascii_lowercase();
        if lower.is_empty() || is_forbidden_response_header(&lower) {
            return Err(json_error_response(
                StatusCode::BAD_GATEWAY,
                "forbidden_header",
                "Extension route attempted to set a forbidden response header.",
            ));
        }
        let Some(val_str) = v.as_str() else {
            return Err(json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_header_value",
                "Extension route header values must be strings.",
            ));
        };
        let Ok(name) = HeaderName::from_bytes(lower.as_bytes()) else {
            return Err(json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_header_name",
                "Extension route header name is invalid.",
            ));
        };
        let Some(val) = sanitize_header_value(val_str) else {
            return Err(json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_header_value",
                "Extension route header value contains disallowed characters.",
            ));
        };
        target.insert(name, val);
    }
    Ok(())
}

fn format_cookie_entry(entry: &Value) -> Result<HeaderValue, Response> {
    if let Some(raw) = entry.as_str() {
        let name = raw
            .split('=')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if name.is_empty() || is_forbidden_cookie_name(&name) {
            return Err(json_error_response(
                StatusCode::BAD_GATEWAY,
                "forbidden_cookie",
                "Extension route cannot override core CMS session cookies.",
            ));
        }
        return sanitize_header_value(raw).ok_or_else(|| {
            json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_cookie",
                "Extension route returned an invalid Set-Cookie value.",
            )
        });
    }
    let Some(map) = entry.as_object() else {
        return Err(json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_cookie",
            "Cookie entry must be a string or object.",
        ));
    };
    let name = map.get("name").and_then(Value::as_str).unwrap_or("").trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        || is_forbidden_cookie_name(&name.to_ascii_lowercase())
    {
        return Err(json_error_response(
            StatusCode::BAD_GATEWAY,
            "forbidden_cookie",
            "Cookie name is invalid or reserved by CMS auth.",
        ));
    }
    let value = map.get("value").and_then(Value::as_str).unwrap_or("");
    if value.bytes().any(|b| b <= 0x20 || b == b';' || b == 0x7f) {
        return Err(json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_cookie",
            "Cookie value contains disallowed characters.",
        ));
    }
    let path = map
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| p.starts_with('/') && !p.contains(';'))
        .unwrap_or("/");
    let mut parts = vec![format!("{name}={value}"), format!("Path={path}")];
    if let Some(age) = map
        .get("max_age")
        .or_else(|| map.get("maxAge"))
        .and_then(Value::as_i64)
    {
        parts.push(format!("Max-Age={age}"));
    }
    if map
        .get("http_only")
        .or_else(|| map.get("httpOnly"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        parts.push("HttpOnly".into());
    }
    if map.get("secure").and_then(Value::as_bool) == Some(true) {
        parts.push("Secure".into());
    }
    let same_site = match map
        .get("same_site")
        .or_else(|| map.get("sameSite"))
        .and_then(Value::as_str)
    {
        Some(s) if s.eq_ignore_ascii_case("strict") => "Strict",
        Some(s) if s.eq_ignore_ascii_case("none") => "None",
        _ => "Lax",
    };
    parts.push(format!("SameSite={same_site}"));
    sanitize_header_value(&parts.join("; ")).ok_or_else(|| {
        json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_cookie",
            "Set-Cookie header exceeds size or syntax limit.",
        )
    })
}

fn collect_set_cookies(obj: &serde_json::Map<String, Value>) -> Result<Vec<HeaderValue>, Response> {
    let raw_list = match obj.get("cookies").or_else(|| obj.get("set_cookie")) {
        None => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_cookie",
                "Extension route cookies field must be an array.",
            ));
        }
    };
    if raw_list.len() > MAX_CUSTOM_COOKIES {
        return Err(json_error_response(
            StatusCode::BAD_GATEWAY,
            "too_many_cookies",
            "Extension route returned more than 8 Set-Cookie entries.",
        ));
    }
    raw_list.iter().map(format_cookie_entry).collect()
}

fn attach_cookies(headers: &mut HeaderMap, cookies: Vec<HeaderValue>) {
    for val in cookies {
        headers.append(header::SET_COOKIE, val);
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("Invalid base64 payload length.");
    }
    let estimated = (clean.len() / 4) * 3;
    if estimated > MAX_EXTENSION_BINARY_BYTES + 3 {
        return Err("Binary payload exceeds 3 MiB limit.");
    }
    let decode_char = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(estimated);
    for (idx, chunk) in clean.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == clean.len() / 4;
        let a = decode_char(chunk[0]).ok_or("Invalid base64 byte.")?;
        let b = decode_char(chunk[1]).ok_or("Invalid base64 byte.")?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' {
                return Err("Invalid base64 padding.");
            }
            break;
        }
        let c = decode_char(chunk[2]).ok_or("Invalid base64 byte.")?;
        out.push((b << 4) | (c >> 2));
        if chunk[3] == b'=' {
            if !is_last {
                return Err("Invalid base64 padding.");
            }
            break;
        }
        let d = decode_char(chunk[3]).ok_or("Invalid base64 byte.")?;
        out.push((c << 6) | d);
    }
    if out.len() > MAX_EXTENSION_BINARY_BYTES {
        return Err("Binary payload exceeds 3 MiB limit.");
    }
    Ok(out)
}

fn is_safe_binary_mime(content_type: &str) -> bool {
    let base = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(
        base.as_str(),
        "application/pdf"
            | "application/octet-stream"
            | "text/csv"
            | "text/plain"
            | "application/json"
            | "application/xml"
            | "text/xml"
            | "image/png"
            | "image/jpeg"
            | "image/webp"
            | "image/gif"
            | "font/woff2"
            | "application/zip"
    )
}

fn format_redirect_response(
    target: &str,
    status_u16: Option<u16>,
    mut headers: HeaderMap,
) -> Response {
    let trimmed = target.trim();
    let valid_target = !trimmed.is_empty()
        && trimmed.len() <= 2048
        && !trimmed.bytes().any(|b| b < 0x20 || b == 0x7f)
        && !trimmed.to_ascii_lowercase().starts_with("javascript:")
        && ((trimmed.starts_with('/') && !trimmed.starts_with("//"))
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://"));
    let Ok(loc_val) = HeaderValue::from_str(trimmed) else {
        return json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_redirect",
            "Invalid redirect target URL.",
        );
    };
    if !valid_target {
        return json_error_response(
            StatusCode::BAD_GATEWAY,
            "invalid_redirect",
            "Redirect target must be a relative path or http(s) URL.",
        );
    }
    let code = match status_u16.unwrap_or(302) {
        c @ (301 | 302 | 303 | 307 | 308) => c,
        _ => 302,
    };
    headers.insert(header::LOCATION, loc_val);
    (
        StatusCode::from_u16(code).unwrap_or(StatusCode::FOUND),
        headers,
        axum::body::Body::empty(),
    )
        .into_response()
}

pub(super) async fn format_route_output(
    db: &SqlitePool,
    themes_root: Option<&std::path::Path>,
    output: Value,
    opts: RouteOutputOptions<'_>,
) -> Response {
    let Some(obj) = output.as_object() else {
        let bytes = serde_json::to_vec(&output).unwrap_or_else(|_| b"null".to_vec());
        if bytes.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "response_too_large",
                "Response from the extension route exceeds the 4 MiB limit.",
            );
        }
        let mut headers = no_store_nosniff_headers();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json; charset=utf-8"),
        );
        return (StatusCode::OK, headers, bytes).into_response();
    };

    let mut base_headers = no_store_nosniff_headers();
    if let Err(err_resp) = apply_custom_headers(obj, &mut base_headers) {
        return err_resp;
    }
    match collect_set_cookies(obj) {
        Ok(cookies) => attach_cookies(&mut base_headers, cookies),
        Err(err_resp) => return err_resp,
    }
    base_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );

    let raw_status = obj
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .filter(|&code| (200..=599).contains(&code));

    if let Some(redirect_url) = obj.get("redirect").and_then(Value::as_str) {
        return format_redirect_response(redirect_url, raw_status, base_headers);
    }

    let status = StatusCode::from_u16(raw_status.unwrap_or(200)).unwrap_or(StatusCode::OK);
    let has_template = obj.get("template").and_then(Value::as_str).is_some();
    let content_type =
        obj.get("content_type")
            .and_then(Value::as_str)
            .unwrap_or(if obj.contains_key("json") {
                "application/json"
            } else if obj.get("body_base64").is_some() {
                "application/octet-stream"
            } else if obj.get("body").is_some() || has_template {
                "text/html"
            } else {
                "application/json"
            });

    if let Some(b64) = obj.get("body_base64").and_then(Value::as_str) {
        if !is_safe_binary_mime(content_type) {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "unsupported_binary_mime",
                "Binary response MIME type is disallowed or unsupported.",
            );
        }
        let Ok(raw_bytes) = decode_base64(b64) else {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_binary_payload",
                "Invalid or oversized base64 payload (> 3 MiB).",
            );
        };
        let Ok(ct_val) = HeaderValue::from_str(content_type) else {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_content_type",
                "Invalid Content-Type header.",
            );
        };
        base_headers.insert(header::CONTENT_TYPE, ct_val);
        if content_type.eq_ignore_ascii_case("application/pdf") {
            base_headers
                .entry(header::CONTENT_SECURITY_POLICY)
                .or_insert_with(|| {
                    HeaderValue::from_static(
                        "default-src 'none'; script-src 'none'; object-src 'none'; base-uri 'none'",
                    )
                });
        }
        return (status, base_headers, raw_bytes).into_response();
    }

    match content_type {
        "application/json" => {
            let body_val = obj.get("json").cloned().unwrap_or(output);
            let bytes = match serde_json::to_vec(&body_val) {
                Ok(b) if b.len() <= MAX_EXTENSION_ROUTE_RESPONSE_BYTES => b,
                _ => {
                    return json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "response_too_large",
                        "JSON response from the extension route exceeds the 4 MiB limit.",
                    );
                }
            };
            base_headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json; charset=utf-8"),
            );
            (status, base_headers, bytes).into_response()
        }
        "text/plain" | "text/csv" | "application/xml" | "text/xml" => {
            let body = obj
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if body.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
                return json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "response_too_large",
                    "Text response from the extension route exceeds the 4 MiB limit.",
                );
            }
            if let Ok(ct_val) = HeaderValue::from_str(&format!("{content_type}; charset=utf-8")) {
                base_headers.insert(header::CONTENT_TYPE, ct_val);
            }
            if matches!(content_type, "application/xml" | "text/xml") {
                base_headers
                    .entry(header::CONTENT_SECURITY_POLICY)
                    .or_insert_with(|| HeaderValue::from_static("default-src 'none'; sandbox"));
            }
            (status, base_headers, body).into_response()
        }
        "text/html" if opts.allow_html_document => {
            render_trusted_layout_doc(db, themes_root, obj, status, base_headers, &opts).await
        }
        _ => json_error_response(
            StatusCode::BAD_GATEWAY,
            "unsupported_content_type",
            "Unsupported content_type for extension route.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn xml_and_pdf_extension_responses_emit_restrictive_csp() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        let policy = crate::routes::public::PublicCspPolicy::default();
        let opts = || RouteOutputOptions {
            allow_html_document: false,
            theme_layout: None,
            plugin_template_owner: None,
            plugins_root: None,
            csp_policy: &policy,
            customer: None,
            admin_frame: None,
        };
        for ct in ["application/xml", "text/xml"] {
            let resp = format_route_output(
                &pool,
                None,
                json!({ "content_type": ct, "body": "<root/>" }),
                opts(),
            )
            .await;
            assert_eq!(
                resp.headers()
                    .get(header::CONTENT_SECURITY_POLICY)
                    .and_then(|v| v.to_str().ok()),
                Some("default-src 'none'; sandbox"),
                "{ct}"
            );
        }
        let pdf_resp = format_route_output(
            &pool,
            None,
            json!({ "content_type": "application/pdf", "body_base64": "JVBERi0xLjQK" }),
            opts(),
        )
        .await;
        let pdf_csp = pdf_resp
            .headers()
            .get(header::CONTENT_SECURITY_POLICY)
            .and_then(|v| v.to_str().ok())
            .unwrap();
        assert!(pdf_csp.contains("script-src 'none'"), "{pdf_csp}");
    }
}
