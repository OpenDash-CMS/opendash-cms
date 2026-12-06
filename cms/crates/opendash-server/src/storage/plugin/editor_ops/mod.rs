//! Safe on-disk folder plugin CRUD, validation, atomic batch apply, and DB sync.

mod batch_reload;
mod mutations;
pub use batch_reload::*;
pub use mutations::*;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use wasmi::Engine;

use crate::{
    error::{ApiError, ApiResult},
    package_fs::sha256_hex,
    plugin::PluginPackage,
    state::AppState,
};
use opendash_core::{
    backup::validate_safe_relative_key, id::validate_package_id,
    package_storage::valid_package_slug, plugin::PluginManifest,
};

pub const MAX_PLUGIN_EDIT_TEXT_BYTES: usize = 512 * 1024;
pub const MAX_PLUGIN_BATCH_FILES: usize = 50;
pub const MAX_PLUGIN_BATCH_BYTES: usize = 4 * 1024 * 1024;
const MAX_PLUGIN_DIR_FILES: usize = crate::plugin::package::MAX_PLUGIN_FILES;
const MAX_PLUGIN_DIR_BYTES: usize = crate::plugin::package::MAX_UNCOMPRESSED_TOTAL_BYTES;

#[derive(Debug, Clone)]
pub struct ResolvedEditablePlugin {
    pub plugin_id: String,
    pub folder_slug: Option<String>,
    pub plugin_dir: Option<PathBuf>,
    pub enabled: bool,
    pub cas_version: i64,
    pub writable: bool,
    pub readonly_reason: Option<&'static str>,
    pub is_installed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListedPluginFile {
    pub path: String,
    pub kind: &'static str,
    pub size: u64,
    pub editable: bool,
    pub binary: bool,
    pub mtime: Option<u64>,
    pub etag: String,
}

#[derive(Debug, Clone)]
pub struct ReadPluginFilePayload {
    pub etag: String,
    pub json: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginPutFileBody {
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub content_base64: Option<String>,
}

impl PluginPutFileBody {
    pub fn decode_bytes(
        &self,
        rel_path: &str,
        max_binary_bytes: usize,
        is_mcp: bool,
    ) -> ApiResult<Vec<u8>> {
        let (_, editable, binary) = classify_plugin_file(rel_path);
        if crate::storage::l10n_compile_sync::is_mo_rel(rel_path).is_some() {
            return Err(ApiError::bad_request(
                "Compiled .mo files are auto-generated from languages/<stem>.po; write the .po file instead.",
            ));
        }
        if !editable {
            return Err(ApiError::bad_request(
                "This file path cannot be modified via the plugin editor.",
            ));
        }
        let bytes = match (&self.content, &self.content_base64) {
            (Some(text), None) => {
                if binary {
                    return Err(ApiError::bad_request(
                        "Binary plugin assets under assets/ must use `content_base64`.",
                    ));
                }
                let text_cap = if crate::plugin::package_asset_sec::is_text_plugin_asset(rel_path) {
                    crate::plugin::package_asset_sec::MAX_PLUGIN_TEXT_ASSET_BYTES
                } else {
                    MAX_PLUGIN_EDIT_TEXT_BYTES
                };
                if text.len() > text_cap {
                    return Err(ApiError::bad_request(format!(
                        "Plugin file exceeds {text_cap} byte text limit."
                    )));
                }
                text.as_bytes().to_vec()
            }
            (None, Some(b64)) => {
                let cap = if binary {
                    crate::plugin::package_asset_sec::MAX_PLUGIN_BINARY_ASSET_BYTES
                        .min(max_binary_bytes)
                } else if crate::plugin::package_asset_sec::is_text_plugin_asset(rel_path) {
                    crate::plugin::package_asset_sec::MAX_PLUGIN_TEXT_ASSET_BYTES
                } else {
                    MAX_PLUGIN_EDIT_TEXT_BYTES
                };
                crate::media::decode_base64_bounded(b64, cap).map_err(|msg| {
                    if is_mcp && binary && msg.contains("limit") {
                        ApiError::bad_request(
                            "Binary plugin asset exceeds the 2.5 MiB MCP limit; upload via PUT /api/v1/plugins/{slug}/files/{path}.",
                        )
                    } else {
                        ApiError::bad_request(msg)
                    }
                })?
            }
            _ => {
                return Err(ApiError::bad_request(
                    "Specify exactly one of `content` (UTF-8) or `content_base64`.",
                ));
            }
        };
        if rel_path.starts_with("assets/") {
            crate::plugin::package_asset_sec::validate_plugin_asset_entry(rel_path, &bytes)
                .map_err(ApiError::bad_request)?;
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct WritePluginFileOutcome {
    pub path: String,
    pub etag: String,
    pub created: bool,
    pub synced: bool,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeletePluginFileOutcome {
    pub deleted: bool,
    pub path: String,
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedPluginOutcome {
    pub plugin_id: String,
    pub folder_slug: String,
    pub version: String,
    pub files: Vec<ListedPluginFile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReloadPluginOutcome {
    pub reloaded: bool,
    pub plugin_id: String,
    pub folder_slug: String,
    pub version: String,
    pub enabled: bool,
    pub content_digest: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidatePluginOutcome {
    pub plugin_id: String,
    pub folder_slug: String,
    pub valid: bool,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginBatchFileOp {
    pub path: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub content_base64: Option<String>,
    #[serde(default)]
    pub delete: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginBatchOutcome {
    pub plugin_id: String,
    pub folder_slug: String,
    pub applied_count: usize,
    pub content_digest: String,
}

pub(super) fn is_ignored_plugin_entry(rel: &str) -> bool {
    rel.split('/').any(|seg| {
        seg.is_empty()
            || seg.starts_with(".opendash-edit-")
            || matches!(
                seg,
                ".git"
                    | ".github"
                    | ".vscode"
                    | ".idea"
                    | "node_modules"
                    | ".DS_Store"
                    | "Thumbs.db"
                    | ".staging"
            )
    })
}

pub fn sanitize_plugin_rel_path(raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim().trim_start_matches('/').replace('\\', "/");
    if trimmed.is_empty() || trimmed.len() > 180 || trimmed.contains('\0') {
        return Err(ApiError::bad_request("Invalid plugin file path."));
    }
    validate_safe_relative_key(&trimmed).map_err(ApiError::bad_request)?;
    if is_ignored_plugin_entry(&trimmed) || trimmed.starts_with('.') {
        return Err(ApiError::bad_request(
            "Hidden or ignored paths cannot be edited.",
        ));
    }
    Ok(trimmed)
}

pub fn classify_plugin_file(rel: &str) -> (&'static str, bool, bool) {
    match rel {
        "manifest.json" => ("manifest", true, false),
        "plugin.js" => ("entrypoint_js", true, false),
        "plugin.wasm" => ("entrypoint_wasm", false, true),
        "README.md" => ("docs", true, false),
        _ if rel.starts_with("blocks/")
            && (rel.ends_with("/block.json") || rel.ends_with("/render.html")) =>
        {
            ("block", true, false)
        }
        _ if rel.starts_with("templates/") && rel.ends_with(".html") => ("template", true, false),
        _ if rel.starts_with("languages/") => {
            if rel.ends_with(".mo") {
                ("l10n", false, true)
            } else {
                ("l10n", rel.ends_with(".po") || rel.ends_with(".pot"), false)
            }
        }
        _ if rel.starts_with("assets/") => {
            if opendash_core::plugin::public_asset_mime(rel).is_some() {
                let text_ok = crate::plugin::package_asset_sec::is_text_plugin_asset(rel);
                ("asset", true, !text_ok)
            } else {
                ("asset", false, false)
            }
        }
        _ => ("other", false, false),
    }
}

pub async fn resolve_editable_plugin(
    db: &SqlitePool,
    plugins_root: &Path,
    id_or_slug: &str,
    is_safe_mode: bool,
) -> ApiResult<ResolvedEditablePlugin> {
    let target = id_or_slug.trim();
    validate_package_id(target).map_err(ApiError::bad_request)?;

    let installed: Option<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT package_id, folder_slug, source_origin
           FROM installed_packages
          WHERE kind = 'plugin'
            AND availability != 'removed'
            AND (package_id = ? OR lower(folder_slug) = lower(?))
          LIMIT 1",
    )
    .bind(target)
    .bind(target)
    .fetch_optional(db)
    .await?;

    let lookup_id = installed
        .as_ref()
        .map(|(pkg_id, _, _)| pkg_id.as_str())
        .unwrap_or(target);
    let db_row: Option<(String, i64, i64, String)> = sqlx::query_as(
        "SELECT id, enabled, cas_version, provenance_json FROM plugins WHERE id = ? LIMIT 1",
    )
    .bind(lookup_id)
    .fetch_optional(db)
    .await?;
    let enabled = db_row.as_ref().is_some_and(|r| r.1 == 1);
    let cas_version = db_row.as_ref().map_or(0, |r| r.2);

    if let Some((pkg_id, folder_slug, origin)) = installed {
        if origin != "folder" {
            return Ok(ResolvedEditablePlugin {
                plugin_id: pkg_id,
                folder_slug: None,
                plugin_dir: None,
                enabled,
                cas_version,
                writable: false,
                readonly_reason: Some("zip_package"),
                is_installed: true,
            });
        }
        let slug = folder_slug
            .filter(|s| valid_package_slug(s))
            .ok_or_else(|| ApiError::conflict("Folder plugin slug is missing or invalid."))?;
        let dir = plugins_root.join(&slug);
        if !dir.is_dir() || crate::secrets::ensure_no_reparse_or_symlink(&dir).is_err() {
            return Err(ApiError::not_found("Plugin folder not found on disk."));
        }
        return Ok(ResolvedEditablePlugin {
            plugin_id: pkg_id,
            folder_slug: Some(slug),
            plugin_dir: Some(dir),
            enabled,
            cas_version,
            writable: !is_safe_mode,
            readonly_reason: is_safe_mode.then_some("safe_mode"),
            is_installed: true,
        });
    }

    if let Some((plugin_id, _, _, prov)) = db_row {
        let Some(slug) = super::parse_folder_provenance(&prov).filter(|s| valid_package_slug(s))
        else {
            return Ok(ResolvedEditablePlugin {
                plugin_id,
                folder_slug: None,
                plugin_dir: None,
                enabled,
                cas_version,
                writable: false,
                readonly_reason: Some("zip_package"),
                is_installed: true,
            });
        };
        let dir = plugins_root.join(&slug);
        if !dir.is_dir() || crate::secrets::ensure_no_reparse_or_symlink(&dir).is_err() {
            return Err(ApiError::not_found("Plugin folder not found on disk."));
        }
        return Ok(ResolvedEditablePlugin {
            plugin_id,
            folder_slug: Some(slug),
            plugin_dir: Some(dir),
            enabled,
            cas_version,
            writable: !is_safe_mode,
            readonly_reason: is_safe_mode.then_some("safe_mode"),
            is_installed: true,
        });
    }

    if let Some(folder) = super::scan_folder_plugins(plugins_root)
        .into_iter()
        .find(|f| f.slug == target || f.manifest.as_ref().is_some_and(|m| m.id == target))
    {
        let dir = plugins_root.join(&folder.slug);
        crate::secrets::ensure_no_reparse_or_symlink(&dir)
            .map_err(|_| ApiError::conflict("The plugin folder contains an invalid symlink."))?;
        let plugin_id = folder
            .manifest
            .map_or_else(|| folder.slug.clone(), |m| m.id);
        return Ok(ResolvedEditablePlugin {
            plugin_id,
            folder_slug: Some(folder.slug),
            plugin_dir: Some(dir),
            enabled: false,
            cas_version: 0,
            writable: !is_safe_mode,
            readonly_reason: is_safe_mode.then_some("safe_mode"),
            is_installed: false,
        });
    }

    Err(ApiError::not_found("Plugin not found."))
}

pub fn ensure_plugin_writable(
    resolved: &ResolvedEditablePlugin,
    is_safe_mode: bool,
) -> ApiResult<(&str, &Path)> {
    if is_safe_mode || resolved.readonly_reason == Some("safe_mode") {
        return Err(ApiError(
            axum::http::StatusCode::LOCKED,
            "Safe Mode is enabled; plugin files cannot be modified.".into(),
        ));
    }
    if resolved.readonly_reason == Some("zip_package") {
        return Err(ApiError::conflict(
            "Plugin was installed from a ZIP archive and is read-only; only folder plugins can be edited.",
        ));
    }
    if !resolved.writable {
        return Err(ApiError::conflict("Plugin is read-only."));
    }
    let slug = resolved
        .folder_slug
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Plugin has no editable folder on disk."))?;
    let dir = resolved
        .plugin_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Plugin has no editable directory on disk."))?;
    Ok((slug, dir))
}

pub(super) fn collect_plugin_dir_recursive(
    root: &Path,
    cur: &Path,
    depth: usize,
    total_bytes: &mut usize,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> ApiResult<()> {
    if depth > 6 {
        return Err(ApiError::bad_request(
            "Plugin directory nesting is too deep.",
        ));
    }
    crate::secrets::ensure_no_reparse_or_symlink(cur)
        .map_err(|_| ApiError::bad_request("Plugin directory contains an invalid symlink."))?;
    for entry in fs::read_dir(cur).map_err(crate::package_fs::io_error)? {
        let entry = entry.map_err(crate::package_fs::io_error)?;
        let path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path)
            .map_err(|_| ApiError::bad_request("Plugin file contains an invalid symlink."))?;
        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.to_str())
            .map(|s| s.replace('\\', "/"))
            .ok_or_else(|| ApiError::bad_request("Invalid plugin path."))?;
        if is_ignored_plugin_entry(&rel) || rel.starts_with('.') {
            continue;
        }
        let meta = fs::symlink_metadata(&path).map_err(crate::package_fs::io_error)?;
        if meta.is_dir() {
            collect_plugin_dir_recursive(root, &path, depth + 1, total_bytes, out)?;
        } else if meta.is_file() {
            if out.len() >= MAX_PLUGIN_DIR_FILES {
                return Err(ApiError::bad_request("Plugin exceeds 104 files."));
            }
            let size = usize::try_from(meta.len()).unwrap_or(usize::MAX);
            *total_bytes = total_bytes.saturating_add(size);
            if *total_bytes > MAX_PLUGIN_DIR_BYTES {
                return Err(ApiError::bad_request("Plugin total size exceeds 10 MiB."));
            }
            let bytes = fs::read(&path).map_err(crate::package_fs::io_error)?;
            out.insert(rel, bytes);
        }
    }
    Ok(())
}

pub fn list_plugin_dir_files(dir: &Path) -> ApiResult<Vec<ListedPluginFile>> {
    let mut total = 0usize;
    let mut files = BTreeMap::new();
    collect_plugin_dir_recursive(dir, dir, 0, &mut total, &mut files)?;
    let mut out = Vec::with_capacity(files.len());
    for (rel, bytes) in files {
        let meta = fs::symlink_metadata(dir.join(&rel)).map_err(crate::package_fs::io_error)?;
        let (kind, editable, binary) = classify_plugin_file(&rel);
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        out.push(ListedPluginFile {
            path: rel,
            kind,
            size: meta.len(),
            editable,
            binary,
            mtime,
            etag: format!("\"{}\"", sha256_hex(&bytes)),
        });
    }
    Ok(out)
}

pub fn validate_plugin_file_map(
    engine: &Engine,
    expected_plugin_id: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> ApiResult<PluginPackage> {
    if files.len() > crate::plugin::package::MAX_PLUGIN_FILES {
        return Err(ApiError::unprocessable(
            "Plugin exceeds maximum of 104 files.",
        ));
    }
    let total_bytes: usize = files.values().map(Vec::len).sum();
    if total_bytes > crate::plugin::package::MAX_UNCOMPRESSED_TOTAL_BYTES {
        return Err(ApiError::unprocessable(
            "Plugin total uncompressed size exceeds 10 MiB limit.",
        ));
    }
    for rel in files.keys() {
        let dir_depth = rel.split('/').count().saturating_sub(1);
        if dir_depth > crate::plugin::package::MAX_PLUGIN_DIR_DEPTH {
            return Err(ApiError::unprocessable(format!(
                "Plugin path '{rel}' exceeds maximum directory depth of 4."
            )));
        }
    }
    let manifest_bytes = files
        .get("manifest.json")
        .ok_or_else(|| ApiError::unprocessable("Plugin package is missing manifest.json."))?;
    let manifest_str = std::str::from_utf8(manifest_bytes)
        .map_err(|_| ApiError::unprocessable("manifest.json must be valid UTF-8."))?;
    let (manifest, _) = PluginManifest::from_json_with_package_assets(manifest_str)
        .map_err(ApiError::unprocessable)?;
    if manifest.id != expected_plugin_id {
        return Err(ApiError::unprocessable(format!(
            "manifest.json id '{}' must match plugin '{}'.",
            manifest.id, expected_plugin_id
        )));
    }
    PluginPackage::finish_from_file_map(files.clone(), engine).map_err(ApiError::unprocessable)
}

pub async fn refresh_plugin_runtime(state: &AppState) -> ApiResult<()> {
    state.plugin_manager.invalidate_cache().await;
    *state.content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&state.db).await?;
    crate::page::BlockTemplateCache::global().clear();
    crate::cache::SiteCacheEpoch::global().bump();
    let _ = state
        .catalog_registry
        .reload_site_with_active_packages(&state.db, state.coordinator.paths())
        .await;
    Ok(())
}
