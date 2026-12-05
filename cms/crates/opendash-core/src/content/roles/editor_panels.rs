use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelDefinition {
    pub panel_id: String,
    pub owner: ResourceOwner,
    pub title: String,
    pub kind: PanelKind,
    pub applies_to: Vec<String>,
    pub default_region: EditorRegion,
    pub allowed_regions: Vec<EditorRegion>,
    pub default_order: i32,
    pub min_view_role: FieldRole,
    pub min_edit_role: FieldRole,
    pub collapsible: bool,
    #[serde(default)]
    pub presentation: FieldGroupPresentation,
    pub required_core: bool,
    pub effective_status: EffectiveFieldStatus,
}

/// Wire DTO for `editor_panels` (`Action` and `Metabox` panels) in `plugin.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestActionPanelInput {
    pub local_key: String,
    pub title: String,
    #[serde(default)]
    pub mode: EditorPanelMode,
    #[serde(default)]
    pub action_id: String,
    #[serde(default)]
    pub button_label: String,
    #[serde(default)]
    pub confirm_message: Option<String>,
    #[serde(default)]
    pub public_effect: bool,
    #[serde(default)]
    pub render_route_id: Option<String>,
    #[serde(default)]
    pub save_action_id: Option<String>,
    #[serde(default)]
    pub fields: Vec<MetaboxFieldDecl>,
    #[serde(default)]
    pub height: Option<u32>,
    pub applies_to: Vec<String>,
    #[serde(default = "EditorRegion::default_sidebar")]
    pub default_region: EditorRegion,
    #[serde(default = "default_action_allowed_regions")]
    pub allowed_regions: Vec<EditorRegion>,
    #[serde(default = "default_panel_order_80")]
    pub default_order: i32,
    #[serde(default)]
    pub min_view_role: Option<FieldRole>,
    #[serde(default)]
    pub min_edit_role: Option<FieldRole>,
    #[serde(default = "default_true")]
    pub collapsible: bool,
}

impl ManifestActionPanelInput {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.local_key.starts_with("core:") || self.local_key.starts_with("layout:") {
            return Err(
                "reserved_panel_namespace: Không được khai báo tiền tố 'core:' hoặc 'layout:' trong editor_panels.",
            );
        }
        if !valid_snake_key(&self.local_key) {
            return Err("local_key của editor_panel phải là snake_case hợp lệ (1..=64 ký tự).");
        }
        if !valid_label(&self.title) {
            return Err("Tiêu đề của editor_panel không hợp lệ.");
        }
        match self.mode {
            EditorPanelMode::Action => {
                if self.action_id.trim().is_empty() || !valid_label(&self.button_label) {
                    return Err("Tiêu đề hoặc nhãn nút của editor_panel không hợp lệ.");
                }
                if let Some(msg) = &self.confirm_message
                    && (msg.chars().count() > 300 || msg.chars().any(char::is_control))
                {
                    return Err("confirm_message của editor_panel không hợp lệ.");
                }
            }
            EditorPanelMode::Metabox => {
                let has_route = self
                    .render_route_id
                    .as_deref()
                    .is_some_and(|r| !r.trim().is_empty());
                if !has_route && self.fields.is_empty() {
                    return Err("editor_panel mode metabox phải có render_route_id hoặc fields.");
                }
                if self.fields.len() > 32 {
                    return Err("Metabox không được khai báo quá 32 trường.");
                }
                if let Some(h) = self.height
                    && !(120..=2000).contains(&h)
                {
                    return Err("Chiều cao metabox phải nằm trong 120..=2000 px.");
                }
                let mut seen_fields = HashSet::new();
                for f in &self.fields {
                    if f.key.is_empty()
                        || f.key.len() > 64
                        || !valid_snake_key(&f.key)
                        || !seen_fields.insert(f.key.as_str())
                    {
                        return Err("Key trường trong metabox không hợp lệ hoặc bị trùng.");
                    }
                    if !valid_label(&f.label) {
                        return Err("Nhãn trường trong metabox không hợp lệ.");
                    }
                    if !matches!(
                        f.field_type.as_str(),
                        "text" | "textarea" | "number" | "checkbox" | "select"
                    ) {
                        return Err("Loại trường metabox không được hỗ trợ.");
                    }
                    if let Some(ph) = f.placeholder.as_deref()
                        && (ph.chars().count() > 300 || ph.chars().any(char::is_control))
                    {
                        return Err("Placeholder của trường metabox không hợp lệ.");
                    }
                    if let Some(help) = f.help.as_deref()
                        && (help.chars().count() > 300 || help.chars().any(char::is_control))
                    {
                        return Err("Help text của trường metabox không hợp lệ.");
                    }
                    if f.field_type == "select" {
                        if f.options.is_empty() || f.options.len() > 100 {
                            return Err(
                                "Trường select trong metabox phải có từ 1 đến 100 lựa chọn.",
                            );
                        }
                        let mut seen_opts = HashSet::new();
                        for opt in &f.options {
                            if opt.value.trim().is_empty()
                                || opt.value.len() > 64
                                || !valid_label(&opt.label)
                                || !seen_opts.insert(opt.value.as_str())
                            {
                                return Err(
                                    "Lựa chọn select trong metabox không hợp lệ hoặc bị trùng.",
                                );
                            }
                        }
                    } else if !f.options.is_empty() {
                        return Err("Chỉ trường select mới được khai báo options.");
                    }
                }
            }
        }
        if self.applies_to.is_empty() || self.applies_to.len() > 16 {
            return Err("applies_to của editor_panel phải có từ 1 đến 16 loại nội dung.");
        }
        let mut seen_types = HashSet::new();
        for t in &self.applies_to {
            if !valid_content_type_key(t) || !seen_types.insert(t.as_str()) {
                return Err("applies_to của editor_panel không hợp lệ hoặc bị trùng lặp.");
            }
        }
        if self.allowed_regions.is_empty() {
            return Err("invalid_panel_region: allowed_regions không được rỗng.");
        }
        for r in &self.allowed_regions {
            let ok = match self.mode {
                EditorPanelMode::Action => matches!(
                    r,
                    EditorRegion::MainTop | EditorRegion::MainBottom | EditorRegion::Sidebar
                ),
                EditorPanelMode::Metabox => matches!(
                    r,
                    EditorRegion::MainTop
                        | EditorRegion::MainPrimary
                        | EditorRegion::MainBottom
                        | EditorRegion::Sidebar
                ),
            };
            if !ok {
                return Err("invalid_panel_region: Panel không được phép đặt trong vùng đã chọn.");
            }
        }
        if !self.allowed_regions.contains(&self.default_region) {
            return Err("invalid_panel_region: default_region phải nằm trong allowed_regions.");
        }
        if !(-1000..=1000).contains(&self.default_order) {
            return Err("default_order của editor_panel phải nằm trong [-1000..=1000].");
        }
        let min_view = self.min_view_role.unwrap_or(FieldRole::Editor);
        let min_edit = self.min_edit_role.unwrap_or(FieldRole::Editor);
        if min_edit < min_view {
            return Err("invalid_panel_acl: min_edit_role không được thấp hơn min_view_role.");
        }
        Ok(())
    }
}

fn core_panel(
    panel_id: &str,
    core_key: &str,
    title: &str,
    type_key: &str,
    default_region: EditorRegion,
    allowed_regions: Vec<EditorRegion>,
    default_order: i32,
    collapsible: bool,
    required_core: bool,
) -> PanelDefinition {
    PanelDefinition {
        panel_id: panel_id.to_owned(),
        owner: ResourceOwner::Core,
        title: title.to_owned(),
        kind: PanelKind::CoreBuiltIn {
            core_key: core_key.to_owned(),
        },
        applies_to: vec![type_key.to_owned()],
        default_region,
        allowed_regions,
        default_order,
        min_view_role: FieldRole::Editor,
        min_edit_role: FieldRole::Editor,
        collapsible,
        presentation: FieldGroupPresentation {
            region: default_region,
            order: default_order,
            collapsible,
            ..FieldGroupPresentation::default()
        },
        required_core,
        effective_status: EffectiveFieldStatus::Active,
    }
}

pub fn build_core_and_group_panels(
    effective: &EffectiveContentSchema,
    has_taxonomies: bool,
    plugin_action_panels: &[PanelDefinition],
) -> Vec<PanelDefinition> {
    let type_key = &effective.base.descriptor.key;
    let settings = &effective.base.descriptor.settings;
    let use_body_panel = has_core_body_panel(effective);
    let mut panels = Vec::new();
    let all_regions = default_all_content_regions();

    panels.push(core_panel(
        "core:header_bar",
        "header_bar",
        crate::l10n::mark_msgid("Header bar"),
        type_key,
        EditorRegion::HeaderBar,
        vec![EditorRegion::HeaderBar],
        0,
        false,
        true,
    ));
    panels.push(core_panel(
        "core:title_slug",
        "title_slug",
        crate::l10n::mark_msgid("Title & permalink"),
        type_key,
        EditorRegion::MainPrimary,
        all_regions.clone(),
        10,
        false,
        true,
    ));

    if use_body_panel {
        panels.push(core_panel(
            "core:body_editor",
            "body_editor",
            crate::l10n::mark_msgid("Main content"),
            type_key,
            EditorRegion::MainPrimary,
            all_regions.clone(),
            20,
            false,
            false,
        ));
    }

    if !matches!(type_key.as_str(), "section" | "pattern")
        && settings.supports(ContentSupport::Excerpt)
    {
        panels.push(core_panel(
            "core:excerpt",
            "excerpt",
            crate::l10n::mark_msgid("Excerpt"),
            type_key,
            EditorRegion::MainBottom,
            all_regions.clone(),
            25,
            true,
            false,
        ));
    }

    panels.push(core_panel(
        "core:seo",
        "seo",
        crate::l10n::mark_msgid("SEO settings"),
        type_key,
        EditorRegion::MainBottom,
        all_regions.clone(),
        90,
        true,
        false,
    ));

    panels.push(core_panel(
        "core:publish_box",
        "publish_box",
        crate::l10n::mark_msgid("Publish & status"),
        type_key,
        EditorRegion::Sidebar,
        all_regions.clone(),
        10,
        false,
        true,
    ));

    if !matches!(type_key.as_str(), "section" | "pattern")
        && (type_key == "page"
            || settings.supports(ContentSupport::CustomTemplate)
            || settings.supports(ContentSupport::MenuOrder)
            || settings.hierarchical)
    {
        panels.push(core_panel(
            "core:page_attributes",
            "page_attributes",
            crate::l10n::mark_msgid("Page attributes"),
            type_key,
            EditorRegion::Sidebar,
            all_regions.clone(),
            60,
            true,
            false,
        ));
    }

    if !matches!(type_key.as_str(), "section" | "pattern")
        && effective.effective_fields.contains_key("featured_image")
    {
        panels.push(core_panel(
            "core:featured_image",
            "featured_image",
            crate::l10n::mark_msgid("Featured image"),
            type_key,
            EditorRegion::Sidebar,
            all_regions.clone(),
            30,
            true,
            false,
        ));
    }

    if type_key == "post" || has_taxonomies {
        panels.push(core_panel(
            "core:taxonomies",
            "taxonomies",
            crate::l10n::mark_msgid("Taxonomies"),
            type_key,
            EditorRegion::Sidebar,
            all_regions.clone(),
            40,
            true,
            false,
        ));
    }

    for group in &effective.attached_groups {
        let Ok(fg_id) = ScopedResourceId::parse(&group.group_id) else {
            continue;
        };
        let admin_only = !group_allows_role_for_target(
            &group.location,
            "content_type",
            type_key,
            FieldRole::Editor,
        );
        let min_view_role = if admin_only {
            FieldRole::Admin
        } else {
            group
                .fields
                .iter()
                .filter(|f| !f.is_ui_only())
                .map(|f| f.effective_acl().0)
                .min()
                .unwrap_or(FieldRole::Editor)
        };
        let min_edit_role = if admin_only {
            FieldRole::Admin
        } else {
            group
                .fields
                .iter()
                .filter(|f| !f.is_ui_only())
                .map(|f| f.effective_acl().1)
                .min()
                .unwrap_or(FieldRole::Editor)
        };
        let effective_status = if group.status == FieldGroupStatus::Withdrawn
            || group.association_state == DeclarationState::Withdrawn
        {
            EffectiveFieldStatus::Withdrawn
        } else if group.status == FieldGroupStatus::ProviderInactive {
            EffectiveFieldStatus::ProviderInactive
        } else {
            EffectiveFieldStatus::Active
        };
        panels.push(PanelDefinition {
            panel_id: group.group_id.clone(),
            owner: group.owner.clone(),
            title: group.title.clone(),
            kind: PanelKind::ContentFields {
                field_group_id: fg_id,
            },
            applies_to: vec![type_key.clone()],
            default_region: group.presentation.region,
            allowed_regions: all_regions.clone(),
            default_order: group.presentation.order,
            min_view_role,
            min_edit_role,
            collapsible: group.presentation.collapsible,
            presentation: group.presentation,
            required_core: false,
            effective_status,
        });
    }

    for ap in plugin_action_panels {
        if ap.applies_to.iter().any(|t| t == type_key) {
            panels.push(ap.clone());
        }
    }

    panels
}
