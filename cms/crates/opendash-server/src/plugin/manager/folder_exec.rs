use std::path::Path;

use crate::storage::plugin as plugin_storage;

pub(super) fn resolve_plugin_executable(
    plugins_root: &Path,
    wasm_blob: Vec<u8>,
    manifest_json: &str,
    revision_digest: Option<&str>,
) -> Result<Vec<u8>, String> {
    if let Some(slug) = revision_digest.and_then(|d| d.strip_prefix("folder-")) {
        return plugin_storage::load_folder_plugin_entrypoint(plugins_root, slug, manifest_json);
    }
    if let Some(digest) = revision_digest {
        plugin_storage::verify_plugin_revision_durability(plugins_root, digest)?;
    }
    Ok(wasm_blob)
}
