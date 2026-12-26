//! Shared `UpdatesService` managing feed RAM cache, Ed25519 verification,
//! cooldowns, serialization semaphore, and Core deployment channel detection.

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use opendash_core::updates::{
    DeploymentChannel, OFFICIAL_UPDATES_DEFAULT_URL, OfficialPackageReleaseV1,
    UPDATE_CACHE_TTL_SECS,
};
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock, Semaphore};
use url::Url;

use super::{
    UpdatesServiceError,
    crypto::{UpdatesVerifyError, verify_signed_updates_index},
    transport::{
        FetchedSignedFeed, INDEX_REQUEST_TIMEOUT, PACKAGE_REQUEST_TIMEOUT, fetch_signed_feed_bytes,
        fetch_verified_package_zip,
    },
};
use crate::{
    cloud_library::transport::is_loopback_host,
    config::{BindMode, RecoveryState, RuntimeConfigV1},
    operations::SiteCoordinator,
};

const CACHE_TTL: Duration = Duration::from_secs(UPDATE_CACHE_TTL_SECS);
const REFRESH_COOLDOWN: Duration = Duration::from_secs(15);

use crate::storage::updates::feed_health::{self, Anchor};
use opendash_core::updates::{CoreReleaseChannelV1, FeedVersion, UPDATES_V2_URL};
#[derive(Clone)]
pub struct VerifiedFeed {
    pub sequence: u64,
    pub generated_at: String,
    pub core: CoreReleaseChannelV1,
    pub packages: Vec<OfficialPackageReleaseV1>,
}
#[derive(Clone)]
pub(super) struct CachedFeedEntry {
    pub(super) revision: Arc<()>,
    index: VerifiedFeed,
    pub(super) anchor: Anchor,
    etag: Option<String>,
    fetched_at_instant: Instant,
    expires_at: Option<jiff::Timestamp>,
}
impl CachedFeedEntry {
    fn expired(&self) -> bool {
        self.expires_at.is_some_and(|t| jiff::Timestamp::now() >= t)
            || super::crypto::REVOKED_UPDATE_KEY_IDS.contains(&self.anchor.key_id.as_str())
    }
    fn snapshot(&self) -> CachedFeedSnapshot {
        let age = self.fetched_at_instant.elapsed();
        CachedFeedSnapshot {
            revision: self.revision.clone(),
            index: self.index.clone(),
            key_id: self.anchor.key_id.clone(),
            anchor: self.anchor.clone(),
            deadline: self.fetched_at_instant + CACHE_TTL,
            expires: self.expires_at,
            cached_at_age_secs: age.as_secs(),
            stale: age >= CACHE_TTL || self.expired(),
        }
    }
}
#[derive(Clone)]
pub struct CachedFeedSnapshot {
    pub(super) revision: Arc<()>,
    pub index: VerifiedFeed,
    pub key_id: String,
    pub anchor: Anchor,
    pub deadline: Instant,
    pub expires: Option<jiff::Timestamp>,
    pub cached_at_age_secs: u64,
    pub stale: bool,
}
fn select_source(url: Option<String>, protocol: Option<String>) -> (String, FeedVersion) {
    let v = match protocol.as_deref() {
        Some("v1") => FeedVersion::V1,
        Some("v2") => FeedVersion::V2,
        None if url.is_some() => FeedVersion::V1,
        None => FeedVersion::V2,
        _ => return (String::new(), FeedVersion::V2),
    };
    let raw = url.unwrap_or_else(|| {
        if v == FeedVersion::V1 {
            OFFICIAL_UPDATES_DEFAULT_URL
        } else {
            UPDATES_V2_URL
        }
        .into()
    });
    let conflict = if v == FeedVersion::V1 {
        UPDATES_V2_URL
    } else {
        OFFICIAL_UPDATES_DEFAULT_URL
    };
    if normalize_base_url(&raw).is_some_and(|u| u.as_str() == conflict) {
        return (String::new(), v);
    }
    (raw, v)
}
pub struct UpdatesService {
    base_url: Option<Url>,
    allow_loopback: bool,
    disabled: bool,
    test_pubkey_hex: Option<String>,
    recovery: RecoveryState,
    pub protocol: FeedVersion,
    pub(super) feed_cache: RwLock<Option<CachedFeedEntry>>,
    refresh_gate: Mutex<Option<Instant>>,
    apply_semaphore: Arc<Semaphore>,
}

fn parse_env_flag(name: &str) -> bool {
    std::env::var(name).ok().is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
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

pub fn detect_deployment_channel(runtime_cfg: &RuntimeConfigV1) -> DeploymentChannel {
    let has_docker_marker = Path::new("/.dockerenv").exists();
    let has_container_env = std::env::var_os("container").is_some_and(|v| !v.is_empty());
    if runtime_cfg.bind_mode == BindMode::ContainerProxy || has_docker_marker || has_container_env {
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

pub(crate) fn allow_updates_loopback_with_flag(
    env_enabled: bool,
    runtime_cfg: &crate::config::RuntimeConfigV1,
) -> bool {
    env_enabled
        && runtime_cfg.bind_mode == crate::config::BindMode::Loopback
        && runtime_cfg.bind_addr.is_loopback()
}

pub fn allow_updates_loopback(runtime_cfg: &crate::config::RuntimeConfigV1) -> bool {
    allow_updates_loopback_with_flag(
        parse_env_flag("OPENDASH_UPDATES_ALLOW_LOOPBACK"),
        runtime_cfg,
    )
}

impl UpdatesService {
    pub fn from_env(recovery: RecoveryState) -> Self {
        let (raw_url, protocol) = select_source(
            std::env::var_os("OPENDASH_UPDATES_URL").map(|v| v.to_string_lossy().into_owned()),
            std::env::var_os("OPENDASH_UPDATES_PROTOCOL").map(|v| v.to_string_lossy().into_owned()),
        );
        let allow_loopback = parse_env_flag("OPENDASH_UPDATES_ALLOW_LOOPBACK");
        let disabled = parse_env_flag("OPENDASH_UPDATES_DISABLED");
        let test_pubkey_hex = std::env::var("OPENDASH_UPDATES_TEST_PUBKEY_HEX")
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty());
        Self::from_protocol(
            raw_url,
            protocol,
            allow_loopback,
            disabled,
            test_pubkey_hex,
            recovery,
        )
    }

    pub fn from_env_with_config(
        recovery: RecoveryState,
        runtime_cfg: &crate::config::RuntimeConfigV1,
    ) -> Self {
        let (raw_url, protocol) = select_source(
            std::env::var_os("OPENDASH_UPDATES_URL").map(|v| v.to_string_lossy().into_owned()),
            std::env::var_os("OPENDASH_UPDATES_PROTOCOL").map(|v| v.to_string_lossy().into_owned()),
        );
        let allow_loopback = allow_updates_loopback(runtime_cfg);
        let disabled = parse_env_flag("OPENDASH_UPDATES_DISABLED");
        let test_pubkey_hex = if allow_loopback {
            std::env::var("OPENDASH_UPDATES_TEST_PUBKEY_HEX")
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        } else {
            None
        };
        Self::from_protocol(
            raw_url,
            protocol,
            allow_loopback,
            disabled,
            test_pubkey_hex,
            recovery,
        )
    }

    pub fn from_parts(
        raw_url: String,
        allow_loopback: bool,
        disabled: bool,
        test_pubkey_hex: Option<String>,
        recovery: RecoveryState,
    ) -> Self {
        Self::from_protocol(
            raw_url,
            FeedVersion::V1,
            allow_loopback,
            disabled,
            test_pubkey_hex,
            recovery,
        )
    }
    pub fn from_protocol(
        raw_url: String,
        protocol: FeedVersion,
        allow_loopback: bool,
        disabled: bool,
        test_pubkey_hex: Option<String>,
        recovery: RecoveryState,
    ) -> Self {
        let base_url = normalize_base_url(&raw_url);
        if base_url.is_none() {
            eprintln!("Warning: Invalid official updates source or protocol");
        }
        Self {
            base_url,
            allow_loopback,
            disabled,
            test_pubkey_hex,
            recovery,
            protocol,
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
        guard.as_ref().map(CachedFeedEntry::snapshot)
    }

    async fn fetch(
        &self,
        base: &Url,
        old: Option<CachedFeedEntry>,
        min: u64,
    ) -> Result<CachedFeedEntry, UpdatesServiceError> {
        let deadline = Instant::now() + INDEX_REQUEST_TIMEOUT;
        let old = old.filter(|e| !e.expired() && e.etag.is_some());
        for attempt in 0..2 {
            let tag = if attempt == 0 {
                old.as_ref().and_then(|e| e.etag.as_deref())
            } else {
                None
            };
            match fetch_signed_feed_bytes(base, self.allow_loopback, tag, deadline).await? {
                FetchedSignedFeed::NotModified => {
                    if tag.is_some()
                        && let Some(mut entry) = old.clone()
                        && !entry.expired()
                    {
                        entry.revision = Arc::new(());
                        entry.fetched_at_instant = Instant::now();
                        return Ok(entry);
                    }
                }
                FetchedSignedFeed::Updated {
                    raw_index,
                    raw_sig,
                    etag,
                } => {
                    let now = jiff::Timestamp::now();
                    let key = self.test_pubkey_hex.as_deref();
                    let decoded = match self.protocol {
                        FeedVersion::V1 => verify_signed_updates_index(
                            &raw_index,
                            &raw_sig,
                            base,
                            self.allow_loopback,
                            key,
                            now,
                            min,
                        )
                        .map(|(i, k)| {
                            (
                                VerifiedFeed {
                                    sequence: i.sequence,
                                    core: i.core,
                                    packages: i.packages,
                                    generated_at: i.generated_at,
                                },
                                k,
                                i.expires_at.parse::<jiff::Timestamp>().ok(),
                            )
                        }),
                        FeedVersion::V2 => super::crypto_v2::verify(
                            &raw_index,
                            &raw_sig,
                            base,
                            self.allow_loopback,
                            key,
                            now,
                            min,
                        )
                        .map(|(i, k)| {
                            (
                                VerifiedFeed {
                                    sequence: i.sequence,
                                    core: i.core,
                                    packages: i.packages,
                                    generated_at: i.generated_at,
                                },
                                k,
                                None,
                            )
                        }),
                    };
                    let (index, key_id, expires_at) = match decoded {
                        Ok(v) => v,
                        Err(UpdatesVerifyError::InvalidSignature(_)) if attempt == 0 => continue,
                        Err(e) => return Err(map_verify_error(e)),
                    };
                    let anchor = Anchor {
                        sequence: index.sequence,
                        raw_sha256: super::transport::sha256_hex(&raw_index),
                        key_id,
                    };
                    return Ok(CachedFeedEntry {
                        revision: Arc::new(()),
                        index,
                        anchor,
                        etag,
                        fetched_at_instant: Instant::now(),
                        expires_at,
                    });
                }
            }
        }
        Err(UpdatesServiceError::UpstreamBadGateway(
            "Invalid conditional feed response".into(),
        ))
    }

    pub async fn get_or_refresh_feed(
        &self,
        db: &SqlitePool,
        coordinator: &SiteCoordinator,
        force_refresh: bool,
    ) -> Result<CachedFeedSnapshot, UpdatesServiceError> {
        let base = self.ensure_network_available()?;
        let mut last = self.refresh_gate.lock().await;
        let health = match feed_health::read(db, self.protocol).await {
            Ok(h) => h,
            Err(e) => {
                *self.feed_cache.write().await = None;
                return Err(e.into());
            }
        };
        let old = self
            .feed_cache
            .read()
            .await
            .clone()
            .filter(|e| health.trusted(self.protocol, &e.anchor));
        if (!force_refresh || last.is_some_and(|t| t.elapsed() < REFRESH_COOLDOWN))
            && let Some(ref entry) = old
            && !entry.snapshot().stale
        {
            return Ok(entry.snapshot());
        }
        if last.is_some_and(|t| t.elapsed() < REFRESH_COOLDOWN) {
            return Err(UpdatesServiceError::UpstreamBadGateway(
                "Retry the update check shortly".into(),
            ));
        }
        let result = self
            .fetch(base, old, health.anchor.map_or(0, |a| a.sequence))
            .await;
        *last = Some(Instant::now());
        // Invalidate before any fallible admission or persistence operation.
        let _lease = match coordinator.admit_mutation() {
            Ok(l) => l,
            Err(e) => {
                *self.feed_cache.write().await = None;
                return Err(UpdatesServiceError::Storage(crate::error::ApiError::from(
                    e,
                )));
            }
        };
        let mut cache = self.feed_cache.write().await;
        *cache = None;
        let outcome = result.as_ref().map(|e| &e.anchor).map_err(|e| e.code());
        feed_health::record(db, self.protocol, outcome).await?;
        let entry = result?;
        let snapshot = entry.snapshot();
        *last = Some(Instant::now());
        *cache = Some(entry);
        Ok(snapshot)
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

#[cfg(test)]
mod protocol_tests {
    use super::*;
    #[test]
    fn updates_v2_source_selection() {
        assert_eq!(
            select_source(None, None),
            (UPDATES_V2_URL.into(), FeedVersion::V2)
        );
        assert_eq!(
            select_source(None, Some("v1".into())),
            (OFFICIAL_UPDATES_DEFAULT_URL.into(), FeedVersion::V1)
        );
        let mirror = "https://mirror.example/feed/";
        assert_eq!(select_source(Some(mirror.into()), None).1, FeedVersion::V1);
        assert_eq!(
            select_source(Some(mirror.into()), Some("v2".into())).1,
            FeedVersion::V2
        );
        assert!(select_source(None, Some("unsupported".into())).0.is_empty());
        assert!(
            select_source(Some(UPDATES_V2_URL.into()), Some("v1".into()))
                .0
                .is_empty()
        );
        assert_eq!(CACHE_TTL.as_secs(), 43200);
        assert_eq!(REFRESH_COOLDOWN.as_secs(), 15);
    }

    #[test]
    fn allow_updates_loopback_requires_loopback_bind_mode_and_addr() {
        let mut cfg = crate::config::RuntimeConfigV1 {
            portable: opendash_core::backup::PortableRuntimeConfigV1::default(),
            ready_marker: None,
            bind_addr: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            bind_mode: crate::config::BindMode::Loopback,
        };
        assert!(allow_updates_loopback_with_flag(true, &cfg));
        assert!(!allow_updates_loopback_with_flag(false, &cfg));

        cfg.bind_mode = crate::config::BindMode::ContainerProxy;
        assert!(!allow_updates_loopback_with_flag(true, &cfg));

        cfg.bind_mode = crate::config::BindMode::Loopback;
        cfg.bind_addr = std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED);
        assert!(!allow_updates_loopback_with_flag(true, &cfg));
    }
}
