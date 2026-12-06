//! Shared `UpdatesService` managing feed RAM cache, Ed25519 verification,
//! cooldowns, serialization semaphore, and Core deployment channel detection.

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use opendash_core::updates::{
    DeploymentChannel, OFFICIAL_UPDATES_DEFAULT_URL, OfficialPackageReleaseV1, UPDATE_CACHE_TTL_SECS,
    UpdatesIndexV1,
};
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock, Semaphore};
use url::Url;

use super::{
    UpdatesServiceError,
    crypto::{UpdatesVerifyError, verify_signed_updates_index},
    transport::{
        FetchedSignedFeed, INDEX_REQUEST_TIMEOUT, PACKAGE_REQUEST_TIMEOUT,
        fetch_signed_feed_bytes, fetch_verified_package_zip,
    },
};
use crate::{
    cloud_library::transport::is_loopback_host,
    config::{BindMode, RecoveryState, RuntimeConfigV1},
    operations::SiteCoordinator,
    storage::updates::{load_updates_state, record_feed_check_error, record_verified_feed_state},
};

const CACHE_TTL: Duration = Duration::from_secs(UPDATE_CACHE_TTL_SECS);
const REFRESH_COOLDOWN: Duration = Duration::from_secs(15);

#[derive(Clone)]
struct CachedFeedEntry {
    index: UpdatesIndexV1,
    key_id: String,
    etag: Option<String>,
    fetched_at_instant: Instant,
    expires_at: jiff::Timestamp,
}

#[derive(Clone)]
pub struct CachedFeedSnapshot {
    pub index: UpdatesIndexV1,
    pub key_id: String,
    pub cached_at_age_secs: u64,
    pub stale: bool,
}

pub struct UpdatesService {
    base_url: Option<Url>,
    allow_loopback: bool,
    disabled: bool,
    test_pubkey_hex: Option<String>,
    recovery: RecoveryState,
    feed_cache: RwLock<Option<CachedFeedEntry>>,
    refresh_gate: Mutex<Option<Instant>>,
    apply_semaphore: Arc<Semaphore>,
}

fn parse_env_flag(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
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

pub fn detect_deployment_channel(runtime_cfg: &RuntimeConfigV1) -> DeploymentChannel {
    let has_docker_marker = Path::new("/.dockerenv").exists();
    let has_container_env = std::env::var_os("container").is_some_and(|v| !v.is_empty());
    if runtime_cfg.bind_mode == BindMode::ContainerProxy || has_docker_marker || has_container_env
    {
        return DeploymentChannel::Docker;
    }
    if cfg!(target_os = "macos") {
        DeploymentChannel::Macos
    } else if cfg!(target_os = "windows") {
        DeploymentChannel::Windows
    } else {
        DeploymentChannel::LinuxSystemd
    }
}

impl UpdatesService {
    pub fn from_env(recovery: RecoveryState) -> Self {
        let raw_url = std::env::var("OPENDASH_UPDATES_URL")
            .unwrap_or_else(|_| OFFICIAL_UPDATES_DEFAULT_URL.to_owned());
        let allow_loopback = parse_env_flag("OPENDASH_UPDATES_ALLOW_LOOPBACK");
        let disabled = parse_env_flag("OPENDASH_UPDATES_DISABLED");
        let test_pubkey_hex = std::env::var("OPENDASH_UPDATES_TEST_PUBKEY_HEX")
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty());
        Self::from_parts(raw_url, allow_loopback, disabled, test_pubkey_hex, recovery)
    }

    pub fn from_parts(
        raw_url: String,
        allow_loopback: bool,
        disabled: bool,
        test_pubkey_hex: Option<String>,
        recovery: RecoveryState,
    ) -> Self {
        let base_url = normalize_base_url(&raw_url);
        if base_url.is_none() {
            eprintln!("Warning: Invalid OPENDASH_UPDATES_URL: {raw_url}");
        }
        Self {
            base_url,
            allow_loopback,
            disabled,
            test_pubkey_hex,
            recovery,
            feed_cache: RwLock::new(None),
            refresh_gate: Mutex::new(None),
            apply_semaphore: Arc::new(Semaphore::new(1)),
        }
    }

    pub fn is_safe_mode(&self) -> bool {
        self.recovery.is_safe_mode()
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn recovery(&self) -> &RecoveryState {
        &self.recovery
    }

    pub fn apply_semaphore(&self) -> &Arc<Semaphore> {
        &self.apply_semaphore
    }

    pub fn ensure_network_available(&self) -> Result<&Url, UpdatesServiceError> {
        if self.disabled || self.recovery.is_safe_mode() {
            return Err(UpdatesServiceError::DisabledOrSafeMode(
                "Official updates checks are disabled or paused in Safe Mode.".into(),
            ));
        }
        let base_url = self.base_url.as_ref().ok_or_else(|| {
            UpdatesServiceError::DisabledOrSafeMode("Official updates URL is invalid.".into())
        })?;
        if base_url.scheme() != "https" && !(self.allow_loopback && is_loopback_host(base_url)) {
            return Err(UpdatesServiceError::DisabledOrSafeMode(
                "Official updates URL must use HTTPS.".into(),
            ));
        }
        Ok(base_url)
    }

    pub async fn cached_snapshot(&self) -> Option<CachedFeedSnapshot> {
        let guard = self.feed_cache.read().await;
        let entry = guard.as_ref()?;
        let now_instant = Instant::now();
        let now_ts = jiff::Timestamp::now();
        let age_secs = now_instant
            .saturating_duration_since(entry.fetched_at_instant)
            .as_secs();
        let expired =
            now_ts >= entry.expires_at || Duration::from_secs(age_secs) >= CACHE_TTL;
        Some(CachedFeedSnapshot {
            index: entry.index.clone(),
            key_id: entry.key_id.clone(),
            cached_at_age_secs: age_secs,
            stale: expired,
        })
    }

    pub async fn get_or_refresh_feed(
        &self,
        db: &SqlitePool,
        coordinator: &SiteCoordinator,
        force_refresh: bool,
    ) -> Result<CachedFeedSnapshot, UpdatesServiceError> {
        let base_url = self.ensure_network_available()?.clone();
        let now_instant = Instant::now();
        let now_ts = jiff::Timestamp::now();

        if !force_refresh
            && let Some(entry) = self.feed_cache.read().await.as_ref()
            && now_instant.saturating_duration_since(entry.fetched_at_instant) < CACHE_TTL
            && now_ts < entry.expires_at
        {
            return Ok(CachedFeedSnapshot {
                index: entry.index.clone(),
                key_id: entry.key_id.clone(),
                cached_at_age_secs: now_instant
                    .saturating_duration_since(entry.fetched_at_instant)
                    .as_secs(),
                stale: false,
            });
        }

        let mut last_refresh = self.refresh_gate.lock().await;
        let now_instant = Instant::now();
        let now_ts = jiff::Timestamp::now();
        if !force_refresh
            && let Some(entry) = self.feed_cache.read().await.as_ref()
            && now_instant.saturating_duration_since(entry.fetched_at_instant) < CACHE_TTL
            && now_ts < entry.expires_at
        {
            return Ok(CachedFeedSnapshot {
                index: entry.index.clone(),
                key_id: entry.key_id.clone(),
                cached_at_age_secs: now_instant
                    .saturating_duration_since(entry.fetched_at_instant)
                    .as_secs(),
                stale: false,
            });
        }
        if force_refresh
            && let Some(prev) = *last_refresh
            && now_instant.saturating_duration_since(prev) < REFRESH_COOLDOWN
            && let Some(entry) = self.feed_cache.read().await.as_ref()
            && now_ts < entry.expires_at
        {
            return Ok(CachedFeedSnapshot {
                index: entry.index.clone(),
                key_id: entry.key_id.clone(),
                cached_at_age_secs: now_instant
                    .saturating_duration_since(entry.fetched_at_instant)
                    .as_secs(),
                stale: false,
            });
        }

        let stored_state = load_updates_state(db).await?;
        let existing_etag = self
            .feed_cache
            .read()
            .await
            .as_ref()
            .and_then(|e| e.etag.clone());
        let deadline = now_instant + INDEX_REQUEST_TIMEOUT;
        let checked_iso = now_ts.to_string();

        let fetch_res = fetch_signed_feed_bytes(
            &base_url,
            self.allow_loopback,
            existing_etag.as_deref(),
            deadline,
        )
        .await;

        let verified_outcome: Result<(UpdatesIndexV1, String, Option<String>), UpdatesServiceError> =
            match fetch_res {
                Ok(FetchedSignedFeed::NotModified) => {
                    let cached_opt = self.feed_cache.read().await.clone();
                    match cached_opt {
                        Some(entry) => {
                            let check_ts = jiff::Timestamp::now();
                            if check_ts >= entry.expires_at {
                                Err(UpdatesServiceError::StaleFeed)
                            } else if entry.index.sequence < stored_state.last_verified_sequence {
                                Err(UpdatesServiceError::FeedRollback)
                            } else {
                                Ok((entry.index, entry.key_id, entry.etag))
                            }
                        }
                        None => Err(UpdatesServiceError::UpstreamBadGateway(
                            "Upstream returned 304 Not Modified without a cached feed.".into(),
                        )),
                    }
                }
                Ok(FetchedSignedFeed::Updated {
                    raw_index,
                    raw_sig,
                    etag,
                }) => {
                    let verify_ts = jiff::Timestamp::now();
                    match verify_signed_updates_index(
                        &raw_index,
                        &raw_sig,
                        &base_url,
                        self.allow_loopback,
                        self.test_pubkey_hex.as_deref(),
                        verify_ts,
                        stored_state.last_verified_sequence,
                    ) {
                        Ok((index, key_id)) => Ok((index, key_id, etag)),
                        Err(err) => Err(map_verify_error(err)),
                    }
                }
                Err(err) => Err(err),
            };

        match verified_outcome {
            Ok((index, key_id, etag)) => {
                *last_refresh = Some(Instant::now());
                let expires_at = index
                    .expires_at
                    .parse::<jiff::Timestamp>()
                    .map_err(|_| UpdatesServiceError::UpstreamBadGateway("Invalid feed timestamp.".into()))?;
                {
                    let mut guard = self.feed_cache.write().await;
                    *guard = Some(CachedFeedEntry {
                        index: index.clone(),
                        key_id: key_id.clone(),
                        etag,
                        fetched_at_instant: Instant::now(),
                        expires_at,
                    });
                }
                let _ = record_verified_feed_state(
                    db,
                    coordinator,
                    index.sequence,
                    &key_id,
                    &checked_iso,
                )
                .await;
                Ok(CachedFeedSnapshot {
                    index,
                    key_id,
                    cached_at_age_secs: 0,
                    stale: false,
                })
            }
            Err(err) => {
                let _ = record_feed_check_error(db, coordinator, &checked_iso, &err.to_string()).await;
                Err(err)
            }
        }
    }

    pub async fn fetch_package_zip(
        &self,
        release: &OfficialPackageReleaseV1,
    ) -> Result<Vec<u8>, UpdatesServiceError> {
        let base_url = self.ensure_network_available()?.clone();
        let deadline = Instant::now() + PACKAGE_REQUEST_TIMEOUT;
        fetch_verified_package_zip(&base_url, self.allow_loopback, release, deadline).await
    }
}

fn map_verify_error(err: UpdatesVerifyError) -> UpdatesServiceError {
    match err {
        UpdatesVerifyError::InvalidTestKeyConfig => UpdatesServiceError::DisabledOrSafeMode(
            "Invalid OPENDASH_UPDATES_TEST_PUBKEY_HEX test key configuration.".into(),
        ),
        UpdatesVerifyError::StaleFeed => UpdatesServiceError::StaleFeed,
        UpdatesVerifyError::RollbackDetected => UpdatesServiceError::FeedRollback,
        UpdatesVerifyError::InvalidSignature(msg) => UpdatesServiceError::InvalidSignature(msg),
        UpdatesVerifyError::KeyRevoked(id) => {
            UpdatesServiceError::InvalidSignature(format!("Signing key '{id}' has been revoked."))
        }
        UpdatesVerifyError::UnknownKey(id) => {
            UpdatesServiceError::InvalidSignature(format!("Unknown signing key '{id}'."))
        }
        UpdatesVerifyError::InvalidFeedPayload(msg) => UpdatesServiceError::UpstreamBadGateway(msg),
    }
}
