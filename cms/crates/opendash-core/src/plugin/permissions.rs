use super::*;

pub(super) use std::collections::HashSet;

pub(super) use serde::{Deserialize, Serialize};

pub use crate::id::{
    valid_package_id as valid_plugin_id, validate_package_id as validate_plugin_id, validate_semver,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NetworkScopeGrant {
    #[serde(default = "default_https_scheme")]
    pub scheme: String,
    pub host: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default = "default_network_methods")]
    pub methods: Vec<String>,
    #[serde(default)]
    pub path_prefix: Option<String>,
}

impl NetworkScopeGrant {
    pub fn effective_port(&self) -> Option<u16> {
        if let Some(p) = self.port {
            return Some(p);
        }
        match self.scheme.to_ascii_lowercase().as_str() {
            "https" => Some(443),
            "http" => Some(80),
            _ => None,
        }
    }
}

pub(super) fn default_https_scheme() -> String {
    "https".into()
}

pub(super) fn default_network_methods() -> Vec<String> {
    vec!["GET".into()]
}

/// Narrowly scoped permission grant for reading or writing `public_exposure = Private` fields
/// owned by another entity (`270-R3`). Wildcard `"*"` is forbidden for both `content_type` and `field_keys`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScopedFieldGrant {
    pub content_type: String,
    pub field_keys: Vec<String>,
}

pub(super) fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PluginPermissions {
    #[serde(default)]
    pub sqlite: Vec<String>,
    #[serde(default)]
    pub http: Vec<String>,
    #[serde(default)]
    pub network: Vec<NetworkScopeGrant>,
    #[serde(default)]
    pub content_read: Vec<String>,
    #[serde(default)]
    pub content_read_all_public: bool,
    #[serde(default)]
    pub content_write: Vec<String>,
    #[serde(default)]
    pub content_read_private: Vec<ScopedFieldGrant>,
    #[serde(default)]
    pub content_write_private: Vec<ScopedFieldGrant>,
    #[serde(default)]
    pub taxonomy_read: bool,
    #[serde(default)]
    pub taxonomy_write: bool,
    #[serde(default)]
    pub media_read: bool,
    #[serde(default)]
    pub media_write: bool,
    #[serde(default)]
    pub site_options_read: bool,
    #[serde(default)]
    pub plugin_settings_read: bool,
    #[serde(default)]
    pub plugin_secrets_read: Vec<String>,
    #[serde(default)]
    pub content_delete: Vec<String>,
    #[serde(default)]
    pub content_trash_read: Vec<String>,
    #[serde(default)]
    pub content_restore: Vec<String>,
    #[serde(default)]
    pub content_purge: Vec<String>,
    #[serde(default)]
    pub mail_send: bool,
    #[serde(default)]
    pub customer_read: bool,
    #[serde(default)]
    pub customer_write: bool,
    #[serde(default)]
    pub commerce_read: bool,
    #[serde(default)]
    pub commerce_write: bool,
    #[serde(default)]
    pub jobs_enqueue: bool,
    #[serde(default)]
    pub custom_hooks_emit: Vec<String>,
    #[serde(default = "default_true")]
    pub render_trusted_html: bool,
}

impl Default for PluginPermissions {
    fn default() -> Self {
        Self {
            sqlite: Vec::new(),
            http: Vec::new(),
            network: Vec::new(),
            content_read: Vec::new(),
            content_read_all_public: false,
            content_write: Vec::new(),
            content_read_private: Vec::new(),
            content_write_private: Vec::new(),
            taxonomy_read: false,
            taxonomy_write: false,
            media_read: false,
            media_write: false,
            site_options_read: false,
            plugin_settings_read: false,
            plugin_secrets_read: Vec::new(),
            content_delete: Vec::new(),
            content_trash_read: Vec::new(),
            content_restore: Vec::new(),
            content_purge: Vec::new(),
            mail_send: false,
            customer_read: false,
            customer_write: false,
            commerce_read: false,
            commerce_write: false,
            jobs_enqueue: false,
            custom_hooks_emit: Vec::new(),
            render_trusted_html: true,
        }
    }
}

pub(super) fn default_action_role() -> String {
    "admin".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PluginActionDeclaration {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default = "default_action_role")]
    pub required_role: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    pub api_version: u32,
    #[serde(default = "default_manifest_schema")]
    pub manifest_schema: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_host_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_domain: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_entrypoint")]
    pub entrypoint: String,
    #[serde(default)]
    pub permissions: PluginPermissions,
    /// Optional lifecycle subscriptions; manual invocation input remains unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<crate::hooks::HookSubscriptionDecl>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<crate::hooks::HookSubscriptionDecl>,
    #[serde(default)]
    pub hook_priority: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<PluginActionDeclaration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<ExtensionRouteDecl>,
    #[serde(default, skip_serializing_if = "RenderCachePolicy::is_default")]
    pub render_cache: RenderCachePolicy,
    #[serde(
        default,
        skip_serializing_if = "crate::content::CntDeclarations::is_empty"
    )]
    pub declarations: crate::content::CntDeclarations,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editor_panels: Vec<crate::content::ManifestActionPanelInput>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings_schema: Vec<crate::field_schema::FieldSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cron: Vec<crate::plugin::PluginCronDecl>,
}

pub(super) fn default_manifest_schema() -> u32 {
    1
}

pub(super) fn default_entrypoint() -> String {
    "plugin.wasm".into()
}

pub(super) fn validate_scoped_field_grants<F>(
    grants: &[ScopedFieldGrant],
    has_base_type_perm: F,
    label: &str,
) -> Result<(), &'static str>
where
    F: Fn(&str) -> bool,
{
    for grant in grants {
        if grant.content_type == "*" || !crate::content::valid_content_type_key(&grant.content_type)
        {
            return Err(match label {
                "read" => {
                    "content_read_private does not allow the '*' wildcard and must use a valid content_type."
                }
                _ => {
                    "content_write_private does not allow the '*' wildcard and must use a valid content_type."
                }
            });
        }
        if !has_base_type_perm(&grant.content_type) {
            return Err(match label {
                "read" => {
                    "content_read_private requires the plugin to already have content_read permission for the corresponding content type."
                }
                _ => {
                    "content_write_private requires the plugin to already have content_write permission for the corresponding content type."
                }
            });
        }
        if grant.field_keys.is_empty() || grant.field_keys.len() > 64 {
            return Err("ScopedFieldGrant.field_keys phải có từ 1 đến 64 khóa trường.");
        }
        let mut seen = HashSet::new();
        for fk in &grant.field_keys {
            if fk == "*" || !crate::id::valid_snake_key(fk) || !seen.insert(fk.as_str()) {
                return Err(
                    "ScopedFieldGrant.field_keys không cho phép wildcard '*', phải là snake_case hợp lệ và không trùng lặp.",
                );
            }
        }
    }
    Ok(())
}
