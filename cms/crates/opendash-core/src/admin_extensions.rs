//! Typed, bounded, declarative Admin extensions. No arbitrary scripts, CSS or HTML.
//! The installed package identity, never the manifest, determines ownership.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const MAX_COLUMNS_PER_OWNER: usize = 16;
pub const MAX_COLUMNS_EFFECTIVE: usize = 32;
pub const MAX_WIDGETS_PER_OWNER: usize = 8;
pub const MAX_WIDGETS_EFFECTIVE: usize = 24;
pub const MAX_ADMIN_PAGES_PER_OWNER: usize = 16;
pub const MAX_ADMIN_PAGES_EFFECTIVE: usize = 48;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AdminExtensions {
    pub schema_version: u8,
    #[serde(default)]
    pub columns: Vec<AdminColumn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dashboard_widgets: Vec<AdminDashboardWidget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admin_pages: Vec<AdminPageDecl>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    Stat,
    List,
    Status,
    Action,
}

fn default_widget_role() -> String {
    "admin".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AdminDashboardWidget {
    pub local_key: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub kind: WidgetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(default)]
    pub order: i32,
    #[serde(default = "default_widget_role")]
    pub required_role: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminPageRenderMode {
    Declarative,
    Iframe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminPageDecl {
    pub local_key: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_menu: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_icon: Option<String>,
    #[serde(default)]
    pub order: i32,
    #[serde(default = "default_widget_role")]
    pub required_role: String,
    pub render_mode: AdminPageRenderMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveAdminPage {
    pub plugin_id: String,
    pub local_key: String,
    pub title: String,
    pub menu_label: String,
    pub parent_menu: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_icon: Option<String>,
    pub order: i32,
    pub required_role: String,
    pub render_mode: AdminPageRenderMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ColumnFormat {
    Text,
    Badge,
    Link,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AdminColumn {
    pub local_key: String,
    pub label: String,
    pub type_keys: Vec<String>,
    pub field_key: String,
    pub format: ColumnFormat,
    pub order: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
}

fn valid_local_key(key: &str) -> bool {
    opendash_key(key)
        && !matches!(
            key,
            "core"
                | "layout"
                | "title"
                | "slug"
                | "status"
                | "version"
                | "id"
                | "author"
                | "comments"
                | "trash"
                | "quick_edit"
                | "post"
                | "page"
                | "category"
                | "tag"
        )
        && !key.starts_with("core_")
        && !key.starts_with("layout_")
}

fn opendash_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 64 && crate::id::valid_snake_key(key)
}

fn valid_label(label: &str) -> bool {
    let s = label.trim();
    !s.is_empty() && s.chars().count() <= 80 && !s.chars().any(char::is_control)
}

impl AdminExtensions {
    /// Validate before package publication and before registry mutation.
    /// Theme actions are forbidden; plugin action IDs must already be declared.
    pub fn validate(
        &self,
        owner_kind: &str,
        declared_plugin_actions: &[String],
    ) -> Result<(), &'static str> {
        if self.schema_version != 1 || !matches!(owner_kind, "theme" | "plugin") {
            return Err("admin_extensions chỉ hỗ trợ schema_version 1 và owner theme/plugin.");
        }
        if self.columns.len() > MAX_COLUMNS_PER_OWNER {
            return Err("admin_extensions exceeds the limit of 16 columns/owner.");
        }
        let mut seen = BTreeSet::new();
        for column in &self.columns {
            if !valid_local_key(&column.local_key) || !seen.insert(column.local_key.as_str()) {
                return Err("admin_extensions local_key trùng hoặc chiếm namespace core/layout.");
            }
            if !valid_label(&column.label) || !opendash_key(&column.field_key) {
                return Err("admin_extensions column label/field_key không hợp lệ.");
            }
            if column.type_keys.is_empty() || column.type_keys.len() > 32 {
                return Err("admin_extensions column type_keys phải có từ 1 đến 32 mục.");
            }
            let mut types = BTreeSet::new();
            for key in &column.type_keys {
                if !crate::content::valid_content_type_key(key) || !types.insert(key.as_str()) {
                    return Err("admin_extensions type_key không hợp lệ hoặc trùng.");
                }
            }
            if let Some(action_id) = &column.action_id {
                if owner_kind != "plugin"
                    || !declared_plugin_actions.iter().any(|id| id == action_id)
                {
                    return Err("Chỉ plugin được tham chiếu action_id đã khai báo.");
                }
            }
        }
        if self.dashboard_widgets.len() > MAX_WIDGETS_PER_OWNER {
            return Err("admin_extensions exceeds the limit of 8 dashboard_widgets/owner.");
        }
        let mut seen_widgets = BTreeSet::new();
        for w in &self.dashboard_widgets {
            if !valid_local_key(&w.local_key) || !seen_widgets.insert(w.local_key.as_str()) {
                return Err("Invalid or duplicate dashboard_widgets local_key.");
            }
            if !valid_label(&w.title) {
                return Err("Invalid dashboard_widgets title.");
            }
            if !matches!(w.required_role.as_str(), "admin" | "editor") {
                return Err("dashboard_widgets required_role must be admin or editor.");
            }
            if let Some(aid) = &w.action_id {
                if owner_kind != "plugin" || !declared_plugin_actions.iter().any(|a| a == aid) {
                    return Err(
                        "dashboard_widgets action_id must refer to a declared plugin action.",
                    );
                }
            }
        }
        if !self.admin_pages.is_empty() && owner_kind != "plugin" {
            return Err("Chỉ plugin mới được khai báo admin_extensions.admin_pages.");
        }
        if self.admin_pages.len() > MAX_ADMIN_PAGES_PER_OWNER {
            return Err("admin_extensions vượt giới hạn 16 admin_pages cho mỗi plugin.");
        }
        let mut seen_pages = BTreeSet::new();
        let mut parent_map = std::collections::BTreeMap::new();
        for p in &self.admin_pages {
            if !valid_local_key(&p.local_key) || !seen_pages.insert(p.local_key.as_str()) {
                return Err("admin_pages local_key không hợp lệ hoặc bị trùng lặp.");
            }
            if !valid_label(&p.title) {
                return Err("admin_pages title không hợp lệ.");
            }
            if let Some(lbl) = p.menu_label.as_deref()
                && !valid_label(lbl)
            {
                return Err("admin_pages menu_label không hợp lệ.");
            }
            if let Some(icon) = p.menu_icon.as_deref() {
                let trimmed = icon.trim();
                if trimmed.is_empty() || trimmed.len() > 64 || trimmed.chars().any(char::is_control)
                {
                    return Err("admin_pages menu_icon không hợp lệ.");
                }
            }
            if !(-1000..=1000).contains(&p.order) {
                return Err("admin_pages order phải nằm trong [-1000..=1000].");
            }
            if !matches!(p.required_role.as_str(), "admin" | "editor") {
                return Err("admin_pages required_role chỉ hỗ trợ admin hoặc editor.");
            }
            if p.render_mode == AdminPageRenderMode::Iframe
                && p.route_id.as_deref().is_none_or(|r| r.trim().is_empty())
            {
                return Err("admin_pages chế độ iframe bắt buộc phải khai báo route_id.");
            }
            if let Some(sid) = p.screen_id.as_deref()
                && (sid.trim().is_empty() || sid.len() > 64 || sid.chars().any(char::is_control))
            {
                return Err("admin_pages screen_id không hợp lệ.");
            }
            if let Some(pm) = p.parent_menu.as_deref()
                && !matches!(
                    pm,
                    "top_level" | "content" | "appearance" | "site-tools" | "system" | "settings"
                )
                && !pm.starts_with("plugin:")
            {
                return Err("admin_pages parent_menu không hợp lệ.");
            }
            parent_map.insert(p.local_key.as_str(), p.parent_menu.as_deref());
        }
        for p in &self.admin_pages {
            if let Some(parent_key) = p
                .parent_menu
                .as_deref()
                .and_then(|s| s.strip_prefix("plugin:"))
            {
                if parent_key == p.local_key {
                    return Err("admin_pages parent_menu không thể trỏ tới chính mình.");
                }
                let Some(grandparent) = parent_map.get(parent_key) else {
                    return Err(
                        "admin_pages parent_menu plugin:<parent> phải trỏ tới trang cha cùng plugin.",
                    );
                };
                if grandparent.is_some_and(|gp| gp.starts_with("plugin:")) {
                    return Err("admin_pages chỉ hỗ trợ lồng nhau tối đa 1 cấp.");
                }
            }
        }
        Ok(())
    }

    pub fn validate_plugin_routes(
        &self,
        routes: &[crate::plugin::ExtensionRouteDecl],
    ) -> Result<(), &'static str> {
        use crate::plugin::{RouteAccess, RouteMethod, RouteMount};
        for p in &self.admin_pages {
            let Some(rid) = p.route_id.as_deref() else {
                continue;
            };
            let Some(route) = routes.iter().find(|r| r.id == rid) else {
                return Err("admin_pages tham chiếu route_id không tồn tại trong routes.");
            };
            if route.mount != RouteMount::Scoped
                || route.method != RouteMethod::Get
                || !matches!(route.access, RouteAccess::Admin | RouteAccess::Session)
                || route.path.contains(':')
            {
                return Err(
                    "route_id của admin_pages phải là tuyến GET scoped (access admin/session) không chứa :param.",
                );
            }
            if p.required_role == "editor" && route.access == RouteAccess::Admin {
                return Err(
                    "admin_pages required_role editor không được trỏ tới route chỉ dành cho admin.",
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_core_namespaces_and_theme_action() {
        let mut value = AdminExtensions {
            schema_version: 1,
            columns: vec![AdminColumn {
                local_key: "core_title".into(),
                label: "Test".into(),
                type_keys: vec!["post".into()],
                field_key: "status_text".into(),
                format: ColumnFormat::Text,
                order: 0,
                action_id: None,
            }],
            dashboard_widgets: Vec::new(),
            admin_pages: Vec::new(),
        };
        assert!(value.validate("plugin", &[]).is_err());
        value.columns[0].local_key = "provider_status".into();
        value.columns[0].action_id = Some("run".into());
        assert!(value.validate("theme", &[]).is_err());
        assert!(value.validate("plugin", &["run".into()]).is_ok());
        value.columns.push(value.columns[0].clone());
        assert!(value.validate("plugin", &["run".into()]).is_err());
    }

    #[test]
    fn validates_admin_pages_hierarchy_and_routes() {
        use crate::plugin::{
            ExtensionRouteDecl, RenderCachePolicy, RouteAccess, RouteMethod, RouteMount,
        };
        let mut ext = AdminExtensions {
            schema_version: 1,
            columns: Vec::new(),
            dashboard_widgets: Vec::new(),
            admin_pages: vec![
                AdminPageDecl {
                    local_key: "orders".into(),
                    title: "Orders".into(),
                    menu_label: None,
                    parent_menu: Some("top_level".into()),
                    menu_icon: Some("cart".into()),
                    order: 10,
                    required_role: "editor".into(),
                    render_mode: AdminPageRenderMode::Iframe,
                    route_id: Some("orders_ui".into()),
                    screen_id: None,
                },
                AdminPageDecl {
                    local_key: "order_stats".into(),
                    title: "Stats".into(),
                    menu_label: None,
                    parent_menu: Some("plugin:orders".into()),
                    menu_icon: None,
                    order: 20,
                    required_role: "admin".into(),
                    render_mode: AdminPageRenderMode::Declarative,
                    route_id: None,
                    screen_id: None,
                },
            ],
        };
        assert!(ext.validate("theme", &[]).is_err());
        assert!(ext.validate("plugin", &[]).is_ok());
        let ok_route = ExtensionRouteDecl {
            id: "orders_ui".into(),
            method: RouteMethod::Get,
            path: "/admin/orders".into(),
            access: RouteAccess::Session,
            mount: RouteMount::Scoped,
            capabilities: Vec::new(),
            cache: RenderCachePolicy::ByRoute,
            accepts_multipart: false,
        };
        assert!(ext.validate_plugin_routes(&[ok_route.clone()]).is_ok());
        let mut bad_route = ok_route;
        bad_route.access = RouteAccess::Admin;
        assert!(ext.validate_plugin_routes(&[bad_route]).is_err());
        ext.admin_pages.push(AdminPageDecl {
            local_key: "too_deep".into(),
            title: "Too deep".into(),
            menu_label: None,
            parent_menu: Some("plugin:order_stats".into()),
            menu_icon: None,
            order: 30,
            required_role: "admin".into(),
            render_mode: AdminPageRenderMode::Declarative,
            route_id: None,
            screen_id: None,
        });
        assert!(ext.validate("plugin", &[]).is_err());
    }
}
