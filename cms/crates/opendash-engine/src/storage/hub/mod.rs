//! SQLite storage queries and adapters for the Official OpenDash Hub (`cloud_template`,
//! `theme_package`, `plugin_package`, `core_release`, `_hub_publisher_state`, and vault refs).

mod github;
mod github_events;
mod packages;
mod state_and_counts;
mod templates;
pub mod updates_v2;

use std::collections::BTreeMap;

use opendash_core::{
    builder::BuilderDocument, cloud_library::CloudTemplateKind, updates::OfficialPackageKind,
};
use serde_json::Value;

pub use github::*;
pub use github_events::*;
pub use packages::*;
pub use state_and_counts::*;
pub use templates::*;

#[derive(Debug, Clone)]
pub struct HubFeedTermRow {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HubFeedTemplateRow {
    pub entry_id: i64,
    pub slug: String,
    pub title: String,
    pub locale: String,
    pub values: BTreeMap<String, Value>,
    pub category_slug: Option<String>,
    pub collection_slug: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct HubCloudFeedSnapshot {
    pub default_locale: String,
    pub categories: Vec<HubFeedTermRow>,
    pub collections: Vec<HubFeedTermRow>,
    pub templates: Vec<HubFeedTemplateRow>,
}

#[derive(Debug, Clone)]
pub struct HubCoreReleaseFeedRow {
    pub entry_id: i64,
    pub slug: String,
    pub version: String,
    pub security_advisory: bool,
    pub release_url: String,
    pub changelog_highlights: Vec<String>,
    pub released_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HubPackageFeedRow {
    pub kind: OfficialPackageKind,
    pub entry_id: i64,
    pub slug: String,
    pub name: String,
    pub package_id: String,
    pub version: String,
    pub min_cms_version: Option<String>,
    pub security_advisory: bool,
    pub changelog_summary: Option<String>,
    pub release_url: Option<String>,
    pub zip_sha256: String,
    pub zip_size_bytes: u64,
    pub content_digest: String,
    pub released_at: Option<String>,
    pub known_version_digests: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct HubUpdatesFeedSnapshot {
    pub cores: Vec<HubCoreReleaseFeedRow>,
    pub packages: Vec<HubPackageFeedRow>,
}

#[derive(Debug, Clone)]
pub struct HubTemplateImportDraftInput {
    pub slug: String,
    pub title: String,
    pub kind: CloudTemplateKind,
    pub category: String,
    pub collection: Option<String>,
    pub tags: Vec<String>,
    pub description: Option<String>,
    pub min_cms_version: Option<String>,
    pub featured_image_id: Option<String>,
    pub mobile_preview_id: Option<String>,
    pub document: BuilderDocument,
}

#[derive(Debug, Clone)]
pub struct HubPackageUpsertInput {
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub title: String,
    pub description: Option<String>,
    pub version: String,
    pub min_cms_version: Option<String>,
    pub runtime_kind: Option<String>,
    pub zip_sha256: String,
    pub zip_size_bytes: u64,
    pub content_digest: String,
}

#[derive(Debug, Clone)]
pub struct HubPackageUpsertOutcome {
    pub entry_id: i64,
    pub slug: String,
    pub created: bool,
    pub archived_previous_version: Option<String>,
}
