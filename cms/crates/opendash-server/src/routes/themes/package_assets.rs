use super::{ThemeStoreRoot, package_lifecycle::view};
use crate::{
    error::{ApiError, ApiResult},
    storage::package_installations as packages,
};
use axum::{
    extract::{Extension, OriginalUri, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct AssetQuery {
    pub v: Option<String>,
}
pub async fn current_asset(
    State(db): State<sqlx::SqlitePool>,
    Extension(root): Extension<ThemeStoreRoot>,
    Path((key, path)): Path<(String, String)>,
    Query(q): Query<AssetQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let id = opendash_core::package_storage::decode_id_key(&key).map_err(ApiError::bad_request)?;
    serve(
        &db,
        &root.0,
        &id,
        &path,
        q.v.as_deref(),
        None,
        Some(&headers),
    )
    .await
}

fn dev_asset_error(status: StatusCode, code: &'static str) -> Response {
    let mut response = (status, [(header::CACHE_CONTROL, "no-store")]).into_response();
    if crate::dev_mode::DevOverlayConfig::global().is_some() {
        eprintln!(
            "[opendash] Theme asset error ({code}): status {}",
            status.as_u16()
        );
        response.headers_mut().insert(
            axum::http::header::HeaderName::from_static("x-opendash-asset-error"),
            HeaderValue::from_static(code),
        );
    }
    response
}

fn build_theme_asset_response(
    mime: &'static str,
    bytes: Vec<u8>,
    cache_control: &'static str,
    etag: Option<&str>,
    headers: Option<&HeaderMap>,
) -> ApiResult<Response> {
    if let (Some(etag_val), Some(hdrs)) = (etag, headers) {
        let fresh = hdrs
            .get_all(header::IF_NONE_MATCH)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .any(|value| crate::media::etag_matches_if_none_match(value, etag_val));
        if fresh {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static(cache_control),
            );
            resp.headers_mut().insert(
                header::ETAG,
                HeaderValue::from_str(etag_val)
                    .map_err(|_| ApiError::internal("Invalid theme asset ETag"))?,
            );
            apply_svg_csp(mime, &mut resp);
            apply_font_cors(mime, &mut resp);
            return Ok(resp);
        }
    }
    let mut response = (
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, cache_control),
        ],
        bytes,
    )
        .into_response();
    if let Some(etag_val) = etag {
        response.headers_mut().insert(
            header::ETAG,
            HeaderValue::from_str(etag_val)
                .map_err(|_| ApiError::internal("Invalid theme asset ETag"))?,
        );
    }
    apply_svg_csp(mime, &mut response);
    apply_font_cors(mime, &mut response);
    Ok(response)
}

pub async fn readable_asset(
    State(db): State<sqlx::SqlitePool>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let Some((slug, path)) =
        opendash_core::package_storage::parse_readable_theme_asset_path(uri.path())
    else {
        return Ok(dev_asset_error(StatusCode::NOT_FOUND, "not_found"));
    };
    let Some(mime) = crate::theme::theme_asset_mime(path) else {
        return Ok(dev_asset_error(StatusCode::NOT_FOUND, "disallowed_type"));
    };
    let Ok(max_bytes) = crate::theme::theme_entry_cap_and_allowlist(path) else {
        return Ok(dev_asset_error(StatusCode::NOT_FOUND, "disallowed_type"));
    };
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global() {
        let dev_matches = dev.dev_theme_id() == Some(slug)
            || dev
                .dev_theme_root()
                .and_then(|r| r.file_name())
                .and_then(|n| n.to_str())
                == Some(slug);
        if dev_matches {
            return match dev.read_dev_theme_asset(path) {
                Ok(bytes) => build_theme_asset_response(mime, bytes, "no-store", None, None),
                Err(msg) => {
                    let lower = msg.to_ascii_lowercase();
                    let code = if lower.contains("symlink") || lower.contains("reparse") {
                        "symlink_blocked"
                    } else if lower.contains("giới hạn") || lower.contains("size") {
                        "too_large"
                    } else {
                        "not_found"
                    };
                    Ok(dev_asset_error(StatusCode::NOT_FOUND, code))
                }
            };
        }
    }
    let _guard = crate::package_fs::gate().read().await;
    let Some(_package) = packages::find_by_folder_slug(&db, "theme", slug)
        .await?
        .filter(|p| p.availability != "removed")
    else {
        return Ok(dev_asset_error(StatusCode::NOT_FOUND, "not_found"));
    };
    let bytes = match crate::package_fs::read_unhashed_theme_asset(&root.0, slug, path, max_bytes) {
        Ok(b) => b,
        Err(crate::package_fs::AssetReadError::Forbidden) => {
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "symlink_blocked"));
        }
        Err(crate::package_fs::AssetReadError::TooLarge) => {
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "too_large"));
        }
        Err(
            crate::package_fs::AssetReadError::NotFound | crate::package_fs::AssetReadError::Io,
        ) => {
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "not_found"));
        }
    };
    let etag = format!("\"{}\"", crate::package_fs::sha256_hex(&bytes));
    build_theme_asset_response(mime, bytes, "public, no-cache", Some(&etag), Some(&headers))
}

pub async fn legacy_asset(
    db: &sqlx::SqlitePool,
    root: &std::path::Path,
    digest: &str,
    path: &str,
) -> ApiResult<Response> {
    let site = root
        .parent()
        .ok_or_else(|| ApiError::internal("Missing site root"))?;
    if digest.starts_with("fallback-") {
        opendash_core::backup::validate_safe_relative_key(path).map_err(ApiError::bad_request)?;
        if !path.starts_with("assets/") {
            return Err(ApiError::not_found("Unknown fallback asset"));
        }
        let files = crate::builtin_themes::builtin_starter_theme_files();
        let (expected, _) = crate::storage::theme::compute_canonical_file_map_digest(&files);
        if digest != format!("fallback-{expected}") {
            return Err(ApiError::not_found("Unknown fallback digest"));
        }
        let bytes = files
            .get(path)
            .ok_or_else(|| ApiError::not_found("Unknown fallback asset"))?;
        let mime = crate::theme::theme_asset_mime(path)
            .ok_or_else(|| ApiError::not_found("Unknown fallback asset type"))?;
        let mut response = (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            bytes.clone(),
        )
            .into_response();
        apply_font_cors(mime, &mut response);
        return Ok(response);
    }
    if let Some(p) = packages::list(db, "theme")
        .await?
        .into_iter()
        .find(|p| p.content_digest.as_deref() == Some(digest))
    {
        return serve(db, root, &p.package_id, path, Some(digest), None, None).await;
    }
    let file = site.join("runtime/storage-aliases.json");
    if !file.exists() {
        return Err(ApiError::not_found("Unknown theme asset"));
    }
    let aliases: std::collections::BTreeMap<String, crate::storage_migration::ThemeAlias> =
        crate::package_fs::read_json(&file)?;
    let a = aliases
        .get(digest)
        .ok_or_else(|| ApiError::not_found("Unknown theme digest"))?;
    serve(db, root, &a.package_id, path, None, Some(&a.files), None).await
}
async fn serve(
    db: &sqlx::SqlitePool,
    root: &std::path::Path,
    id: &str,
    path: &str,
    digest: Option<&str>,
    alias: Option<&std::collections::BTreeMap<String, String>>,
    headers: Option<&HeaderMap>,
) -> ApiResult<Response> {
    opendash_core::backup::validate_safe_relative_key(path).map_err(ApiError::bad_request)?;
    let Some(mime) = crate::theme::theme_asset_mime(path) else {
        return Ok(dev_asset_error(StatusCode::NOT_FOUND, "disallowed_type"));
    };
    let Ok(max_bytes) = crate::theme::theme_entry_cap_and_allowlist(path) else {
        return Ok(dev_asset_error(StatusCode::NOT_FOUND, "disallowed_type"));
    };
    let _guard = crate::package_fs::gate().read().await;
    let p = packages::find(db, "theme", id)
        .await?
        .ok_or_else(|| ApiError::not_found("Theme not installed"))?;
    if p.availability == "removed" {
        return Err(ApiError::not_found("Theme unavailable"));
    }
    if alias.is_none()
        && let Some(ref slug) = p.folder_slug
        && crate::storage::theme::valid_folder_slug(slug)
    {
        // Live-editable folder themes resolve assets from disk without 410 digest/hash rejection.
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
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "disallowed_type"));
        }
        let bytes = match crate::package_fs::read_unhashed_theme_asset(root, slug, path, max_bytes)
        {
            Ok(b) => b,
            Err(crate::package_fs::AssetReadError::Forbidden) => {
                return Ok(dev_asset_error(StatusCode::NOT_FOUND, "symlink_blocked"));
            }
            Err(crate::package_fs::AssetReadError::TooLarge) => {
                return Ok(dev_asset_error(StatusCode::NOT_FOUND, "too_large"));
            }
            Err(
                crate::package_fs::AssetReadError::NotFound | crate::package_fs::AssetReadError::Io,
            ) => {
                return Ok(dev_asset_error(StatusCode::NOT_FOUND, "not_found"));
            }
        };
        let etag = format!("\"{}\"", crate::package_fs::sha256_hex(&bytes));
        return build_theme_asset_response(mime, bytes, "public, no-cache", Some(&etag), headers);
    }
    if p.availability != "ready" {
        return Err(ApiError::not_found("Theme unavailable"));
    }
    if digest.is_some_and(|d| p.content_digest.as_deref() != Some(d)) {
        return Ok((
            StatusCode::GONE,
            [(header::CACHE_CONTROL, "no-store")],
            "Theme asset cache expired",
        )
            .into_response());
    }
    let hashes: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&p.file_digests_json)?;
    let expected = alias
        .unwrap_or(&hashes)
        .get(path)
        .ok_or_else(|| ApiError::not_found("Asset not declared"))?;
    // Only declared asset files are public; templates, config and entrypoint JS remain private.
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
    if crate::package_fs::hash_file(&file)? != *expected {
        return Ok((
            StatusCode::GONE,
            [(header::CACHE_CONTROL, "no-store")],
            "Theme asset cache expired",
        )
            .into_response());
    }
    let bytes = std::fs::read(file).map_err(crate::package_fs::io_error)?;
    let cache_control = if digest.is_some() || alias.is_some() {
        "public, max-age=31536000, immutable"
    } else {
        "public, no-cache"
    };
    let etag = format!("\"{expected}\"");
    build_theme_asset_response(mime, bytes, cache_control, Some(&etag), headers)
}

fn apply_svg_csp(mime: &str, response: &mut Response) {
    if mime == "image/svg+xml" {
        response.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            axum::http::HeaderValue::from_static(
                "default-src 'none'; style-src 'unsafe-inline'; sandbox",
            ),
        );
    }
}

fn apply_font_cors(mime: &str, response: &mut Response) {
    if mime.starts_with("font/") {
        response.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            axum::http::HeaderValue::from_static("*"),
        );
    }
}
