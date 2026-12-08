use super::*;

pub(crate) const fn default_panel_order_80() -> i32 {
    80
}

pub(crate) fn default_action_allowed_regions() -> Vec<EditorRegion> {
    vec![
        EditorRegion::MainTop,
        EditorRegion::MainBottom,
        EditorRegion::Sidebar,
    ]
}

pub(crate) fn default_all_content_regions() -> Vec<EditorRegion> {
    vec![
        EditorRegion::MainTop,
        EditorRegion::MainPrimary,
        EditorRegion::MainBottom,
        EditorRegion::Sidebar,
    ]
}

fn default_metabox_field_type() -> String {
    "text".to_owned()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorPanelMode {
    #[default]
    Action,
    Metabox,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetaboxFieldDecl {
    pub key: String,
    pub label: String,
    #[serde(default = "default_metabox_field_type")]
    pub field_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<crate::field_schema::SelectOption>,
}

/// Panel kinds in the Single Edit Panel Registry (`270-R9`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PanelKind {
    CoreBuiltIn {
        core_key: String,
    },
    ContentFields {
        field_group_id: ScopedResourceId,
    },
    Action {
        action_id: String,
        button_label: String,
        confirm_message: Option<String>,
        public_effect: bool,
    },
    PluginMetabox {
        plugin_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        render_route_path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        save_action_id: Option<String>,
        #[serde(default)]
        fields: Vec<MetaboxFieldDecl>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<u32>,
        #[serde(default = "default_true")]
        editable: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutFieldSubgroup {
    pub subgroup_id: String,
    pub title: String,
    pub field_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelPlacementConfig {
    pub panel_id: String,
    pub enabled: bool,
    pub order: i32,
    #[serde(default)]
    pub collapsed_by_default: bool,
    #[serde(default)]
    pub subgroups: Vec<LayoutFieldSubgroup>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorRegionsConfig {
    #[serde(default)]
    pub main_top: Vec<PanelPlacementConfig>,
    #[serde(default)]
    pub main_primary: Vec<PanelPlacementConfig>,
    #[serde(default)]
    pub main_bottom: Vec<PanelPlacementConfig>,
    #[serde(default)]
    pub sidebar: Vec<PanelPlacementConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorLayoutConfigV1 {
    pub schema_version: u32,
    pub type_key: String,
    #[serde(default)]
    pub version: u64,
    pub regions: EditorRegionsConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveFieldProjection {
    pub definition: crate::field_schema::FieldSpec,
    pub owner: ResourceOwner,
    pub source_id: String,
    pub effective_status: EffectiveFieldStatus,
    pub effective_required: bool,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectivePanelProjection {
    pub panel: PanelDefinition,
    pub placement: PanelPlacementConfig,
    pub field_keys: Vec<String>,
    pub subgroups: Vec<LayoutFieldSubgroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_fields: Vec<crate::field_schema::FieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<LocationRuleGroups>,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectiveEditorRegionsProjection {
    pub main_top: Vec<EffectivePanelProjection>,
    pub main_primary: Vec<EffectivePanelProjection>,
    pub main_bottom: Vec<EffectivePanelProjection>,
    pub sidebar: Vec<EffectivePanelProjection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveEditorConfigProjection {
    pub type_key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singular_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub settings: ContentTypeSettings,
    pub owner: ResourceOwner,
    pub provider_status: ProviderStatus,
    pub declaration_state: DeclarationState,
    pub base_version: i64,
    pub layout_token: String,
    pub schema_token: String,
    pub taxonomies: Vec<String>,
    pub regions: EffectiveEditorRegionsProjection,
    pub effective_fields: BTreeMap<String, EffectiveFieldProjection>,
}

pub(crate) fn owner_rank(owner: &ResourceOwner) -> u8 {
    match owner {
        ResourceOwner::Core => 0,
        ResourceOwner::User => 2,
        ResourceOwner::Theme(_) => 3,
        ResourceOwner::Plugin(_) => 4,
    }
}

pub(crate) fn panel_sort_key(
    def: &PanelDefinition,
    placement: &PanelPlacementConfig,
) -> (i32, u8, String) {
    (
        placement.order,
        owner_rank(&def.owner),
        def.panel_id.clone(),
    )
}

pub(crate) fn has_core_body_panel(effective: &EffectiveContentSchema) -> bool {
    let type_key = effective.base.descriptor.key.as_str();
    let settings = &effective.base.descriptor.settings;
    !matches!(type_key, "section" | "pattern")
        && (settings.supports(ContentSupport::Editor) || settings.supports(ContentSupport::Builder))
        && effective
            .effective_fields
            .get("body")
            .is_some_and(|fe| fe.definition.field_type == crate::field_schema::FieldType::Richtext)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutValidationError {
    pub code: &'static str,
    pub message: String,
}

impl LayoutValidationError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: format!("{code}: {}", message.into()),
        }
    }
}

#[cfg(test)]
mod layout_types_tests {
    use super::PanelKind;

    #[test]
    fn plugin_metabox_serializes_empty_fields_and_deserializes_omitted_fields() {
        let metabox = PanelKind::PluginMetabox {
            plugin_id: "opendash-hub".to_owned(),
            render_route_path: Some("/api/p/opendash-hub/metabox".to_owned()),
            save_action_id: None,
            fields: Vec::new(),
            height: Some(260),
            editable: true,
        };
        let encoded = serde_json::to_value(&metabox).expect("serialize PanelKind::PluginMetabox");
        assert_eq!(encoded.get("fields"), Some(&serde_json::json!([])));

        let decoded: PanelKind = serde_json::from_value(serde_json::json!({
            "kind": "plugin_metabox",
            "plugin_id": "opendash-hub",
            "editable": true
        }))
        .expect("deserialize omitted fields");
        assert!(matches!(decoded, PanelKind::PluginMetabox { fields, .. } if fields.is_empty()));
    }
}
