//! Wave 2 Content, Navigation, Media, Taxonomy & SEO/Public Edge hook/filter DTOs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const EVENT_CONTENT_AFTER_TRASH: &str = "content/after_trash";
pub const EVENT_CONTENT_AFTER_RESTORE: &str = "content/after_restore";
pub const FILTER_CONTENT_RENDER_HTML: &str = "filter:content/render_html";
pub const FILTER_NAV_MENU_ITEMS: &str = "filter:nav/menu_items";
pub const FILTER_MEDIA_BEFORE_UPLOAD: &str = "filter:media/before_upload";
pub const EVENT_MEDIA_AFTER_UPLOAD: &str = "media/after_upload";
pub const EVENT_MEDIA_AFTER_DELETE: &str = "media/after_delete";
pub const FILTER_TAXONOMY_PREPARE_SAVE: &str = "filter:taxonomy/prepare_save";
pub const EVENT_TAXONOMY_AFTER_SAVE: &str = "taxonomy/after_save";
pub const EVENT_TAXONOMY_AFTER_DELETE: &str = "taxonomy/after_delete";
pub const FILTER_SEO_ROBOTS_TXT: &str = "filter:seo/robots_txt";
pub const FILTER_SEO_SITEMAP_ENTRIES: &str = "filter:seo/sitemap_entries";
pub const FILTER_PUBLIC_NOT_FOUND: &str = "filter:public/not_found";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentAfterTrashPayload {
    pub type_key: String,
    pub id: i64,
    pub entry_id: i64,
    pub version: Option<i64>,
    pub locale: String,
    pub publication_before: Option<String>,
    pub publication_status: Option<String>,
    pub translation_group_id: String,
    pub trashed_at: Option<String>,
    pub detached_parent_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentAfterRestorePayload {
    pub type_key: String,
    pub id: i64,
    pub entry_id: i64,
    pub version: Option<i64>,
    pub locale: String,
    pub publication_status: Option<String>,
    pub translation_group_id: String,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRenderHtmlPayload {
    pub entry_id: i64,
    pub type_key: String,
    pub version: i64,
    pub locale: String,
    pub content_mode: String,
    pub html: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRenderHtmlOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavMenuItemInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    pub label: String,
    pub url: String,
    #[serde(default)]
    pub is_external: bool,
    #[serde(default)]
    pub children: Vec<NavMenuItemInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavMenuItemsPayload {
    pub menu_id: i64,
    pub menu_key: String,
    pub title: String,
    pub locale: String,
    pub is_customer_logged_in: bool,
    pub items: Vec<NavMenuItemInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavMenuItemsOutput {
    pub items: Vec<NavMenuItemInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaBeforeUploadPayload {
    pub operation: String,
    pub media_id: Option<String>,
    pub kind: String,
    pub filename: String,
    pub title: Option<String>,
    pub alt_text: Option<String>,
    pub mime_type: String,
    pub extension: String,
    pub byte_size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub content_sha256: String,
    pub actor_user_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum MediaBeforeUploadDecision {
    Allow {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alt_text: Option<String>,
    },
    Reject {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaAfterUploadPayload {
    pub operation: String,
    pub media_id: String,
    pub kind: String,
    pub filename: String,
    pub title: Option<String>,
    pub alt_text: Option<String>,
    pub mime_type: String,
    pub extension: String,
    pub byte_size: i64,
    pub width: i64,
    pub height: i64,
    pub duration_ms: Option<i64>,
    pub content_sha256: String,
    pub generation: i64,
    pub version: i64,
    pub deduplicated: bool,
    pub actor_user_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaAfterDeletePayload {
    pub media_id: String,
    pub kind: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_size: i64,
    pub content_sha256: String,
    pub actor_user_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaxonomyPrepareSavePayload {
    pub operation: String,
    pub term_id: Option<i64>,
    pub kind: String,
    pub public: bool,
    pub locale: String,
    pub name: String,
    pub slug: String,
    pub parent_id: Option<i64>,
    pub description: String,
    pub sort_order: i32,
    pub featured_image_media_id: Option<String>,
    pub candidate_values: BTreeMap<String, Value>,
    pub actor_user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum TaxonomyPrepareSaveDecision {
    Allow {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slug: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sort_order: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        featured_image_media_id: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        values_patch: BTreeMap<String, Value>,
    },
    Reject {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxonomyAfterSavePayload {
    pub operation: String,
    pub term_id: i64,
    pub kind: String,
    pub public: bool,
    pub locale: String,
    pub translation_group_id: String,
    pub name: String,
    pub slug: String,
    pub parent_id: Option<i64>,
    pub sort_order: i32,
    pub version: i64,
    pub actor_user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxonomyAfterDeletePayload {
    pub term_id: i64,
    pub kind: String,
    pub public: bool,
    pub locale: String,
    pub translation_group_id: String,
    pub name: String,
    pub slug: String,
    pub parent_id: Option<i64>,
    pub version: i64,
    pub actor_user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeoRobotsTxtPayload {
    pub text: String,
    pub indexing_enabled: bool,
    pub public_origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeoRobotsTxtOutput {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeoSitemapEntriesPayload {
    pub public_origin: String,
    pub default_locale: String,
    pub enabled_locales: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeoSitemapEntry {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lastmod: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changefreq: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicNotFoundPayload {
    pub method: String,
    pub path: String,
    pub raw_query: Option<String>,
    pub locale: Option<String>,
    pub origin_host: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum PublicNotFoundDecision {
    Pass,
    Redirect {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
        location: String,
    },
}
