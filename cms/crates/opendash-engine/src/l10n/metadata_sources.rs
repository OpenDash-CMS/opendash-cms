//! Owner-aware metadata bindings. No string-equality inference for user labels.
use super::{
    metadata_projection::{MetadataBinding, pointer_segment},
    registry::L10nScope,
};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct PackageSource {
    pub scope: L10nScope,
    pub domain: String,
    pub version: String,
    pub schemas: std::sync::Arc<BTreeMap<String, Value>>,
}
pub type PackageSources = BTreeMap<(String, String), PackageSource>;

#[cfg(any(test, debug_assertions))]
thread_local! {
    static SOURCE_QUERIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(any(test, debug_assertions))]
pub fn reset_source_queries_for_test() {
    SOURCE_QUERIES.with(|count| count.set(0));
}

#[cfg(any(test, debug_assertions))]
pub fn source_queries_for_test() -> usize {
    SOURCE_QUERIES.with(|count| count.get())
}

fn owner(value: &Value) -> Option<(String, String)> {
    if let Some(kind) = value.pointer("/owner/kind").and_then(Value::as_str) {
        return Some((
            kind.to_owned(),
            value
                .pointer("/owner/id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        ));
    }
    let kind = value.get("owner_kind")?.as_str()?;
    Some((
        kind.to_owned(),
        value
            .get("owner_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    ))
}

pub fn metadata_sources(
    raw: &Value,
    packages: &PackageSources,
    inherited: Option<(String, String)>,
) -> Vec<MetadataBinding> {
    let Ok(legacy_labels) = super::metadata_references::legacy_starter_labels(raw, packages) else {
        return Vec::new();
    };
    if legacy_labels.is_empty()
        && let Some(schema) = raw.get("schema")
        && let Some((kind, id)) = owner(raw)
        && matches!(kind.as_str(), "theme" | "plugin")
    {
        let trusted = packages.get(&(kind, id)).and_then(|p| {
            schema
                .get("id")
                .and_then(Value::as_str)
                .and_then(|id| p.schemas.get(id))
        });
        if trusted != Some(schema) {
            return Vec::new();
        }
    }
    let mut out = Vec::new();
    walk(raw, "", inherited, packages, &mut out, 0);
    for binding in &mut out {
        if let Some(msgid) = legacy_labels.get(&binding.pointer) {
            binding.msgid = msgid.clone();
        }
    }
    if let Some((pointer, msgid)) = super::metadata_references::core_descriptor_label(raw) {
        out.push(MetadataBinding {
            pointer: pointer.to_owned(),
            scope: L10nScope::Core,
            domain: "opendash".to_owned(),
            msgid,
        });
    }
    if let Some(msgid) = super::metadata_references::core_taxonomy_label(raw) {
        out.push(MetadataBinding {
            pointer: "/label".to_owned(),
            scope: L10nScope::Core,
            domain: "opendash".to_owned(),
            msgid,
        });
    }
    out
}

fn walk(
    value: &Value,
    path: &str,
    inherited: Option<(String, String)>,
    packages: &PackageSources,
    out: &mut Vec<MetadataBinding>,
    depth: usize,
) {
    if depth > 32 {
        return;
    }
    match value {
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                walk(
                    item,
                    &format!("{path}/{i}"),
                    inherited.clone(),
                    packages,
                    out,
                    depth + 1,
                );
            }
        }
        Value::Object(object) => {
            let identity = owner(value).or(inherited);
            if identity.as_ref().is_some_and(|(kind, _)| kind == "user") {
                return;
            }
            let source = identity.as_ref().and_then(|(kind, id)| {
                if kind == "core" {
                    Some((L10nScope::Core, "opendash".to_owned()))
                } else {
                    packages
                        .get(&(kind.clone(), id.clone()))
                        .map(|p| (p.scope, p.domain.clone()))
                }
            });
            for (key, child) in object {
                if matches!(
                    key.as_str(),
                    "display_i18n"
                        | "default"
                        | "default_children"
                        | "presets"
                        | "values"
                        | "props"
                        | "data"
                        | "rows"
                        | "entries"
                        | "value"
                        | "summary_json"
                ) {
                    continue;
                }
                let pointer = format!("{path}/{}", pointer_segment(key));
                if matches!(
                    key.as_str(),
                    "title"
                        | "label"
                        | "singular_label"
                        | "description"
                        | "help"
                        | "help_text"
                        | "instructions"
                        | "placeholder"
                        | "button_label"
                        | "confirm_message"
                ) {
                    if let (Some(text), Some((scope, domain))) = (child.as_str(), source.as_ref()) {
                        // Persisted Core descriptors require complete known references. Generated
                        // panel/field identities and immutable Core block metadata are separate.
                        let generated = value.get("panel_id").is_some_and(|id| {
                            id.as_str().is_some_and(|id| id.starts_with("core:"))
                        }) || path.contains("/definition")
                            || path.contains("/schema");
                        if *scope != L10nScope::Core || generated {
                            out.push(MetadataBinding {
                                pointer,
                                scope: *scope,
                                domain: domain.clone(),
                                msgid: text.to_owned(),
                            });
                        }
                    }
                } else if child.is_array() || child.is_object() {
                    walk(child, &pointer, identity.clone(), packages, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

struct SourceCache {
    site: std::sync::Weak<crate::operations::SiteCoordinator>,
    epoch: u64,
    packages: PackageSources,
}

/// One bounded cache entry; site identity and epoch prevent cross-site/restore reuse.
pub async fn load_package_sources(
    state: &crate::state::AppState,
) -> Result<PackageSources, crate::error::ApiError> {
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<Option<SourceCache>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let epoch = state.site_cache_epoch.current();
    {
        let guard = cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(entry) = guard.as_ref()
            && entry.epoch == epoch
            && entry
                .site
                .upgrade()
                .is_some_and(|site| Arc::ptr_eq(&site, &state.coordinator))
        {
            return Ok(entry.packages.clone());
        }
    }
    let mut packages = PackageSources::new();
    for (kind, scope) in [("theme", L10nScope::Theme), ("plugin", L10nScope::Plugin)] {
        let installed = crate::storage::package_installations::list(&state.db, kind).await?;
        #[cfg(any(test, debug_assertions))]
        SOURCE_QUERIES.with(|count| count.set(count.get() + 1));
        for package in installed {
            if package.availability != "ready" {
                continue;
            }
            let Ok(manifest) = serde_json::from_str::<Value>(&package.manifest_json) else {
                continue;
            };
            let domain = manifest
                .get("text_domain")
                .and_then(Value::as_str)
                .unwrap_or(&package.package_id)
                .to_owned();
            if opendash_core::l10n::validate_extension_text_domain(&domain).is_err() {
                continue;
            }
            let stored = serde_json::from_str::<BTreeMap<String, Value>>(&package.blocks_json)
                .unwrap_or_default();
            let schemas = stored
                .into_values()
                .filter_map(|block| {
                    let schema: opendash_core::block_schema::BlockSchema =
                        serde_json::from_value(block.get("schema")?.clone()).ok()?;
                    let id = schema.id.clone();
                    serde_json::to_value(schema).ok().map(|schema| (id, schema))
                })
                .collect();
            packages.insert(
                (kind.to_owned(), package.package_id),
                PackageSource {
                    scope,
                    domain,
                    version: package.display_version,
                    schemas: Arc::new(schemas),
                },
            );
        }
    }
    if state.site_cache_epoch.current() == epoch {
        *cache.lock().unwrap_or_else(|p| p.into_inner()) = Some(SourceCache {
            site: Arc::downgrade(&state.coordinator),
            epoch,
            packages: packages.clone(),
        });
    }
    Ok(packages)
}
