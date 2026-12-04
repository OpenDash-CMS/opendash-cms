//! Display-only translations. Raw DTOs and concurrency tokens never change.
use std::{collections::BTreeMap, sync::Arc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use serde_json::Value;
use super::registry::{CatalogKey, CatalogSnapshot, L10nScope};

#[derive(Debug, Clone)]
pub struct MetadataBinding {
    pub pointer: String,
    pub scope: L10nScope,
    pub domain: String,
    pub msgid: String,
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
}

impl AdminLocaleView {
    pub fn translate(&self, binding: &MetadataBinding) -> String {
        let mut locale = self.locale.as_str();
        loop {
            let key = CatalogKey {
                scope: binding.scope,
                domain: binding.domain.clone(),
                locale: locale.to_owned(),
            };
            if let Some(catalog) = self.snapshot.catalogs.get(&key)
                && let Some(text) = catalog.catalog.get_with_context(None, &binding.msgid)
            {
                return text.to_owned();
            }
            let Some((parent, _)) = locale.rsplit_once('-') else { break };
            locale = parent;
        }
        binding.msgid.clone()
    }
}

pub fn project_admin_metadata(raw: &Value, sources: &[MetadataBinding], view: &AdminLocaleView) -> DisplayI18n {
    let labels = sources.iter().filter_map(|binding| {
        raw.pointer(&binding.pointer)?.as_str()?;
        Some((binding.pointer.clone(), view.translate(binding)))
    }).collect();
    let mut versions: Vec<_> = view.snapshot.catalogs.iter().map(|(key, loaded)| {
        format!("{:?}:{}:{}:{}", key.scope, key.domain, key.locale, loaded.sha256_etag)
    }).collect();
    versions.sort();
    DisplayI18n { locale: view.locale.clone(), catalog_version: format!("{:x}", Sha256::digest(versions.join(";").as_bytes())), labels }
}

pub fn pointer_segment(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}
