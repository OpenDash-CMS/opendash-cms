//! Pinned-DNS SSRF-safe HTTPS/loopback transport and bounded streaming download
//! for `UpdatesV1` feeds and packages.

use std::{
    cmp::min,
    sync::Arc,
    time::{Duration, Instant},
};

use opendash_core::updates::{
    MAX_PLUGIN_UPDATE_ZIP_BYTES, MAX_THEME_UPDATE_ZIP_BYTES, MAX_UPDATE_INDEX_BYTES,
    MAX_UPDATE_SIG_BYTES, OfficialPackageKind, OfficialPackageReleaseV1, resolve_safe_update_url,
};
use reqwest::header::{ETAG, IF_NONE_MATCH};
use sha2::{Digest, Sha256};
use url::Url;

use super::UpdatesServiceError;
use crate::{
    cloud_library::transport::is_loopback_host,
    plugin::egress::{PinnedDnsResolver, resolve_and_pin_addrs_async},
};

pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub(crate) const INDEX_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const PACKAGE_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) enum FetchedSignedFeed {
    NotModified,
    Updated {
        raw_index: Vec<u8>,
        raw_sig: Vec<u8>,
        etag: Option<String>,
    },
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

async fn build_pinned_client(
    url: &Url,
    allow_loopback_env: bool,
    request_timeout: Duration,
    deadline: Instant,
) -> Result<reqwest::Client, UpdatesServiceError> {
    let host = url
        .host_str()
        .ok_or_else(|| {
            UpdatesServiceError::UpstreamBadGateway("Official update feed URL has no host.".into())
        })?
        .trim_start_matches('[')
        .trim_end_matches(']');
    let port = url.port_or_known_default().ok_or_else(|| {
        UpdatesServiceError::UpstreamBadGateway("Official update feed URL has invalid port.".into())
    })?;
    let allow_loopback = allow_loopback_env && is_loopback_host(url);
    if !allow_loopback && url.scheme() != "https" {
        return Err(UpdatesServiceError::DisabledOrSafeMode(
            "Official update feed URL must use HTTPS.".into(),
        ));
    }

    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(UpdatesServiceError::UpstreamTimeout(
            "Official update feed request timed out.".into(),
        ));
    }
    let dns_timeout = min(CONNECT_TIMEOUT, remaining);
    let pinned_addrs = resolve_and_pin_addrs_async(host, port, allow_loopback, dns_timeout)
        .await
        .map_err(|msg| {
            UpdatesServiceError::UpstreamBadGateway(format!(
                "Failed to resolve Official OpenDash update host: {msg}"
            ))
        })?;

    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .pool_max_idle_per_host(0)
        .connect_timeout(min(CONNECT_TIMEOUT, remaining))
        .timeout(min(request_timeout, remaining))
        .dns_resolver(Arc::new(PinnedDnsResolver::new(pinned_addrs)));
    if !allow_loopback {
        builder = builder.https_only(true);
    }
    builder.build().map_err(|_| {
        UpdatesServiceError::UpstreamBadGateway(
            "Failed to build HTTP client for Official OpenDash update host.".into(),
        )
    })
}

async fn read_response_bytes_bounded(
    mut response: reqwest::Response,
    max_bytes: usize,
    deadline: Instant,
) -> Result<Vec<u8>, UpdatesServiceError> {
    if let Some(len) = response.content_length()
        && len > max_bytes as u64
    {
        return Err(UpdatesServiceError::UpstreamBadGateway(
            "Update feed response exceeded maximum allowed size.".into(),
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
                UpdatesServiceError::UpstreamTimeout(
                    "Timed out while downloading Official OpenDash update payload.".into(),
                )
            })?
            .map_err(|_| {
                UpdatesServiceError::UpstreamBadGateway(
                    "Connection dropped while reading Official OpenDash update payload.".into(),
                )
            })?;
        let Some(chunk) = chunk_res else {
            break;
        };
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(UpdatesServiceError::UpstreamBadGateway(
                "Update feed response exceeded maximum allowed size.".into(),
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
    request_timeout: Duration,
    deadline: Instant,
) -> Result<reqwest::Response, UpdatesServiceError> {
    let client = build_pinned_client(url, allow_loopback_env, request_timeout, deadline).await?;
    let mut req = client.get(url.as_str());
    if let Some(tag) = etag {
        req = req.header(IF_NONE_MATCH, tag);
    }
    tokio::time::timeout_at(deadline.into(), req.send())
        .await
        .map_err(|_| {
            UpdatesServiceError::UpstreamTimeout(
                "Timed out connecting to Official OpenDash update host.".into(),
            )
        })?
        .map_err(|_| {
            UpdatesServiceError::UpstreamBadGateway(
                "Failed to connect to Official OpenDash update host.".into(),
            )
        })
}

pub(crate) async fn fetch_signed_feed_bytes(
    base_url: &Url,
    allow_loopback_env: bool,
    etag: Option<&str>,
    deadline: Instant,
) -> Result<FetchedSignedFeed, UpdatesServiceError> {
    let index_url = resolve_safe_update_url(base_url, "index.json")
        .map_err(|err| UpdatesServiceError::UpstreamBadGateway(err.to_string()))?;
    let resp = get_url_response(
        &index_url,
        allow_loopback_env,
        etag,
        INDEX_REQUEST_TIMEOUT,
        deadline,
    )
    .await?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(FetchedSignedFeed::NotModified);
    }
    if !resp.status().is_success() {
        return Err(UpdatesServiceError::UpstreamBadGateway(format!(
            "Update feed index returned HTTP {}.",
            resp.status().as_u16()
        )));
    }
    let next_etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let raw_index = read_response_bytes_bounded(resp, MAX_UPDATE_INDEX_BYTES, deadline).await?;

    let sig_url = resolve_safe_update_url(base_url, "index.json.sig")
        .map_err(|err| UpdatesServiceError::UpstreamBadGateway(err.to_string()))?;
    let sig_resp = get_url_response(
        &sig_url,
        allow_loopback_env,
        None,
        INDEX_REQUEST_TIMEOUT,
        deadline,
    )
    .await?;
    if !sig_resp.status().is_success() {
        return Err(UpdatesServiceError::InvalidSignature(format!(
            "Update feed signature returned HTTP {}.",
            sig_resp.status().as_u16()
        )));
    }
    let raw_sig = read_response_bytes_bounded(sig_resp, MAX_UPDATE_SIG_BYTES, deadline).await?;

    Ok(FetchedSignedFeed::Updated {
        raw_index,
        raw_sig,
        etag: next_etag,
    })
}

pub(crate) async fn fetch_verified_package_zip(
    base_url: &Url,
    allow_loopback_env: bool,
    release: &OfficialPackageReleaseV1,
    deadline: Instant,
) -> Result<Vec<u8>, UpdatesServiceError> {
    let url = resolve_safe_update_url(base_url, &release.download_url)
        .map_err(|err| UpdatesServiceError::UpstreamBadGateway(err.to_string()))?;
    let kind_cap = match release.kind {
        OfficialPackageKind::Theme => MAX_THEME_UPDATE_ZIP_BYTES,
        OfficialPackageKind::Plugin => MAX_PLUGIN_UPDATE_ZIP_BYTES,
    };
    if release.zip_size_bytes == 0 || release.zip_size_bytes > kind_cap {
        return Err(UpdatesServiceError::UpstreamBadGateway(
            "Feed package size metadata exceeds maximum ceiling.".into(),
        ));
    }
    let stream_cap = usize::try_from(min(kind_cap, release.zip_size_bytes))
        .map_err(|_| UpdatesServiceError::UpstreamBadGateway("Package ceiling overflow.".into()))?;

    let resp = get_url_response(
        &url,
        allow_loopback_env,
        None,
        PACKAGE_REQUEST_TIMEOUT,
        deadline,
    )
    .await?;
    if !resp.status().is_success() {
        return Err(UpdatesServiceError::UpstreamBadGateway(format!(
            "Package archive download returned HTTP {}.",
            resp.status().as_u16()
        )));
    }
    let bytes = read_response_bytes_bounded(resp, stream_cap, deadline).await?;
    if bytes.len() as u64 != release.zip_size_bytes
        || sha256_hex(&bytes) != release.zip_sha256
    {
        return Err(UpdatesServiceError::DigestMismatch(format!(
            "Package '{}' failed zip size or SHA-256 verification.",
            release.package_id
        )));
    }
    Ok(bytes)
}
