//! Data Import runtime (Wave 1 WXR & Wave 2 Commerce): staging, XLSX unpacker, sideloader, and worker.

pub mod commerce_worker;
pub mod sideload;
pub mod worker;
pub mod xlsx_zip;

#[cfg(test)]
mod commerce_tests;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use tokio::sync::Notify;

use crate::config::{BindMode, RuntimeConfigV1};
use crate::error::{ApiError, ApiResult};
use crate::paths::{
    SitePaths, reject_reparse_or_symlink_ancestors, reject_reparse_or_symlink_entry,
};

pub use worker::spawn_data_import_worker;

#[derive(Debug, Default)]
pub struct DataImportWakeup {
    notify: Notify,
}

impl DataImportWakeup {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn wake(&self) {
        self.notify.notify_one();
    }

    pub async fn notified(&self) {
        self.notify.notified().await;
    }
}

pub fn imports_staging_dir(paths: &SitePaths) -> PathBuf {
    paths.runtime_dir().join("staging").join("imports")
}

pub fn allow_import_loopback(runtime_cfg: &RuntimeConfigV1) -> bool {
    let env_enabled = std::env::var("OPENDASH_IMPORT_ALLOW_LOOPBACK")
        .is_ok_and(|v| v.trim() == "1" || v.trim().eq_ignore_ascii_case("true"));
    env_enabled
        && runtime_cfg.bind_mode == BindMode::Loopback
        && runtime_cfg.bind_addr.is_loopback()
}

pub fn resolve_staged_import_path(paths: &SitePaths, rel_path: &str) -> ApiResult<PathBuf> {
    let rel = Path::new(rel_path);
    if rel.is_absolute()
        || rel.components().next().is_none()
        || rel.components().any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(ApiError::conflict(
            crate::storage::data_import::ERR_STAGED_FILE_MISSING,
        ));
    }
    let root = imports_staging_dir(paths);
    let full = root.join(rel);
    reject_reparse_or_symlink_ancestors(&root)
        .and_then(|()| reject_reparse_or_symlink_entry(&full))
        .map_err(|_| ApiError::conflict(crate::storage::data_import::ERR_STAGED_FILE_MISSING))?;
    Ok(full)
}

pub async fn remove_staged_import_file(paths: &SitePaths, rel_path: Option<&str>) {
    let Some(rel) = rel_path.filter(|s| !s.trim().is_empty()) else {
        return;
    };
    if let Ok(full) = resolve_staged_import_path(paths, rel) {
        let _ = tokio::fs::remove_file(full).await;
    }
}

pub async fn sweep_stale_staged_import_files(paths: &SitePaths, retained_rel_paths: &[String]) {
    let dir = imports_staging_dir(paths);
    if !dir.is_dir() {
        return;
    }
    let retained: HashSet<String> = retained_rel_paths
        .iter()
        .map(|s| s.trim().to_owned())
        .collect();
    if let Ok(mut entries) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if !retained.contains(name_str.as_ref()) {
                let path = entry.path();
                if path.is_file() {
                    let _ = tokio::fs::remove_file(path).await;
                } else if path.is_dir() {
                    let _ = tokio::fs::remove_dir_all(path).await;
                }
            }
        }
    }
}

pub fn parse_wp_local_datetime_utc(raw: &str, site_tz: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() != 19 || trimmed.starts_with("0000-") {
        return None;
    }
    let iso_like = format!("{}T{}", &trimmed[..10], &trimmed[11..19]);
    let civil = iso_like.parse::<jiff::civil::DateTime>().ok()?;
    let tz = jiff::tz::TimeZone::get(site_tz).unwrap_or(jiff::tz::TimeZone::UTC);
    let zoned = civil.to_zoned_datetime(tz).ok()?;
    Some(zoned.timestamp().to_string())
}

pub fn shared_wakeup() -> Arc<DataImportWakeup> {
    Arc::new(DataImportWakeup::new())
}
