use std::{collections::BTreeMap, path::Path};

use sqlx::SqlitePool;

use super::{compute_canonical_file_map_digest, valid_folder_slug};
use crate::{
    builtin_themes::builtin_starter_theme_files,
    error::{ApiError, ApiResult},
    package_fs::{AssetReadError, gate, read_unhashed_theme_asset, sha256_hex},
    storage::package_installations as packages,
    theme::{theme_asset_mime, theme_entry_cap_and_allowlist},
};

#[derive(Debug, Clone)]
pub enum ThemeAssetResolution {
    Asset {
        mime: &'static str,
        bytes: Vec<u8>,
        cache_control: &'static str,
        etag: Option<String>,
    },
    GoneCacheExpired,
    NotFoundCode(&'static str),
}

pub async fn resolve_theme_package_asset(
    db: &SqlitePool,
    root: &Path,
    id: &str,
    path: &str,
    digest: Option<&str>,
) -> ApiResult<ThemeAssetResolution> {
    opendash_core::backup::validate_safe_relative_key(path).map_err(ApiError::bad_request)?;
    let Some(mime) = theme_asset_mime(path) else {
        return Ok(ThemeAssetResolution::NotFoundCode("disallowed_type"));
    };
    let Ok(max_bytes) = theme_entry_cap_and_allowlist(path) else {
        return Ok(ThemeAssetResolution::NotFoundCode("disallowed_type"));
    };
    let _guard = gate().read().await;
    let pkg = packages::find(db, "theme", id).await?;
    let active_pkg = pkg.as_ref().filter(|p| p.availability != "removed");
    let mut disk_missing = false;

    if let Some(p) = active_pkg
        && digest.is_none_or(|d| p.content_digest.as_deref() == Some(d))
        && let Some(ref slug) = p.folder_slug
        && valid_folder_slug(slug)
    {
        let manifest_cap =
            theme_entry_cap_and_allowlist("theme.json").map_err(ApiError::bad_request)?;
        let disk_manifest: Option<opendash_core::theme::ThemeManifest> =
            read_unhashed_theme_asset(root, slug, "theme.json", manifest_cap)
                .ok()
                .and_then(|raw| serde_json::from_slice(&raw).ok());
        let db_manifest: Option<opendash_core::theme::ThemeManifest> =
            serde_json::from_str(&p.manifest_json).ok();
        let declared_asset = disk_manifest
            .as_ref()
            .is_some_and(|m| m.assets.iter().any(|a| a == path))
            || db_manifest
                .as_ref()
                .is_some_and(|m| m.assets.iter().any(|a| a == path));
        if !path.starts_with("assets/") && !declared_asset {
            return Ok(ThemeAssetResolution::NotFoundCode("disallowed_type"));
        }
        match read_unhashed_theme_asset(root, slug, path, max_bytes) {
            Ok(bytes) => {
                let actual_sha = sha256_hex(&bytes);
                let cache_control = if digest.is_some() {
                    let hashes: BTreeMap<String, String> =
                        serde_json::from_str(&p.file_digests_json)?;
                    if hashes.get(path).map(String::as_str) != Some(actual_sha.as_str()) {
                        return Ok(ThemeAssetResolution::GoneCacheExpired);
                    }
                    "public, max-age=31536000, immutable"
                } else {
                    "public, no-cache"
                };
                return Ok(ThemeAssetResolution::Asset {
                    mime,
                    bytes,
                    cache_control,
                    etag: Some(format!("\"{actual_sha}\"")),
                });
            }
            Err(AssetReadError::Forbidden) => {
                return Ok(ThemeAssetResolution::NotFoundCode("symlink_blocked"));
            }
            Err(AssetReadError::TooLarge) => {
                return Ok(ThemeAssetResolution::NotFoundCode("too_large"));
            }
            Err(AssetReadError::NotFound | AssetReadError::Io) => {
                disk_missing = true;
            }
        }
    }

    if id == "opendash-starter"
        && path.starts_with("assets/")
        && let Some(req_digest) = digest
    {
        let files = builtin_starter_theme_files();
        let (builtin_digest, _) = compute_canonical_file_map_digest(&files);
        if req_digest == builtin_digest {
            let Some(bytes) = files.get(path) else {
                return Ok(ThemeAssetResolution::NotFoundCode("not_found"));
            };
            let etag = format!("\"{}\"", sha256_hex(bytes));
            return Ok(ThemeAssetResolution::Asset {
                mime,
                bytes: bytes.clone(),
                cache_control: "public, max-age=31536000, immutable",
                etag: Some(etag),
            });
        }
    }

    if let Some(p) = active_pkg {
        if digest.is_some_and(|d| p.content_digest.as_deref() != Some(d)) {
            return Ok(ThemeAssetResolution::GoneCacheExpired);
        }
        if disk_missing {
            return Ok(ThemeAssetResolution::NotFoundCode("not_found"));
        }
        return Err(ApiError::not_found("Theme unavailable"));
    }
    Err(ApiError::not_found(if pkg.is_some() {
        "Theme unavailable"
    } else {
        "Theme not installed"
    }))
}
