mod commerce;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::theme::ThemeDesignTokens;
pub use commerce::{
    BlueprintCommerceSpec, BlueprintDiscountSpec, BlueprintProductSpec, BlueprintShippingRateSpec,
    BlueprintShippingZoneSpec,
};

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
    #[serde(default)]
    pub media: usize,
    #[serde(default)]
    pub contact_forms: usize,
    #[serde(default)]
    pub commerce_products: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintMediaSpec {
    pub key: String,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_base64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default)]
    pub alt: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintEntryTermRef {
    pub taxonomy: String,
    pub slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintContactFormSpec {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub status: Option<String>,
    pub schema: crate::contact::FormSchema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintApplyReport {
    pub ok: bool,
    pub dry_run: bool,
    pub mode: BlueprintApplyMode,
    pub counts: BlueprintApplyCounts,
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub media_ids: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub form_ids: BTreeMap<String, i64>,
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
    #[serde(default)]
    pub excerpt: Option<String>,
    #[serde(default)]
    pub page_layout_key: Option<String>,
    #[serde(default)]
    pub terms: Vec<BlueprintEntryTermRef>,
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
    pub media: Vec<BlueprintMediaSpec>,
    #[serde(default)]
    pub contact_forms: Vec<BlueprintContactFormSpec>,
    #[serde(default)]
    pub reading: Option<BlueprintReadingSpec>,
    #[serde(default)]
    pub commerce: Option<BlueprintCommerceSpec>,
}

fn valid_blueprint_ref_key(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && matches!(bytes[0], b'a'..=b'z' | b'0'..=b'9')
        && bytes
            .iter()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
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
            if let Some(ex) = entry.excerpt.as_deref()
                && (ex.chars().count() > 2000
                    || ex
                        .chars()
                        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
            {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}].excerpt"),
                    message: "excerpt contains control characters or exceeds 2000 chars".into(),
                });
            }
            if let Some(layout_key) = entry.page_layout_key.as_deref()
                && (entry.content_type != "page" || !valid_blueprint_ref_key(layout_key))
            {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}].page_layout_key"),
                    message: "page_layout_key is only allowed on 'page' with valid key".into(),
                });
            }
            for (ti, tref) in entry.terms.iter().enumerate() {
                if !crate::id::valid_snake_key(&tref.taxonomy) {
                    errors.push(BlueprintFieldError {
                        path: format!("entries[{i}].terms[{ti}].taxonomy"),
                        message: "invalid taxonomy snake_key".into(),
                    });
                }
                if tref.slug.trim().is_empty()
                    || tref.slug.len() > 120
                    || tref.slug.chars().any(char::is_control)
                {
                    errors.push(BlueprintFieldError {
                        path: format!("entries[{i}].terms[{ti}].slug"),
                        message: "term slug must be non-empty <= 120 chars".into(),
                    });
                }
            }
        }
        if self.media.len() > 64 {
            errors.push(BlueprintFieldError {
                path: "media".into(),
                message: "blueprint media cannot exceed 64 items".into(),
            });
        }
        let mut seen_media = std::collections::BTreeSet::new();
        for (i, m) in self.media.iter().enumerate() {
            if !valid_blueprint_ref_key(&m.key) || !seen_media.insert(m.key.as_str()) {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}].key"),
                    message: "media key must be unique [a-z0-9][a-z0-9_-]* (<= 64 chars)".into(),
                });
            }
            let src_count = u8::from(m.file.is_some())
                + u8::from(m.media_id.is_some())
                + u8::from(m.data_base64.is_some());
            if src_count != 1 {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}]"),
                    message:
                        "media entry must declare exactly one of file, media_id, or data_base64"
                            .into(),
                });
            }
            if let Some(file) = m.file.as_deref()
                && (file.trim().is_empty() || file.chars().count() > 512)
            {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}].file"),
                    message: "media.file must be 1..=512 chars".into(),
                });
            }
            if let Some(mid) = m.media_id.as_deref() {
                let trimmed = mid.trim();
                if trimmed.is_empty()
                    || trimmed.len() > 128
                    || trimmed.chars().any(char::is_control)
                {
                    errors.push(BlueprintFieldError {
                        path: format!("media[{i}].media_id"),
                        message: "media_id must be 1..=128 chars without control chars".into(),
                    });
                }
            }
            if let Some(b64) = m.data_base64.as_deref() {
                const MAX_RAW_B64_BYTES: usize = 11_500_000;
                const MAX_NON_WS_B64_CHARS: usize = 11_184_812;
                let non_ws = b64.bytes().filter(|b| !b.is_ascii_whitespace()).count();
                if non_ws == 0 || b64.len() > MAX_RAW_B64_BYTES || non_ws > MAX_NON_WS_B64_CHARS {
                    errors.push(BlueprintFieldError {
                        path: format!("media[{i}].data_base64"),
                        message: "media data_base64 must be non-empty and <= 8 MiB decoded".into(),
                    });
                }
            }
            if let Some(ct) = m.content_type.as_deref() {
                if m.data_base64.is_none() {
                    errors.push(BlueprintFieldError {
                        path: format!("media[{i}].content_type"),
                        message: "content_type is only valid alongside data_base64".into(),
                    });
                } else {
                    let base = ct
                        .split(';')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();
                    let norm = if base == "image/jpg" {
                        "image/jpeg"
                    } else {
                        base.as_str()
                    };
                    if ct.trim().len() > 64
                        || !matches!(norm, "image/png" | "image/jpeg" | "image/webp")
                    {
                        errors.push(BlueprintFieldError {
                            path: format!("media[{i}].content_type"),
                            message: "content_type must be image/png, image/jpeg, or image/webp"
                                .into(),
                        });
                    }
                }
            }
            for (field_name, opt) in [("alt", m.alt.as_deref()), ("title", m.title.as_deref())] {
                if let Some(val) = opt
                    && (val.chars().count() > 240 || val.chars().any(char::is_control))
                {
                    errors.push(BlueprintFieldError {
                        path: format!("media[{i}].{field_name}"),
                        message: "media alt/title must be <= 240 chars without control chars"
                            .into(),
                    });
                }
            }
        }
        let mut seen_forms = std::collections::BTreeSet::new();
        for (i, cf) in self.contact_forms.iter().enumerate() {
            if !crate::id::valid_kebab_segment_with_limit(&cf.slug, 64)
                || !seen_forms.insert(cf.slug.as_str())
            {
                errors.push(BlueprintFieldError {
                    path: format!("contact_forms[{i}].slug"),
                    message: "contact form slug must be unique kebab-case <= 64 bytes".into(),
                });
            }
            let title_trimmed = cf.title.trim();
            if title_trimmed.is_empty()
                || title_trimmed.chars().count() > 160
                || title_trimmed.chars().any(char::is_control)
            {
                errors.push(BlueprintFieldError {
                    path: format!("contact_forms[{i}].title"),
                    message: "contact form title must be 1..=160 chars without control chars"
                        .into(),
                });
            }
            if let Some(st) = cf.status.as_deref()
                && !matches!(st, "active" | "disabled")
            {
                errors.push(BlueprintFieldError {
                    path: format!("contact_forms[{i}].status"),
                    message: "status must be 'active' or 'disabled'".into(),
                });
            }
            if let Err(msg) = crate::contact::validate_form_schema(&cf.schema) {
                errors.push(BlueprintFieldError {
                    path: format!("contact_forms[{i}].schema"),
                    message: msg,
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
        if let Some(commerce) = &self.commerce {
            commerce::validate_commerce_spec(commerce, &mut errors);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod spec_b_tests {
    use super::*;

    #[test]
    fn blueprint_validates_media_forms_terms_and_legacy_backcompat() {
        let legacy: SiteBlueprintV1 = serde_json::from_str(r#"{"blueprint_version":1}"#).unwrap();
        assert!(legacy.media.is_empty() && legacy.contact_forms.is_empty());
        assert!(legacy.validate().is_ok());

        let valid: SiteBlueprintV1 = serde_json::from_value(serde_json::json!({
            "blueprint_version": 1,
            "media": [{ "key": "hero-img", "file": "assets/hero.png", "alt": "Hero" }],
            "contact_forms": [{
                "slug": "lead-form",
                "title": "Lead Form",
                "schema": {
                    "version": 1,
                    "fields": [{ "key": "name", "label": "Name", "kind": "text", "col_span": 6 }]
                }
            }],
            "entries": [{
                "content_type": "page",
                "slug": "home",
                "title": "Home",
                "excerpt": "Welcome",
                "page_layout_key": "full-width",
                "terms": [{ "taxonomy": "category", "slug": "news" }]
            }]
        }))
        .unwrap();
        assert!(valid.validate().is_ok());

        let mut dup_media = valid.clone();
        dup_media.media.push(dup_media.media[0].clone());
        assert!(dup_media.validate().is_err());

        let mut bad_layout = valid.clone();
        bad_layout.entries[0].content_type = "post".into();
        assert!(bad_layout.validate().is_err());

        let remote_ok: SiteBlueprintV1 = serde_json::from_value(serde_json::json!({
            "blueprint_version": 1,
            "media": [
                { "key": "existing", "media_id": "abc123", "alt": "Existing" },
                { "key": "uploaded", "data_base64": "AAAA", "content_type": "image/png", "title": "Uploaded" }
            ]
        }))
        .unwrap();
        assert!(remote_ok.validate().is_ok());

        let mut both_sources = remote_ok.clone();
        both_sources.media[0].data_base64 = Some("AAAA".into());
        assert!(both_sources.validate().is_err());

        let oversized: SiteBlueprintV1 = serde_json::from_value(serde_json::json!({
            "blueprint_version": 1,
            "media": [{ "key": "big", "data_base64": "A".repeat(11_184_813) }]
        }))
        .unwrap();
        assert!(oversized.validate().is_err());
    }
}
