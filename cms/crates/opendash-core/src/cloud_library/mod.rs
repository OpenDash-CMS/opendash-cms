//! Portable Cloud Template Library (`CloudLibraryV1`) schema, compatibility
//! evaluation, same-origin URL containment, and `$media:<key>` placeholder rewriting.

mod export;
mod validation;

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use export::*;
pub use validation::*;

pub const CLOUD_LIBRARY_SCHEMA_VERSION: u8 = 1;
pub const MAX_CLOUD_CATALOG_ITEMS: usize = 1_000;
pub const MAX_CLOUD_PACKAGE_ASSETS: usize = 24;
pub const MAX_CLOUD_INDEX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CLOUD_ITEM_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CLOUD_TOTAL_ASSETS_BYTES: usize = 48 * 1024 * 1024;
pub const CLOUD_MEDIA_PREFIX: &str = "$media:";

/// Blocks disallowed inside portable Cloud templates because they bind to site-specific
/// state, raw template parts, archive context, unsafe HTML, or unsupported media kinds.
pub const FORBIDDEN_CLOUD_BLOCKS: &[&str] = &[
    "core/pattern-ref",
    "core/contact-form",
    "core/template-part",
    "core/entry-title",
    "core/entry-featured-image",
    "core/entry-meta",
    "core/entry-excerpt",
    "core/entry-terms",
    "core/entry-field",
    "core/entry-content",
    "core/entry-author-box",
    "core/entry-prev-next",
    "core/entry-related",
    "core/archive-loop",
    "core/archive-title",
    "core/archive-pagination",
    "core/taxonomy-filter",
    "core/search-results",
    "core/search-title",
    "core/menu",
    "core/site-brand",
    "core/video",
    "core/html",
    "core/toc",
    "core/breadcrumbs",
    "core/language-switcher",
    "core/archive-description",
    "core/archive-featured-image",
    "core/entry-nav",
    "core/search-form",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudTemplateKind {
    Section,
    Page,
}

impl CloudTemplateKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Section => "section",
            Self::Page => "page",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudCatalogCategoryV1 {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudCatalogCollectionV1 {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudCatalogItemV1 {
    pub slug: String,
    pub title: String,
    pub kind: CloudTemplateKind,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobile_preview_url: Option<String>,
    pub item_url: String,
    #[serde(default)]
    pub block_count: u16,
    #[serde(default)]
    pub required_blocks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cms_version: Option<String>,
    pub content_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudCatalogIndexV1 {
    pub schema_version: u8,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub categories: Vec<CloudCatalogCategoryV1>,
    #[serde(default)]
    pub collections: Vec<CloudCatalogCollectionV1>,
    #[serde(default)]
    pub items: Vec<CloudCatalogItemV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudTemplateAssetV1 {
    pub key: String,
    pub url: String,
    pub sha256: String,
    pub mime_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudTemplatePackageRawV1 {
    pub schema_version: u8,
    pub slug: String,
    pub title: String,
    pub kind: CloudTemplateKind,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cms_version: Option<String>,
    #[serde(default)]
    pub assets: Vec<CloudTemplateAssetV1>,
    pub document: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudTemplatePackageV1 {
    pub schema_version: u8,
    pub slug: String,
    pub title: String,
    pub kind: CloudTemplateKind,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cms_version: Option<String>,
    #[serde(default)]
    pub assets: Vec<CloudTemplateAssetV1>,
    pub document: crate::builder::BuilderDocument,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudItemCompatibility {
    pub compatible: bool,
    pub missing_blocks: Vec<String>,
    pub requires_newer_cms: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudLibraryError {
    InvalidSchemaVersion(u8),
    TooManyItems,
    DuplicateSlug(String),
    InvalidSlug,
    InvalidTitle,
    InvalidCategory,
    TooManyTags,
    InvalidDescription,
    InvalidBlockId(String),
    ForbiddenBlock(String),
    EmptyDocument,
    RequiresNewerCms(String),
    InvalidDocumentAst(String),
    TooManyAssets,
    InvalidAssetKey(String),
    DuplicateAssetKey(String),
    InvalidAssetMimeType(String),
    InvalidSha256,
    MissingReferencedAsset(String),
    LeakedLocalMediaId(String),
    UnresolvedMediaPlaceholder(String),
    UnsafeAssetUrl,
    InvalidSemver,
}

impl fmt::Display for CloudLibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchemaVersion(v) => {
                write!(f, "Unsupported Cloud Library schema version: {v}.")
            }
            Self::TooManyItems => write!(
                f,
                "Cloud catalog exceeds maximum item count ({MAX_CLOUD_CATALOG_ITEMS})."
            ),
            Self::DuplicateSlug(s) => write!(f, "Duplicate cloud template slug: {s}."),
            Self::InvalidSlug => f.write_str("Cloud template slug is invalid."),
            Self::InvalidTitle => f.write_str("Cloud template title is invalid."),
            Self::InvalidCategory => f.write_str("Cloud template category is invalid."),
            Self::TooManyTags => f.write_str("Cloud template has too many tags."),
            Self::InvalidDescription => f.write_str("Cloud template description exceeds limit."),
            Self::InvalidBlockId(id) => {
                write!(f, "Invalid block identifier in cloud template: {id}.")
            }
            Self::ForbiddenBlock(id) => {
                write!(f, "Block is not allowed in portable cloud templates: {id}.")
            }
            Self::EmptyDocument => f.write_str("Cloud template document contains no blocks."),
            Self::RequiresNewerCms(ver) => write!(
                f,
                "Cloud template requires a newer OpenDash CMS version ({ver})."
            ),
            Self::InvalidDocumentAst(msg) => {
                write!(f, "Invalid cloud template Builder document: {msg}")
            }
            Self::TooManyAssets => write!(
                f,
                "Cloud template exceeds maximum asset count ({MAX_CLOUD_PACKAGE_ASSETS})."
            ),
            Self::InvalidAssetKey(key) => write!(f, "Invalid cloud template asset key: {key}."),
            Self::DuplicateAssetKey(key) => write!(f, "Duplicate cloud template asset key: {key}."),
            Self::InvalidAssetMimeType(mime) => {
                write!(f, "Unsupported cloud asset MIME type: {mime}.")
            }
            Self::InvalidSha256 => {
                f.write_str("Invalid SHA-256 digest in cloud template metadata.")
            }
            Self::MissingReferencedAsset(key) => {
                write!(f, "Cloud template references missing asset key: {key}.")
            }
            Self::LeakedLocalMediaId(block_id) => write!(
                f,
                "Cloud template contains unmapped local media ID in {block_id}."
            ),
            Self::UnresolvedMediaPlaceholder(key) => {
                write!(f, "Missing imported media mapping for placeholder: {key}.")
            }
            Self::UnsafeAssetUrl => {
                f.write_str("Cloud template URL is outside the configured trusted origin.")
            }
            Self::InvalidSemver => {
                f.write_str("Invalid version constraint in cloud template metadata.")
            }
        }
    }
}

impl std::error::Error for CloudLibraryError {}

pub fn valid_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn valid_cloud_asset_key(key: &str) -> bool {
    (1..=48).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn valid_cloud_asset_mime(mime: &str) -> bool {
    matches!(mime, "image/webp" | "image/png" | "image/jpeg")
}

pub(crate) fn valid_text_bounded(text: &str, min_chars: usize, max_chars: usize) -> bool {
    let trimmed = text.trim();
    let count = trimmed.chars().count();
    count >= min_chars && count <= max_chars && !text.chars().any(char::is_control)
}
