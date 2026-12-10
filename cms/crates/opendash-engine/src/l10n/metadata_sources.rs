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
    pub field_set_origins: std::sync::Arc<BTreeMap<String, BTreeMap<String, String>>>,
}
pub type PackageSources = BTreeMap<(String, String), PackageSource>;

thread_local! {
    static SOURCE_QUERIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[doc(hidden)]
pub fn reset_source_queries_for_test() {
    SOURCE_QUERIES.with(|count| count.set(0));
}

#[doc(hidden)]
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
    walk(raw, "", inherited, None, "", packages, &mut out, 0);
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
            allow_core_fallback: false,
        });
    }
    if let Some(msgid) = super::metadata_references::core_taxonomy_label(raw) {
        out.push(MetadataBinding {
            pointer: "/label".to_owned(),
            scope: L10nScope::Core,
            domain: "opendash".to_owned(),
            msgid,
            allow_core_fallback: false,
        });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn walk(
    value: &Value,
    path: &str,
    inherited: Option<(String, String)>,
    block_id: Option<&str>,
    field_path: &str,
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
                    block_id,
                    field_path,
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
            let current_block_id =
                if object.contains_key("schema_version") && object.contains_key("fields") {
                    object.get("id").and_then(Value::as_str).or(block_id)
                } else {
                    block_id
                };
            let next_field_path = if current_block_id.is_some()
                && object.get("type").and_then(Value::as_str).is_some()
            {
                object.get("key").and_then(Value::as_str).map(|k| {
                    if field_path.is_empty() {
                        k.to_owned()
                    } else {
                        format!("{field_path}.{k}")
                    }
                })
            } else {
                None
            };
            let cur_field_path = next_field_path.as_deref().unwrap_or(field_path);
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
                        | "defaults"
                        | "default_children"
                        | "presets"
                        | "values"
                        | "props"
                        | "data"
                        | "rows"
                        | "entries"
                        | "value"
                        | "summary_json"
                        | "use_field_set"
                        | "pick"
                        | "omit"
                        | "flatten"
                        | "field_conditions"
                        | "field_css_vars"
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
                        | "on_label"
                        | "off_label"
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
                            let allow_core_fallback = *scope != L10nScope::Core
                                && !cur_field_path.is_empty()
                                && opendash_core::block_schema::is_core_field_set_msgid(text)
                                && identity.as_ref().is_some_and(|(kind, id)| {
                                    current_block_id.is_some_and(|bid| {
                                        packages
                                            .get(&(kind.clone(), id.clone()))
                                            .and_then(|p| p.field_set_origins.get(bid))
                                            .and_then(|origins| origins.get(cur_field_path))
                                            .is_some_and(|origin| origin.starts_with("core/"))
                                    })
                                });
                            out.push(MetadataBinding {
                                pointer,
                                scope: *scope,
                                domain: domain.clone(),
                                msgid: text.to_owned(),
                                allow_core_fallback,
                            });
                        }
                    }
                } else if child.is_array() || child.is_object() {
                    walk(
                        child,
                        &pointer,
                        identity.clone(),
                        current_block_id,
                        cur_field_path,
                        packages,
                        out,
                        depth + 1,
                    );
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
            let mut schemas = BTreeMap::new();
            let mut field_set_origins = BTreeMap::new();
            for block in stored.into_values() {
                let raw_schema = block
                    .get("schema")
                    .cloned()
                    .unwrap_or_else(|| block.clone());
                let Ok(schema) =
                    serde_json::from_value::<opendash_core::block_schema::BlockSchema>(raw_schema)
                else {
                    continue;
                };
                let id = schema.id.clone();
                let Ok(schema_val) = serde_json::to_value(schema) else {
                    continue;
                };
                schemas.insert(id.clone(), schema_val);
                if let Some(origins_val) = block.get("field_set_origins")
                    && let Ok(origins) =
                        serde_json::from_value::<BTreeMap<String, String>>(origins_val.clone())
                    && !origins.is_empty()
                {
                    field_set_origins.insert(id, origins);
                }
            }
            packages.insert(
                (kind.to_owned(), package.package_id),
                PackageSource {
                    scope,
                    domain,
                    version: package.display_version,
                    schemas: Arc::new(schemas),
                    field_set_origins: Arc::new(field_set_origins),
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
