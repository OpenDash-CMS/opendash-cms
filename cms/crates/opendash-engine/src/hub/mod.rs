//! Official OpenDash Hub publisher coordination, private package vault,
//! generation-pointed feeds (`cloud-library/v1` and `updates/v1`), and coalescing worker.

pub mod auto_sign;
pub mod cloud_feed;
pub mod cloud_import;
pub mod github_fetch;
pub mod github_sync;
pub mod publish_v2;
pub mod reconcile_v2;
pub mod updates_feed;
pub mod updates_rollback;
pub mod vault;
pub mod worker;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

use opendash_core::{
    cloud_library::CloudCatalogIndexV1,
    hub::{
        HUB_CURRENT_POINTER_FILE, HUB_EXPIRY_WARNING_SECS, HUB_PACKAGE_VAULT_DIR,
        HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR, HubFeedHealthDto, HubStatusResponse,
        valid_hub_generation_id,
    },
    updates::UpdatesIndexV1,
};
use ring::rand::{SecureRandom as _, SystemRandom};

use crate::{
    error::ApiResult,
    package_fs::{ensure_safe_parent_dirs, io_error, sync_dir, write_file_atomic},
    secrets::ensure_no_reparse_or_symlink,
    state::AppState,
};

pub use cloud_feed::sync_cloud_feed_from_db;
pub use cloud_import::import_cloud_template_zip;
pub use updates_feed::{prepare_updates_feed, publish_signed_updates_feed, rollback_feed};
pub use vault::{gc_unreferenced_vault_zips, upload_package_zip};
pub use worker::{ensure_hub_worker_attached, run_full_hub_sync};

pub(crate) fn random_hex_id(bytes_len: usize) -> ApiResult<String> {
    let mut buf = vec![0u8; bytes_len.clamp(4, 32)];
    SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| crate::error::ApiError::internal("Entropy source unavailable."))?;
    let mut out = String::with_capacity(buf.len() * 2);
    for b in buf {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

pub(crate) fn now_utc_rfc3339_secs() -> String {
    let secs = jiff::Timestamp::now().as_second();
    jiff::Timestamp::from_second(secs)
        .map(|ts| ts.to_string())
        .unwrap_or_else(|_| jiff::Timestamp::now().to_string())
}

pub(crate) fn new_cloud_generation_id() -> ApiResult<String> {
    let ms = jiff::Timestamp::now().as_millisecond().max(0);
    let rand = random_hex_id(4)?;
    Ok(format!("g{ms}-{rand}"))
}

pub(crate) fn hub_vault_root(site_root: &Path) -> PathBuf {
    site_root.join(HUB_PACKAGE_VAULT_DIR)
}

pub(crate) fn cloud_feed_base_dir(site_root: &Path) -> PathBuf {
    site_root.join("cloud-library").join("v1")
}

pub(crate) fn updates_feed_base_dir(site_root: &Path) -> PathBuf {
    site_root.join("updates").join("v1")
}

pub(crate) fn set_dir_permissions_private(path: &Path) -> ApiResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(io_error)?;
    }
    Ok(())
}

pub(crate) fn set_dir_permissions_public(path: &Path) -> ApiResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(io_error)?;
    }
    Ok(())
}

pub(crate) fn set_file_permissions_public(path: &Path) -> ApiResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o644)).map_err(io_error)?;
    }
    Ok(())
}

/// Returns `true` strictly when `OPENDASH_HUB_MODE` explicitly disables public feeds (`0` / `false`).
pub fn is_public_feed_disabled_by_env() -> bool {
    matches!(crate::config::env_hub_mode_override(), Some(false))
}

/// Evaluates Hub mode dynamically:
/// `OPENDASH_HUB_MODE` env override > `runtime_config.portable.hub_mode` >
/// active non-user declarations for all 4 `HUB_CPT_KEYS` (`cloud_template`, `theme_package`, `plugin_package`, `core_release`).
pub async fn is_hub_mode_enabled(state: &AppState) -> ApiResult<bool> {
    if let Some(override_flag) = crate::config::env_hub_mode_override() {
        return Ok(override_flag);
    }
    if state.runtime_config.portable.hub_mode {
        return Ok(true);
    }
    let epoch = crate::cache::SiteCacheEpoch::global().current();
    if let Some(cached) = state.coordinator.cached_active_theme_is_hub(epoch) {
        return Ok(cached);
    }
    let is_hub = crate::storage::hub::has_all_active_hub_cpts(&state.db).await?;
    state.coordinator.store_active_theme_is_hub(epoch, is_hub);
    Ok(is_hub)
}

pub(crate) fn read_pointer_file(feed_dir: &Path, file_name: &str) -> Option<String> {
    let pointer_path = feed_dir.join(file_name);
    let meta = fs::symlink_metadata(&pointer_path).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() || meta.len() > 64 {
        return None;
    }
    ensure_no_reparse_or_symlink(&pointer_path).ok()?;
    let raw = fs::read_to_string(&pointer_path).ok()?;
    let trimmed = raw.trim();
    if valid_hub_generation_id(trimmed) {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

/// Resolves `<feed_dir>` through an immutable `CURRENT` generation pointer (`releases/<gen>`)
/// if present, falling back to `<feed_dir>` directly when `CURRENT` is absent.
/// Returns `None` (causing `404`) when `OPENDASH_HUB_MODE=0` or symlinks/corrupt pointers exist.
pub fn resolve_public_feed_root(feed_dir: &Path) -> Option<PathBuf> {
    if is_public_feed_disabled_by_env() {
        return None;
    }
    ensure_no_reparse_or_symlink(feed_dir).ok()?;
    let feed_meta = fs::symlink_metadata(feed_dir).ok()?;
    if feed_meta.file_type().is_symlink() || !feed_meta.file_type().is_dir() {
        return None;
    }

    let pointer_path = feed_dir.join(HUB_CURRENT_POINTER_FILE);
    match fs::symlink_metadata(&pointer_path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Some(feed_dir.to_path_buf()),
        Err(_) => None,
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_file() || meta.len() > 64 {
                return None;
            }
            ensure_no_reparse_or_symlink(&pointer_path).ok()?;
            let raw = fs::read_to_string(&pointer_path).ok()?;
            let gen_id = raw.trim();
            if !valid_hub_generation_id(gen_id) {
                return None;
            }
            let releases_dir = feed_dir.join(HUB_RELEASES_DIR);
            let gen_dir = releases_dir.join(gen_id);
            for dir in [&releases_dir, &gen_dir] {
                ensure_no_reparse_or_symlink(dir).ok()?;
                let dir_meta = fs::symlink_metadata(dir).ok()?;
                if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
                    return None;
                }
            }
            Some(gen_dir)
        }
    }
}

/// Ensures `target_dir` and its intermediate parents under `base_dir` exist without symlinks.
pub(crate) fn ensure_safe_dir_tree(base_dir: &Path, target_dir: &Path) -> ApiResult<()> {
    ensure_safe_parent_dirs(base_dir, &target_dir.join(".dir_probe"))
}

pub(crate) fn swap_feed_generation_pointers(
    site_root: &Path,
    feed_dir: &Path,
    next_gen_id: &str,
) -> ApiResult<()> {
    ensure_safe_dir_tree(site_root, feed_dir)?;
    set_dir_permissions_public(feed_dir)?;
    let previous = read_pointer_file(feed_dir, HUB_CURRENT_POINTER_FILE);
    if let Some(prev_id) = previous.as_deref()
        && prev_id != next_gen_id
    {
        let prev_path = feed_dir.join(HUB_PREV_POINTER_FILE);
        write_file_atomic(&prev_path, format!("{prev_id}\n").as_bytes())?;
        let _ = set_file_permissions_public(&prev_path);
    }
    let cur_path = feed_dir.join(HUB_CURRENT_POINTER_FILE);
    write_file_atomic(&cur_path, format!("{next_gen_id}\n").as_bytes())?;
    let _ = set_file_permissions_public(&cur_path);
    sync_dir(feed_dir)?;
    Ok(())
}

pub(crate) fn inspect_cloud_feed_health(
    site_root: &Path,
    last_synced_at: Option<String>,
) -> HubFeedHealthDto {
    let feed_dir = cloud_feed_base_dir(site_root);
    let active_generation = read_pointer_file(&feed_dir, HUB_CURRENT_POINTER_FILE);
    let prev_generation = read_pointer_file(&feed_dir, HUB_PREV_POINTER_FILE);
    let resolved_root = resolve_public_feed_root(&feed_dir).unwrap_or(feed_dir);
    let index_path = resolved_root.join("index.json");
    let mut item_count = 0usize;
    let mut generated_at = None;
    if let Ok(bytes) = fs::read(index_path)
        && let Ok(index) = serde_json::from_slice::<CloudCatalogIndexV1>(&bytes)
    {
        item_count = index.items.len();
        if !index.generated_at.is_empty() {
            generated_at = Some(index.generated_at);
        }
    }
    HubFeedHealthDto {
        active_generation,
        prev_generation,
        item_count,
        sequence: None,
        generated_at,
        expires_at: None,
        expiry_warning: false,
        last_synced_at,
    }
}

pub(crate) fn inspect_updates_feed_health(
    site_root: &Path,
    last_published_at: Option<String>,
    min_known_sequence: u64,
) -> (HubFeedHealthDto, Option<UpdatesIndexV1>) {
    let feed_dir = updates_feed_base_dir(site_root);
    let active_generation = read_pointer_file(&feed_dir, HUB_CURRENT_POINTER_FILE);
    let prev_generation = read_pointer_file(&feed_dir, HUB_PREV_POINTER_FILE);
    let resolved_root = resolve_public_feed_root(&feed_dir).unwrap_or(feed_dir);
    let index_path = resolved_root.join("index.json");
    let mut parsed_index = None;
    let mut item_count = 0usize;
    let mut sequence = (min_known_sequence > 0).then_some(min_known_sequence);
    let mut generated_at = None;
    let mut expires_at = None;
    let mut expiry_warning = false;

    if let Ok(bytes) = fs::read(index_path)
        && let Ok(index) = serde_json::from_slice::<UpdatesIndexV1>(&bytes)
    {
        item_count = index.packages.len();
        sequence = Some(index.sequence.max(min_known_sequence));
        generated_at = Some(index.generated_at.clone());
        expires_at = Some(index.expires_at.clone());
        if let Ok(exp_ts) = index.expires_at.parse::<jiff::Timestamp>() {
            let now_secs = jiff::Timestamp::now().as_second();
            if exp_ts.as_second() - now_secs <= HUB_EXPIRY_WARNING_SECS {
                expiry_warning = true;
            }
        }
        parsed_index = Some(index);
    }

    let dto = HubFeedHealthDto {
        active_generation,
        prev_generation,
        item_count,
        sequence,
        generated_at,
        expires_at,
        expiry_warning,
        last_synced_at: last_published_at,
    };
    (dto, parsed_index)
}

pub async fn get_hub_status(state: &AppState) -> ApiResult<HubStatusResponse> {
    let _ = Ordering::Acquire;
    let hub_mode_enabled = is_hub_mode_enabled(state).await?;
    let active_theme_id = crate::storage::hub::load_active_theme_id(&state.db).await?;
    let publisher_state = crate::storage::hub::load_hub_publisher_state(&state.db).await?;
    let published_counts = crate::storage::hub::load_published_hub_counts(&state.db).await?;
    let referenced_zips = crate::storage::hub::load_referenced_vault_sha256s(&state.db).await?;

    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let last_cloud_sync_at = publisher_state.last_cloud_sync_at.clone();
    let last_updates_published_at = publisher_state.last_updates_published_at.clone();
    let max_seq = publisher_state.max_updates_sequence;

    let (cloud_feed, updates_feed, vault_stats) = tokio::task::spawn_blocking(move || {
        let cloud = inspect_cloud_feed_health(&site_root, last_cloud_sync_at);
        let (updates, live_index) =
            inspect_updates_feed_health(&site_root, last_updates_published_at, max_seq);
        let vault = vault::inspect_vault_stats(&site_root, &referenced_zips, live_index.as_ref());
        (cloud, updates, vault)
    })
    .await
    .map_err(|_| crate::error::ApiError::internal("Failed to inspect Hub status."))?;

    let auto_sign_enabled = crate::config::env_hub_signing_key_file().is_some();
    let sync_entries = crate::storage::hub::list_hub_sync_summaries(&state.db).await?;

    Ok(HubStatusResponse {
        hub_mode_enabled,
        active_theme_id,
        cloud_feed,
        updates_feed,
        vault_zip_count: vault_stats.zip_count,
        vault_total_bytes: vault_stats.total_bytes,
        unreferenced_vault_zips: vault_stats.unreferenced_zips,
        template_warnings: publisher_state.last_cloud_warnings,
        published_counts,
        auto_sign_enabled,
        sync_entries,
    })
}
