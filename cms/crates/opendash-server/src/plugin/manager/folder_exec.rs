use std::path::Path;

use crate::storage::plugin as plugin_storage;

pub(super) async fn resolve_plugin_executable(
    db: &sqlx::SqlitePool,
    plugins_root: &Path,
    wasm_blob: Vec<u8>,
    manifest_json: &str,
    revision_digest: Option<&str>,
) -> Result<Vec<u8>, String> {
    if crate::storage::storage_layout::is_calendar(db)
        .await
        .map_err(|e| e.1.to_string())?
    {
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
        return std::fs::read(root.join(&manifest.entrypoint)).map_err(|e| e.to_string());
    }
    if let Some(slug) = revision_digest.and_then(|d| d.strip_prefix("folder-")) {
        return plugin_storage::load_folder_plugin_entrypoint(plugins_root, slug, manifest_json);
    }
    if let Some(digest) = revision_digest {
        plugin_storage::verify_plugin_revision_durability(plugins_root, digest)?;
    }
    Ok(wasm_blob)
}
