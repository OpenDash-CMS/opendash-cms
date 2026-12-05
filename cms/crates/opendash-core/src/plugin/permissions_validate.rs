use super::*;

pub(super) fn is_false(v: &bool) -> bool {
    !*v
}

fn valid_custom_hook_emit_segment(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    (2..=48).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// Validate one entry in `permissions.custom_hooks_emit` (`*`, `<ns>/*`, `filter:<ns>/*`, or valid custom name).
pub fn valid_custom_hook_emit_pattern(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed == "*" {
        return true;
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
    !matches!(ns, "core" | "action" | "route" | "cron" | "job")
        && valid_custom_hook_emit_segment(ns)
}

/// Check whether `pattern` authorizes emitting `event`.
pub fn custom_hook_pattern_matches(pattern: &str, event: &str) -> bool {
    let pat = pattern.trim();
    if pat == "*" {
        return true;
    }
    if pat == event {
        return true;
    }
    if let Some(pat_ns) = pat.strip_prefix("filter:").and_then(|s| s.strip_suffix("/*")) {
        return event
            .strip_prefix("filter:")
            .and_then(|s| s.split_once('/'))
            .is_some_and(|(ns, _)| ns == pat_ns);
    }
    if let Some(pat_ns) = pat.strip_suffix("/*") {
        return !event.starts_with("filter:")
            && event
                .split_once('/')
                .is_some_and(|(ns, _)| ns == pat_ns);
    }
    false
}

pub(crate) fn validate_permissions(
    permissions: &PluginPermissions,
    secret_keys: &HashSet<&str>,
) -> Result<(), &'static str> {
    for (list, err_msg) in [
        (&permissions.content_read, "Quyền content_read không hợp lệ."),
        (&permissions.content_write, "Quyền content_write không hợp lệ."),
        (&permissions.content_delete, "Quyền content_delete không hợp lệ."),
        (&permissions.content_trash_read, "Invalid content_trash_read permission."),
        (&permissions.content_restore, "Invalid content_restore permission."),
        (&permissions.content_purge, "Invalid content_purge permission."),
    ] {
        for ct_perm in list {
            if ct_perm != "*" && !crate::id::valid_snake_key(ct_perm) {
                return Err(err_msg);
            }
        }
    }
    let mut seen_secrets_read = HashSet::new();
    for secret_key in &permissions.plugin_secrets_read {
        if secret_key == "*"
            || !crate::id::valid_snake_key(secret_key)
            || !seen_secrets_read.insert(secret_key.as_str())
            || !secret_keys.contains(secret_key.as_str())
        {
            return Err(
                "plugin_secrets_read phải liệt kê các khóa secret hợp lệ tồn tại trong settings_schema (cấm wildcard '*').",
            );
        }
    }
    validate_scoped_field_grants(
        &permissions.content_read_private,
        |ct| {
            permissions.content_read_all_public
                || permissions.content_read.iter().any(|k| k == "*" || k == ct)
        },
        "read",
    )?;
    validate_scoped_field_grants(
        &permissions.content_write_private,
        |ct| permissions.content_write.iter().any(|k| k == "*" || k == ct),
        "write",
    )?;
    for perm in &permissions.sqlite {
        if !matches!(
            perm.as_str(),
            "kv_read" | "kv_write" | "db_read" | "db_write" | "db_migrate" | "db"
        ) {
            return Err(
                "Invalid SQLite permission (supported: 'kv_read', 'kv_write', 'db_read', 'db_write', 'db_migrate', 'db').",
            );
        }
    }
    for grant in &permissions.network {
        let scheme = grant.scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err("Network scope scheme chỉ hỗ trợ http hoặc https.");
        }
        let host = grant.host.trim();
        if host.is_empty()
            || host.contains('/')
            || host.contains('?')
            || host.contains('#')
            || host.contains('@')
            || host.chars().any(|c| c.is_whitespace())
        {
            return Err("Network scope host không hợp lệ.");
        }
        if grant.port == Some(0) {
            return Err("Network scope port phải lớn hơn 0.");
        }
        if grant.methods.is_empty() {
            return Err("Network scope methods không được rỗng.");
        }
        for m in &grant.methods {
            let upper = m.to_ascii_uppercase();
            if !matches!(
                upper.as_str(),
                "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD"
            ) {
                return Err("Network scope method không được hỗ trợ.");
            }
        }
        if let Some(prefix) = &grant.path_prefix
            && (!prefix.starts_with('/')
                || prefix.contains('?')
                || prefix.contains('#')
                || prefix.contains('%')
                || prefix.contains('\\')
                || prefix.contains(".."))
        {
            return Err("Network scope path_prefix không hợp lệ.");
        }
    }
    for url_str in &permissions.http {
        let parsed = url::Url::parse(url_str).map_err(|_| "URL trong quyền HTTP không hợp lệ.")?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err("Chỉ hỗ trợ scheme http hoặc https.");
        }
    }
    if permissions.custom_hooks_emit.len() > 64 {
        return Err("custom_hooks_emit exceeds limit of 64 entries.");
    }
    for pattern in &permissions.custom_hooks_emit {
        if !valid_custom_hook_emit_pattern(pattern) {
            return Err("Invalid pattern in permissions.custom_hooks_emit.");
        }
    }
    Ok(())
}

pub(crate) fn validate_actions(
    actions: &[PluginActionDeclaration],
    permissions: &PluginPermissions,
) -> Result<(), &'static str> {
    let mut seen_actions = HashSet::new();
    for action in actions {
        if !crate::id::valid_package_id(&action.id) && !crate::id::valid_snake_key(&action.id) {
            return Err("Action id trong manifest không hợp lệ.");
        }
        if !seen_actions.insert(action.id.as_str()) {
            return Err("Action id trong manifest bị trùng lặp.");
        }
        if action.required_role != "admin" && action.required_role != "editor" {
            return Err("Action required_role chỉ hỗ trợ 'admin' hoặc 'editor'.");
        }
        let mut has_kv_write = false;
        let mut has_db_write = false;
        let mut has_content_write = false;
        let mut has_content_delete = false;
        let mut has_content_restore = false;
        let mut has_content_purge = false;
        let mut has_http = false;
        let mut has_mail_send = false;
        let mut has_content_read = false;
        let mut has_content_read_private = false;
        let mut has_content_write_private = false;
        for cap in &action.capabilities {
            match cap.as_str() {
                "kv_read"
                | "kv_list"
                | "db_read"
                | "taxonomy_read"
                | "media_read"
                | "media_write"
                | "site_options_read"
                | "plugin_settings_read"
                | "plugin_secrets_read"
                | "content_trash_read"
                | "customer_read"
                | "customer_write"
                | "custom_hooks"
                | "log" => {}
                "db_write" | "db_migrate" => has_db_write = true,
                "http" => has_http = true,
                "mail_send" => has_mail_send = true,
                "content_read" => has_content_read = true,
                "content_read_private" => has_content_read_private = true,
                "kv_write" | "kv_delete" => has_kv_write = true,
                "content_write" => has_content_write = true,
                "content_write_private" => has_content_write_private = true,
                "content_delete" => has_content_delete = true,
                "content_restore" => has_content_restore = true,
                "content_purge" => has_content_purge = true,
                _ => return Err("Action capability không nằm trong allowlist."),
            }
        }
        if (has_content_restore as u8) + (has_content_purge as u8) > 1
            || ((has_content_restore || has_content_purge)
                && (has_kv_write || has_db_write || has_content_write || has_content_delete))
        {
            return Err(
                "An action declaring content_restore or content_purge must not combine with another restore/purge or kv/db/content writes.",
            );
        }
        if (has_content_restore || has_content_purge) && (has_http || has_mail_send) {
            return Err(
                "Actions declaring content_restore or content_purge must not combine them with http or mail_send.",
            );
        }
        if has_content_read_private
            && (!has_content_read || permissions.content_read_private.is_empty())
        {
            return Err(
                "Action khai báo content_read_private phải kèm content_read và permissions.content_read_private.",
            );
        }
        if has_content_write_private
            && (!has_content_write || permissions.content_write_private.is_empty())
        {
            return Err(
                "Action khai báo content_write_private phải kèm content_write và permissions.content_write_private.",
            );
        }
    }
    Ok(())
}

pub(crate) fn validate_routes(
    routes: &[ExtensionRouteDecl],
    permissions: &PluginPermissions,
) -> Result<(), &'static str> {
    if routes.len() > 32 {
        return Err("A manifest must not declare more than 32 routes.");
    }
    let mut seen_ids = HashSet::new();
    let mut seen_method_paths = HashSet::new();
    for route in routes {
        if !crate::id::valid_kebab_segment_with_limit(&route.id, 64) {
            return Err("A route id in the manifest must be kebab-case (1..=64 characters).");
        }
        if !seen_ids.insert(route.id.as_str()) {
            return Err("Duplicate route id in manifest.");
        }
        if route.method == RouteMethod::Get && route.access == RouteAccess::Webhook {
            return Err("A GET route does not support access='webhook'.");
        }
        if route.accepts_multipart {
            if !matches!(route.method, RouteMethod::Post | RouteMethod::Put | RouteMethod::Patch) {
                return Err("accepts_multipart is only supported on POST, PUT, or PATCH routes.");
            }
            if route.access == RouteAccess::Webhook {
                return Err("accepts_multipart cannot be enabled on webhook routes.");
            }
        }
        let path = route.path.as_str();
        if path.is_empty()
            || path.len() > 128
            || !path.starts_with('/')
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b':' | b'-'))
            || path.contains("..")
            || (path.len() > 1 && path.ends_with('/'))
        {
            return Err("Invalid route path in manifest.");
        }
        if path != "/" {
            let segments: Vec<&str> = path[1..].split('/').collect();
            if segments.len() > 8 {
                return Err("A route path must not exceed 8 segments.");
            }
            let mut param_names = HashSet::new();
            for seg in segments {
                if seg.is_empty() {
                    return Err("A route path must not contain an empty segment.");
                }
                if let Some(param) = seg.strip_prefix(':') {
                    if param.is_empty()
                        || param.len() > 32
                        || !param
                            .bytes()
                            .next()
                            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                        || !param
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    {
                        return Err("Invalid route parameter (:param) name.");
                    }
                    if !param_names.insert(param) {
                        return Err("Duplicate route parameter (:param) name in the same path.");
                    }
                } else if seg.contains(':') {
                    return Err(
                        "The ':' character may only appear at the start of a parameter segment (:param).",
                    );
                }
            }
        }
        if route.mount == RouteMount::Root {
            if path == "/" {
                return Err("Root plugin routes cannot bind '/'.");
            }
            let first_seg = path.trim_start_matches('/').split('/').next().unwrap_or("");
            if crate::id::is_reserved_system_root(&first_seg.to_ascii_lowercase()) {
                return Err("Root plugin route collides with a reserved system path prefix.");
            }
        }
        if !seen_method_paths.insert((route.mount, route.method, path)) {
            return Err("Duplicate (mount, method, path) tuple in routes.");
        }
        let mut has_content_read = false;
        let mut has_content_read_private = false;
        let mut has_content_write = false;
        let mut has_content_write_private = false;
        for cap in &route.capabilities {
            match cap.as_str() {
                "kv_read"
                | "kv_list"
                | "db_read"
                | "db_write"
                | "db_migrate"
                | "http"
                | "mail_send"
                | "taxonomy_read"
                | "media_read"
                | "media_write"
                | "site_options_read"
                | "plugin_settings_read"
                | "plugin_secrets_read"
                | "customer_read"
                | "customer_write"
                | "custom_hooks"
                | "kv_write"
                | "kv_delete"
                | "content_delete"
                | "log" => {}
                "content_read" => has_content_read = true,
                "content_read_private" => has_content_read_private = true,
                "content_write" => has_content_write = true,
                "content_write_private" => has_content_write_private = true,
                _ => return Err("The route capability is not in the allowlist."),
            }
        }
        if has_content_read_private
            && (!has_content_read || permissions.content_read_private.is_empty())
        {
            return Err(
                "A route declaring content_read_private must also declare content_read and permissions.content_read_private.",
            );
        }
        if has_content_write_private
            && (!has_content_write || permissions.content_write_private.is_empty())
        {
            return Err(
                "A route declaring content_write_private must also declare content_write and permissions.content_write_private.",
            );
        }
    }
    Ok(())
}

pub(crate) fn validate_plugin_manifest_rules(manifest: &PluginManifest) -> Result<(), &'static str> {
    if manifest.api_version != PLUGIN_ABI_VERSION {
        return Err("Chỉ hỗ trợ api_version 1.");
    }
    if !matches!(manifest.manifest_schema, 1..=4) {
        return Err("Unsupported manifest_schema (only 1 to 4 are supported).");
    }
    if manifest.manifest_schema == 4 && manifest.min_host_version.is_none() {
        return Err("manifest_schema 4 requires a min_host_version declaration.");
    }
    if let Some(domain) = manifest.text_domain.as_deref() {
        crate::l10n::validate_extension_text_domain(domain)
            .map_err(|_| "Invalid text_domain in manifest.json.")?;
    }
    if !manifest.declarations.field_groups.is_empty() && manifest.manifest_schema < 2 {
        return Err("field_groups trong plugin.json chỉ hợp lệ khi manifest_schema >= 2.");
    }
    if !manifest.editor_panels.is_empty() && manifest.manifest_schema < 2 {
        return Err("editor_panels trong plugin.json chỉ hợp lệ khi manifest_schema >= 2.");
    }
    if manifest.editor_panels.len() > 16 {
        return Err("plugin.json không được khai báo quá 16 editor_panels.");
    }
    if (!manifest.permissions.content_read_private.is_empty()
        || !manifest.permissions.content_write_private.is_empty())
        && (manifest.manifest_schema < 2 || manifest.min_host_version.is_none())
    {
        return Err(
            "content_read_private và content_write_private chỉ hợp lệ khi manifest_schema >= 2 và có khai báo min_host_version.",
        );
    }
    let uses_lifecycle_v011 = !manifest.permissions.content_trash_read.is_empty()
        || !manifest.permissions.content_restore.is_empty()
        || !manifest.permissions.content_purge.is_empty()
        || manifest.actions.iter().any(|action| {
            action.capabilities.iter().any(|cap| {
                matches!(
                    cap.as_str(),
                    "content_trash_read" | "content_restore" | "content_purge"
                )
            })
        });
    let uses_v3_features = uses_lifecycle_v011
        || manifest.entrypoint == "plugin.js"
        || manifest.render_cache != RenderCachePolicy::ByRoute
        || !manifest.routes.is_empty()
        || !manifest.filters.is_empty()
        || !manifest.settings_schema.is_empty()
        || !manifest.cron.is_empty()
        || manifest.permissions.content_read_all_public
        || manifest.permissions.taxonomy_read
        || manifest.permissions.media_read
        || manifest.permissions.site_options_read
        || manifest.permissions.plugin_settings_read
        || manifest.permissions.customer_read
        || manifest.permissions.customer_write
        || !manifest.permissions.plugin_secrets_read.is_empty()
        || !manifest.permissions.content_delete.is_empty()
        || !manifest.declarations.options_pages.is_empty()
        || manifest
            .editor_panels
            .iter()
            .any(|ep| ep.mode == crate::content::EditorPanelMode::Metabox)
        || manifest.hooks.iter().any(|h| {
            !matches!(
                h.core_event(),
                Some(
                    crate::hooks::HookEvent::PageAfterSave
                        | crate::hooks::HookEvent::ContentBeforeSave
                        | crate::hooks::HookEvent::ContentAfterSave
                )
            )
        });
    if uses_v3_features && (manifest.manifest_schema < 3 || manifest.min_host_version.is_none()) {
        return Err(
            "v3 extension features (plugin.js, filters, settings_schema, options_pages, v3 permissions, v3 lifecycle hooks) require manifest_schema >= 3 and a min_host_version declaration.",
        );
    }
    let uses_v4_features = !manifest.permissions.custom_hooks_emit.is_empty()
        || manifest.permissions.media_write
        || manifest.routes.iter().any(|r| r.accepts_multipart)
        || manifest.hooks.iter().chain(manifest.filters.iter()).any(|sub| {
            matches!(sub, crate::hooks::HookSubscriptionDecl::Detailed { .. }) || sub.is_custom()
        })
        || manifest.actions.iter().any(|a| {
            a.capabilities
                .iter()
                .any(|c| matches!(c.as_str(), "custom_hooks" | "media_write"))
        })
        || manifest.routes.iter().any(|r| {
            r.capabilities
                .iter()
                .any(|c| matches!(c.as_str(), "custom_hooks" | "media_write"))
        });
    if uses_v4_features && (manifest.manifest_schema < 4 || manifest.min_host_version.is_none()) {
        return Err(
            "v4 extensibility features (custom hooks/filters, subscription priority) require manifest_schema >= 4 and a min_host_version declaration.",
        );
    }
    validate_min_host_version(manifest.min_host_version.as_deref())?;
    crate::plugin::validate_cron_decls(&manifest.cron)?;
    if uses_lifecycle_v011
        && !manifest
            .min_host_version
            .as_deref()
            .is_some_and(|min_ver| host_satisfies_min_version(min_ver, "0.1.1"))
    {
        return Err(
            "Advanced lifecycle permissions (content_trash_read, content_restore, content_purge) require min_host_version >= 0.1.1.",
        );
    }
    if !validate_semver(&manifest.version) {
        return Err("Phiên bản plugin không đúng định dạng SemVer 2.0.0.");
    }
    validate_plugin_id(&manifest.id)?;
    if manifest.name.trim().is_empty() || manifest.name.chars().count() > 100 {
        return Err("Tên plugin không hợp lệ.");
    }
    if manifest.description.chars().count() > 500 {
        return Err("Mô tả plugin quá dài.");
    }
    if manifest.entrypoint != "plugin.wasm" && manifest.entrypoint != "plugin.js" {
        return Err("Entrypoint must be 'plugin.wasm' or 'plugin.js'.");
    }
    validate_hooks_and_filters(&manifest.hooks, &manifest.filters, false)?;
    let secret_keys = validate_settings_schema(&manifest.settings_schema)?;
    validate_permissions(&manifest.permissions, &secret_keys)?;
    validate_actions(&manifest.actions, &manifest.permissions)?;
    validate_routes(&manifest.routes, &manifest.permissions)?;
    let mut seen_panel_keys = HashSet::new();
    for fg in &manifest.declarations.field_groups {
        seen_panel_keys.insert(fg.local_key.as_str());
    }
    for ep in &manifest.editor_panels {
        ep.validate()?;
        if !seen_panel_keys.insert(ep.local_key.as_str()) {
            return Err("local_key trong editor_panels bị trùng lặp hoặc trùng với field_groups.");
        }
        let min_view = ep.min_view_role.unwrap_or(crate::content::FieldRole::Editor);
        let min_edit = ep.min_edit_role.unwrap_or(crate::content::FieldRole::Editor);
        match ep.mode {
            crate::content::EditorPanelMode::Action => {
                let Some(act) = manifest.action(&ep.action_id) else {
                    return Err("editor_panels tham chiếu action_id không tồn tại trong actions.");
                };
                let act_role = if act.required_role == "admin" {
                    crate::content::FieldRole::Admin
                } else {
                    crate::content::FieldRole::Editor
                };
                if min_edit < act_role {
                    return Err("editor_panels có min_edit_role thấp hơn required_role của action.");
                }
            }
            crate::content::EditorPanelMode::Metabox => {
                if let Some(rid) = ep.render_route_id.as_deref() {
                    let Some(route) = manifest.routes.iter().find(|r| r.id == rid) else {
                        return Err("metabox tham chiếu render_route_id không tồn tại trong routes.");
                    };
                    if route.mount != RouteMount::Scoped
                        || route.method != RouteMethod::Get
                        || !matches!(route.access, RouteAccess::Admin | RouteAccess::Session)
                        || route.path.contains(':')
                    {
                        return Err(
                            "render_route_id của metabox phải là tuyến GET scoped (access admin/session) không chứa :param.",
                        );
                    }
                    if min_view == crate::content::FieldRole::Editor
                        && route.access == RouteAccess::Admin
                    {
                        return Err("metabox min_view_role editor không được trỏ tới route admin.");
                    }
                }
                if let Some(aid) = ep.save_action_id.as_deref() {
                    let Some(act) = manifest.action(aid) else {
                        return Err(
                            "metabox tham chiếu save_action_id không tồn tại trong actions.",
                        );
                    };
                    let act_role = if act.required_role == "admin" {
                        crate::content::FieldRole::Admin
                    } else {
                        crate::content::FieldRole::Editor
                    };
                    if min_edit < act_role {
                        return Err(
                            "metabox có min_edit_role thấp hơn required_role của save_action_id.",
                        );
                    }
                }
            }
        }
    }
    manifest.declarations.validate()?;
    Ok(())
}
