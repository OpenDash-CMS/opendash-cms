use crate::content::{PatchField, deserialize_patch_field};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImagePreview {
    None,
    Standard,
    Large,
}

fn optional_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    bool::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RobotsPolicy {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_bool"
    )]
    pub noindex: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_bool"
    )]
    pub nofollow: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_bool"
    )]
    pub nosnippet: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_image_preview: Option<ImagePreview>,
}

impl RobotsPolicy {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoAuthoring {
    #[serde(default)]
    pub focus_keywords: Vec<String>,
    #[serde(default)]
    pub robots: RobotsPolicy,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoAuthoringPatch {
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub focus_keywords: PatchField<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub robots: PatchField<RobotsPolicy>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoMetadataPatch {
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub title: PatchField<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub description: PatchField<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub canonical_url: PatchField<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub og_image_id: PatchField<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub noindex: PatchField<bool>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub robots: PatchField<RobotsPolicy>,
    #[serde(
        default,
        deserialize_with = "deserialize_patch_field",
        skip_serializing_if = "PatchField::is_omitted"
    )]
    pub focus_keywords: PatchField<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoProfile {
    pub scope_kind: String,
    #[serde(default)]
    pub scope_key: String,
    pub locale: String,
    pub title_template: Option<String>,
    pub description_template: Option<String>,
    pub include_in_sitemap: Option<bool>,
    #[serde(default)]
    pub robots: RobotsPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoProposalInput {
    pub base_entry_version: i64,
    pub base_context_digest: String,
    pub patch: SeoMetadataPatch,
    pub rationale: String,
    pub client_request_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoProposalAcceptance {
    pub id: String,
    pub version: i64,
    pub selected_fields: Vec<String>,
    pub base_context_digest: String,
}
