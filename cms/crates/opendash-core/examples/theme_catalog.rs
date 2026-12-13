//! Offline metadata exporter for the portable theme kit. No site access.
use opendash_core::{block_schema::BlockSchema, field_discovery};
use serde_json::{Value, json};
use std::{collections::BTreeMap, env, error::Error, fs, path::Path};

// Use the same manifest list as the shipping binary without a runtime dependency.
#[path = "../../opendash-embedded-assets/src/builtin_blocks.rs"]
mod registry;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Records = BTreeMap<String, Value>;

fn details(list: Value, lookup: fn(&str) -> Option<Value>) -> Result<Records> {
    let mut records = Records::new();
    for item in list["items"].as_array().ok_or("missing discovery items")? {
        let id = item["id"].as_str().ok_or("invalid discovery id")?;
        let value = lookup(id).ok_or_else(|| format!("no detail for {id}"))?;
        if records.insert(id.to_owned(), value).is_some() {
            return Err(format!("duplicate discovery id {id}").into());
        }
    }
    Ok(records)
}

fn catalog() -> Result<String> {
    let mut blocks = Records::new();
    for (source, _) in registry::embedded_core_block_sources() {
        let raw: Value = serde_json::from_str(source)?;
        let schema: BlockSchema = serde_json::from_value(raw.clone())?;
        let id = schema.id.clone();
        if registry::core_block_json(&id) != Some(*source) {
            return Err(format!("registry key mismatch for {id}").into());
        }
        let record = json!({"manifest":raw, "schema":schema});
        if blocks.insert(id.clone(), record).is_some() {
            return Err(format!("duplicate block {id}").into());
        }
    }
    let types = details(field_discovery::types(), field_discovery::type_detail)?;
    let sets = details(field_discovery::sets(), field_discovery::set_detail)?;
    // One record per line allows targeted lookup without loading the entire file.
    let mut groups = Vec::new();
    for (key, entries) in [
        ("blocks", blocks),
        ("field_sets", sets),
        ("field_types", types),
    ] {
        let mut lines = Vec::new();
        for (id, mut value) in entries {
            value.sort_all_objects();
            lines.push(format!("    {}: {}", serde_json::to_string(&id)?, value));
        }
        groups.push(format!("  \"{key}\": {{\n{}\n  }}", lines.join(",\n")));
    }
    Ok(format!("{{\n{}\n}}\n", groups.join(",\n")))
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let path = root.join(".agents/skills/opendash-theme-authoring/references/core-catalog.json");
    let output = catalog()?;
    match env::args().nth(1).as_deref() {
        Some("--write") => fs::write(path, output)?,
        Some("--check") => {
            if fs::read(path)? != output.as_bytes() {
                return Err("catalog drift detected, regenerate with --write".into());
            }
        }
        _ => return Err("expected --check or --write".into()),
    }
    Ok(())
}
