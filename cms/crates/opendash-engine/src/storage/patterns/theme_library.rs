//! Read-only active-theme Pattern Library queries.

use std::{collections::BTreeSet, path::Path};

use opendash_core::{builder::BuilderDocument, id::valid_snake_key};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    error::{ApiError, ApiResult},
    storage::theme,
};

#[derive(Debug, Clone, Serialize)]
pub struct ThemePatternItem {
    pub source: &'static str,
    pub id: String,
    pub key: String,
    pub title: String,
    pub category: String,
    pub description: Option<String>,
    pub preview_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ThemePatternCatalog {
    pub categories: Vec<String>,
    pub items: Vec<ThemePatternItem>,
}

#[derive(Debug, Serialize)]
pub struct ThemePatternDocument {
    pub source: &'static str,
    pub key: String,
    pub title: String,
    pub document: BuilderDocument,
}

/// Read the verified active V1 manifest; uninstalled/unavailable themes yield an empty
/// catalog. Preview URLs use the actual revision-digest asset route.
pub async fn list_theme_patterns(
    db: &SqlitePool,
    themes_root: &Path,
    category: Option<&str>,
    q: Option<&str>,
) -> ApiResult<ThemePatternCatalog> {
    let mut categories = BTreeSet::new();
    let mut items = Vec::new();
    if let Some(active) = theme::load_active_theme(db, themes_root).await? {
        let query = q.unwrap_or("").trim().to_lowercase();
        let filter = category.unwrap_or("").trim();
        for pattern in active.manifest.patterns.clone() {
            categories.insert(pattern.category.clone());
            if !filter.is_empty() && filter != "all" && filter != pattern.category {
                continue;
            }
            if !query.is_empty()
                && !format!(
                    "{} {} {}",
                    pattern.title,
                    pattern.category,
                    pattern.description.as_deref().unwrap_or("")
                )
                .to_lowercase()
                .contains(&query)
            {
                continue;
            }
            items.push(ThemePatternItem {
                source: "theme",
                id: format!("theme:{}:{}", active.manifest.theme_id, pattern.key),
                key: pattern.key,
                title: pattern.title,
                category: pattern.category,
                description: pattern.description,
                preview_url: pattern.preview_asset.map(|file| active.asset_url(&file)),
            });
        }
    }
    let mut all_categories = vec!["all".to_string()];
    all_categories.extend(categories);
    Ok(ThemePatternCatalog {
        categories: all_categories,
        items,
    })
}

pub async fn get_theme_pattern(
    db: &SqlitePool,
    themes_root: &Path,
    key: &str,
) -> ApiResult<ThemePatternDocument> {
    if !valid_snake_key(key) {
        return Err(ApiError::bad_request("Khóa Pattern không hợp lệ."));
    }
    let active = theme::load_active_theme(db, themes_root)
        .await?
        .ok_or_else(|| ApiError::not_found("Không có active theme v1."))?;
    let pattern = active
        .manifest
        .patterns
        .iter()
        .find(|pattern| pattern.key == key)
        .ok_or_else(|| ApiError::not_found("Theme Pattern không tồn tại."))?;
    // The manifest was validated and its revision files passed the durable
    // digest check (or are served from an explicit local Dev Live-Edit mount).
    // Never read a caller-supplied filesystem path.
    let bytes = if active.revision_digest.starts_with("dev-") {
        crate::dev_mode::DevOverlayConfig::global()
            .ok_or_else(|| ApiError::not_found("Theme Pattern không khả dụng."))?
            .read_dev_theme_pattern(&pattern.file)
            .map_err(|_| ApiError::not_found("Theme Pattern không khả dụng."))?
    } else if let Some(slug) = active.registered_folder_slug.as_deref() {
        opendash_core::backup::validate_safe_relative_key(&pattern.file)
            .map_err(|_| ApiError::not_found("Theme Pattern không khả dụng."))?;
        let target = themes_root.join(slug).join(&pattern.file);
        crate::package_fs::read_bounded_owned_file(
            themes_root,
            &target,
            crate::package::V2_MAX_THEME_TEMPLATE_TEXT_BYTES,
        )
        .ok_or_else(|| ApiError::not_found("Theme Pattern không khả dụng."))?
    } else {
        let revision = theme::find_revision_by_id(db, &active.revision_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Theme Pattern unavailable"))?;
        let rev_root = theme::resolve_revision_source(
            themes_root,
            &revision.revision_digest,
            &revision.provenance_json,
        );
        opendash_core::backup::validate_safe_relative_key(&pattern.file)
            .map_err(|_| ApiError::not_found("Theme Pattern không khả dụng."))?;
        let file = rev_root.join(&pattern.file);
        crate::package_fs::read_bounded_owned_file(
            &rev_root,
            &file,
            crate::package::V2_MAX_THEME_TEMPLATE_TEXT_BYTES,
        )
        .ok_or_else(|| ApiError::not_found("Theme Pattern không khả dụng."))?
    };
    let (_, document) = opendash_core::theme::ThemePatternFile::from_json(&bytes)
        .map_err(|_| ApiError::not_found("Theme Pattern không khả dụng."))?;
    Ok(ThemePatternDocument {
        source: "theme",
        key: pattern.key.clone(),
        title: pattern.title.clone(),
        document,
    })
}
