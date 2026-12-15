//! Strict V2 taxonomy sidecar contract (`terms.json`) and Admin payload checks.
use super::*;
use crate::content::{
    FieldGroupDomain, FieldGroupPresentation, FieldRole, LocationOp, LocationParam, LocationRule,
    NormalizedFieldGroup, UserFieldGroupInput,
};
use crate::field_schema::{
    FieldSpec, FieldType, MediaFieldKind, PublicExposure, valid_safe_url,
};
use crate::id::valid_snake_key;
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const DEMO_TERMS_VERSION: u8 = 1;
pub const MAX_TERM_SELECTORS: usize = 32;
pub const MAX_TERM_SIDECAR_TERMS: usize = 512;
pub const MAX_TERM_SIDECAR_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ADMIN_TERM_PATCH_BYTES: usize = 15 * 1024;
pub const MAX_ADMIN_GROUP_PUT_BYTES: usize = 511 * 1024;

type TermResult<T> = std::result::Result<T, Vec<BlueprintFieldError>>;

fn invalid(path: impl Into<String>, message: impl Into<String>) -> Vec<BlueprintFieldError> {
    vec![BlueprintFieldError {
        path: path.into(),
        message: message.into(),
    }]
}

pub fn normalize_term_description(raw: &str) -> std::result::Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > 500 || trimmed.chars().any(|c| c.is_control() && c != '\n') {
        return Err(
            "The term description must be at most 500 characters and contain no control characters.",
        );
    }
    Ok(trimmed.to_owned())
}

struct UniqueJson;

impl<'de> Visitor<'de> for UniqueJson {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("valid JSON without duplicate keys")
    }
    fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<Value, E> {
        serde_json::Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }
    fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }
    fn visit_string<E>(self, v: String) -> std::result::Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(UniqueJson)? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Value, A::Error> {
        let mut obj = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if obj.contains_key(&key) {
                return Err(serde::de::Error::custom("Duplicate JSON key"));
            }
            let val = map.next_value_seed(UniqueJson)?;
            obj.insert(key, val);
        }
        Ok(Value::Object(obj))
    }
}

impl<'de> DeserializeSeed<'de> for UniqueJson {
    type Value = Value;
    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Value, D::Error> {
        deserializer.deserialize_any(UniqueJson)
    }
}

pub fn parse_json_no_duplicate_keys(bytes: &[u8], path: &str) -> TermResult<Value> {
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let val = UniqueJson
        .deserialize(&mut de)
        .map_err(|_| invalid(path, "Invalid JSON or duplicate object key"))?;
    de.end()
        .map_err(|_| invalid(path, "Trailing JSON tokens"))?;
    Ok(val)
}

fn reject_nulls(val: &Value, path: &str) -> TermResult<()> {
    match val {
        Value::Null => Err(invalid(path, "Explicit null is not allowed")),
        Value::Array(arr) => {
            for (i, item) in arr.iter().enumerate() {
                reject_nulls(item, &format!("{path}[{i}]"))?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for (k, v) in map {
                reject_nulls(v, &format!("{path}.{k}"))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TermGroupSelector {
    pub taxonomy: String,
    pub local_key: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TermSelection {
    pub descriptions: Vec<String>,
    pub groups: Vec<TermGroupSelector>,
}

impl TermSelection {
    pub fn parse(descriptions: &[String], groups: &[String]) -> TermResult<Self> {
        if descriptions.len() > MAX_TERM_SELECTORS || groups.len() > MAX_TERM_SELECTORS {
            return Err(invalid("terms", "Too many term selectors"));
        }
        let mut seen_desc = BTreeSet::new();
        let mut desc_out = Vec::with_capacity(descriptions.len());
        for (i, tax) in descriptions.iter().enumerate() {
            if !valid_snake_key(tax) || !seen_desc.insert(tax.clone()) {
                return Err(invalid(
                    format!("term_descriptions[{i}]"),
                    "Invalid or duplicate taxonomy selector",
                ));
            }
            desc_out.push(tax.clone());
        }
        desc_out.sort();

        let mut seen_keys = BTreeSet::new();
        let mut groups_out = Vec::with_capacity(groups.len());
        for (i, raw) in groups.iter().enumerate() {
            let Some((tax, key)) = raw.split_once(':') else {
                return Err(invalid(
                    format!("term_groups[{i}]"),
                    "Expected TAXONOMY:LOCAL_KEY",
                ));
            };
            if !valid_snake_key(tax) || !valid_snake_key(key) || !seen_keys.insert(key.to_owned()) {
                return Err(invalid(
                    format!("term_groups[{i}]"),
                    "Invalid or duplicate term group selector",
                ));
            }
            groups_out.push(TermGroupSelector {
                taxonomy: tax.to_owned(),
                local_key: key.to_owned(),
            });
        }
        groups_out.sort();
        Ok(Self {
            descriptions: desc_out,
            groups: groups_out,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.descriptions.is_empty() && self.groups.is_empty()
    }

    pub fn has_description(&self, taxonomy: &str) -> bool {
        self.descriptions.binary_search(&taxonomy.to_owned()).is_ok()
    }

    pub fn has_groups(&self, taxonomy: &str) -> bool {
        self.groups.iter().any(|g| g.taxonomy == taxonomy)
    }

    pub fn all_taxonomies(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self.descriptions.iter().cloned().collect();
        out.extend(self.groups.iter().map(|g| g.taxonomy.clone()));
        out
    }

    pub fn group_selectors(&self) -> Vec<String> {
        self.groups
            .iter()
            .map(|g| format!("{}:{}", g.taxonomy, g.local_key))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoTermGroup {
    pub taxonomy: String,
    pub local_key: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<FieldGroupPresentation>,
    pub fields: Vec<FieldSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoTermRow {
    pub taxonomy: String,
    pub locale: String,
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoTermsSidecar {
    pub version: u8,
    #[serde(default)]
    pub descriptions: Vec<String>,
    #[serde(default)]
    pub groups: Vec<DemoTermGroup>,
    #[serde(default)]
    pub terms: Vec<DemoTermRow>,
}

impl DemoTermsSidecar {
    pub fn selection(&self) -> TermResult<TermSelection> {
        let groups: Vec<String> = self
            .groups
            .iter()
            .map(|g| format!("{}:{}", g.taxonomy, g.local_key))
            .collect();
        TermSelection::parse(&self.descriptions, &groups)
    }
}

pub fn user_group_input(group: &DemoTermGroup) -> UserFieldGroupInput {
    UserFieldGroupInput {
        group_id: Some(format!("user:{}", group.local_key)),
        local_key: Some(group.local_key.clone()),
        title: group.title.clone(),
        description: group.description.clone(),
        location: Some(vec![vec![LocationRule {
            param: LocationParam::TaxonomyTerm,
            op: LocationOp::Eq,
            value: group.taxonomy.clone(),
        }]]),
        target_types: None,
        presentation: Some(group.presentation.unwrap_or_default()),
        default_region: None,
        default_order: None,
        collapsible: None,
        active: true,
        fields: group.fields.clone(),
    }
}

fn check_portable_spec(spec: &FieldSpec, path: &str) -> TermResult<()> {
    let allowed = matches!(
        spec.field_type,
        FieldType::Text
            | FieldType::Textarea
            | FieldType::Number
            | FieldType::Range
            | FieldType::Boolean
            | FieldType::Url
            | FieldType::Link
            | FieldType::Select
            | FieldType::Checkbox
            | FieldType::RadioButtons
            | FieldType::Group
            | FieldType::Repeater
            | FieldType::Media
            | FieldType::Gallery
    );
    if !allowed
        || spec.is_withdrawn()
        || spec.conditions.is_some()
        || spec.options_source.is_some()
        || spec.translatable
        || spec.responsive
        || spec.css_var.is_some()
        || spec.sync_entry_terms
        || spec.taxonomy.is_some()
        || spec.taxonomy_from_field.is_some()
        || !spec.target_types.is_empty()
    {
        return Err(invalid(path, "Unsupported term field specification"));
    }
    if spec.effective_acl()
        != (
            FieldRole::Editor,
            FieldRole::Editor,
            PublicExposure::Public,
        )
    {
        return Err(invalid(path, "Restricted term field ACL is not portable"));
    }
    if matches!(spec.field_type, FieldType::Media | FieldType::Gallery)
        && spec.effective_media_kind() != MediaFieldKind::Image
    {
        return Err(invalid(path, "Only image media is portable in demo terms"));
    }
    if let Some(def) = &spec.default {
        let primitive_ok = matches!(
            spec.field_type,
            FieldType::Text
                | FieldType::Textarea
                | FieldType::Number
                | FieldType::Range
                | FieldType::Boolean
                | FieldType::Url
                | FieldType::RadioButtons
        ) || (spec.field_type == FieldType::Select && !spec.multiple);
        if !primitive_ok || def.is_null() || def.is_array() || def.is_object() {
            return Err(invalid(
                format!("{path}.default"),
                "Only validated primitive defaults are allowed",
            ));
        }
        if spec.field_type == FieldType::Url
            && let Some(s) = def.as_str()
            && !s.is_empty()
            && !valid_safe_url(s)
        {
            return Err(invalid(format!("{path}.default"), "Invalid default URL"));
        }
    }
    for (i, child) in spec.fields.iter().enumerate() {
        check_portable_spec(child, &format!("{path}.fields[{i}]"))?;
    }
    Ok(())
}

pub fn validate_portable_term_group(
    group: &DemoTermGroup,
    path: &str,
) -> TermResult<(UserFieldGroupInput, NormalizedFieldGroup)> {
    if !valid_snake_key(&group.taxonomy) || !valid_snake_key(&group.local_key) {
        return Err(invalid(path, "Invalid taxonomy or local_key"));
    }
    let input = user_group_input(group);
    let expected_gid = format!("user:{}", group.local_key);
    let (_, norm) = input
        .validate_and_normalize(Some(&expected_gid))
        .map_err(|msg| invalid(path, msg))?;
    if norm.domain != FieldGroupDomain::Term {
        return Err(invalid(path, "Group must belong to term domain"));
    }
    for (i, spec) in norm.fields.iter().enumerate() {
        check_portable_spec(spec, &format!("{path}.fields[{i}]"))?;
    }
    let mut canonical = input;
    canonical.fields = norm.fields.clone();
    canonical.location = Some(norm.location.clone());
    canonical.presentation = Some(norm.presentation);
    let put_bytes = serde_json::to_vec(&canonical).map_err(|_| invalid(path, "Invalid group"))?;
    if put_bytes.len() > MAX_ADMIN_GROUP_PUT_BYTES {
        return Err(invalid(
            path,
            "Normalized group exceeds 511 KiB Admin PUT limit",
        ));
    }
    Ok((canonical, norm))
}

pub fn check_admin_term_patch_size(
    description: Option<&str>,
    resolved_values: Option<&BTreeMap<String, Value>>,
    schema_token: &str,
    row_path: &str,
) -> TermResult<()> {
    let mut body = serde_json::Map::new();
    if let Some(desc) = description {
        body.insert("description".into(), Value::String(desc.to_owned()));
    }
    if let Some(vals) = resolved_values.filter(|m| !m.is_empty()) {
        body.insert("values".into(), json!(vals));
        body.insert("schema_token".into(), Value::String(schema_token.to_owned()));
    }
    let bytes = serde_json::to_vec(&Value::Object(body))
        .map_err(|_| invalid(row_path, "Invalid term PATCH payload"))?;
    if bytes.len() > MAX_ADMIN_TERM_PATCH_BYTES {
        let err_path = resolved_values
            .and_then(|vals| {
                vals.iter()
                    .max_by_key(|(_, v)| serde_json::to_vec(v).map(|b| b.len()).unwrap_or(0))
                    .map(|(k, _)| format!("{row_path}.values.{k}"))
            })
            .unwrap_or_else(|| row_path.to_owned());
        return Err(invalid(
            err_path,
            "Term PATCH payload exceeds 15 KiB Admin edit limit",
        ));
    }
    Ok(())
}

pub fn parse_sidecar_bytes(bytes: &[u8]) -> TermResult<DemoTermsSidecar> {
    if bytes.len() > MAX_TERM_SIDECAR_BYTES {
        return Err(invalid("terms.json", "terms.json exceeds 2 MiB limit"));
    }
    let raw = parse_json_no_duplicate_keys(bytes, "terms.json")?;
    let Some(obj) = raw.as_object() else {
        return Err(invalid("terms.json", "terms.json must be a JSON object"));
    };
    for key in ["version", "descriptions", "groups", "terms"] {
        if obj.get(key).is_some_and(Value::is_null) {
            return Err(invalid(format!("terms.json.{key}"), "Null not allowed"));
        }
    }
    if let Some(groups) = obj.get("groups").and_then(Value::as_array) {
        for (i, g) in groups.iter().enumerate() {
            reject_nulls(g, &format!("terms.json.groups[{i}]"))?;
        }
    }
    if let Some(terms) = obj.get("terms").and_then(Value::as_array) {
        for (i, t) in terms.iter().enumerate() {
            reject_nulls(t, &format!("terms.json.terms[{i}]"))?;
        }
    }
    let sidecar: DemoTermsSidecar = serde_json::from_value(raw)
        .map_err(|_| invalid("terms.json", "Invalid or unknown property in terms.json"))?;
    if sidecar.version != DEMO_TERMS_VERSION {
        return Err(invalid("terms.json.version", "Unsupported version"));
    }
    if sidecar.terms.len() > MAX_TERM_SIDECAR_TERMS {
        return Err(invalid("terms.json.terms", "Too many sidecar terms"));
    }
    let sel = sidecar.selection()?;
    if sel.is_empty() {
        return Err(invalid(
            "terms.json",
            "Sidecar must select at least one description or field group",
        ));
    }
    let mut seen_rows = BTreeSet::new();
    for (i, row) in sidecar.terms.iter().enumerate() {
        if !seen_rows.insert((&row.taxonomy, &row.locale, &row.slug)) {
            return Err(invalid(
                format!("terms.json.terms[{i}]"),
                "Duplicate term tuple in terms.json",
            ));
        }
    }
    Ok(sidecar)
}

pub fn validate_sidecar_coverage(
    sidecar: &DemoTermsSidecar,
    bp: &SiteBlueprintV1,
    default_locale: &str,
) -> TermResult<TermSelection> {
    let sel = sidecar.selection()?;
    let selected_taxes = sel.all_taxonomies();
    let mut expected = BTreeSet::new();
    let mut explicit_all = BTreeSet::new();
    let mut explicit_taxes = BTreeSet::new();
    for (i, t) in bp.terms.iter().enumerate() {
        let loc = t.locale.as_deref().unwrap_or(default_locale);
        if loc != default_locale {
            return Err(invalid(format!("terms[{i}].locale"), "Wrong locale"));
        }
        if !explicit_all.insert((t.taxonomy.clone(), loc.to_owned(), t.slug.clone())) {
            return Err(invalid(format!("terms[{i}]"), "Duplicate explicit term"));
        }
        if selected_taxes.contains(&t.taxonomy) {
            explicit_taxes.insert(t.taxonomy.clone());
            expected.insert((t.taxonomy.clone(), loc.to_owned(), t.slug.clone()));
        }
    }
    for tax in &selected_taxes {
        if !explicit_taxes.contains(tax) {
            return Err(invalid(
                "terms.json",
                "Selected taxonomy has no explicit Blueprint terms in default locale",
            ));
        }
    }
    let mut actual = BTreeSet::new();
    let mut group_keys_by_tax: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for g in &sidecar.groups {
        let entry = group_keys_by_tax.entry(g.taxonomy.as_str()).or_default();
        for f in &g.fields {
            if !f.is_ui_only() && !entry.insert(f.key.as_str()) {
                return Err(invalid("terms.json.groups", "Duplicate field key"));
            }
        }
    }
    for (i, row) in sidecar.terms.iter().enumerate() {
        let path = format!("terms.json.terms[{i}]");
        if row.locale != default_locale {
            return Err(invalid(format!("{path}.locale"), "Wrong locale"));
        }
        if !selected_taxes.contains(&row.taxonomy) {
            return Err(invalid(&path, "Unselected taxonomy in terms.json"));
        }
        if row.description.is_some() != sel.has_description(&row.taxonomy) {
            return Err(invalid(
                format!("{path}.description"),
                "Description presence mismatch with selection",
            ));
        }
        if row.values.is_some() != sel.has_groups(&row.taxonomy) {
            return Err(invalid(
                format!("{path}.values"),
                "Values presence mismatch with selection",
            ));
        }
        if let Some(desc) = row.description.as_deref()
            && let Err(msg) = normalize_term_description(desc)
        {
            return Err(invalid(format!("{path}.description"), msg));
        }
        if let Some(vals) = &row.values {
            let allowed = group_keys_by_tax
                .get(row.taxonomy.as_str())
                .ok_or_else(|| invalid(&path, "Missing group for values"))?;
            for k in vals.keys() {
                if !allowed.contains(k.as_str()) {
                    return Err(invalid(
                        format!("{path}.values.{k}"),
                        "Unknown or unselected key in term values",
                    ));
                }
            }
        }
        actual.insert((row.taxonomy.clone(), row.locale.clone(), row.slug.clone()));
    }
    if actual != expected {
        return Err(invalid(
            "terms.json.terms",
            "Sidecar terms must exactly cover selected explicit Blueprint terms",
        ));
    }
    Ok(sel)
}
