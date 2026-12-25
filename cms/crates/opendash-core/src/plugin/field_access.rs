use super::*;

pub const CURRENT_HOST_VERSION: &str = env!("CARGO_PKG_VERSION");

pub(super) fn parse_core_semver(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn host_satisfies_min_version(host: &str, min: &str) -> bool {
    match (parse_core_semver(host), parse_core_semver(min)) {
        (Some(h), Some(m)) => h >= m,
        _ => false,
    }
}

pub(crate) fn validate_min_host_version(
    min_host_version: Option<&str>,
) -> Result<(), &'static str> {
    if let Some(min_ver) = min_host_version {
        if !validate_semver(min_ver) {
            return Err("min_host_version không đúng định dạng SemVer 2.0.0.");
        }
        if !host_satisfies_min_version(CURRENT_HOST_VERSION, min_ver) {
            return Err("Phiên bản host hiện tại thấp hơn min_host_version yêu cầu.");
        }
    }
    Ok(())
}

pub(crate) fn validate_hooks_and_filters(
    hooks: &[crate::hooks::HookSubscriptionDecl],
    filters: &[crate::hooks::HookSubscriptionDecl],
    allow_theme_after_activate: bool,
) -> Result<(), &'static str> {
    let mut seen_hooks = HashSet::new();
    for sub in hooks {
        let disallowed_core = sub.core_event().is_some_and(|ev| {
            !allow_theme_after_activate && ev == crate::hooks::HookEvent::ThemeAfterActivate
        });
        if disallowed_core || sub.is_filter() {
            return Err("Sự kiện hook không được hỗ trợ trong danh sách hooks.");
        }
        if !seen_hooks.insert(sub.as_str()) {
            return Err("Danh sách hooks không được chứa sự kiện trùng lặp.");
        }
    }
    let mut seen_filters = HashSet::new();
    for sub in filters {
        if !sub.is_filter() {
            return Err("Chỉ các filter:* mới được khai báo trong danh sách filters.");
        }
        if !seen_filters.insert(sub.as_str()) {
            return Err("Danh sách filters không được chứa sự kiện trùng lặp.");
        }
    }
    Ok(())
}

pub(crate) fn validate_settings_schema(
    settings_schema: &[crate::field_schema::FieldSpec],
) -> Result<HashSet<&str>, &'static str> {
    crate::field_schema::validate_field_specs(
        settings_schema,
        crate::field_schema::FieldContext::OwnerSettings,
    )?;
    let mut secret_keys = HashSet::new();
    for field in settings_schema {
        if field.field_type == crate::field_schema::FieldType::Secret {
            secret_keys.insert(field.key.as_str());
        }
    }
    Ok(secret_keys)
}

/// Checks whether an extension (`owner_kind` Plugin or Theme) is permitted to read
/// `field_entry` for `actor_role`.
pub fn plugin_can_read_field_for_owner(
    owner_kind: crate::hooks::ExtensionOwnerKind,
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    type_key: &str,
    field_entry: &crate::content::EffectiveFieldEntry,
) -> bool {
    if !manifest.can_read_content_type(type_key) {
        return false;
    }
    if let Some(caps) = action_caps {
        if !caps.iter().any(|c| c == "content_read") {
            return false;
        }
    }
    let (min_view_role, _, public_exposure) = field_entry.definition.effective_acl();
    if actor_role < min_view_role {
        return false;
    }
    if public_exposure == crate::content::PublicExposure::Public {
        return true;
    }
    let expected_owner = match owner_kind {
        crate::hooks::ExtensionOwnerKind::Plugin => {
            crate::registry::ResourceOwner::Plugin(manifest.id.clone())
        }
        crate::hooks::ExtensionOwnerKind::Theme => {
            crate::registry::ResourceOwner::Theme(manifest.id.clone())
        }
    };
    if field_entry.owner == expected_owner {
        return true;
    }
    manifest.has_private_read_grant(type_key, &field_entry.definition.key)
        && action_caps.is_none_or(|caps| caps.iter().any(|c| c == "content_read_private"))
}

/// Checks whether a plugin (in hook mode `action_caps == None` or action mode `Some(caps)`)
/// is permitted to read `field_entry` for `actor_role` (`270-R3`).
pub fn plugin_can_read_field(
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    type_key: &str,
    field_entry: &crate::content::EffectiveFieldEntry,
) -> bool {
    plugin_can_read_field_for_owner(
        crate::hooks::ExtensionOwnerKind::Plugin,
        manifest,
        action_caps,
        actor_role,
        type_key,
        field_entry,
    )
}

/// Checks whether an extension (`owner_kind` Plugin or Theme) is permitted to write
/// `field_entry` for `actor_role`.
pub fn plugin_can_write_field_for_owner(
    owner_kind: crate::hooks::ExtensionOwnerKind,
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    type_key: &str,
    field_entry: &crate::content::EffectiveFieldEntry,
) -> bool {
    if !manifest.can_write_content_type(type_key) {
        return false;
    }
    if let Some(caps) = action_caps {
        if !caps.iter().any(|c| c == "content_write") {
            return false;
        }
    }
    let (_, min_edit_role, public_exposure) = field_entry.definition.effective_acl();
    if actor_role < min_edit_role {
        return false;
    }
    if public_exposure == crate::content::PublicExposure::Public {
        return true;
    }
    let expected_owner = match owner_kind {
        crate::hooks::ExtensionOwnerKind::Plugin => {
            crate::registry::ResourceOwner::Plugin(manifest.id.clone())
        }
        crate::hooks::ExtensionOwnerKind::Theme => {
            crate::registry::ResourceOwner::Theme(manifest.id.clone())
        }
    };
    if field_entry.owner == expected_owner {
        return true;
    }
    manifest.has_private_write_grant(type_key, &field_entry.definition.key)
        && action_caps.is_none_or(|caps| caps.iter().any(|c| c == "content_write_private"))
}

/// Checks whether a plugin (in hook/filter mode `action_caps == None` or action mode `Some(caps)`)
/// is permitted to write `field_entry` for `actor_role` (`270-R3`).
pub fn plugin_can_write_field(
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    type_key: &str,
    field_entry: &crate::content::EffectiveFieldEntry,
) -> bool {
    plugin_can_write_field_for_owner(
        crate::hooks::ExtensionOwnerKind::Plugin,
        manifest,
        action_caps,
        actor_role,
        type_key,
        field_entry,
    )
}

pub const PLUGIN_ABI_VERSION: u32 = 1;

fn expected_resource_owner(
    owner_kind: crate::hooks::ExtensionOwnerKind,
    manifest: &PluginManifest,
) -> crate::registry::ResourceOwner {
    match owner_kind {
        crate::hooks::ExtensionOwnerKind::Plugin => {
            crate::registry::ResourceOwner::Plugin(manifest.id.clone())
        }
        crate::hooks::ExtensionOwnerKind::Theme => {
            crate::registry::ResourceOwner::Theme(manifest.id.clone())
        }
    }
}

fn check_term_field_access_for_owner(
    owner_kind: crate::hooks::ExtensionOwnerKind,
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    schema: &crate::content::EffectiveTermSchema,
    key: &str,
    write: bool,
) -> bool {
    if owner_kind == crate::hooks::ExtensionOwnerKind::Theme && !schema.taxonomy.public {
        return false;
    }
    if owner_kind == crate::hooks::ExtensionOwnerKind::Plugin {
        let perm_ok = if write {
            manifest.permissions.taxonomy_write
        } else {
            manifest.permissions.taxonomy_read
        };
        if !perm_ok {
            return false;
        }
        if let Some(caps) = action_caps {
            let needed = if write {
                "taxonomy_write"
            } else {
                "taxonomy_read"
            };
            if !caps.iter().any(|c| c == needed) {
                return false;
            }
        }
    }
    let Some(field_entry) = schema.effective_fields.get(key) else {
        return false;
    };
    if field_entry.definition.is_ui_only()
        || (write && field_entry.effective_status != crate::content::EffectiveFieldStatus::Active)
    {
        return false;
    }
    let (min_view_role, min_edit_role, public_exposure) = field_entry.definition.effective_acl();
    let required_role = if write { min_edit_role } else { min_view_role };
    if actor_role < required_role {
        return false;
    }
    if field_entry.owner != crate::registry::ResourceOwner::Core {
        let Some(group) = schema
            .attached_groups
            .iter()
            .find(|g| g.group_id == field_entry.source_id)
        else {
            return false;
        };
        if !group.is_runtime_active()
            || !crate::content::group_allows_role_for_target(
                &group.location,
                "taxonomy_term",
                &schema.taxonomy.key,
                actor_role,
            )
        {
            return false;
        }
    }
    public_exposure == crate::content::PublicExposure::Public
        || field_entry.owner == expected_resource_owner(owner_kind, manifest)
}

/// Checks whether an extension (`owner_kind` Plugin or Theme) is permitted to read
/// a taxonomy term custom field `key` for `actor_role`.
pub fn plugin_can_read_term_field_for_owner(
    owner_kind: crate::hooks::ExtensionOwnerKind,
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    schema: &crate::content::EffectiveTermSchema,
    key: &str,
) -> bool {
    check_term_field_access_for_owner(
        owner_kind,
        manifest,
        action_caps,
        actor_role,
        schema,
        key,
        false,
    )
}

/// Checks whether an extension (`owner_kind` Plugin or Theme) is permitted to write
/// a taxonomy term custom field `key` for `actor_role`.
pub fn plugin_can_write_term_field_for_owner(
    owner_kind: crate::hooks::ExtensionOwnerKind,
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: crate::content::FieldRole,
    schema: &crate::content::EffectiveTermSchema,
    key: &str,
) -> bool {
    check_term_field_access_for_owner(
        owner_kind,
        manifest,
        action_caps,
        actor_role,
        schema,
        key,
        true,
    )
}
