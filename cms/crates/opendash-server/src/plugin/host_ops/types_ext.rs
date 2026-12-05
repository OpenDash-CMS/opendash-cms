use super::*;

pub const MAX_CUSTOM_HOOK_DEPTH: u8 = 4;

pub const MAX_CUSTOM_HOOK_CALLS: usize = 16;

pub const MAX_CUSTOM_HOOK_PAYLOAD_BYTES: usize = 256 * 1024;

pub const MAX_MEDIA_UPLOADS_PER_RUN: usize = 5;

#[derive(Debug, Clone, Default)]
pub struct HostP4Counters {
    pub custom_hook_calls: usize,
    pub media_uploads: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaUploadReq {
    #[serde(default)]
    pub upload_token: Option<String>,
    #[serde(default)]
    pub data_base64: Option<String>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub alt_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaDeleteReq {
    pub media_id: String,
    pub expected_generation: i64,
    pub expected_version: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContentListExtReq {
    #[serde(default)]
    pub taxonomy_key: Option<String>,
    #[serde(default)]
    pub term_slug: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub sort: Option<opendash_core::plugin::ContentListSort>,
    #[serde(default)]
    pub field_filters: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyCreateReq {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub parent_id: Option<i64>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub featured_image_media_id: Option<String>,
    #[serde(default)]
    pub values: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyUpdateReq {
    pub id: i64,
    pub expected_version: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(
        default,
        deserialize_with = "opendash_core::content::deserialize_patch_field",
        skip_serializing_if = "opendash_core::content::PatchField::is_omitted"
    )]
    pub parent_id: opendash_core::content::PatchField<i64>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
    #[serde(
        default,
        deserialize_with = "opendash_core::content::deserialize_patch_field",
        skip_serializing_if = "opendash_core::content::PatchField::is_omitted"
    )]
    pub featured_image_media_id: opendash_core::content::PatchField<String>,
    #[serde(default)]
    pub values: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyDeleteReq {
    pub id: i64,
    pub expected_version: i64,
}

pub(crate) fn extra_action_cap_allowed(manifest: &PluginManifest, cap: &str) -> bool {
    match cap {
        "custom_hooks" => !manifest.permissions.custom_hooks_emit.is_empty(),
        "media_write" => manifest.permissions.media_write,
        "taxonomy_write" => manifest.permissions.taxonomy_write,
        "jobs" => manifest.permissions.jobs_enqueue,
        _ => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHookEmitReq {
    pub event: String,
    #[serde(default)]
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFilterApplyReq {
    pub filter_name: String,
    #[serde(default)]
    pub value: Value,
    #[serde(default)]
    pub context: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobEnqueueReq {
    pub job_name: String,
    #[serde(default)]
    pub payload: Value,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub delay_secs: Option<i64>,
    #[serde(default)]
    pub max_attempts: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobStatusReq {
    pub job_id: String,
}

/// Checks Package 4 action/route capability scoping.
/// Routes (`RouteGet` / `RoutePost`) never bypass this check when `capabilities: []` is empty.
pub(crate) fn has_p4_scoped_cap(
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req_cap: &str,
) -> bool {
    match action_caps {
        Some(caps) => caps.iter().any(|c| c == req_cap),
        None => !matches!(
            execution_mode,
            HookExecutionMode::RouteGet | HookExecutionMode::RoutePost
        ),
    }
}
