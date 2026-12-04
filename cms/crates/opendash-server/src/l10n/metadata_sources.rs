//! Owner-aware metadata bindings. No string-equality inference for user labels.
use std::collections::BTreeMap;
use serde_json::Value;
use super::{metadata_projection::{MetadataBinding, pointer_segment}, registry::L10nScope};

#[derive(Clone)]
pub struct PackageSource {
    pub scope: L10nScope,
    pub domain: String,
    pub version: String,
}
pub type PackageSources = BTreeMap<(String, String), PackageSource>;

fn owner(value: &Value) -> Option<(String, String)> {
    if let Some(kind) = value.pointer("/owner/kind").and_then(Value::as_str) {
        return Some((kind.to_owned(), value.pointer("/owner/id").and_then(Value::as_str).unwrap_or("").to_owned()));
    }
    let kind = value.get("owner_kind")?.as_str()?;
    Some((kind.to_owned(), value.get("owner_id").and_then(Value::as_str).unwrap_or("").to_owned()))
}

pub fn metadata_sources(raw: &Value, packages: &PackageSources, inherited: Option<(String, String)>) -> Vec<MetadataBinding> {
    let mut out = Vec::new();
    walk(raw, "", inherited, packages, &mut out, 0);
    out
}

fn walk(value: &Value, path: &str, inherited: Option<(String, String)>, packages: &PackageSources, out: &mut Vec<MetadataBinding>, depth: usize) {
    if depth > 32 { return; }
    match value {
        Value::Array(items) => for (i, item) in items.iter().enumerate() {
            walk(item, &format!("{path}/{i}"), inherited.clone(), packages, out, depth + 1);
        },
        Value::Object(object) => {
            let identity = owner(value).or(inherited);
            if identity.as_ref().is_some_and(|(kind, _)| kind == "user") { return; }
            let source = identity.as_ref().and_then(|(kind, id)| {
                if kind == "core" { Some((L10nScope::Core, "opendash".to_owned())) }
                else { packages.get(&(kind.clone(), id.clone())).map(|p| (p.scope, p.domain.clone())) }
            });
            for (key, child) in object {
                if matches!(key.as_str(), "display_i18n" | "default" | "default_children" | "presets" | "values" | "props" | "data" | "rows" | "entries" | "value" | "summary_json") { continue; }
                let pointer = format!("{path}/{}", pointer_segment(key));
                if matches!(key.as_str(), "title" | "label" | "singular_label" | "description" | "help" | "help_text" | "placeholder" | "button_label" | "confirm_message") {
                    if let (Some(text), Some((scope, domain))) = (child.as_str(), source.as_ref()) {
                        // Persisted Core descriptors require complete known references. Generated
                        // panel/field identities and immutable Core block metadata are separate.
                        let generated = value.get("panel_id").is_some_and(|id| id.as_str().is_some_and(|id| id.starts_with("core:")))
                            || path.contains("/definition") || path.contains("/schema");
                        if *scope != L10nScope::Core || generated {
                            out.push(MetadataBinding { pointer, scope: *scope, domain: domain.clone(), msgid: text.to_owned() });
                        }
                    }
                } else if child.is_array() || child.is_object() {
                    walk(child, &pointer, identity.clone(), packages, out, depth + 1);
                }
            }
        },
        _ => {},
    }
}
