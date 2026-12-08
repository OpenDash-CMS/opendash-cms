//! Pure contracts and backup logical-key validation for the Official OpenDash
//! Hub Publisher (`cloud_template`, `theme_package`, `plugin_package`, `core_release`).
//! Uses strictly `{serde, serde_json, url}` with zero I/O, SQL, HTTP, or crypto.

pub mod backup_rules;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use backup_rules::*;

pub const OPENDASHCMS_THEME_ID: &str = "opendashcms-theme";
pub const HUB_CPT_KEYS: [&str; 4] = [
    "cloud_template",
    "theme_package",
    "plugin_package",
    "core_release",
];
pub const HUB_PACKAGE_VAULT_DIR: &str = "hub-vault";
pub const HUB_CURRENT_POINTER_FILE: &str = "CURRENT";
pub const HUB_PREV_POINTER_FILE: &str = "PREV";
pub const HUB_RELEASES_DIR: &str = "releases";
pub const HUB_PUBLISHER_OPTION_KEY: &str = "_hub_publisher_state";
pub const MAX_HUB_RELEASE_HISTORY: usize = 32;
pub const HUB_EXPIRY_WARNING_SECS: i64 = 72 * 3600;
pub const HUB_DEFAULT_EXPIRES_DAYS: u16 = 14;
pub const HUB_MAX_EXPIRES_DAYS: u16 = 30;
pub const MAX_CLOUD_FEED_JSON_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_CLOUD_FEED_ASSET_BYTES: u64 = 8 * 1024 * 1024;

pub fn valid_hub_generation_id(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 64 {
        return false;
    }
    let bytes = raw.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

pub fn valid_sha256_lower(raw: &str) -> bool {
    raw.len() == 64 && raw.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn valid_hub_package_id(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes[0].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubFeedHealthDto {
    pub active_generation: Option<String>,
    pub prev_generation: Option<String>,
    pub item_count: usize,
    pub sequence: Option<u64>,
    pub generated_at: Option<String>,
    pub expires_at: Option<String>,
    pub expiry_warning: bool,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubTemplateWarningDto {
    pub entry_id: i64,
    pub slug: String,
    pub title: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubSyncEntrySummaryDto {
    pub entry_id: i64,
    pub type_key: String,
    pub slug: String,
    pub title: String,
    pub publication_status: String,
    #[serde(default)]
    pub source_repo_url: Option<String>,
    #[serde(default)]
    pub repo_subpath: Option<String>,
    #[serde(default)]
    pub git_ref: Option<String>,
    #[serde(default)]
    pub release_zip_url: Option<String>,
    #[serde(default)]
    pub sync_status: Option<String>,
    #[serde(default)]
    pub synced_source_key: Option<String>,
    #[serde(default)]
    pub failed_source_key: Option<String>,
    #[serde(default)]
    pub last_sync_error: Option<String>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubSyncEntryOutcome {
    pub entry_id: i64,
    pub type_key: String,
    pub slug: String,
    pub status: String,
    #[serde(default)]
    pub version: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubGitHubSyncReport {
    pub checked: usize,
    pub synced: usize,
    pub skipped: usize,
    pub failed: usize,
    #[serde(default)]
    pub outcomes: Vec<HubSyncEntryOutcome>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubFullSyncReport {
    pub github: HubGitHubSyncReport,
    pub cloud_feed_synced: bool,
    #[serde(default)]
    pub auto_signed_sequence: Option<u64>,
    #[serde(default)]
    pub auto_sign_skipped_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubStatusResponse {
    pub hub_mode_enabled: bool,
    pub active_theme_id: Option<String>,
    pub cloud_feed: HubFeedHealthDto,
    pub updates_feed: HubFeedHealthDto,
    pub vault_zip_count: usize,
    pub vault_total_bytes: u64,
    pub unreferenced_vault_zips: usize,
    pub template_warnings: Vec<HubTemplateWarningDto>,
    pub published_counts: HubPublishedCountsDto,
    #[serde(default)]
    pub auto_sign_enabled: bool,
    #[serde(default)]
    pub sync_entries: Vec<HubSyncEntrySummaryDto>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPublishedCountsDto {
    pub cloud_templates: usize,
    pub theme_packages: usize,
    pub plugin_packages: usize,
    pub core_releases: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubCloudSyncReport {
    pub generation: String,
    pub published_count: usize,
    pub skipped_warnings: Vec<HubTemplateWarningDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubTemplateImportResult {
    pub entry_id: i64,
    pub slug: String,
    pub title: String,
    pub created: bool,
    pub imported_assets: usize,
    pub reused_assets: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPackageUploadResult {
    pub kind: crate::updates::OfficialPackageKind,
    pub entry_id: i64,
    pub slug: String,
    pub package_id: String,
    pub version: String,
    pub min_cms_version: Option<String>,
    pub zip_sha256: String,
    pub zip_size_bytes: u64,
    pub content_digest: String,
    pub created: bool,
    pub archived_previous_version: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPrepareUpdatesInput {
    #[serde(default)]
    pub expires_days: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPreparedUpdatesResponse {
    pub raw_index_json: String,
    pub sequence: u64,
    pub expires_at: String,
    pub package_count: usize,
    pub core_version: String,
    #[serde(default)]
    pub skipped_packages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPublishUpdatesInput {
    pub raw_index_json: String,
    pub signature: crate::updates::UpdatesIndexSignatureV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPublishUpdatesResult {
    pub generation: String,
    pub sequence: u64,
    pub key_id: String,
    pub expires_at: String,
    pub package_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubRollbackInput {
    pub feed: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum HubRollbackResponse {
    Swapped {
        feed: String,
        active_generation: String,
    },
    PreparedCandidate {
        feed: String,
        candidate: HubPreparedUpdatesResponse,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubVaultGcReport {
    pub removed_vault_zips: usize,
    pub removed_feed_generations: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPublisherStateV1 {
    #[serde(default)]
    pub last_cloud_sync_at: Option<String>,
    #[serde(default)]
    pub last_cloud_warnings: Vec<HubTemplateWarningDto>,
    #[serde(default)]
    pub max_updates_sequence: u64,
    #[serde(default)]
    pub last_updates_published_at: Option<String>,
    #[serde(default)]
    pub last_updates_key_id: Option<String>,
    #[serde(default)]
    pub last_updates_expires_at: Option<String>,
}
