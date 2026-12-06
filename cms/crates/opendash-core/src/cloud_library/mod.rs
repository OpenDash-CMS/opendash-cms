//! Portable Cloud Template Library (`CloudLibraryV1`) schema, compatibility
//! evaluation, same-origin URL containment, and `$media:<key>` placeholder rewriting.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::{
    block_schema::RegisteredBlockSchema,
    builder::{BlockNode, BuilderDocument},
    field_schema::{FieldSpec, FieldType},
    id::{valid_kebab_segment_with_limit, valid_namespaced_block_id},
    registry::{DeclarationState, ProviderStatus, RegistryCatalog},
};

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
    pub document: BuilderDocument,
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
            Self::InvalidSchemaVersion(v) => write!(f, "Unsupported Cloud Library schema version: {v}."),
            Self::TooManyItems => write!(f, "Cloud catalog exceeds maximum item count ({MAX_CLOUD_CATALOG_ITEMS})."),
            Self::DuplicateSlug(s) => write!(f, "Duplicate cloud template slug: {s}."),
            Self::InvalidSlug => f.write_str("Cloud template slug is invalid."),
            Self::InvalidTitle => f.write_str("Cloud template title is invalid."),
            Self::InvalidCategory => f.write_str("Cloud template category is invalid."),
            Self::TooManyTags => f.write_str("Cloud template has too many tags."),
            Self::InvalidDescription => f.write_str("Cloud template description exceeds limit."),
            Self::InvalidBlockId(id) => write!(f, "Invalid block identifier in cloud template: {id}."),
            Self::ForbiddenBlock(id) => write!(f, "Block is not allowed in portable cloud templates: {id}."),
            Self::EmptyDocument => f.write_str("Cloud template document contains no blocks."),
            Self::RequiresNewerCms(ver) => write!(f, "Cloud template requires a newer OpenDash CMS version ({ver})."),
            Self::InvalidDocumentAst(msg) => write!(f, "Invalid cloud template Builder document: {msg}"),
            Self::TooManyAssets => write!(f, "Cloud template exceeds maximum asset count ({MAX_CLOUD_PACKAGE_ASSETS})."),
            Self::InvalidAssetKey(key) => write!(f, "Invalid cloud template asset key: {key}."),
            Self::DuplicateAssetKey(key) => write!(f, "Duplicate cloud template asset key: {key}."),
            Self::InvalidAssetMimeType(mime) => write!(f, "Unsupported cloud asset MIME type: {mime}."),
            Self::InvalidSha256 => f.write_str("Invalid SHA-256 digest in cloud template metadata."),
            Self::MissingReferencedAsset(key) => write!(f, "Cloud template references missing asset key: {key}."),
            Self::LeakedLocalMediaId(block_id) => write!(f, "Cloud template contains unmapped local media ID in {block_id}."),
            Self::UnresolvedMediaPlaceholder(key) => write!(f, "Missing imported media mapping for placeholder: {key}."),
            Self::UnsafeAssetUrl => f.write_str("Cloud template URL is outside the configured trusted origin."),
            Self::InvalidSemver => f.write_str("Invalid version constraint in cloud template metadata."),
        }
    }
}

impl std::error::Error for CloudLibraryError {}

pub fn valid_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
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

fn valid_text_bounded(text: &str, min_chars: usize, max_chars: usize) -> bool {
    let trimmed = text.trim();
    let count = trimmed.chars().count();
    count >= min_chars
        && count <= max_chars
        && !text.chars().any(char::is_control)
}

fn valid_slug_or_key(value: &str, max_len: usize) -> bool {
    valid_kebab_segment_with_limit(value, max_len)
}

pub fn parse_semver_triplet(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    let core = trimmed.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn cms_satisfies_min_version(
    current: &str,
    min_required: Option<&str>,
) -> Result<bool, CloudLibraryError> {
    let Some(req_raw) = min_required.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(true);
    };
    let req = parse_semver_triplet(req_raw).ok_or(CloudLibraryError::InvalidSemver)?;
    let cur = parse_semver_triplet(current).ok_or(CloudLibraryError::InvalidSemver)?;
    Ok(cur >= req)
}

pub fn is_portable_cloud_block(block_id: &str, kind: CloudTemplateKind) -> bool {
    if !valid_namespaced_block_id(block_id) || !block_id.starts_with("core/") {
        return false;
    }
    if FORBIDDEN_CLOUD_BLOCKS.contains(&block_id) {
        return false;
    }
    if block_id == "core/list" && kind != CloudTemplateKind::Page {
        return false;
    }
    true
}

pub fn validate_catalog_index(index: &CloudCatalogIndexV1) -> Result<(), CloudLibraryError> {
    if index.schema_version != CLOUD_LIBRARY_SCHEMA_VERSION {
        return Err(CloudLibraryError::InvalidSchemaVersion(index.schema_version));
    }
    if index.items.len() > MAX_CLOUD_CATALOG_ITEMS {
        return Err(CloudLibraryError::TooManyItems);
    }
    let mut seen_slugs = BTreeSet::new();
    for item in &index.items {
        if !valid_slug_or_key(&item.slug, 64) {
            return Err(CloudLibraryError::InvalidSlug);
        }
        if !seen_slugs.insert(item.slug.as_str()) {
            return Err(CloudLibraryError::DuplicateSlug(item.slug.clone()));
        }
        if !valid_text_bounded(&item.title, 1, 200) {
            return Err(CloudLibraryError::InvalidTitle);
        }
        if !valid_slug_or_key(&item.category, 48) {
            return Err(CloudLibraryError::InvalidCategory);
        }
        if let Some(col) = item.collection.as_deref()
            && !valid_slug_or_key(col, 48)
        {
            return Err(CloudLibraryError::InvalidCategory);
        }
        if item.tags.len() > 12 {
            return Err(CloudLibraryError::TooManyTags);
        }
        if let Some(desc) = item.description.as_deref()
            && desc.chars().count() > 500
        {
            return Err(CloudLibraryError::InvalidDescription);
        }
        if !valid_sha256_hex(&item.content_sha256) {
            return Err(CloudLibraryError::InvalidSha256);
        }
        if let Some(ver) = item.min_cms_version.as_deref()
            && parse_semver_triplet(ver).is_none()
        {
            return Err(CloudLibraryError::InvalidSemver);
        }
        for block_id in &item.required_blocks {
            if !valid_namespaced_block_id(block_id) || !block_id.starts_with("core/") {
                return Err(CloudLibraryError::InvalidBlockId(block_id.clone()));
            }
        }
    }
    Ok(())
}

pub fn parse_template_package(
    raw: CloudTemplatePackageRawV1,
    current_cms_version: &str,
) -> Result<CloudTemplatePackageV1, CloudLibraryError> {
    if raw.schema_version != CLOUD_LIBRARY_SCHEMA_VERSION {
        return Err(CloudLibraryError::InvalidSchemaVersion(raw.schema_version));
    }
    if !valid_slug_or_key(&raw.slug, 64) {
        return Err(CloudLibraryError::InvalidSlug);
    }
    if !valid_text_bounded(&raw.title, 1, 200) {
        return Err(CloudLibraryError::InvalidTitle);
    }
    if !valid_slug_or_key(&raw.category, 48) {
        return Err(CloudLibraryError::InvalidCategory);
    }
    if raw.assets.len() > MAX_CLOUD_PACKAGE_ASSETS {
        return Err(CloudLibraryError::TooManyAssets);
    }
    if !cms_satisfies_min_version(current_cms_version, raw.min_cms_version.as_deref())? {
        return Err(CloudLibraryError::RequiresNewerCms(
            raw.min_cms_version.unwrap_or_default(),
        ));
    }
    if raw.document.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err(CloudLibraryError::RequiresNewerCms("AST v2+".to_owned()));
    }
    let document: BuilderDocument = serde_json::from_value(raw.document).map_err(|err| {
        let msg = err.to_string();
        if msg.contains("unknown field") {
            CloudLibraryError::RequiresNewerCms(
                raw.min_cms_version.clone().unwrap_or_else(|| "newer AST".to_owned()),
            )
        } else {
            CloudLibraryError::InvalidDocumentAst(msg)
        }
    })?;
    if document.blocks.is_empty() {
        return Err(CloudLibraryError::EmptyDocument);
    }
    let mut seen_assets = BTreeSet::new();
    for asset in &raw.assets {
        if !valid_cloud_asset_key(&asset.key) {
            return Err(CloudLibraryError::InvalidAssetKey(asset.key.clone()));
        }
        if !seen_assets.insert(asset.key.as_str()) {
            return Err(CloudLibraryError::DuplicateAssetKey(asset.key.clone()));
        }
        if !valid_cloud_asset_mime(&asset.mime_type) {
            return Err(CloudLibraryError::InvalidAssetMimeType(asset.mime_type.clone()));
        }
        if !valid_sha256_hex(&asset.sha256) {
            return Err(CloudLibraryError::InvalidSha256);
        }
    }
    Ok(CloudTemplatePackageV1 {
        schema_version: raw.schema_version,
        slug: raw.slug,
        title: raw.title,
        kind: raw.kind,
        category: raw.category,
        collection: raw.collection,
        description: raw.description,
        min_cms_version: raw.min_cms_version,
        assets: raw.assets,
        document,
    })
}

fn check_leaked_media_ids_in_specs(
    block_id: &str,
    specs: &[FieldSpec],
    values: &BTreeMap<String, Value>,
) -> Result<(), CloudLibraryError> {
    for spec in specs {
        let Some(val) = values.get(spec.key.as_str()) else {
            continue;
        };
        match spec.field_type {
            FieldType::Media => {
                if let Some(s) = val.as_str()
                    && valid_sha256_hex(s)
                {
                    return Err(CloudLibraryError::LeakedLocalMediaId(block_id.to_owned()));
                }
            }
            FieldType::Gallery => {
                if let Some(arr) = val.as_array() {
                    for item in arr {
                        if let Some(s) = item.as_str()
                            && valid_sha256_hex(s)
                        {
                            return Err(CloudLibraryError::LeakedLocalMediaId(block_id.to_owned()));
                        }
                    }
                }
            }
            FieldType::Group => {
                if let Some(obj) = val.as_object() {
                    let map: BTreeMap<String, Value> =
                        obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                    check_leaked_media_ids_in_specs(block_id, &spec.fields, &map)?;
                }
            }
            FieldType::Repeater => {
                if let Some(arr) = val.as_array() {
                    for item in arr {
                        if let Some(obj) = item.as_object() {
                            let map: BTreeMap<String, Value> =
                                obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                            check_leaked_media_ids_in_specs(block_id, &spec.fields, &map)?;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn scan_placeholders_in_value(
    val: &Value,
    declared_assets: &BTreeSet<&str>,
    used: &mut BTreeSet<String>,
) -> Result<(), CloudLibraryError> {
    match val {
        Value::String(s) => {
            if let Some(key) = s.strip_prefix(CLOUD_MEDIA_PREFIX) {
                if !valid_cloud_asset_key(key) {
                    return Err(CloudLibraryError::InvalidAssetKey(key.to_owned()));
                }
                if !declared_assets.contains(key) {
                    return Err(CloudLibraryError::MissingReferencedAsset(key.to_owned()));
                }
                used.insert(key.to_owned());
            }
        }
        Value::Array(items) => {
            for item in items {
                scan_placeholders_in_value(item, declared_assets, used)?;
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                scan_placeholders_in_value(item, declared_assets, used)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn validate_template_package_assets(
    pkg: &CloudTemplatePackageV1,
    catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>,
) -> Result<BTreeSet<String>, CloudLibraryError> {
    if pkg.document.blocks.is_empty() {
        return Err(CloudLibraryError::EmptyDocument);
    }
    let declared_assets: BTreeSet<&str> = pkg.assets.iter().map(|a| a.key.as_str()).collect();
    let mut used = BTreeSet::new();
    let mut first_err: Option<CloudLibraryError> = None;

    pkg.document.walk_blocks(|node, _| {
        if first_err.is_some() {
            return;
        }
        if !valid_namespaced_block_id(&node.block_id) || !node.block_id.starts_with("core/") {
            first_err = Some(CloudLibraryError::InvalidBlockId(node.block_id.clone()));
            return;
        }
        if !is_portable_cloud_block(&node.block_id, pkg.kind) {
            first_err = Some(CloudLibraryError::ForbiddenBlock(node.block_id.clone()));
            return;
        }
        if let Some(cat) = catalog
            && let Some(entry) = cat.get(&node.block_id)
            && entry.status == ProviderStatus::Active
            && entry.declaration_state == DeclarationState::Declared
            && let Err(err) = check_leaked_media_ids_in_specs(
                &node.block_id,
                &entry.descriptor.schema.fields,
                &node.props,
            )
        {
            first_err = Some(err);
            return;
        }
        for val in node.props.values() {
            if let Err(err) = scan_placeholders_in_value(val, &declared_assets, &mut used) {
                first_err = Some(err);
                return;
            }
        }
    });

    if let Some(err) = first_err {
        return Err(err);
    }
    Ok(used)
}

pub fn collect_required_blocks(doc: &BuilderDocument) -> Vec<String> {
    let mut set = BTreeSet::new();
    doc.walk_blocks(|node, _| {
        set.insert(node.block_id.clone());
    });
    set.into_iter().collect()
}

pub fn evaluate_item_compatibility(
    kind: CloudTemplateKind,
    required_blocks: &[String],
    min_cms_version: Option<&str>,
    current_cms_version: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
) -> CloudItemCompatibility {
    let version_ok = cms_satisfies_min_version(current_cms_version, min_cms_version).unwrap_or(false);
    let mut missing = Vec::new();
    for block_id in required_blocks {
        let active = catalog.get(block_id).is_some_and(|entry| {
            entry.status == ProviderStatus::Active
                && entry.declaration_state == DeclarationState::Declared
        });
        if !active || !is_portable_cloud_block(block_id, kind) {
            missing.push(block_id.clone());
        }
    }
    CloudItemCompatibility {
        compatible: version_ok && missing.is_empty(),
        missing_blocks: missing,
        requires_newer_cms: !version_ok,
    }
}

fn rewrite_value_placeholders(
    val: &mut Value,
    media_map: &BTreeMap<String, String>,
) -> Result<(), CloudLibraryError> {
    match val {
        Value::String(s) => {
            if let Some(key) = s.strip_prefix(CLOUD_MEDIA_PREFIX) {
                let replacement = media_map
                    .get(key)
                    .ok_or_else(|| CloudLibraryError::UnresolvedMediaPlaceholder(key.to_owned()))?;
                *s = replacement.clone();
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite_value_placeholders(item, media_map)?;
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                rewrite_value_placeholders(item, media_map)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn rewrite_nodes_recursive(
    nodes: &mut [BlockNode],
    media_map: &BTreeMap<String, String>,
) -> Result<(), CloudLibraryError> {
    for node in nodes {
        for val in node.props.values_mut() {
            rewrite_value_placeholders(val, media_map)?;
        }
        rewrite_nodes_recursive(&mut node.children, media_map)?;
    }
    Ok(())
}

pub fn rewrite_document_media_placeholders(
    doc: &BuilderDocument,
    media_map: &BTreeMap<String, String>,
) -> Result<BuilderDocument, CloudLibraryError> {
    let mut out = doc.clone();
    rewrite_nodes_recursive(&mut out.blocks, media_map)?;
    Ok(out)
}

/// Resolves relative or same-origin URLs safely under `base_url`, preventing path
/// traversal, credential injection, query-injected escapes, and cross-origin SSRF.
pub fn resolve_safe_cloud_asset_url(
    base_url: &Url,
    raw: &str,
) -> Result<Url, CloudLibraryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\\')
        || trimmed.contains('\0')
        || trimmed.contains('#')
        || trimmed.contains('@')
        || trimmed.starts_with("//")
        || trimmed.to_ascii_lowercase().contains("%2e")
        || trimmed.chars().any(char::is_control)
    {
        return Err(CloudLibraryError::UnsafeAssetUrl);
    }
    if let Ok(abs) = Url::parse(trimmed)
        && (abs.scheme() != base_url.scheme()
            || abs.host_str() != base_url.host_str()
            || abs.port_or_known_default() != base_url.port_or_known_default()
            || !abs.username().is_empty()
            || abs.password().is_some())
    {
        return Err(CloudLibraryError::UnsafeAssetUrl);
    }
    let resolved = base_url
        .join(trimmed)
        .map_err(|_| CloudLibraryError::UnsafeAssetUrl)?;
    if resolved.scheme() != base_url.scheme()
        || resolved.host_str() != base_url.host_str()
        || resolved.port_or_known_default() != base_url.port_or_known_default()
        || !resolved.username().is_empty()
        || resolved.password().is_some()
    {
        return Err(CloudLibraryError::UnsafeAssetUrl);
    }
    let prefix = base_url.path();
    let norm_prefix = if prefix.ends_with('/') {
        prefix.to_owned()
    } else {
        format!("{prefix}/")
    };
    if !resolved.path().starts_with(&norm_prefix) {
        return Err(CloudLibraryError::UnsafeAssetUrl);
    }
    Ok(resolved)
}

pub fn resolve_optional_preview_url(base_url: &Url, raw: Option<&str>) -> Option<String> {
    raw.and_then(|value| resolve_safe_cloud_asset_url(base_url, value).ok())
        .map(|url| url.into())
}
