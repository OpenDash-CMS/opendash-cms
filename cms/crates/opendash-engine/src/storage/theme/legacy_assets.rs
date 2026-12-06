use std::{collections::BTreeMap, path::Path};

use sqlx::SqlitePool;

use super::{compute_canonical_file_map_digest, valid_folder_slug};
use crate::{
    builtin_themes::builtin_starter_theme_files,
    error::{ApiError, ApiResult},
    package_fs::{
        AssetReadError, gate, hash_file, io_error, read_json, read_unhashed_theme_asset, sha256_hex,
    },
    storage::package_installations as packages,
    storage_migration::ThemeAlias,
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

pub async fn resolve_legacy_theme_asset(
    db: &SqlitePool,
    root: &Path,
    digest: &str,
    path: &str,
) -> ApiResult<ThemeAssetResolution> {
    let site = root
        .parent()
        .ok_or_else(|| ApiError::internal("Missing site root"))?;
    if digest.starts_with("fallback-") {
        opendash_core::backup::validate_safe_relative_key(path).map_err(ApiError::bad_request)?;
        if !path.starts_with("assets/") {
            return Err(ApiError::not_found("Unknown fallback asset"));
        }
        let files = builtin_starter_theme_files();
        let (expected, _) = compute_canonical_file_map_digest(&files);
        if digest != format!("fallback-{expected}") {
            return Err(ApiError::not_found("Unknown fallback digest"));
        }
        let bytes = files
            .get(path)
            .ok_or_else(|| ApiError::not_found("Unknown fallback asset"))?;
        let mime = theme_asset_mime(path)
            .ok_or_else(|| ApiError::not_found("Unknown fallback asset type"))?;
        return Ok(ThemeAssetResolution::Asset {
            mime,
            bytes: bytes.clone(),
            cache_control: "public, max-age=31536000, immutable",
            etag: None,
        });
    }
    if let Some(p) = packages::list(db, "theme")
        .await?
        .into_iter()
        .find(|p| p.content_digest.as_deref() == Some(digest))
    {
        return resolve_theme_package_asset(db, root, &p.package_id, path, Some(digest), None)
            .await;
    }
    let file = site.join("runtime/storage-aliases.json");
    if !file.exists() {
        return Err(ApiError::not_found("Unknown theme asset"));
    }
    let aliases: BTreeMap<String, ThemeAlias> = read_json(&file)?;
    let a = aliases
        .get(digest)
        .ok_or_else(|| ApiError::not_found("Unknown theme digest"))?;
    resolve_theme_package_asset(db, root, &a.package_id, path, None, Some(&a.files)).await
}

pub async fn resolve_theme_package_asset(
    db: &SqlitePool,
    root: &Path,
    id: &str,
    path: &str,
    digest: Option<&str>,
    alias: Option<&BTreeMap<String, String>>,
) -> ApiResult<ThemeAssetResolution> {
    opendash_core::backup::validate_safe_relative_key(path).map_err(ApiError::bad_request)?;
    let Some(mime) = theme_asset_mime(path) else {
        return Ok(ThemeAssetResolution::NotFoundCode("disallowed_type"));
    };
    let Ok(max_bytes) = theme_entry_cap_and_allowlist(path) else {
        return Ok(ThemeAssetResolution::NotFoundCode("disallowed_type"));
    };
    let _guard = gate().read().await;
    let p = packages::find(db, "theme", id)
        .await?
        .ok_or_else(|| ApiError::not_found("Theme not installed"))?;
    if p.availability == "removed" {
        return Err(ApiError::not_found("Theme unavailable"));
    }
    if alias.is_none()
        && let Some(ref slug) = p.folder_slug
        && valid_folder_slug(slug)
    {
        let disk_manifest: Option<opendash_core::theme::ThemeManifest> =
            std::fs::read_to_string(root.join(slug).join("theme.json"))
                .ok()
                .and_then(|raw| serde_json::from_str(&raw).ok());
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
        let bytes = match read_unhashed_theme_asset(root, slug, path, max_bytes) {
            Ok(b) => b,
            Err(AssetReadError::Forbidden) => {
                return Ok(ThemeAssetResolution::NotFoundCode("symlink_blocked"));
            }
            Err(AssetReadError::TooLarge) => {
                return Ok(ThemeAssetResolution::NotFoundCode("too_large"));
            }
            Err(AssetReadError::NotFound | AssetReadError::Io) => {
                return Ok(ThemeAssetResolution::NotFoundCode("not_found"));
            }
        };
        let etag = format!("\"{}\"", sha256_hex(&bytes));
        return Ok(ThemeAssetResolution::Asset {
            mime,
            bytes,
            cache_control: "public, no-cache",
            etag: Some(etag),
        });
    }
    if p.availability != "ready" {
        return Err(ApiError::not_found("Theme unavailable"));
    }
    if digest.is_some_and(|d| p.content_digest.as_deref() != Some(d)) {
        return Ok(ThemeAssetResolution::GoneCacheExpired);
    }
    let hashes: BTreeMap<String, String> = serde_json::from_str(&p.file_digests_json)?;
    let expected = alias
        .unwrap_or(&hashes)
        .get(path)
        .ok_or_else(|| ApiError::not_found("Asset not declared"))?;
    let manifest: opendash_core::theme::ThemeManifest = serde_json::from_str(&p.manifest_json)?;
    if !path.starts_with("assets/") && !manifest.assets.iter().any(|p| p == path) {
        return Err(ApiError::not_found("Not a public theme asset"));
    }
    let file = root
        .join(
            p.folder_slug
                .ok_or_else(|| ApiError::not_found("Theme removed"))?,
        )
        .join(path);
    if hash_file(&file)? != *expected {
        return Ok(ThemeAssetResolution::GoneCacheExpired);
    }
    let bytes = std::fs::read(file).map_err(io_error)?;
    let cache_control = if digest.is_some() || alias.is_some() {
        "public, max-age=31536000, immutable"
    } else {
        "public, no-cache"
    };
    let etag = format!("\"{expected}\"");
    Ok(ThemeAssetResolution::Asset {
        mime,
        bytes,
        cache_control,
        etag: Some(etag),
    })
}
