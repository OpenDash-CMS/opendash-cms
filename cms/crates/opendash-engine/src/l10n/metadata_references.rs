//! Immutable baseline references. Matching never removes authored schema leaves.
use super::metadata_sources::PackageSources;

/// Complete built-in taxonomy signatures from migration 0039 and the Core post eligibility bootstrap (unchanged through 0072).
/// A label/settings/attachment/version edit fails closed, including an identical user-owned name.
pub fn core_taxonomy_label(raw: &Value) -> Option<String> {
    use opendash_core::content::TaxonomyDefinition;
    if raw.pointer("/owner/kind")?.as_str()? != "core"
        || !matches!(raw.get("key")?.as_str()?, "category" | "tag")
    {
        return None;
    }
    let typed: TaxonomyDefinition = serde_json::from_value(raw.clone()).ok()?;
    let (key, label, hierarchical) = match typed.key.as_str() {
        "category" => ("category", "Category", true),
        "tag" => ("tag", "Tag", false),
        _ => return None,
    };
    let reference: TaxonomyDefinition = serde_json::from_value(json!({
        "key":key, "label":label, "hierarchical":hierarchical, "public":true,
        "settings":{}, "content_types":["post"], "version":1,
        "owner":{"kind":"core"}, "provider_status":"active", "declaration_state":"declared"
    }))
    .ok()?;
    (typed == reference).then(|| label.to_owned())
}
use opendash_core::{block_schema::BlockSchema, content::ContentTypeDefinition};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};

pub fn core_descriptor_label(raw: &Value) -> Option<(&'static str, String)> {
    if raw.pointer("/owner/kind")?.as_str()? != "core" {
        return None;
    }
    let (pointer, descriptor) = if let Some(descriptor) = raw.get("descriptor") {
        ("/descriptor/label", descriptor.clone())
    } else {
        (
            "/label",
            json!({"key": raw.get("type_key")?, "label": raw.get("label")?,
            "singular_label": raw.get("singular_label"), "description": raw.get("description"), "settings": raw.get("settings")?}),
        )
    };
    let typed: ContentTypeDefinition = serde_json::from_value(descriptor).ok()?;
    let current = serde_json::to_value(&typed).ok()?;
    let key = typed.key.as_str();
    let (english, legacy_core_label) = match key {
        "post" => ("Posts", "Bài viết"),
        "page" => ("Pages", "Trang"),
        "pattern" => ("Patterns", "Mẫu"),
        _ => return None,
    };
    if let Some(default) = crate::storage::content::builtin_definition(key) {
        let mut normalized_current = current.clone();
        if normalized_current.get("label").and_then(Value::as_str) == Some(legacy_core_label) {
            normalized_current["label"] = Value::String(default.label.clone());
        }
        if serde_json::to_value(default).ok()? == normalized_current {
            return Some((pointer, english.to_owned()));
        }
    }
    static REFERENCES: OnceLock<Vec<Value>> = OnceLock::new();
    let references = REFERENCES.get_or_init(|| {
        let data: Value =
            serde_json::from_str(include_str!("references/core-descriptors-baseline.json"))
                .expect("valid baseline reference");
        data["references"]
            .as_array()
            .expect("reference list")
            .iter()
            .filter_map(|item| {
                let descriptor: ContentTypeDefinition =
                    serde_json::from_value(item["descriptor"].clone()).ok()?;
                serde_json::to_value(descriptor).ok()
            })
            .collect()
    });
    references
        .iter()
        .any(|reference| reference == &current)
        .then(|| (pointer, english.to_owned()))
}

/// Err means a known legacy resource was customized: preserve its literal labels.
pub fn legacy_starter_labels(
    raw: &Value,
    packages: &PackageSources,
) -> Result<BTreeMap<String, String>, ()> {
    if raw.get("owner_kind").and_then(Value::as_str) != Some("theme")
        || raw.get("owner_id").and_then(Value::as_str) != Some("opendash-starter")
    {
        return Ok(BTreeMap::new());
    }
    let Some(package) = packages.get(&("theme".to_owned(), "opendash-starter".to_owned())) else {
        return Err(());
    };
    if package.version != "1.2.0" {
        return Ok(BTreeMap::new());
    }
    let schema = raw.get("schema").ok_or(())?;
    let id = schema.get("id").and_then(Value::as_str).ok_or(())?;
    static REFERENCES: OnceLock<Vec<(Value, BTreeMap<String, String>)>> = OnceLock::new();
    let references = REFERENCES.get_or_init(|| {
        let source: Value =
            serde_json::from_str(include_str!("references/starter-1.2.0-blocks.json"))
                .expect("valid legacy blocks");
        let index: Value = serde_json::from_str(include_str!("references/reference-index.json"))
            .expect("valid label index");
        source["schemas"]
            .as_array()
            .expect("schema list")
            .iter()
            .filter_map(|raw| {
                let typed: BlockSchema = serde_json::from_value(raw.clone()).ok()?;
                let canonical = serde_json::to_value(typed).ok()?;
                let metadata = index["references"]
                    .as_array()?
                    .iter()
                    .find(|r| r["id"] == canonical["id"])?;
                let labels: BTreeMap<String, String> =
                    serde_json::from_value(metadata["english_metadata"].clone()).ok()?;
                Some((canonical, labels))
            })
            .collect()
    });
    let Some((reference, labels)) = references
        .iter()
        .find(|(reference, _)| reference["id"] == id)
    else {
        return Ok(BTreeMap::new());
    };
    if reference != schema {
        return Err(());
    }
    Ok(labels
        .iter()
        .map(|(pointer, msgid)| (format!("/schema{pointer}"), msgid.clone()))
        .collect())
}
