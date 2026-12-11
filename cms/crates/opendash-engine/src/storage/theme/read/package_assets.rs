use std::path::Path;

use sqlx::SqlitePool;

use super::{compute_canonical_file_map_digest, valid_folder_slug};
use crate::{
    builtin_themes::{STARTER_THEME_ID, builtin_theme_files},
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
                return Ok(ThemeAssetResolution::Asset {
                    mime,
                    bytes,
                    cache_control: "public, no-cache",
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

    if (active_pkg.is_none() || disk_missing)
        && path.starts_with("assets/")
        && (id == STARTER_THEME_ID || pkg.as_ref().is_some_and(|p| p.availability != "removed"))
        && let Some(files) = builtin_theme_files(id)
    {
        let (builtin_digest, _) = compute_canonical_file_map_digest(&files);
        if let Some(req_digest) = digest
            && req_digest != builtin_digest
        {
            return Ok(ThemeAssetResolution::GoneCacheExpired);
        }
        let Some(bytes) = files.get(path) else {
            return Ok(ThemeAssetResolution::NotFoundCode("not_found"));
        };
        let cache_control = if digest.is_some() {
            "public, max-age=31536000, immutable"
        } else {
            "public, no-cache"
        };
        let etag = format!("\"{}\"", sha256_hex(bytes));
        return Ok(ThemeAssetResolution::Asset {
            mime,
            bytes: bytes.clone(),
            cache_control,
            etag: Some(etag),
        });
    }

    if active_pkg.is_some() {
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
