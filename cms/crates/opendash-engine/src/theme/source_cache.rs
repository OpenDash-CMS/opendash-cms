//! Parsed defaults are immutable. Source/schema fingerprints invalidate the
//! cache on package updates and on registry activation/withdrawal changes.
use super::*;
use sha2::{Digest, Sha256};
use std::sync::{OnceLock, RwLock};

#[derive(Clone)]
pub(super) enum ParsedThemeSource {
    Part(BuilderDocument),
    Layout(ParsedLayoutRegion),
}
fn cache() -> &'static RwLock<BTreeMap<String, ParsedThemeSource>> {
    static CACHE: OnceLock<RwLock<BTreeMap<String, ParsedThemeSource>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(BTreeMap::new()))
}
pub(super) fn source_cache_key(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
    layout: bool,
    preserve_inactive: bool,
) -> String {
    let mut hash = Sha256::new();
    hash.update([u8::from(layout), u8::from(preserve_inactive)]);
    hash.update(source.len().to_le_bytes());
    hash.update(source.as_bytes());
    let target = format!("{target:?}");
    hash.update(target.len().to_le_bytes());
    hash.update(target);
    // BTreeMap-backed serialization has a stable ordering and includes owner,
    // active/withdrawn status, fields, parent/context and resource constraints.
    if let Ok(bytes) = serde_json::to_vec(catalog) {
        hash.update(bytes);
    }
    format!("{:x}", hash.finalize())
}
pub(super) fn cached_source(key: &str) -> Option<ParsedThemeSource> {
    cache()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
        .cloned()
}
pub(super) fn cache_source(key: String, value: ParsedThemeSource) {
    let mut cache = cache().write().unwrap_or_else(|e| e.into_inner());
    if cache.len() >= 64 {
        cache.clear();
    }
    cache.insert(key, value);
}
