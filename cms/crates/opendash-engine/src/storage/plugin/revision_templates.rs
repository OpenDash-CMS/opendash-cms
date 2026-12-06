use std::{collections::BTreeMap, fs, path::Path};

use opendash_core::block_schema::BlockSchema;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use super::{
    PluginStorageError, install_plugin_revision_with_l10n_and_templates, write_durable_file,
};
use crate::plugin::manifest::PluginManifest;

pub async fn install_plugin_revision(
    db_pool: &SqlitePool,
    plugins_root: &Path,
    manifest: &PluginManifest,
    manifest_json: &str,
    wasm_bytes: &[u8],
    extensions: Option<&opendash_core::admin_extensions::AdminExtensions>,
    blocks: &[(BlockSchema, String)],
) -> Result<i64, PluginStorageError> {
    install_plugin_revision_with_l10n_and_templates(
        db_pool,
        plugins_root,
        manifest,
        manifest_json,
        wasm_bytes,
        extensions,
        blocks,
        &BTreeMap::new(),
        &BTreeMap::new(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn install_plugin_revision_with_l10n(
    db_pool: &SqlitePool,
    plugins_root: &Path,
    manifest: &PluginManifest,
    manifest_json: &str,
    wasm_bytes: &[u8],
    extensions: Option<&opendash_core::admin_extensions::AdminExtensions>,
    blocks: &[(BlockSchema, String)],
    l10n_files: &BTreeMap<String, Vec<u8>>,
) -> Result<i64, PluginStorageError> {
    install_plugin_revision_with_l10n_and_templates(
        db_pool,
        plugins_root,
        manifest,
        manifest_json,
        wasm_bytes,
        extensions,
        blocks,
        l10n_files,
        &BTreeMap::new(),
    )
    .await
}

pub(in crate::storage) fn compute_plugin_revision_digest_with_l10n_and_templates(
    manifest_json: &str,
    wasm_bytes: &[u8],
    extensions: Option<&opendash_core::admin_extensions::AdminExtensions>,
    blocks_json: Option<&str>,
    l10n_files: Option<&BTreeMap<String, Vec<u8>>>,
    template_files: Option<&BTreeMap<String, Vec<u8>>>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(manifest_json.as_bytes());
    hasher.update([0u8]);
    hasher.update(wasm_bytes);
    if let Some(ext) = extensions {
        hasher.update(b"\0admin_extensions\0");
        hasher.update(serde_json::to_vec(ext).expect("validated admin declarations serialize"));
    }
    if let Some(blocks_json) = blocks_json {
        hasher.update(b"\0blocks_json\0");
        hasher.update(blocks_json.as_bytes());
    }
    for (tag, opt) in [
        (&b"\0l10n_files\0"[..], l10n_files),
        (&b"\0template_files\0"[..], template_files),
    ] {
        if let Some(files) = opt
            && !files.is_empty()
        {
            hasher.update(tag);
            for (rel, bytes) in files {
                hasher.update(rel.as_bytes());
                hasher.update([0u8]);
                hasher.update((bytes.len() as u64).to_le_bytes());
                hasher.update(bytes);
            }
        }
    }
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(in crate::storage) fn stage_plugin_template_files(
    staging_dir: &Path,
    template_files: &BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    for (rel, bytes) in template_files {
        if !rel.starts_with("templates/")
            || !rel.ends_with(".html")
            || opendash_core::backup::validate_safe_relative_key(rel).is_err()
        {
            return Err("Invalid plugin templates/ path.".to_owned());
        }
        let target = staging_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create templates/ dir: {e}"))?;
        }
        write_durable_file(&target, bytes)?;
    }
    Ok(())
}
