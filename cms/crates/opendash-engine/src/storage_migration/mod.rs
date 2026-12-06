//! Offline layout conversion; all SQL is delegated to storage::storage_layout.
mod capacity;
use capacity::require_capacity;
mod conversion;
mod files;
mod planning;
mod recovery_bundle;
use crate::{
    error::{ApiError, ApiResult},
    paths::SitePaths,
};
pub use conversion::*;
pub use files::*;
pub use planning::*;
pub use recovery_bundle::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub key: String,
    pub sha256: String,
    pub size: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyEntry {
    pub source: String,
    pub target: String,
    pub sha256: String,
    pub size: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaMove {
    pub id: String,
    pub location: opendash_core::package_storage::MediaLocation,
    pub copies: Vec<CopyEntry>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageMove {
    pub draft: crate::storage::package_installations::PackageDraft,
    pub source: String,
    pub old_revision_ids: Vec<String>,
    pub enabled: bool,
    pub old_generation: i64,
    pub copies: Vec<CopyEntry>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationPlan {
    #[serde(default)]
    pub retired_files: Vec<String>,
    #[serde(default)]
    pub embedded_paths: Vec<LegacyPathAudit>,
    pub version: u32,
    pub run_id: String,
    pub source_root: PathBuf,
    pub source_db: PathBuf,
    pub source_schema: i64,
    pub source_db_digest: String,
    pub source_files: Vec<FileEntry>,
    pub packages: Vec<PackageMove>,
    pub media: Vec<MediaMove>,
    pub selected_theme: Option<String>,
    pub aliases: BTreeMap<String, String>,
    pub warnings: Vec<String>,
    pub conflicts: Vec<String>,
    pub created_at: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupReceipt {
    pub version: u32,
    pub mode: String,
    pub bundle: PathBuf,
    pub source_root: PathBuf,
    pub source_db: PathBuf,
    pub db_digest: String,
    pub source_inventory_digest: String,
    pub files: Vec<FileEntry>,
    pub manifest_sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationRun {
    pub version: u32,
    pub plan: MigrationPlan,
    pub backup: BackupReceipt,
    pub phase: String,
    pub copied: Vec<String>,
    pub cutover_db_digest: Option<String>,
    pub cutover_files: Vec<FileEntry>,
    pub last_error: Option<String>,
}

pub fn digest_json<T: Serialize>(value: &T) -> ApiResult<String> {
    use sha2::{Digest, Sha256};
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}
pub fn run_path(paths: &SitePaths, id: &str) -> ApiResult<PathBuf> {
    if !opendash_core::backup::is_valid_sha256_hex(id) {
        return Err(ApiError::bad_request("Invalid migration run ID"));
    }
    Ok(paths
        .site_root()
        .join("runtime/storage-migration")
        .join(id)
        .join("manifest.json"))
}
pub fn failpoint(name: &str) -> ApiResult<()> {
    if std::env::var("OPENDASH_STORAGE_FAILPOINT").ok().as_deref() == Some(name) {
        return Err(ApiError::internal(format!("storage_failpoint:{name}")));
    }
    Ok(())
}

mod startup;
pub use startup::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeAlias {
    pub package_id: String,
    pub files: BTreeMap<String, String>,
}
pub fn write_aliases(paths: &SitePaths, plan: &MigrationPlan) -> ApiResult<()> {
    let mut aliases: BTreeMap<String, ThemeAlias> = BTreeMap::new();
    for (digest, id) in &plan.aliases {
        if let Some(pkg) = plan
            .packages
            .iter()
            .find(|p| p.draft.kind == "theme" && &p.draft.package_id == id)
        {
            aliases.insert(
                digest.clone(),
                ThemeAlias {
                    package_id: id.clone(),
                    files: serde_json::from_str(&pkg.draft.file_digests_json)?,
                },
            );
        }
    }
    write_private(
        &paths.site_root().join("runtime/storage-aliases.json"),
        &aliases,
    )
}

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegacyPathAudit {
    pub location: String,
    pub url: String,
}
