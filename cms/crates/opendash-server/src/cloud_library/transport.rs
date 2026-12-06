//! Pinned-DNS SSRF-safe HTTPS/loopback HTTP transport and SHA-256 verification
//! for fetching Cloud Template Library catalog, packages, and image assets.

use std::{
    cmp::min,
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::http::StatusCode;
use opendash_core::cloud_library::{
    CloudCatalogIndexV1, CloudLibraryError, CloudTemplatePackageRawV1, CloudTemplatePackageV1,
    MAX_CLOUD_INDEX_BYTES, MAX_CLOUD_ITEM_BYTES, parse_template_package,
    resolve_safe_cloud_asset_url, valid_sha256_hex, validate_catalog_index,
};
use reqwest::header::{ETAG, IF_NONE_MATCH};
use sha2::{Digest, Sha256};
use url::Url;

use crate::{
    error::{ApiError, ApiResult},
    media::MAX_MEDIA_BYTES,
    plugin::egress::{PinnedDnsResolver, resolve_and_pin_addrs_async},
};

pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub(crate) const PER_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const TOTAL_IMPORT_TIMEOUT: Duration = Duration::from_secs(45);

pub(crate) enum FetchedIndex {
    NotModified,
    Updated {
        index: CloudCatalogIndexV1,
        etag: Option<String>,
    },
}

pub(crate) enum FetchPackageOutcome {
    Ready(Box<CloudTemplatePackageV1>),
    DigestMismatch,
}

pub(crate) fn is_loopback_host(url: &Url) -> bool {
    let Some(raw) = url.host_str() else {
        return false;
    };
    let host = raw.trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub(crate) fn map_cloud_library_error(err: CloudLibraryError) -> ApiError {
    match err {
        CloudLibraryError::RequiresNewerCms(_) => {
            ApiError::unprocessable("This cloud template requires a newer version of OpenDash CMS.")
        }
        CloudLibraryError::UnsafeAssetUrl => {
            ApiError::unprocessable("Cloud Library URL is outside the configured trusted origin.")
        }
        CloudLibraryError::InvalidBlockId(_) | CloudLibraryError::ForbiddenBlock(_) => {
            ApiError::unprocessable(
                "This cloud template contains blocks or schema fields not supported by this site.",
            )
        }
        CloudLibraryError::InvalidAssetKey(_)
        | CloudLibraryError::DuplicateAssetKey(_)
        | CloudLibraryError::InvalidAssetMimeType(_)
        | CloudLibraryError::MissingReferencedAsset(_)
        | CloudLibraryError::LeakedLocalMediaId(_)
        | CloudLibraryError::UnresolvedMediaPlaceholder(_)
        | CloudLibraryError::TooManyAssets => {
            ApiError::unprocessable("Cloud template contains invalid or unmapped media assets.")
        }
        CloudLibraryError::InvalidSchemaVersion(_)
        | CloudLibraryError::TooManyItems
        | CloudLibraryError::DuplicateSlug(_)
        | CloudLibraryError::InvalidSlug
        | CloudLibraryError::InvalidTitle
        | CloudLibraryError::InvalidCategory
        | CloudLibraryError::TooManyTags
        | CloudLibraryError::InvalidDescription
        | CloudLibraryError::EmptyDocument
        | CloudLibraryError::InvalidDocumentAst(_)
        | CloudLibraryError::InvalidSha256
        | CloudLibraryError::InvalidSemver => ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        ),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

async fn build_pinned_client(
    url: &Url,
    allow_loopback_env: bool,
    deadline: Instant,
) -> ApiResult<reqwest::Client> {
    let host = url
        .host_str()
        .ok_or_else(|| {
            ApiError::service_unavailable("Cloud Library base URL is invalid or must use HTTPS.")
        })?
        .trim_start_matches('[')
        .trim_end_matches(']');
    let port = url.port_or_known_default().ok_or_else(|| {
        ApiError::service_unavailable("Cloud Library base URL is invalid or must use HTTPS.")
    })?;
    let allow_loopback = allow_loopback_env && is_loopback_host(url);
    if !allow_loopback && url.scheme() != "https" {
        return Err(ApiError::service_unavailable(
            "Cloud Library base URL is invalid or must use HTTPS.",
        ));
    }

    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(ApiError(
            StatusCode::GATEWAY_TIMEOUT,
            "Cloud template import timed out.".into(),
        ));
    }
    let dns_timeout = min(CONNECT_TIMEOUT, remaining);
    let pinned_addrs = resolve_and_pin_addrs_async(host, port, allow_loopback, dns_timeout)
        .await
        .map_err(|msg| {
            if msg.contains("permission_denied") {
                ApiError::unprocessable(
                    "Cloud Library URL resolves to a forbidden network address.",
                )
            } else {
                ApiError(
                    StatusCode::BAD_GATEWAY,
                    "Failed to connect to the Cloud Template Library.".into(),
                )
            }
        })?;

    let timeout = min(PER_REQUEST_TIMEOUT, remaining);
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .pool_max_idle_per_host(0)
        .connect_timeout(min(CONNECT_TIMEOUT, remaining))
        .timeout(timeout)
        .dns_resolver(Arc::new(PinnedDnsResolver::new(pinned_addrs)));
    if !allow_loopback {
        builder = builder.https_only(true);
    }
    builder.build().map_err(|_| {
        ApiError(
            StatusCode::BAD_GATEWAY,
            "Failed to connect to the Cloud Template Library.".into(),
        )
    })
}

async fn read_response_bytes_bounded(
    mut response: reqwest::Response,
    max_bytes: usize,
    deadline: Instant,
) -> ApiResult<Vec<u8>> {
    if let Some(len) = response.content_length()
        && len > max_bytes as u64
    {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library response exceeded the size limit.".into(),
        ));
    }
    let mut buf = Vec::with_capacity(
        response
            .content_length()
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or(0)
            .min(64 * 1024),
    );
    loop {
        let chunk_res = tokio::time::timeout_at(deadline.into(), response.chunk())
            .await
            .map_err(|_| {
                ApiError(
                    StatusCode::GATEWAY_TIMEOUT,
                    "Cloud template import timed out.".into(),
                )
            })?
            .map_err(|_| {
                ApiError(
                    StatusCode::BAD_GATEWAY,
                    "Failed to connect to the Cloud Template Library.".into(),
                )
            })?;
        let Some(chunk) = chunk_res else {
            break;
        };
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "The Cloud Template Library response exceeded the size limit.".into(),
            ));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

async fn get_url_response(
    url: &Url,
    allow_loopback_env: bool,
    etag: Option<&str>,
    deadline: Instant,
) -> ApiResult<reqwest::Response> {
    let client = build_pinned_client(url, allow_loopback_env, deadline).await?;
    let mut req = client.get(url.as_str());
    if let Some(tag) = etag {
        req = req.header(IF_NONE_MATCH, tag);
    }
    tokio::time::timeout_at(deadline.into(), req.send())
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::GATEWAY_TIMEOUT,
                "Cloud template import timed out.".into(),
            )
        })?
        .map_err(|_| {
            ApiError(
                StatusCode::BAD_GATEWAY,
                "Failed to connect to the Cloud Template Library.".into(),
            )
        })
}

pub(crate) async fn fetch_catalog_index(
    base_url: &Url,
    allow_loopback_env: bool,
    etag: Option<&str>,
    deadline: Instant,
) -> ApiResult<FetchedIndex> {
    let url =
        resolve_safe_cloud_asset_url(base_url, "index.json").map_err(map_cloud_library_error)?;
    let resp = get_url_response(&url, allow_loopback_env, etag, deadline).await?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(FetchedIndex::NotModified);
    }
    if !resp.status().is_success() {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        ));
    }
    let next_etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = read_response_bytes_bounded(resp, MAX_CLOUD_INDEX_BYTES, deadline).await?;
    let index: CloudCatalogIndexV1 = serde_json::from_slice(&bytes).map_err(|_| {
        ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        )
    })?;
    validate_catalog_index(&index).map_err(map_cloud_library_error)?;
    Ok(FetchedIndex::Updated {
        index,
        etag: next_etag,
    })
}

pub(crate) async fn fetch_template_package(
    base_url: &Url,
    allow_loopback_env: bool,
    item_url: &str,
    expected_sha256: &str,
    current_cms_version: &str,
    deadline: Instant,
) -> ApiResult<FetchPackageOutcome> {
    if !valid_sha256_hex(expected_sha256) {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        ));
    }
    let url = resolve_safe_cloud_asset_url(base_url, item_url).map_err(map_cloud_library_error)?;
    let resp = get_url_response(&url, allow_loopback_env, None, deadline).await?;
    if !resp.status().is_success() {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        ));
    }
    let bytes = read_response_bytes_bounded(resp, MAX_CLOUD_ITEM_BYTES, deadline).await?;
    if sha256_hex(&bytes) != expected_sha256 {
        return Ok(FetchPackageOutcome::DigestMismatch);
    }
    let raw: CloudTemplatePackageRawV1 = serde_json::from_slice(&bytes).map_err(|_| {
        ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        )
    })?;
    let pkg = parse_template_package(raw, current_cms_version).map_err(map_cloud_library_error)?;
    for asset in &pkg.assets {
        resolve_safe_cloud_asset_url(base_url, &asset.url).map_err(map_cloud_library_error)?;
    }
    Ok(FetchPackageOutcome::Ready(Box::new(pkg)))
}

pub(crate) async fn fetch_asset_bytes(
    base_url: &Url,
    allow_loopback_env: bool,
    asset_url: &str,
    expected_raw_sha256: &str,
    deadline: Instant,
) -> ApiResult<Vec<u8>> {
    if !valid_sha256_hex(expected_raw_sha256) {
        return Err(ApiError::unprocessable(
            "Cloud template contains invalid or unmapped media assets.",
        ));
    }
    let url = resolve_safe_cloud_asset_url(base_url, asset_url).map_err(map_cloud_library_error)?;
    let resp = get_url_response(&url, allow_loopback_env, None, deadline).await?;
    if !resp.status().is_success() {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library returned an invalid response.".into(),
        ));
    }
    let bytes = read_response_bytes_bounded(resp, MAX_MEDIA_BYTES, deadline).await?;
    if sha256_hex(&bytes) != expected_raw_sha256 {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "The Cloud Template Library response did not match its expected SHA-256 digest.".into(),
        ));
    }
    Ok(bytes)
}
