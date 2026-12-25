use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use image::ImageFormat;
use opendash_core::import::{ImportWarningItem, ImportWarningSeverity, WxrAttachmentRecord};
use reqwest::header::{ACCEPT, LOCATION, USER_AGENT};
use tokio::sync::watch;
use url::Url;

use crate::error::ApiError;
use crate::media::{MAX_MEDIA_BYTES, MediaStore, upload_image_bytes_for_host};
use crate::operations::SiteCoordinator;
use crate::plugin::egress::{
    PinnedDnsResolver, is_forbidden_internal_path, resolve_and_pin_addrs_async,
};
use crate::storage::data_import::{
    ScopeSourceMap, is_active_image_asset, is_import_job_cancel_requested, media_external_id,
    push_warning_capped, record_media_source_map_entry, sha256_hex_bytes,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECT_HOPS: usize = 3;
pub const MAX_FETCHES_PER_JOB: usize = 2_000;
const MAX_BYTES_PER_JOB: usize = 1024 * 1024 * 1024;
const MAX_CONSECUTIVE_HOST_TIMEOUTS: usize = 5;

pub struct SideloadContext {
    pub db: sqlx::SqlitePool,
    pub media_store: Arc<MediaStore>,
    pub coordinator: Arc<SiteCoordinator>,
    pub job_id: String,
    pub source_kind: String,
    pub source_scope: String,
    pub target_locale: String,
    pub max_fetches: usize,
    pub allow_loopback: bool,
    pub allow_external_hosts: bool,
    pub allowed_hosts: HashSet<String>,
    pub url_cache: BTreeMap<String, String>,
    pub failed_urls: HashSet<String>,
    pub total_fetches: usize,
    pub total_bytes: usize,
    pub host_consecutive_timeouts: HashMap<String, usize>,
    pub downloaded_count: usize,
    pub reused_count: usize,
    pub failed_count: usize,
}

impl SideloadContext {
    pub fn build_allowed_hosts(
        base_site_url: Option<&str>,
        attachments: &BTreeMap<String, WxrAttachmentRecord>,
    ) -> HashSet<String> {
        let mut hosts = HashSet::new();
        if let Some(base) = base_site_url
            && let Ok(parsed) = Url::parse(base)
            && let Some(host) = parsed.host_str()
        {
            hosts.insert(host.to_ascii_lowercase());
        }
        for att in attachments.values() {
            if let Ok(parsed) = Url::parse(&att.url)
                && let Some(host) = parsed.host_str()
            {
                hosts.insert(host.to_ascii_lowercase());
            }
        }
        hosts
    }

    pub async fn resolve_or_sideload(
        &mut self,
        raw_url: &str,
        title_hint: Option<&str>,
        alt_hint: Option<&str>,
        ext_id: &str,
        source_map: &mut ScopeSourceMap,
        warnings: &mut Vec<ImportWarningItem>,
        warnings_total: &mut usize,
        shutdown_rx: &watch::Receiver<bool>,
    ) -> Option<String> {
        let canonical = normalize_candidate_url(raw_url)?;
        if let Some(mid) = self.url_cache.get(&canonical) {
            self.reused_count += 1;
            return Some(mid.clone());
        }
        if self.failed_urls.contains(&canonical) {
            return None;
        }

        let map_key = media_external_id(&canonical);
        if let Some(mapped_mid) = source_map.media.get(&map_key)
            && is_active_image_asset(&self.db, mapped_mid)
                .await
                .unwrap_or(false)
        {
            self.url_cache.insert(canonical, mapped_mid.clone());
            self.reused_count += 1;
            return Some(mapped_mid.clone());
        }

        if let Err((code, msg)) = self.check_url_policy(&canonical) {
            self.failed_urls.insert(canonical);
            self.failed_count += 1;
            emit_media_warn(warnings, warnings_total, &code, ext_id, &msg);
            return None;
        }

        if *shutdown_rx.borrow()
            || is_import_job_cancel_requested(&self.db, &self.job_id)
                .await
                .unwrap_or(false)
        {
            return None;
        }

        if self.total_fetches >= self.max_fetches || self.total_bytes >= MAX_BYTES_PER_JOB {
            self.failed_urls.insert(canonical);
            self.failed_count += 1;
            emit_media_warn(
                warnings,
                warnings_total,
                "media_job_quota_exceeded",
                ext_id,
                "Job media fetch quota reached; remaining images left unimported.",
            );
            return None;
        }

        let host_key = Url::parse(&canonical)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
            .unwrap_or_default();
        if self
            .host_consecutive_timeouts
            .get(&host_key)
            .copied()
            .unwrap_or(0)
            >= MAX_CONSECUTIVE_HOST_TIMEOUTS
        {
            self.failed_urls.insert(canonical);
            self.failed_count += 1;
            emit_media_warn(
                warnings,
                warnings_total,
                "media_host_circuit_open",
                ext_id,
                &format!("Skipped '{host_key}' after consecutive fetch timeouts."),
            );
            return None;
        }

        self.total_fetches += 1;
        let fetched = match fetch_image_with_ssrf_pinning(
            &canonical,
            self.allow_loopback,
            self.allow_external_hosts,
            &self.allowed_hosts,
        )
        .await
        {
            Ok(bytes) => {
                self.host_consecutive_timeouts.remove(&host_key);
                bytes
            }
            Err(FetchError::Timeout(msg)) => {
                let count = self.host_consecutive_timeouts.entry(host_key).or_insert(0);
                *count += 1;
                self.failed_urls.insert(canonical);
                self.failed_count += 1;
                emit_media_warn(
                    warnings,
                    warnings_total,
                    "media_fetch_timeout",
                    ext_id,
                    &msg,
                );
                return None;
            }
            Err(FetchError::Other(code, msg)) => {
                self.failed_urls.insert(canonical);
                self.failed_count += 1;
                emit_media_warn(warnings, warnings_total, &code, ext_id, &msg);
                return None;
            }
        };

        self.total_bytes = self.total_bytes.saturating_add(fetched.len());
        let Some(sniffed_mime) = sniff_supported_image_mime(&fetched) else {
            self.failed_urls.insert(canonical.clone());
            self.failed_count += 1;
            emit_media_warn(
                warnings,
                warnings_total,
                "media_unsupported_format",
                ext_id,
                &format!(
                    "Skipped unsupported media format at {canonical} (only JPEG, PNG, WebP allowed)."
                ),
            );
            return None;
        };

        let sha = sha256_hex_bytes(&fetched);
        if let Ok(Some(existing_mid)) =
            crate::storage::hub::find_active_image_by_sha256(&self.db, &sha).await
        {
            if let Some(lease) = acquire_sideload_lease(&self.coordinator, shutdown_rx).await {
                let _ = record_media_source_map_entry(
                    &lease,
                    &self.db,
                    &self.source_kind,
                    &self.source_scope,
                    &self.target_locale,
                    &map_key,
                    &existing_mid,
                    None,
                    &self.job_id,
                )
                .await;
            }
            source_map.media.insert(map_key, existing_mid.clone());
            self.url_cache.insert(canonical, existing_mid.clone());
            self.reused_count += 1;
            return Some(existing_mid);
        }

        let filename_hint = Url::parse(&canonical)
            .ok()
            .and_then(|u| {
                u.path_segments()
                    .and_then(|mut segs| segs.next_back().map(str::to_owned))
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "imported-image".to_owned());

        let asset = loop {
            if *shutdown_rx.borrow() {
                return None;
            }
            match upload_image_bytes_for_host(
                &self.db,
                &self.media_store,
                &self.coordinator,
                fetched.clone(),
                sniffed_mime,
                &filename_hint,
                title_hint,
                alt_hint,
                false,
            )
            .await
            {
                Ok(asset) => break asset,
                Err(ApiError(StatusCode::SERVICE_UNAVAILABLE, _)) => {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Err(err) => {
                    self.failed_urls.insert(canonical.clone());
                    self.failed_count += 1;
                    emit_media_warn(
                        warnings,
                        warnings_total,
                        "media_ingest_failed",
                        ext_id,
                        &format!("Could not decode/store image {canonical}: {}", err.1),
                    );
                    return None;
                }
            }
        };

        if let Some(lease) = acquire_sideload_lease(&self.coordinator, shutdown_rx).await {
            let _ = record_media_source_map_entry(
                &lease,
                &self.db,
                &self.source_kind,
                &self.source_scope,
                &self.target_locale,
                &map_key,
                &asset.id,
                Some(&self.job_id),
                &self.job_id,
            )
            .await;
        }
        source_map.media.insert(map_key, asset.id.clone());
        self.url_cache.insert(canonical, asset.id.clone());
        self.downloaded_count += 1;
        Some(asset.id)
    }

    fn check_url_policy(&self, raw: &str) -> Result<(), (String, String)> {
        let parsed = Url::parse(raw).map_err(|_| {
            (
                "media_invalid_url".to_owned(),
                format!("Invalid image URL: {raw}"),
            )
        })?;
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.fragment().is_some()
        {
            return Err((
                "media_ssrf_blocked".to_owned(),
                format!("Blocked unsafe media URL: {raw}"),
            ));
        }
        if self.allow_external_hosts && !self.allow_loopback {
            let port = parsed.port_or_known_default().unwrap_or(0);
            if !matches!(port, 80 | 443) {
                return Err((
                    "media_ssrf_blocked".to_owned(),
                    format!("Blocked non-standard remote media port ({port}) on URL: {raw}"),
                ));
            }
        }
        if is_forbidden_internal_path(parsed.path()) {
            return Err((
                "media_ssrf_blocked".to_owned(),
                format!("Blocked forbidden internal path on media URL: {raw}"),
            ));
        }
        let host = parsed
            .host_str()
            .map(|h| h.to_ascii_lowercase())
            .ok_or_else(|| ("media_invalid_url".to_owned(), "Missing host".to_owned()))?;
        if !is_host_allowed(&host, self.allow_external_hosts, &self.allowed_hosts) {
            return Err((
                "media_external_host_skipped".to_owned(),
                format!("Skipped external image host '{host}' (sideload_external_images=false)."),
            ));
        }
        Ok(())
    }
}

enum FetchError {
    Timeout(String),
    Other(String, String),
}

async fn fetch_image_with_ssrf_pinning(
    start_url: &str,
    allow_loopback: bool,
    allow_external_hosts: bool,
    allowed_hosts: &HashSet<String>,
) -> Result<Vec<u8>, FetchError> {
    let mut current = Url::parse(start_url)
        .map_err(|_| FetchError::Other("media_invalid_url".into(), "Invalid URL".into()))?;

    for hop in 0..=MAX_REDIRECT_HOPS {
        if !matches!(current.scheme(), "http" | "https")
            || !current.username().is_empty()
            || current.password().is_some()
            || current.fragment().is_some()
            || is_forbidden_internal_path(current.path())
        {
            return Err(FetchError::Other(
                "media_ssrf_blocked".into(),
                format!("Blocked unsafe redirect target: {current}"),
            ));
        }
        let host = current
            .host_str()
            .map(|h| h.to_ascii_lowercase())
            .ok_or_else(|| FetchError::Other("media_invalid_url".into(), "Missing host".into()))?;
        if hop > 0 && !is_host_allowed(&host, allow_external_hosts, allowed_hosts) {
            return Err(FetchError::Other(
                "media_external_host_skipped".into(),
                format!("Redirected to disallowed external host '{host}'."),
            ));
        }
        let port = current
            .port_or_known_default()
            .ok_or_else(|| FetchError::Other("media_invalid_url".into(), "Invalid port".into()))?;
        if allow_external_hosts && !allow_loopback && !matches!(port, 80 | 443) {
            return Err(FetchError::Other(
                "media_ssrf_blocked".into(),
                format!("Blocked non-standard redirect port {port} on {current}"),
            ));
        }

        let pinned = resolve_and_pin_addrs_async(&host, port, allow_loopback, CONNECT_TIMEOUT)
            .await
            .map_err(|msg| FetchError::Other("media_ssrf_blocked".into(), msg))?;

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .pool_max_idle_per_host(0)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TRANSFER_TIMEOUT)
            .dns_resolver(Arc::new(PinnedDnsResolver::new(pinned)))
            .build()
            .map_err(|e| {
                FetchError::Other("media_fetch_failed".into(), format!("Client error: {e}"))
            })?;

        let mut resp = client
            .get(current.clone())
            .header(USER_AGENT, "OpenDash-Importer/1.0")
            .header(ACCEPT, "image/webp,image/png,image/jpeg,image/*;q=0.8")
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    FetchError::Timeout(format!("Timeout fetching {current}"))
                } else {
                    FetchError::Other("media_fetch_failed".into(), format!("Fetch error: {e}"))
                }
            })?;

        if resp.status().is_redirection() {
            if hop == MAX_REDIRECT_HOPS {
                return Err(FetchError::Other(
                    "media_too_many_redirects".into(),
                    format!("Exceeded max {MAX_REDIRECT_HOPS} redirects for {start_url}"),
                ));
            }
            let loc = resp
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| {
                    FetchError::Other(
                        "media_fetch_failed".into(),
                        "Redirect missing Location".into(),
                    )
                })?;
            current = current.join(loc).map_err(|_| {
                FetchError::Other(
                    "media_invalid_url".into(),
                    "Invalid redirect location".into(),
                )
            })?;
            continue;
        }

        if !resp.status().is_success() {
            return Err(FetchError::Other(
                "media_http_status".into(),
                format!("HTTP {} fetching {current}", resp.status()),
            ));
        }

        if let Some(len) = resp.content_length()
            && usize::try_from(len).unwrap_or(usize::MAX) > MAX_MEDIA_BYTES
        {
            return Err(FetchError::Other(
                "media_size_exceeded".into(),
                format!("Image exceeds {MAX_MEDIA_BYTES} bytes limit."),
            ));
        }

        let mut buf = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| {
            if e.is_timeout() {
                FetchError::Timeout(format!("Body read timeout on {current}"))
            } else {
                FetchError::Other("media_fetch_failed".into(), format!("Body error: {e}"))
            }
        })? {
            if buf.len().saturating_add(chunk.len()) > MAX_MEDIA_BYTES {
                return Err(FetchError::Other(
                    "media_size_exceeded".into(),
                    format!("Image body exceeded {MAX_MEDIA_BYTES} bytes limit."),
                ));
            }
            buf.extend_from_slice(&chunk);
        }
        return Ok(buf);
    }

    Err(FetchError::Other(
        "media_too_many_redirects".into(),
        "Too many redirects".into(),
    ))
}

pub(crate) fn sniff_supported_image_mime(bytes: &[u8]) -> Option<&'static str> {
    match image::guess_format(bytes).ok()? {
        ImageFormat::Jpeg => Some("image/jpeg"),
        ImageFormat::Png => Some("image/png"),
        ImageFormat::WebP => Some("image/webp"),
        _ => None,
    }
}

pub(super) fn normalize_candidate_url(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw.trim()).ok()?;
    matches!(parsed.scheme(), "http" | "https").then(|| parsed.to_string())
}

pub(crate) fn is_host_allowed(
    host: &str,
    allow_external_hosts: bool,
    allowed_hosts: &HashSet<String>,
) -> bool {
    if allow_external_hosts {
        return true;
    }
    if host == "wp.com" || host.ends_with(".wp.com") {
        return true;
    }
    allowed_hosts.iter().any(|allowed| {
        host == allowed
            || host
                .strip_suffix(allowed)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

fn emit_media_warn(
    warnings: &mut Vec<ImportWarningItem>,
    total: &mut usize,
    code: &str,
    ext_id: &str,
    msg: &str,
) {
    push_warning_capped(
        warnings,
        total,
        ImportWarningItem {
            code: code.to_owned(),
            severity: ImportWarningSeverity::Warning,
            external_id: Some(ext_id.to_owned()),
            message: msg.to_owned(),
        },
    );
}

async fn acquire_sideload_lease(
    coordinator: &SiteCoordinator,
    shutdown_rx: &watch::Receiver<bool>,
) -> Option<crate::operations::MutationLease> {
    loop {
        if *shutdown_rx.borrow() {
            return None;
        }
        if let Ok(lease) = coordinator.admit_mutation() {
            return Some(lease);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}
