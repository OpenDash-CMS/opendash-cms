mod commerce;
pub mod demo;
pub mod references;
mod validate;
#[path = "validate_menus.rs"]
mod validate_menus;
mod validate_terms;

pub use validate_terms::blueprint_term_translation_group_id;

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
    #[serde(default)]
    pub content_language: Option<String>,
    #[serde(default)]
    pub cms_locale: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub featured_image: Option<String>,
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
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unknown_fields: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlueprintMenuItemSpec {
    pub label: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub entry_slug: Option<String>,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub taxonomy: Option<String>,
    #[serde(default)]
    pub term_slug: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub children: Vec<BlueprintMenuItemSpec>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posts_page_slug: Option<String>,
    #[serde(
        default,
        alias = "archive_per_page",
        skip_serializing_if = "Option::is_none"
    )]
    pub posts_per_page: Option<u16>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlueprintPermalinksConfig {
    #[serde(
        default,
        alias = "post_permalink_structure",
        skip_serializing_if = "Option::is_none"
    )]
    pub post_structure: Option<String>,
    #[serde(
        default,
        alias = "content_type_prefixes",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub content_type_bases: BTreeMap<String, Option<String>>,
    #[serde(
        default,
        alias = "taxonomy_prefixes",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub taxonomy_bases: BTreeMap<String, Option<String>>,
}

fn deserialize_opt_schema_version<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct SchemaVersionVisitor;
    impl<'de> serde::de::Visitor<'de> for SchemaVersionVisitor {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("schema_version string or number (1, 1.0, 1.1, 1.2)")
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_owned()))
        }
        fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
            Ok(Some(v))
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
    }
    deserializer.deserialize_any(SchemaVersionVisitor)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteBlueprintV1 {
    pub blueprint_version: u8,
    #[serde(
        default,
        deserialize_with = "deserialize_opt_schema_version",
        skip_serializing_if = "Option::is_none"
    )]
    pub schema_version: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permalinks: Option<BlueprintPermalinksConfig>,
    #[serde(default)]
    pub commerce: Option<BlueprintCommerceSpec>,
}

pub(crate) fn valid_blueprint_ref_key(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && matches!(bytes[0], b'a'..=b'z' | b'0'..=b'9')
        && bytes
            .iter()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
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

        let v1_1: SiteBlueprintV1 = serde_json::from_value(serde_json::json!({
            "blueprint_version": 1,
            "site": {
                "title": "Kien Architects",
                "timezone": "UTC",
                "content_language": "en",
                "cms_locale": "en"
            },
            "menus": [
                {
                    "key": "primary",
                    "title": "Primary Navigation",
                    "slot": "primary",
                    "items": [
                        { "label": "Projects", "url": "/projects" },
                        {
                            "label": "Journal",
                            "entry_slug": "journal",
                            "content_type": "page",
                            "children": [
                                { "label": "Residential", "taxonomy": "project_type", "term_slug": "residential" },
                                { "label": "Search", "url": "/?s=lime#results" }
                            ]
                        }
                    ]
                },
                {
                    "key": "footer-nav",
                    "title": "Footer Navigation",
                    "slot": "footer_navigation",
                    "items": [{ "label": "External", "url": "https://example.com" }]
                }
            ]
        }))
        .unwrap();
        assert!(v1_1.validate().is_ok());

        for bad_lang in ["posts", "category", "tag", "multilingual", "admin"] {
            let mut bad = v1_1.clone();
            bad.site.as_mut().unwrap().content_language = Some(bad_lang.into());
            assert!(bad.validate().is_err(), "{bad_lang}");
        }
        let mut ctrl_title = v1_1.clone();
        ctrl_title.site.as_mut().unwrap().title = Some("\n  ".into());
        assert!(ctrl_title.validate().is_err());

        let mut dup_slot = v1_1.clone();
        dup_slot.menus[1].slot = Some("primary".into());
        assert!(dup_slot.validate().is_err());

        let mut bad_url = v1_1.clone();
        bad_url.menus[0].items[0].url = Some("//evil.test/x".into());
        assert!(bad_url.validate().is_err());

        // Depth 9 exceeds MAX_BLUEPRINT_MENU_DEPTH = 8
        let mut deep_leaf = BlueprintMenuItemSpec {
            label: "Leaf".into(),
            url: Some("/leaf".into()),
            ..Default::default()
        };
        for depth in (1..=8).rev() {
            deep_leaf = BlueprintMenuItemSpec {
                label: format!("L{depth}"),
                url: Some(format!("/l{depth}")),
                children: vec![deep_leaf],
                ..Default::default()
            };
        }
        let mut too_deep = v1_1.clone();
        too_deep.menus[0].items = vec![deep_leaf];
        assert!(too_deep.validate().is_err());

        let unknown_entry: SiteBlueprintV1 = serde_json::from_value(serde_json::json!({
            "blueprint_version": 1,
            "entries": [{
                "content_type": "post",
                "slug": "hello",
                "title": "Hello",
                "featured_image": "$media:hero",
                "content": "<p>Hi</p>",
                "categories": ["news"],
                "extra_badge": "new"
            }]
        }))
        .unwrap();
        let errs = unknown_entry.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.path == "entries[0].featured_image"
            && e.message.contains("fields.featured_image")));
        assert!(
            errs.iter()
                .any(|e| e.path == "entries[0].content" && e.message.contains("fields.body"))
        );
        assert!(errs.iter().any(|e| e.path == "entries[0].categories" && e.message.contains("entries[].terms")));
        assert!(errs.iter().any(|e| e.path == "entries[0].extra_badge"
            && e.message.contains("entries[0].fields.extra_badge")));

        let ok_reading: SiteBlueprintV1 = serde_json::from_value(serde_json::json!({
            "blueprint_version": 1,
            "reading": { "archive_per_page": 24 }
        }))
        .unwrap();
        assert_eq!(
            ok_reading.reading.as_ref().unwrap().posts_per_page,
            Some(24)
        );
        assert!(ok_reading.validate().is_ok());

        for bad in [0, 101] {
            let mut invalid = ok_reading.clone();
            invalid.reading.as_mut().unwrap().posts_per_page = Some(bad);
            let errs = invalid.validate().unwrap_err();
            assert!(
                errs.iter().any(|e| e.path == "reading.posts_per_page"),
                "{errs:?}"
            );
        }
    }
}
