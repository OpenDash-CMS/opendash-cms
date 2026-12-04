//! Immutable baseline references. Matching never removes authored schema leaves.
use std::{collections::BTreeMap, sync::OnceLock};
use serde_json::{Value, json};
use opendash_core::{block_schema::BlockSchema, content::ContentTypeDefinition};
use super::metadata_sources::PackageSources;

pub fn core_descriptor_label(raw: &Value) -> Option<(&'static str, String)> {
    if raw.pointer("/owner/kind")?.as_str()? != "core" { return None; }
    let (pointer, descriptor) = if let Some(descriptor) = raw.get("descriptor") {
        ("/descriptor/label", descriptor.clone())
    } else {
        ("/label", json!({"key": raw.get("type_key")?, "label": raw.get("label")?,
            "singular_label": raw.get("singular_label"), "description": raw.get("description"), "settings": raw.get("settings")?}))
    };
    let typed: ContentTypeDefinition = serde_json::from_value(descriptor).ok()?;
    let current = serde_json::to_value(&typed).ok()?;
    let key = typed.key.as_str();
    let english = match key { "post" => "Posts", "page" => "Pages", "pattern" => "Patterns", _ => return None };
    if let Some(default) = crate::storage::content::builtin_definition(key)
        && serde_json::to_value(default).ok()? == current
    { return Some((pointer, english.to_owned())); }
    static REFERENCES: OnceLock<Vec<Value>> = OnceLock::new();
    let references = REFERENCES.get_or_init(|| {
        let data: Value = serde_json::from_str(include_str!("references/core-descriptors-baseline.json")).expect("valid baseline reference");
        data["references"].as_array().expect("reference list").iter().filter_map(|item| {
            let descriptor: ContentTypeDefinition = serde_json::from_value(item["descriptor"].clone()).ok()?;
            serde_json::to_value(descriptor).ok()
        }).collect()
    });
    references.iter().any(|reference| reference == &current).then(|| (pointer, english.to_owned()))
}

/// Err means a known legacy resource was customized: preserve its literal labels.
pub fn legacy_starter_labels(raw: &Value, packages: &PackageSources) -> Result<BTreeMap<String, String>, ()> {
    if raw.get("owner_kind").and_then(Value::as_str) != Some("theme")
        || raw.get("owner_id").and_then(Value::as_str) != Some("opendash-starter") {
        return Ok(BTreeMap::new());
    }
    let Some(package) = packages.get(&("theme".to_owned(), "opendash-starter".to_owned())) else { return Err(()) };
    if package.version != "1.2.0" { return Ok(BTreeMap::new()); }
    let schema = raw.get("schema").ok_or(())?;
    let id = schema.get("id").and_then(Value::as_str).ok_or(())?;
    static REFERENCES: OnceLock<Vec<(Value, BTreeMap<String, String>)>> = OnceLock::new();
    let references = REFERENCES.get_or_init(|| {
        let source: Value = serde_json::from_str(include_str!("references/starter-1.2.0-blocks.json")).expect("valid legacy blocks");
        let index: Value = serde_json::from_str(include_str!("references/reference-index.json")).expect("valid label index");
        source["schemas"].as_array().expect("schema list").iter().filter_map(|raw| {
            let typed: BlockSchema = serde_json::from_value(raw.clone()).ok()?;
            let canonical = serde_json::to_value(typed).ok()?;
            let metadata = index["references"].as_array()?.iter().find(|r| r["id"] == canonical["id"])?;
            let labels: BTreeMap<String, String> = serde_json::from_value(metadata["english_metadata"].clone()).ok()?;
            Some((canonical, labels))
        }).collect()
    });
    let Some((reference, labels)) = references.iter().find(|(reference, _)| reference["id"] == id) else { return Ok(BTreeMap::new()) };
    if reference != schema { return Err(()); }
    Ok(labels.iter().map(|(pointer, msgid)| (format!("/schema{pointer}"), msgid.clone())).collect())
}
