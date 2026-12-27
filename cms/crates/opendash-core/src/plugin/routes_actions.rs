use super::*;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RenderCachePolicy {
    #[default]
    ByRoute,
    Global,
    None,
}

impl RenderCachePolicy {
    pub fn is_default(&self) -> bool {
        *self == Self::ByRoute
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RouteMethod {
    #[serde(alias = "get")]
    Get,
    #[serde(alias = "post")]
    Post,
    #[serde(alias = "put")]
    Put,
    #[serde(alias = "patch")]
    Patch,
    #[serde(alias = "delete")]
    Delete,
}

impl RouteMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteMount {
    #[default]
    Scoped,
    Root,
}

impl RouteMount {
    pub fn is_default(&self) -> bool {
        *self == Self::Scoped
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentListSort {
    #[default]
    #[serde(alias = "id_desc")]
    Newest,
    #[serde(alias = "id_asc")]
    Oldest,
    TitleAsc,
    TitleDesc,
    #[serde(alias = "menu_order_asc")]
    MenuOrder,
    #[serde(alias = "updated_at_desc")]
    UpdatedDesc,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteAccess {
    #[default]
    Public,
    Session,
    Admin,
    Webhook,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionRouteDecl {
    pub id: String,
    pub method: RouteMethod,
    pub path: String,
    #[serde(default)]
    pub access: RouteAccess,
    #[serde(default, skip_serializing_if = "RouteMount::is_default")]
    pub mount: RouteMount,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "RenderCachePolicy::is_default")]
    pub cache: RenderCachePolicy,
    #[serde(default, skip_serializing_if = "super::permissions_validate::is_false")]
    pub accepts_multipart: bool,
}

/// Match a normalized request subpath (with or without leading `/`) against a declared route path.
pub fn match_route_path(
    pattern: &str,
    subpath: &str,
) -> Option<std::collections::BTreeMap<String, String>> {
    let trimmed = subpath.trim_matches('/');
    let req_norm = if trimmed.is_empty() { "/" } else { trimmed };
    if pattern == "/" {
        return (req_norm == "/").then(std::collections::BTreeMap::new);
    }
    if req_norm == "/" {
        return None;
    }
    let pat_segs: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let req_segs: Vec<&str> = req_norm.split('/').collect();
    if pat_segs.len() != req_segs.len() {
        return None;
    }
    let mut params = std::collections::BTreeMap::new();
    for (p, r) in pat_segs.into_iter().zip(req_segs.into_iter()) {
        if let Some(name) = p.strip_prefix(':') {
            if r.is_empty() || r == "." || r == ".." {
                return None;
            }
            params.insert(name.to_owned(), r.to_owned());
        } else if p != r {
            return None;
        }
    }
    Some(params)
}

pub(super) fn uses_v071_hook_features(manifest: &PluginManifest) -> bool {
    manifest
        .hooks
        .iter()
        .chain(manifest.filters.iter())
        .any(|sub| {
            sub.core_event().is_some_and(|ev| ev.requires_v071_host())
                || sub
                    .custom_name()
                    .is_some_and(crate::hooks::is_wave3_v071_commerce_event)
        })
}

pub(super) fn validate_v4_manifest_gate(manifest: &PluginManifest) -> Result<(), &'static str> {
    let uses_v4_features = uses_v071_hook_features(manifest)
        || !manifest.permissions.custom_hooks_emit.is_empty()
        || manifest.permissions.media_write
        || manifest.permissions.taxonomy_write
        || manifest.permissions.jobs_enqueue
        || manifest.permissions.commerce_read
        || manifest.permissions.commerce_write
        || manifest.permissions.http.iter().any(|u| {
            let t = u.trim();
            t == "*" || t.eq_ignore_ascii_case("https://*")
        })
        || manifest.routes.iter().any(|r| r.accepts_multipart)
        || manifest
            .hooks
            .iter()
            .chain(manifest.filters.iter())
            .any(|sub| {
                matches!(sub, crate::hooks::HookSubscriptionDecl::Detailed { .. })
                    || sub.is_custom()
            })
        || manifest.actions.iter().any(|a| {
            a.capabilities.iter().any(|c| {
                matches!(
                    c.as_str(),
                    "custom_hooks"
                        | "media_write"
                        | "taxonomy_write"
                        | "jobs"
                        | "commerce_read"
                        | "commerce_write"
                )
            })
        })
        || manifest.routes.iter().any(|r| {
            r.capabilities.iter().any(|c| {
                matches!(
                    c.as_str(),
                    "custom_hooks"
                        | "media_write"
                        | "taxonomy_write"
                        | "jobs"
                        | "commerce_read"
                        | "commerce_write"
                )
            })
        });
    if uses_v4_features && (manifest.manifest_schema < 4 || manifest.min_host_version.is_none()) {
        return Err(
            "v4 extensibility features (custom hooks/filters, priority, multipart/media_write, taxonomy_write, jobs, wildcard http, commerce_read/commerce_write) require manifest_schema >= 4 and a min_host_version declaration.",
        );
    }
    Ok(())
}

impl PluginManifest {
    pub fn from_json_str(json_str: &str) -> Result<Self, &'static str> {
        Self::from_json_with_package_assets(json_str).map(|(manifest, _)| manifest)
    }

    /// Parse host package metadata without adding it to the runtime manifest.
    pub fn from_json_with_package_assets(
        json_str: &str,
    ) -> Result<(Self, Vec<String>), &'static str> {
        crate::icons::plugin::parse(json_str.as_bytes())?;
        let mut raw_val: serde_json::Value =
            serde_json::from_str(json_str).map_err(|_| "JSON manifest không hợp lệ.")?;
        let mut public_assets = Vec::new();
        let mut admin_ext: Option<crate::admin_extensions::AdminExtensions> = None;
        if let Some(obj) = raw_val.as_object_mut() {
            obj.remove("ui_icons");
            public_assets = super::public_assets::take_public_assets(obj)?;
            // Admin extensions are persisted in the owner-aware registry, not in
            // the Wasm ABI manifest. Keep Rust PluginManifest literals and ABI
            // clients backwards compatible.
            if let Some(raw) = obj.remove("admin_extensions") {
                let value: crate::admin_extensions::AdminExtensions =
                    serde_json::from_value(raw)
                        .map_err(|_| "admin_extensions không đúng cấu trúc.")?;
                let schema = obj
                    .get("manifest_schema")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                if schema != 4 {
                    return Err("Unsupported manifest_schema (only schema 4 is supported).");
                }
                let actions = obj
                    .get("actions")
                    .and_then(serde_json::Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(|action| {
                                action
                                    .get("id")
                                    .and_then(serde_json::Value::as_str)
                                    .map(str::to_string)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                value.validate("plugin", &actions)?;
                admin_ext = Some(value);
            }
            if let Some(top_fg) = obj.remove("field_groups") {
                let decl = obj
                    .entry("declarations")
                    .or_insert_with(|| serde_json::json!({}));
                let Some(decl_obj) = decl.as_object_mut() else {
                    return Err("Trường declarations trong plugin.json không hợp lệ.");
                };
                if decl_obj.contains_key("field_groups") {
                    return Err(
                        "Không được khai báo trùng field_groups ở cả cấp gốc và trong declarations.",
                    );
                }
                decl_obj.insert("field_groups".into(), top_fg);
            }
        }
        let manifest: Self =
            serde_json::from_value(raw_val).map_err(|_| "JSON manifest không hợp lệ.")?;
        manifest.validate()?;
        if let Some(ext) = admin_ext.as_ref() {
            ext.validate_plugin_routes(&manifest.routes)?;
        }
        Ok((manifest, public_assets))
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        validate_plugin_manifest_rules(self)
    }

    pub fn runtime_kind(&self) -> crate::hooks::ExtensionRuntimeKind {
        crate::hooks::ExtensionRuntimeKind::from_entrypoint(&self.entrypoint)
    }

    pub fn can_read_content_type(&self, type_key: &str) -> bool {
        self.permissions.content_read_all_public
            || self
                .permissions
                .content_read
                .iter()
                .any(|k| k == "*" || k == type_key)
    }

    pub fn has_sqlite_perm(&self, perm: &str) -> bool {
        if matches!(perm, "db_read" | "db_write" | "db_migrate")
            && self.permissions.sqlite.iter().any(|p| p == "db")
        {
            return true;
        }
        self.permissions.sqlite.iter().any(|p| p == perm)
    }

    pub fn can_write_content_type(&self, type_key: &str) -> bool {
        self.permissions
            .content_write
            .iter()
            .any(|k| k == "*" || k == type_key)
    }

    pub fn can_delete_content_type(&self, type_key: &str) -> bool {
        self.permissions
            .content_delete
            .iter()
            .any(|k| k == "*" || k == type_key)
    }

    pub fn can_read_trash_content_type(&self, type_key: &str) -> bool {
        self.permissions
            .content_trash_read
            .iter()
            .any(|k| k == "*" || k == type_key)
    }

    pub fn can_restore_content_type(&self, type_key: &str) -> bool {
        self.permissions
            .content_restore
            .iter()
            .any(|k| k == "*" || k == type_key)
    }

    pub fn can_purge_content_type(&self, type_key: &str) -> bool {
        self.permissions
            .content_purge
            .iter()
            .any(|k| k == "*" || k == type_key)
    }

    pub fn has_private_read_grant(&self, type_key: &str, field_key: &str) -> bool {
        self.permissions
            .content_read_private
            .iter()
            .any(|g| g.content_type == type_key && g.field_keys.iter().any(|k| k == field_key))
    }

    pub fn has_private_write_grant(&self, type_key: &str, field_key: &str) -> bool {
        self.permissions
            .content_write_private
            .iter()
            .any(|g| g.content_type == type_key && g.field_keys.iter().any(|k| k == field_key))
    }

    pub fn action(&self, id: &str) -> Option<&PluginActionDeclaration> {
        self.actions.iter().find(|a| a.id == id)
    }

    pub fn action_allowed_for_role(
        &self,
        action_id: &str,
        role: crate::content::FieldRole,
    ) -> Option<&PluginActionDeclaration> {
        self.actions.iter().find(|a| {
            a.id == action_id
                && (role == crate::content::FieldRole::Admin || a.required_role == "editor")
        })
    }

    pub fn has_core_hook(&self, ev: crate::hooks::HookEvent) -> bool {
        self.hooks.iter().any(|sub| sub.matches_core(ev))
    }

    pub fn hook_priority_for_core(&self, ev: crate::hooks::HookEvent) -> Option<i32> {
        self.hooks
            .iter()
            .find(|sub| sub.matches_core(ev))
            .map(|sub| sub.effective_priority(self.hook_priority))
    }

    pub fn has_core_filter(&self, ev: crate::hooks::HookEvent) -> bool {
        self.filters.iter().any(|sub| sub.matches_core(ev))
    }

    pub fn filter_priority_for_core(&self, ev: crate::hooks::HookEvent) -> Option<i32> {
        self.filters
            .iter()
            .find(|sub| sub.matches_core(ev))
            .map(|sub| sub.effective_priority(self.hook_priority))
    }

    pub fn custom_hook_priority(&self, event: &str) -> Option<i32> {
        self.hooks
            .iter()
            .find(|sub| sub.matches_custom(event))
            .map(|sub| sub.effective_priority(self.hook_priority))
    }

    pub fn custom_filter_priority(&self, filter_name: &str) -> Option<i32> {
        self.filters
            .iter()
            .find(|sub| sub.matches_custom(filter_name))
            .map(|sub| sub.effective_priority(self.hook_priority))
    }

    pub fn can_emit_custom_hook(&self, event: &str) -> bool {
        self.permissions
            .custom_hooks_emit
            .iter()
            .any(|pat| super::custom_hook_pattern_matches(pat, event))
    }

    pub fn is_http_allowed_with_method(&self, method: &str, target_url: &str) -> bool {
        let Ok(target) = url::Url::parse(target_url) else {
            return false;
        };
        if !target.username().is_empty()
            || target.password().is_some()
            || target.fragment().is_some()
        {
            return false;
        }
        let lower_url = target_url.to_ascii_lowercase();
        let path_and_query = match lower_url.split_once("://") {
            Some((_, rest)) => rest.split_once('/').map(|(_, p)| p).unwrap_or(""),
            None => return false,
        };
        if path_and_query.contains("%2e")
            || path_and_query.contains("%2f")
            || path_and_query.contains("%5c")
            || path_and_query.contains('\\')
            || target
                .path()
                .split('/')
                .any(|seg| seg == "." || seg == "..")
        {
            return false;
        }
        let method_upper = method.to_ascii_uppercase();
        let target_scheme = target.scheme().to_ascii_lowercase();
        let Some(target_host_raw) = target.host_str() else {
            return false;
        };
        let target_host = target_host_raw
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase();
        let target_port = target.port_or_known_default();

        for grant in &self.permissions.network {
            let grant_scheme = grant.scheme.to_ascii_lowercase();
            let grant_host = grant
                .host
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_ascii_lowercase();
            if target_scheme != grant_scheme || target_host != grant_host {
                continue;
            }
            if target_port != grant.effective_port() {
                continue;
            }
            if !grant
                .methods
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&method_upper))
            {
                continue;
            }
            if let Some(prefix) = &grant.path_prefix {
                if prefix != "/" {
                    let trimmed = prefix.trim_end_matches('/');
                    let path = target.path();
                    let matches_prefix = if prefix.ends_with('/') {
                        path.starts_with(prefix)
                    } else {
                        path == trimmed || path.starts_with(&format!("{trimmed}/"))
                    };
                    if !matches_prefix {
                        continue;
                    }
                }
            }
            return true;
        }

        for allowed in &self.permissions.http {
            let trimmed = allowed.trim();
            if trimmed == "*" {
                if matches!(target_scheme.as_str(), "http" | "https")
                    && matches!(target_port, Some(80 | 443))
                {
                    return true;
                }
                continue;
            }
            if trimmed.eq_ignore_ascii_case("https://*") {
                if target_scheme == "https" && target_port == Some(443) {
                    return true;
                }
                continue;
            }
        }
        false
    }

    pub fn is_http_allowed(&self, target_url: &str) -> bool {
        self.is_http_allowed_with_method("GET", target_url)
    }
}

fn valid_custom_hook_emit_segment(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    (2..=48).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// Namespaces reserved for Core-originated custom hooks/filters that plugins may
/// subscribe to but must never emit directly.
pub fn is_reserved_core_emit_namespace(event: &str) -> bool {
    let trimmed = event.trim();
    let body = trimmed.strip_prefix("filter:").unwrap_or(trimmed);
    let ns = body.split('/').next().unwrap_or("");
    matches!(
        ns,
        "core" | "action" | "route" | "cron" | "job" | "commerce"
    )
}

/// Validate one entry in `permissions.custom_hooks_emit` (`*`, `<ns>/*`, `filter:<ns>/*`, or valid custom name).
pub fn valid_custom_hook_emit_pattern(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed == "*" {
        return true;
    }
    if is_reserved_core_emit_namespace(trimmed) {
        return false;
    }
    if crate::hooks::valid_custom_hook_name(trimmed)
        || crate::hooks::valid_custom_filter_name(trimmed)
    {
        return true;
    }
    let body = trimmed.strip_prefix("filter:").unwrap_or(trimmed);
    let Some(ns) = body.strip_suffix("/*") else {
        return false;
    };
    !matches!(
        ns,
        "core" | "action" | "route" | "cron" | "job" | "commerce"
    ) && valid_custom_hook_emit_segment(ns)
}

/// Check whether `pattern` authorizes emitting `event`.
pub fn custom_hook_pattern_matches(pattern: &str, event: &str) -> bool {
    if is_reserved_core_emit_namespace(event) {
        return false;
    }
    let pat = pattern.trim();
    if pat == "*" {
        return true;
    }
    if pat == event {
        return true;
    }
    if let Some(pat_ns) = pat
        .strip_prefix("filter:")
        .and_then(|s| s.strip_suffix("/*"))
    {
        return event
            .strip_prefix("filter:")
            .and_then(|s| s.split_once('/'))
            .is_some_and(|(ns, _)| ns == pat_ns);
    }
    if let Some(pat_ns) = pat.strip_suffix("/*") {
        return !event.starts_with("filter:")
            && event.split_once('/').is_some_and(|(ns, _)| ns == pat_ns);
    }
    false
}
