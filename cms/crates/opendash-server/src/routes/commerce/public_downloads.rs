use std::{net::SocketAddr, time::Duration};

use axum::{
    Extension, Json,
    body::Body,
    extract::ConnectInfo,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostBytes, HostPath},
    routes::{contact::ExpectedListenerOrigin, customer_auth::require_customer_session_with_csrf},
    storage::{
        commerce::{
            self as commerce_storage, DownloadClaimAuth, RedeemedDownloadPayload,
            parse_receipt_cookie,
        },
        customers::resolve_customer_session_from_headers,
    },
};

use super::rate_limit::{CommerceRateLimiter, admit_public_commerce_mutation};

const DOWNLOAD_RATE_WINDOW: Duration = Duration::from_secs(60);
const DOWNLOAD_RATE_MAX: usize = 60;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct DownloadClaimBody {
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    order_number: Option<String>,
    #[serde(default)]
    lookup_token: Option<String>,
}

fn rfc5987_content_disposition(filename: &str) -> String {
    let ascii: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ascii_clean = ascii.trim();
    let fallback = if ascii_clean.is_empty() {
        "download.bin"
    } else {
        ascii_clean
    };
    let mut pct = String::with_capacity(filename.len() * 3);
    for b in filename.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'.' | b'_' | b'~') {
            pct.push(char::from(*b));
        } else {
            use std::fmt::Write;
            let _ = write!(pct, "%{b:02X}");
        }
    }
    format!("attachment; filename=\"{fallback}\"; filename*=UTF-8''{pct}")
}

fn non_empty(opt: Option<String>) -> Option<String> {
    opt.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn parse_claim_body(headers: &HeaderMap, bytes: &[u8]) -> ApiResult<(DownloadClaimBody, bool)> {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if bytes.is_empty() {
        return Ok((DownloadClaimBody::default(), ct == "application/json"));
    }
    if ct == "application/json" {
        let parsed: DownloadClaimBody = serde_json::from_slice(bytes)
            .map_err(|_| ApiError::bad_request("Dữ liệu JSON tải tệp không hợp lệ."))?;
        return Ok((parsed, true));
    }
    if ct == "application/x-www-form-urlencoded" {
        let mut parsed = DownloadClaimBody::default();
        for (k, v) in url::form_urlencoded::parse(bytes) {
            match k.as_ref() {
                "token" => parsed.token = Some(v.into_owned()),
                "order_number" => parsed.order_number = Some(v.into_owned()),
                "lookup_token" => parsed.lookup_token = Some(v.into_owned()),
                _ => {}
            }
        }
        return Ok((parsed, false));
    }
    Err(ApiError::bad_request(
        "Content-Type không được hỗ trợ cho yêu cầu tải tệp.",
    ))
}

#[allow(clippy::too_many_arguments)]
pub async fn claim_download_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostPath(grant_id): HostPath<i64>,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "downloads",
        DOWNLOAD_RATE_MAX,
        DOWNLOAD_RATE_WINDOW,
    )
    .await?;

    if headers.contains_key(header::RANGE) {
        return Err(ApiError::bad_request(
            "download_range_not_supported: Không hỗ trợ Range request cho tệp tải có giới hạn lượt.",
        ));
    }

    let (body_fields, is_json_req) = parse_claim_body(&headers, &bytes)?;
    let body_tok = non_empty(body_fields.token);
    let body_ord = non_empty(body_fields.order_number);
    let body_lookup = non_empty(body_fields.lookup_token);

    let outcome = if let Some(ref tok) = body_tok {
        commerce_storage::redeem_download_grant(
            &state.db,
            grant_id,
            DownloadClaimAuth::BodyToken(tok),
        )
        .await?
    } else if let (Some(on), Some(lt)) = (body_ord.as_deref(), body_lookup.as_deref()) {
        commerce_storage::redeem_download_grant(
            &state.db,
            grant_id,
            DownloadClaimAuth::BodyOrderLookup {
                order_number: on,
                lookup_token: lt,
            },
        )
        .await?
    } else if resolve_customer_session_from_headers(&state.db, &headers)
        .await
        .is_some()
    {
        let session = require_customer_session_with_csrf(&headers, &state.db).await?;
        commerce_storage::redeem_download_grant(
            &state.db,
            grant_id,
            DownloadClaimAuth::CustomerSession(session.customer.id),
        )
        .await?
    } else if let Some((ord, tok)) = parse_receipt_cookie(&headers) {
        commerce_storage::redeem_download_grant(
            &state.db,
            grant_id,
            DownloadClaimAuth::ReceiptCookie {
                order_number: &ord,
                lookup_token: &tok,
            },
        )
        .await?
    } else {
        return Err(ApiError::not_found(
            "download_not_found: Không tìm thấy quyền tải tệp.",
        ));
    };

    match outcome {
        RedeemedDownloadPayload::InlineBlob {
            filename,
            mime_type,
            payload,
        } => {
            let mut resp = Response::new(Body::from(payload));
            *resp.status_mut() = StatusCode::OK;
            let h = resp.headers_mut();
            let ct_val = HeaderValue::from_str(&mime_type)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
            h.insert(header::CONTENT_TYPE, ct_val);
            if let Ok(cd) = HeaderValue::from_str(&rfc5987_content_disposition(&filename)) {
                h.insert(header::CONTENT_DISPOSITION, cd);
            }
            h.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            h.insert(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; sandbox"),
            );
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            );
            h.insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            h.insert(
                axum::http::HeaderName::from_static("x-robots-tag"),
                HeaderValue::from_static("noindex, nofollow"),
            );
            Ok(resp)
        }
        RedeemedDownloadPayload::ExternalUrl { url } => {
            let wants_json = is_json_req
                || headers
                    .get(header::ACCEPT)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|a| a.contains("application/json"));
            let mut resp_headers = HeaderMap::new();
            resp_headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            );
            resp_headers.insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            resp_headers.insert(
                axum::http::HeaderName::from_static("x-robots-tag"),
                HeaderValue::from_static("noindex, nofollow"),
            );
            if wants_json {
                Ok((
                    StatusCode::OK,
                    resp_headers,
                    Json(json!({ "delivery_kind": "external_url", "url": url })),
                )
                    .into_response())
            } else {
                if let Ok(loc) = HeaderValue::from_str(&url) {
                    resp_headers.insert(header::LOCATION, loc);
                }
                Ok((StatusCode::SEE_OTHER, resp_headers).into_response())
            }
        }
    }
}
