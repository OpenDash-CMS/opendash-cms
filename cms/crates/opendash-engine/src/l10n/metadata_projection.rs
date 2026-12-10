//! Display-only translations. Raw DTOs and concurrency tokens never change.
use super::registry::{CatalogKey, CatalogSnapshot, L10nScope};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone)]
pub struct MetadataBinding {
    pub pointer: String,
    pub scope: L10nScope,
    pub domain: String,
    pub msgid: String,
    pub allow_core_fallback: bool,
}

#[derive(Debug, Clone)]
pub struct TrustedMetadataLeaves(pub Vec<MetadataBinding>);

#[derive(Debug, Clone, Serialize)]
pub struct DisplayI18n {
    pub locale: String,
    pub catalog_version: String,
    pub labels: BTreeMap<String, String>,
}

pub struct AdminLocaleView {
    pub locale: String,
    pub snapshot: Arc<CatalogSnapshot>,
    catalog_version: String,
}

impl AdminLocaleView {
    pub fn new(locale: String, snapshot: Arc<CatalogSnapshot>) -> Self {
        let mut versions: Vec<_> = snapshot
            .catalogs
            .iter()
            .map(|(key, loaded)| {
                format!(
                    "{:?}:{}:{}:{}",
                    key.scope, key.domain, key.locale, loaded.sha256_etag
                )
            })
            .collect();
        versions.sort();
        let catalog_version = format!("{:x}", Sha256::digest(versions.join(";").as_bytes()));
        Self {
            locale,
            snapshot,
            catalog_version,
        }
    }

    pub fn translate(&self, binding: &MetadataBinding) -> String {
        let lookup = |scope: L10nScope, domain: &str| -> Option<String> {
            let mut locale = self.locale.as_str();
            loop {
                let key = CatalogKey {
                    scope,
                    domain: domain.to_owned(),
                    locale: locale.to_owned(),
                };
                if let Some(catalog) = self.snapshot.catalogs.get(&key)
                    && let Some(text) = catalog.catalog.get_with_context(None, &binding.msgid)
                {
                    return Some(text.to_owned());
                }
                let Some((parent, _)) = locale.rsplit_once('-') else {
                    return None;
                };
                locale = parent;
            }
        };
        if let Some(text) = lookup(binding.scope, &binding.domain) {
            return text;
        }
        if binding.allow_core_fallback
            && (binding.scope != L10nScope::Core || binding.domain != "opendash")
            && let Some(text) = lookup(L10nScope::Core, "opendash")
        {
            return text;
        }
        binding.msgid.clone()
    }
}

pub fn project_admin_metadata(
    raw: &Value,
    sources: &[MetadataBinding],
    view: &AdminLocaleView,
) -> DisplayI18n {
    let mut translated = std::collections::HashMap::new();
    let labels = sources
        .iter()
        .filter_map(|binding| {
            raw.pointer(&binding.pointer)?.as_str()?;
            let text = translated
                .entry((
                    binding.scope,
                    binding.domain.as_str(),
                    binding.msgid.as_str(),
                ))
                .or_insert_with(|| view.translate(binding));
            Some((binding.pointer.clone(), text.clone()))
        })
        .collect();
    DisplayI18n {
        locale: view.locale.clone(),
        catalog_version: view.catalog_version.clone(),
        labels,
    }
}

pub fn pointer_segment(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}
