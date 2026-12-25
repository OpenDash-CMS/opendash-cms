use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    extract_wxr_seo, meta_find, normalize_kebab_slug, normalize_term_name, parse_wp_gmt_datetime,
};

pub const MAX_WXR_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_WXR_ITEMS: usize = 10_000;
pub const MAX_WXR_TERMS: usize = 5_000;
pub const MAX_WXR_DEPTH: usize = 64;
pub const MAX_COMMERCE_UPLOAD_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_COMMERCE_ROWS: usize = 5_000;
pub const MAX_COMMERCE_PRODUCTS: usize = 2_500;
pub const MAX_COMMERCE_IMAGE_FETCHES_PER_JOB: usize = 10_000;
pub const MAX_IMPORT_WARNINGS_STORED: usize = 200;
pub const MAX_PREFLIGHT_SAMPLE_ITEMS: usize = 25;
pub const MAX_SOURCE_SCOPE_BYTES: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportSourceKind {
    WordpressWxr,
    WoocommerceCsv,
    ShopifyCsv,
    ShopeeExport,
    UniversalCsv,
}

impl ImportSourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WordpressWxr => "wordpress_wxr",
            Self::WoocommerceCsv => "woocommerce_csv",
            Self::ShopifyCsv => "shopify_csv",
            Self::ShopeeExport => "shopee_export",
            Self::UniversalCsv => "universal_csv",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "wordpress_wxr" => Some(Self::WordpressWxr),
            "woocommerce_csv" => Some(Self::WoocommerceCsv),
            "shopify_csv" => Some(Self::ShopifyCsv),
            "shopee_export" => Some(Self::ShopeeExport),
            "universal_csv" => Some(Self::UniversalCsv),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportConflictMode {
    #[default]
    Upsert,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WxrRunOptions {
    #[serde(default)]
    pub conflict_mode: ImportConflictMode,
    #[serde(default = "default_true")]
    pub sideload_media: bool,
    #[serde(default)]
    pub sideload_external_images: bool,
    #[serde(default = "default_true")]
    pub generate_redirects: bool,
    #[serde(default)]
    pub force_draft: bool,
    #[serde(default = "default_true")]
    pub strip_shortcodes: bool,
    #[serde(default = "default_true")]
    pub preserve_publish_dates: bool,
}

fn default_true() -> bool {
    true
}

impl Default for WxrRunOptions {
    fn default() -> Self {
        Self {
            conflict_mode: ImportConflictMode::Upsert,
            sideload_media: true,
            sideload_external_images: false,
            generate_redirects: true,
            force_draft: false,
            strip_shortcodes: true,
            preserve_publish_dates: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportWarningSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportWarningItem {
    pub code: String,
    pub severity: ImportWarningSeverity,
    pub external_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WxrPreflightCounts {
    pub posts: usize,
    pub pages: usize,
    pub categories: usize,
    pub tags: usize,
    pub attachments: usize,
    pub seo_entries: usize,
    pub existing_mapped_entries: usize,
    pub unmapped_slug_collisions: usize,
    pub trashed_slug_collisions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WxrPreflightSampleItem {
    pub external_id: String,
    pub post_type: String,
    pub title: String,
    pub slug: String,
    pub status: String,
    pub action: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WxrPreflightReport {
    pub site_title: String,
    pub base_site_url: Option<String>,
    pub resolved_source_scope: String,
    pub target_locale: String,
    pub counts: WxrPreflightCounts,
    pub ignored_post_types: BTreeMap<String, usize>,
    pub sample_items: Vec<WxrPreflightSampleItem>,
    pub warnings: Vec<ImportWarningItem>,
    pub total_warnings: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportPhase {
    #[default]
    Queued,
    Terms,
    Entries,
    Redirects,
    Finalizing,
    Done,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportProgressSnapshot {
    pub phase: ImportPhase,
    pub terms_done: usize,
    pub terms_total: usize,
    pub entries_done: usize,
    pub entries_total: usize,
    pub media_downloaded: usize,
    pub media_reused: usize,
    pub redirects_created: usize,
    pub warnings_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportExecutionSummary {
    pub terms_created: usize,
    pub terms_reused: usize,
    pub entries_created: usize,
    pub entries_updated: usize,
    pub entries_skipped: usize,
    pub media_downloaded: usize,
    pub media_reused: usize,
    pub media_failed: usize,
    pub redirects_created: usize,
    pub warnings_count: usize,
    #[serde(default)]
    pub variants_upserted: usize,
    #[serde(default)]
    pub images_failed: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportRollbackSummary {
    pub redirects_deleted: usize,
    pub entries_deleted: usize,
    pub entries_skipped_protected: usize,
    pub terms_deleted: usize,
    pub terms_skipped_referenced: usize,
    pub media_retained_count: usize,
    pub warnings_count: usize,
    #[serde(default)]
    pub variants_deleted: usize,
    #[serde(default)]
    pub variants_skipped_protected: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackCreatedCounts {
    pub redirects: usize,
    pub entries: usize,
    pub terms: usize,
    pub media: usize,
    #[serde(default)]
    pub variants: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrTermRecord {
    pub taxonomy: String,
    pub external_id: String,
    pub raw_slug: String,
    pub name: String,
    pub description: String,
    pub parent_slug: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrAttachmentRecord {
    pub post_id: String,
    pub url: String,
    pub title: String,
    pub alt_text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WxrSeoFields {
    pub title: Option<String>,
    pub description: Option<String>,
    pub canonical_url: Option<String>,
    pub noindex: bool,
    pub og_image_attachment_id: Option<String>,
    pub og_image_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrEntryRecord {
    pub post_id: String,
    pub post_type: String,
    pub raw_status: String,
    pub title: String,
    pub raw_slug: String,
    pub link: Option<String>,
    pub body_html: String,
    pub excerpt: String,
    pub parent_post_id: Option<String>,
    pub menu_order: i64,
    pub post_date_gmt: Option<String>,
    pub post_date_local: Option<String>,
    pub category_refs: Vec<(String, String)>,
    pub tag_refs: Vec<(String, String)>,
    pub thumbnail_attachment_id: Option<String>,
    pub seo: WxrSeoFields,
}

#[derive(Debug, Clone, Default)]
pub struct WxrParsedExport {
    pub site_title: String,
    pub site_link: Option<String>,
    pub base_site_url: Option<String>,
    pub terms: Vec<WxrTermRecord>,
    pub attachments: BTreeMap<String, WxrAttachmentRecord>,
    pub entries: Vec<WxrEntryRecord>,
    pub ignored_post_types: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WxrParseError {
    EntityForbidden,
    QuotaExceeded(&'static str),
    InvalidXml(String),
}

#[derive(Debug, Default)]
pub(super) struct ActiveTerm {
    pub taxonomy: String,
    pub term_id: String,
    pub slug: String,
    pub parent: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Default)]
pub(super) struct ActiveItem {
    pub post_id: String,
    pub post_type: String,
    pub raw_status: String,
    pub title: String,
    pub slug: String,
    pub link: String,
    pub guid: String,
    pub attachment_url: String,
    pub body_html: String,
    pub excerpt: String,
    pub parent_post_id: String,
    pub menu_order: String,
    pub post_date_gmt: String,
    pub post_date_local: String,
    pub category_refs: Vec<(String, String)>,
    pub tag_refs: Vec<(String, String)>,
    pub postmeta: Vec<(String, String)>,
    pub meta_key: String,
    pub meta_val: String,
    pub in_postmeta: bool,
}

pub(super) fn finalize_term_into(
    mut term: ActiveTerm,
    seen_terms: &mut BTreeSet<(String, String)>,
    parsed: &mut WxrParsedExport,
) {
    if term.taxonomy == "post_tag" {
        term.taxonomy = "tag".into();
    }
    if !matches!(term.taxonomy.as_str(), "category" | "tag") {
        return;
    }
    let norm_slug = normalize_kebab_slug(&term.slug, &term.name, "t-", 64);
    if !seen_terms.insert((term.taxonomy.clone(), norm_slug.clone())) {
        return;
    }
    let external_id = if !term.term_id.is_empty() {
        format!("{}:{}", term.taxonomy, term.term_id)
    } else {
        format!("{}:slug:{}", term.taxonomy, norm_slug)
    };
    let (name, _) = normalize_term_name(&term.name, &norm_slug);
    parsed.terms.push(WxrTermRecord {
        taxonomy: term.taxonomy,
        external_id,
        raw_slug: term.slug,
        name,
        description: term.description,
        parent_slug: (!term.parent.is_empty() && term.parent != "0").then_some(term.parent),
    });
}

pub(super) fn finalize_item_into(
    item: ActiveItem,
    seen_terms: &mut BTreeSet<(String, String)>,
    parsed: &mut WxrParsedExport,
) {
    let ptype = if item.post_type.is_empty() {
        "post".into()
    } else {
        item.post_type
    };
    if ptype == "attachment" {
        let url = if !item.attachment_url.is_empty() {
            item.attachment_url
        } else {
            item.guid
        };
        if !item.post_id.is_empty() && !url.is_empty() {
            let alt = meta_find(&item.postmeta, "_wp_attachment_image_alt").unwrap_or_default();
            parsed.attachments.insert(
                item.post_id.clone(),
                WxrAttachmentRecord {
                    post_id: item.post_id,
                    url,
                    title: item.title.trim().into(),
                    alt_text: alt,
                },
            );
        }
        return;
    }
    if !matches!(ptype.as_str(), "post" | "page") {
        *parsed.ignored_post_types.entry(ptype).or_insert(0) += 1;
        return;
    }
    for (tax, refs) in [("category", &item.category_refs), ("tag", &item.tag_refs)] {
        for (slug, label) in refs {
            if parsed.terms.len() < MAX_WXR_TERMS && seen_terms.insert((tax.into(), slug.clone())) {
                let (name, _) = normalize_term_name(label, slug);
                parsed.terms.push(WxrTermRecord {
                    taxonomy: tax.into(),
                    external_id: format!("{tax}:slug:{slug}"),
                    raw_slug: slug.clone(),
                    name,
                    description: String::new(),
                    parent_slug: None,
                });
            }
        }
    }
    let thumb_id = meta_find(&item.postmeta, "_thumbnail_id").filter(|v| !v.is_empty() && v != "0");
    let seo = extract_wxr_seo(&item.postmeta, item.title.trim());
    parsed.entries.push(WxrEntryRecord {
        post_id: item.post_id,
        post_type: ptype,
        raw_status: item.raw_status,
        title: item.title,
        raw_slug: item.slug,
        link: (!item.link.is_empty()).then_some(item.link),
        body_html: item.body_html,
        excerpt: item.excerpt,
        parent_post_id: (!item.parent_post_id.is_empty() && item.parent_post_id != "0")
            .then_some(item.parent_post_id),
        menu_order: item.menu_order.parse::<i64>().unwrap_or(0),
        post_date_gmt: parse_wp_gmt_datetime(&item.post_date_gmt),
        post_date_local: (!item.post_date_local.is_empty()
            && !item.post_date_local.starts_with("0000-"))
        .then_some(item.post_date_local),
        category_refs: item.category_refs,
        tag_refs: item.tag_refs,
        thumbnail_attachment_id: thumb_id,
        seo,
    });
}
