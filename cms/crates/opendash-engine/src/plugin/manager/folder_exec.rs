use std::path::Path;

use crate::storage::plugin as plugin_storage;

pub(super) async fn resolve_plugin_executable(
    db: &sqlx::SqlitePool,
    plugins_root: &Path,
    _wasm_blob: Vec<u8>,
    manifest_json: &str,
    _revision_digest: Option<&str>,
) -> Result<Vec<u8>, String> {
    let manifest = opendash_core::plugin::PluginManifest::from_json_str(manifest_json)?;
    let p = crate::storage::package_installations::find(db, "plugin", &manifest.id)
        .await
        .map_err(|e| e.1.to_string())?
        .ok_or("Plugin not installed")?;
    if p.availability != "ready" {
        return Err("Plugin unavailable".into());
    }
    let _guard = crate::package_fs::gate().read().await;
    let root = plugins_root.join(p.folder_slug.as_deref().ok_or("Plugin folder missing")?);
    let hashes: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&p.file_digests_json).map_err(|e| e.to_string())?;
    for (rel, hash) in hashes {
        opendash_core::backup::validate_safe_relative_key(&rel).map_err(str::to_string)?;
        if crate::package_fs::hash_file(&root.join(rel)).map_err(|e| e.1.to_string())? != hash {
            return Err("Plugin files changed; validate/reload before execution".into());
        }
    }
    std::fs::read(root.join(&manifest.entrypoint)).map_err(|e| e.to_string())
}
