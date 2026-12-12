mod core_content_sets;
mod core_layout_sets;
mod core_query_sets;
mod directive_rules;
mod expand;

#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::field_schema::{ConditionGroups, FieldSpec};

use super::{BlockCategory, BlockPresetSpec, BlockSchema, DefaultChildSpec};

pub use expand::resolve_theme_field_sets;

pub const MAX_THEME_FIELD_SETS: usize = 64;
pub const MAX_FIELD_SET_DEPTH: usize = 4;
pub const MAX_EXPANDED_SPECS_PER_SET: usize = 48;
pub const RESERVED_FIELD_SET_PREFIX: &str = "od_fs_";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockFieldSetDirective {
    pub use_field_set: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub flatten: bool,
    #[serde(default)]
    pub open_by_default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omit: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub defaults: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<ConditionGroups>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_conditions: BTreeMap<String, ConditionGroups>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_css_vars: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RawBlockFieldEntry {
    Field {
        spec: Box<FieldSpec>,
        children: Vec<RawBlockFieldEntry>,
    },
    Directive(BlockFieldSetDirective),
}

impl<'de> Deserialize<'de> for RawBlockFieldEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut obj: serde_json::Map<String, Value> = serde_json::Map::deserialize(deserializer)?;
        if obj.contains_key("use_field_set") {
            let dir: BlockFieldSetDirective =
                serde_json::from_value(Value::Object(obj)).map_err(serde::de::Error::custom)?;
            return Ok(Self::Directive(dir));
        }
        let children = match obj.remove("fields") {
            Some(raw_children) => serde_json::from_value::<Vec<RawBlockFieldEntry>>(raw_children)
                .map_err(serde::de::Error::custom)?,
            None => Vec::new(),
        };
        let spec: FieldSpec =
            serde_json::from_value(Value::Object(obj)).map_err(serde::de::Error::custom)?;
        Ok(Self::Field {
            spec: Box::new(spec),
            children,
        })
    }
}

impl Serialize for RawBlockFieldEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Directive(d) => d.serialize(serializer),
            Self::Field { spec, children } => {
                let mut val = serde_json::to_value(spec).map_err(serde::ser::Error::custom)?;
                if !children.is_empty()
                    && let Some(obj) = val.as_object_mut()
                {
                    let serialized_children =
                        serde_json::to_value(children).map_err(serde::ser::Error::custom)?;
                    obj.insert("fields".to_owned(), serialized_children);
                }
                val.serialize(serializer)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockFieldSetDecl {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub fields: Vec<RawBlockFieldEntry>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBlockSchema {
    pub schema_version: u8,
    pub id: String,
    pub title: String,
    pub category: BlockCategory,
    #[serde(default)]
    pub icon: Option<String>,
    pub render: String,
    #[serde(default)]
    pub supports_children: bool,
    #[serde(default)]
    pub allowed_parents: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provides_context: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires_context: Vec<String>,
    #[serde(default)]
    pub allowed_children: Option<Vec<String>>,
    #[serde(default)]
    pub allowed_contexts: Option<Vec<String>>,
    #[serde(default)]
    pub default_children: Vec<DefaultChildSpec>,
    #[serde(default)]
    pub presets: Vec<BlockPresetSpec>,
    #[serde(default)]
    pub fields: Vec<RawBlockFieldEntry>,
}

#[derive(Debug, Clone)]
pub struct CoreSetDef {
    pub title: &'static str,
    pub fields: Vec<FieldSpec>,
}

#[derive(Debug, Clone)]
pub struct ResolvedFieldSet {
    pub title: String,
    pub fields: Vec<FieldSpec>,
    pub origins: BTreeMap<String, String>,
}

pub type ResolvedFieldSetMap = BTreeMap<String, ResolvedFieldSet>;

#[derive(Debug, Clone, PartialEq)]
pub struct ExpandedBlockSchema {
    pub schema: BlockSchema,
    pub field_set_origins: BTreeMap<String, String>,
}

#[derive(Debug)]
pub enum FieldSetParseError {
    JsonSyntax(serde_json::Error),
    Expansion(&'static str),
}

impl std::fmt::Display for FieldSetParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::JsonSyntax(err) => write!(f, "{err}"),
            Self::Expansion(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for FieldSetParseError {}

pub(super) fn insert_core_set(
    out: &mut BTreeMap<String, CoreSetDef>,
    id: &str,
    title: &'static str,
    fields: Vec<FieldSpec>,
) {
    out.insert(id.to_owned(), CoreSetDef { title, fields });
}

pub fn core_field_set_registry() -> &'static BTreeMap<String, CoreSetDef> {
    static REGISTRY: OnceLock<BTreeMap<String, CoreSetDef>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut out = BTreeMap::new();
        core_query_sets::register_query_sets(&mut out);
        core_layout_sets::register_layout_sets(&mut out);
        core_content_sets::register_content_sets(&mut out);
        out
    })
}

fn collect_msgids_from_spec(spec: &FieldSpec, out: &mut BTreeSet<String>) {
    for raw in [
        Some(spec.label.as_str()),
        spec.instructions.as_deref(),
        spec.placeholder.as_deref(),
        spec.on_label.as_deref(),
        spec.off_label.as_deref(),
        spec.button_label.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if !raw.is_empty() {
            out.insert(raw.to_owned());
        }
    }
    for option in &spec.options {
        if !option.label.is_empty() {
            out.insert(option.label.clone());
        }
    }
    for child in &spec.fields {
        collect_msgids_from_spec(child, out);
    }
}

pub fn is_core_field_set_msgid(msgid: &str) -> bool {
    static MSGIDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    let set = MSGIDS.get_or_init(|| {
        let mut out = BTreeSet::new();
        for def in core_field_set_registry().values() {
            out.insert(def.title.to_owned());
            for field in &def.fields {
                collect_msgids_from_spec(field, &mut out);
            }
        }
        out
    });
    set.contains(msgid)
}

fn contains_directive(entries: &[RawBlockFieldEntry]) -> bool {
    entries.iter().any(|entry| match entry {
        RawBlockFieldEntry::Directive(_) => true,
        RawBlockFieldEntry::Field { children, .. } => contains_directive(children),
    })
}

pub(crate) fn expand_raw_block_schema(
    raw: RawBlockSchema,
    expected_owner_prefix: Option<&str>,
    extra_sets: Option<&ResolvedFieldSetMap>,
    forbid_all_od_fs: bool,
) -> Result<ExpandedBlockSchema, &'static str> {
    let empty_sets = ResolvedFieldSetMap::new();
    let theme_sets = extra_sets.unwrap_or(&empty_sets);
    let derived_owner = expected_owner_prefix.or_else(|| raw.id.split_once('/').map(|(o, _)| o));
    let allow_preexpanded = !forbid_all_od_fs && !contains_directive(&raw.fields);

    let mut seq = 0usize;
    let mut fields = Vec::new();
    let mut field_set_origins = BTreeMap::new();
    expand::expand_entries_in_scope(
        &raw.fields,
        derived_owner,
        theme_sets,
        0,
        false,
        &mut seq,
        "",
        allow_preexpanded,
        &mut fields,
        &mut field_set_origins,
    )?;

    Ok(ExpandedBlockSchema {
        schema: BlockSchema {
            schema_version: raw.schema_version,
            id: raw.id,
            title: raw.title,
            category: raw.category,
            icon: raw.icon,
            render: raw.render,
            supports_children: raw.supports_children,
            allowed_parents: raw.allowed_parents,
            provides_context: raw.provides_context,
            requires_context: raw.requires_context,
            allowed_children: raw.allowed_children,
            allowed_contexts: raw.allowed_contexts,
            default_children: raw.default_children,
            presets: raw.presets,
            fields,
        },
        field_set_origins,
    })
}

/// Authoring parser for `block.json`: enforces `RawBlockSchema`, forbids `od_fs_*` author keys,
/// preserves `serde_json` syntax coordinates on error, and returns expanded schema + provenance.
pub fn parse_block_schema_with_field_sets(
    raw_json: &str,
    expected_owner_prefix: &str,
    extra_sets: Option<&ResolvedFieldSetMap>,
) -> Result<ExpandedBlockSchema, FieldSetParseError> {
    let raw: RawBlockSchema =
        serde_json::from_str(raw_json).map_err(FieldSetParseError::JsonSyntax)?;
    expand_raw_block_schema(raw, Some(expected_owner_prefix), extra_sets, true)
        .map_err(FieldSetParseError::Expansion)
}
