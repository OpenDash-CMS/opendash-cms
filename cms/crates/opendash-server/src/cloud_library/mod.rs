//! Server-side Cloud Template Library service: catalog ETag/TTL cache, refresh
//! singleflight, bounded import concurrency, and RAM raw-SHA to active media dedup.

pub(crate) mod transport;

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

use axum::http::StatusCode;
use opendash_core::cloud_library::{
    CloudCatalogIndexV1, CloudCatalogItemV1, CloudTemplatePackageV1, MAX_CLOUD_INDEX_BYTES,
};
use tokio::sync::{Mutex, RwLock, Semaphore};
use url::Url;

use crate::{
    config::RecoveryState,
    error::{ApiError, ApiResult},
};
use transport::{
    FetchPackageOutcome, FetchedIndex, PER_REQUEST_TIMEOUT, TOTAL_IMPORT_TIMEOUT,
    fetch_asset_bytes, fetch_catalog_index, fetch_template_package, is_loopback_host,
};

pub const DEFAULT_CLOUD_LIBRARY_URL: &str = "https://opendashcms.com/cloud-library/v1/";
const CATALOG_TTL: Duration = Duration::from_secs(15 * 60);
const REFRESH_COOLDOWN: Duration = Duration::from_secs(15);
const MAX_CACHED_ASSET_SHAS: usize = 1_024;
const MAX_CONCURRENT_IMPORTS: usize = 2;

#[derive(Clone, Debug)]
pub(crate) struct CachedAssetEntry {
    pub media_id: String,
    pub decoded_sha256: String,
}

#[derive(Default)]
struct AssetShaCache {
    entries: BTreeMap<String, CachedAssetEntry>,
    order: VecDeque<String>,
}

impl AssetShaCache {
    fn get(&self, raw_sha256: &str) -> Option<CachedAssetEntry> {
        self.entries.get(raw_sha256).cloned()
    }

    fn insert(&mut self, raw_sha256: String, entry: CachedAssetEntry) {
        if !self.entries.contains_key(&raw_sha256) {
            if self.order.len() >= MAX_CACHED_ASSET_SHAS
                && let Some(oldest) = self.order.pop_front()
            {
                self.entries.remove(&oldest);
            }
            self.order.push_back(raw_sha256.clone());
        }
        self.entries.insert(raw_sha256, entry);
    }

    fn remove(&mut self, raw_sha256: &str) {
        self.entries.remove(raw_sha256);
    }
}

struct CachedCatalog {
    index: CloudCatalogIndexV1,
    etag: Option<String>,
    fetched_at: Instant,
}

pub(crate) struct CatalogSnapshot {
    pub index: CloudCatalogIndexV1,
    pub cached_at_age_secs: u64,
    pub stale: bool,
}

pub struct CloudLibraryService {
    base_url: Option<Url>,
    allow_loopback: bool,
    disabled: bool,
    recovery: RecoveryState,
    catalog: RwLock<Option<CachedCatalog>>,
    refresh_gate: Mutex<Option<Instant>>,
    asset_sha_cache: Mutex<AssetShaCache>,
    import_semaphore: Arc<Semaphore>,
}

fn parse_env_flag(key: &str) -> bool {
    std::env::var(key).ok().is_some_and(|raw| {
        matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn normalize_base_url(raw: &str) -> Option<Url> {
    let mut url = Url::parse(raw.trim()).ok()?;
    if !matches!(url.scheme(), "https" | "http") {
        return None;
    }
    if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    if !url.path().ends_with('/') {
        let with_slash = format!("{}/", url.path());
        url.set_path(&with_slash);
    }
    url.set_query(None);
    url.set_fragment(None);
    Some(url)
}

impl CloudLibraryService {
    pub fn from_env(recovery: RecoveryState) -> Self {
        let raw_url = std::env::var("OPENDASH_CLOUD_LIBRARY_URL")
            .unwrap_or_else(|_| DEFAULT_CLOUD_LIBRARY_URL.to_owned());
        let allow_loopback = parse_env_flag("OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK");
        let disabled = parse_env_flag("OPENDASH_CLOUD_LIBRARY_DISABLED");
        let base_url = normalize_base_url(&raw_url);
        if base_url.is_none() {
            eprintln!("Warning: Invalid OPENDASH_CLOUD_LIBRARY_URL: {raw_url}");
        }
        Self {
            base_url,
            allow_loopback,
            disabled,
            recovery,
            catalog: RwLock::new(None),
            refresh_gate: Mutex::new(None),
            asset_sha_cache: Mutex::new(AssetShaCache::default()),
            import_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_IMPORTS)),
        }
    }

    pub fn ensure_available(&self) -> ApiResult<&Url> {
        if self.disabled || self.recovery.is_safe_mode() {
            return Err(ApiError::service_unavailable(
                "Cloud Template Library is temporarily unavailable in Safe Mode or by configuration.",
            ));
        }
        let base_url = self.base_url.as_ref().ok_or_else(|| {
            ApiError::service_unavailable("Cloud Library base URL is invalid or must use HTTPS.")
        })?;
        if base_url.scheme() != "https" && !(self.allow_loopback && is_loopback_host(base_url)) {
            return Err(ApiError::service_unavailable(
                "Cloud Library base URL is invalid or must use HTTPS.",
            ));
        }
        Ok(base_url)
    }

    pub(crate) fn try_acquire_import_permit(&self) -> ApiResult<tokio::sync::OwnedSemaphorePermit> {
        self.import_semaphore
            .clone()
            .try_acquire_owned()
            .map_err(|_| {
                ApiError(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Cloud Library requests are temporarily limited; please retry shortly.".into(),
                )
            })
    }

    pub(crate) async fn get_catalog(&self, force_refresh: bool) -> ApiResult<CatalogSnapshot> {
        let base_url = self.ensure_available()?.clone();
        let now = Instant::now();
        if !force_refresh
            && let Some(entry) = self.catalog.read().await.as_ref()
            && now.saturating_duration_since(entry.fetched_at) < CATALOG_TTL
        {
            return Ok(CatalogSnapshot {
                index: entry.index.clone(),
                cached_at_age_secs: now.saturating_duration_since(entry.fetched_at).as_secs(),
                stale: false,
            });
        }

        let mut last_refresh = self.refresh_gate.lock().await;
        let now = Instant::now();
        if !force_refresh
            && let Some(entry) = self.catalog.read().await.as_ref()
            && now.saturating_duration_since(entry.fetched_at) < CATALOG_TTL
        {
            return Ok(CatalogSnapshot {
                index: entry.index.clone(),
                cached_at_age_secs: now.saturating_duration_since(entry.fetched_at).as_secs(),
                stale: false,
            });
        }
        if force_refresh
            && let Some(prev) = *last_refresh
            && now.saturating_duration_since(prev) < REFRESH_COOLDOWN
            && let Some(entry) = self.catalog.read().await.as_ref()
        {
            return Ok(CatalogSnapshot {
                index: entry.index.clone(),
                cached_at_age_secs: now.saturating_duration_since(entry.fetched_at).as_secs(),
                stale: now.saturating_duration_since(entry.fetched_at) >= CATALOG_TTL,
            });
        }

        let existing_etag = self
            .catalog
            .read()
            .await
            .as_ref()
            .and_then(|entry| entry.etag.clone());
        let deadline = now + PER_REQUEST_TIMEOUT;
        let _ = MAX_CLOUD_INDEX_BYTES;
        match fetch_catalog_index(
            &base_url,
            self.allow_loopback,
            existing_etag.as_deref(),
            deadline,
        )
        .await
        {
            Ok(FetchedIndex::NotModified) => {
                *last_refresh = Some(Instant::now());
                let mut guard = self.catalog.write().await;
                if let Some(entry) = guard.as_mut() {
                    entry.fetched_at = Instant::now();
                    return Ok(CatalogSnapshot {
                        index: entry.index.clone(),
                        cached_at_age_secs: 0,
                        stale: false,
                    });
                }
                Err(ApiError(
                    StatusCode::BAD_GATEWAY,
                    "The Cloud Template Library returned an invalid response.".into(),
                ))
            }
            Ok(FetchedIndex::Updated { index, etag }) => {
                *last_refresh = Some(Instant::now());
                let mut guard = self.catalog.write().await;
                *guard = Some(CachedCatalog {
                    index: index.clone(),
                    etag,
                    fetched_at: Instant::now(),
                });
                Ok(CatalogSnapshot {
                    index,
                    cached_at_age_secs: 0,
                    stale: false,
                })
            }
            Err(err) => {
                if let Some(entry) = self.catalog.read().await.as_ref() {
                    return Ok(CatalogSnapshot {
                        index: entry.index.clone(),
                        cached_at_age_secs: Instant::now()
                            .saturating_duration_since(entry.fetched_at)
                            .as_secs(),
                        stale: true,
                    });
                }
                Err(err)
            }
        }
    }

    pub(crate) async fn fetch_item_package_verified(
        &self,
        slug: &str,
        deadline: Instant,
    ) -> ApiResult<(CloudCatalogItemV1, CloudTemplatePackageV1)> {
        let base_url = self.ensure_available()?.clone();
        let snap = self.get_catalog(false).await?;
        let item = snap
            .index
            .items
            .iter()
            .find(|i| i.slug == slug)
            .cloned()
            .ok_or_else(|| {
                ApiError::not_found("The requested cloud template does not exist in the catalog.")
            })?;

        let cms_version = env!("CARGO_PKG_VERSION");
        match fetch_template_package(
            &base_url,
            self.allow_loopback,
            &item.item_url,
            &item.content_sha256,
            cms_version,
            deadline,
        )
        .await?
        {
            FetchPackageOutcome::Ready(pkg) => Ok((item, *pkg)),
            FetchPackageOutcome::DigestMismatch => {
                let refreshed = self.get_catalog(true).await?;
                let next_item = refreshed
                    .index
                    .items
                    .iter()
                    .find(|i| i.slug == slug)
                    .cloned()
                    .ok_or_else(|| {
                        ApiError::not_found(
                            "The requested cloud template does not exist in the catalog.",
                        )
                    })?;
                match fetch_template_package(
                    &base_url,
                    self.allow_loopback,
                    &next_item.item_url,
                    &next_item.content_sha256,
                    cms_version,
                    deadline,
                )
                .await?
                {
                    FetchPackageOutcome::Ready(pkg) => Ok((next_item, *pkg)),
                    FetchPackageOutcome::DigestMismatch => Err(ApiError(
                        StatusCode::BAD_GATEWAY,
                        "The Cloud Template Library response did not match its expected SHA-256 digest."
                            .into(),
                    )),
                }
            }
        }
    }

    pub(crate) async fn fetch_asset(
        &self,
        asset_url: &str,
        expected_raw_sha256: &str,
        deadline: Instant,
    ) -> ApiResult<Vec<u8>> {
        let base_url = self.ensure_available()?.clone();
        fetch_asset_bytes(
            &base_url,
            self.allow_loopback,
            asset_url,
            expected_raw_sha256,
            deadline,
        )
        .await
    }

    pub(crate) async fn get_cached_asset(&self, raw_sha256: &str) -> Option<CachedAssetEntry> {
        self.asset_sha_cache.lock().await.get(raw_sha256)
    }

    pub(crate) async fn put_cached_asset(&self, raw_sha256: String, entry: CachedAssetEntry) {
        self.asset_sha_cache.lock().await.insert(raw_sha256, entry);
    }

    pub(crate) async fn remove_cached_asset(&self, raw_sha256: &str) {
        self.asset_sha_cache.lock().await.remove(raw_sha256);
    }

    pub(crate) fn import_deadline() -> Instant {
        Instant::now() + TOTAL_IMPORT_TIMEOUT
    }
}
