use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::theme::ThemeDesignTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlueprintApplyMode {
    #[default]
    Upsert,
    CreateOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintFieldError {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlueprintApplyCounts {
    pub content_types: usize,
    pub field_groups: usize,
    pub taxonomies: usize,
    pub terms: usize,
    pub entries: usize,
    pub menus: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintApplyReport {
    pub ok: bool,
    pub dry_run: bool,
    pub mode: BlueprintApplyMode,
    pub counts: BlueprintApplyCounts,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlueprintSiteSpec {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub tagline: Option<String>,
    #[serde(default)]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlueprintThemeSpec {
    #[serde(default)]
    pub activate: Option<String>,
    #[serde(default)]
    pub options: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub design_tokens_override: Option<ThemeDesignTokens>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintContentTypeSpec {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub singular_label: Option<String>,
    #[serde(default)]
    pub public: Option<bool>,
    #[serde(default)]
    pub has_archive: Option<bool>,
    #[serde(default)]
    pub publication: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintFieldGroupSpec {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub fields: Vec<Value>,
    #[serde(default)]
    pub location_rules: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintTaxonomySpec {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub hierarchical: Option<bool>,
    #[serde(default)]
    pub public: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintTermSpec {
    pub taxonomy: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintEntrySpec {
    pub content_type: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub fields: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub builder_blocks: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintMenuItemSpec {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintMenuSpec {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub items: Vec<BlueprintMenuItemSpec>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlueprintReadingSpec {
    #[serde(default)]
    pub home_page_slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteBlueprintV1 {
    pub blueprint_version: u8,
    #[serde(default)]
    pub site: Option<BlueprintSiteSpec>,
    #[serde(default)]
    pub theme: Option<BlueprintThemeSpec>,
    #[serde(default)]
    pub content_types: Vec<BlueprintContentTypeSpec>,
    #[serde(default)]
    pub field_groups: Vec<BlueprintFieldGroupSpec>,
    #[serde(default)]
    pub taxonomies: Vec<BlueprintTaxonomySpec>,
    #[serde(default)]
    pub terms: Vec<BlueprintTermSpec>,
    #[serde(default)]
    pub entries: Vec<BlueprintEntrySpec>,
    #[serde(default)]
    pub menus: Vec<BlueprintMenuSpec>,
    #[serde(default)]
    pub reading: Option<BlueprintReadingSpec>,
}

impl SiteBlueprintV1 {
    pub fn validate(&self) -> Result<(), Vec<BlueprintFieldError>> {
        let mut errors = Vec::new();
        if self.blueprint_version != 1 {
            errors.push(BlueprintFieldError {
                path: "blueprint_version".into(),
                message: "blueprint_version must be 1".into(),
            });
        }
        if let Some(site) = &self.site {
            if let Some(t) = &site.title
                && (t.trim().is_empty() || t.len() > 120)
            {
                errors.push(BlueprintFieldError {
                    path: "site.title".into(),
                    message: "site.title must be 1..=120 chars".into(),
                });
            }
            if let Some(tag) = &site.tagline
                && tag.len() > 240
            {
                errors.push(BlueprintFieldError {
                    path: "site.tagline".into(),
                    message: "site.tagline must be <= 240 chars".into(),
                });
            }
        }
        if let Some(theme) = &self.theme {
            if let Some(tokens) = &theme.design_tokens_override
                && let Err(msg) = tokens.validate()
            {
                errors.push(BlueprintFieldError {
                    path: "theme.design_tokens_override".into(),
                    message: msg.into(),
                });
            }
        }
        for (i, ct) in self.content_types.iter().enumerate() {
            if !crate::id::valid_snake_key(&ct.key) {
                errors.push(BlueprintFieldError {
                    path: format!("content_types[{i}].key"),
                    message: "invalid snake_key".into(),
                });
            }
            if ct.label.trim().is_empty() {
                errors.push(BlueprintFieldError {
                    path: format!("content_types[{i}].label"),
                    message: "label must not be empty".into(),
                });
            }
        }
        for (i, fg) in self.field_groups.iter().enumerate() {
            if !crate::id::valid_snake_key(&fg.key) {
                errors.push(BlueprintFieldError {
                    path: format!("field_groups[{i}].key"),
                    message: "invalid snake_key".into(),
                });
            }
        }
        for (i, tx) in self.taxonomies.iter().enumerate() {
            if !crate::id::valid_snake_key(&tx.key) {
                errors.push(BlueprintFieldError {
                    path: format!("taxonomies[{i}].key"),
                    message: "invalid snake_key".into(),
                });
            }
        }
        for (i, entry) in self.entries.iter().enumerate() {
            if !crate::id::valid_snake_key(&entry.content_type) {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}].content_type"),
                    message: "invalid content_type key".into(),
                });
            }
            if entry.slug.trim().is_empty() || entry.title.trim().is_empty() {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}]"),
                    message: "slug and title must not be empty".into(),
                });
            }
            if let Some(st) = entry.status.as_deref()
                && !matches!(st, "draft" | "published")
            {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}].status"),
                    message: "status must be 'draft' or 'published'".into(),
                });
            }
        }
        for (i, menu) in self.menus.iter().enumerate() {
            if !crate::id::valid_snake_key(&menu.key) {
                errors.push(BlueprintFieldError {
                    path: format!("menus[{i}].key"),
                    message: "invalid menu key".into(),
                });
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
