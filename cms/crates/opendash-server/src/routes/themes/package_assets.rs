use super::ThemeStoreRoot;
use crate::{
    error::{ApiError, ApiResult},
    storage::{
        package_installations as packages,
        theme::{ThemeAssetResolution, resolve_theme_package_asset},
    },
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
    serve(&db, &root.0, &id, &path, q.v.as_deref(), Some(&headers)).await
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
    let registered = packages::find_by_folder_slug(&db, "theme", slug)
        .await?
        .filter(|p| p.availability != "removed");
    if registered.is_none() {
        let Some(scanned) = crate::storage::theme::scan_folder_themes(&root.0)
            .into_iter()
            .find(|f| f.slug == slug)
        else {
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "not_found"));
        };
        let Some(manifest) = scanned.manifest else {
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "not_found"));
        };
        let allowed = path.starts_with("assets/")
            || manifest.assets.iter().any(|a| a == path)
            || manifest.screenshot.as_deref() == Some(path);
        if !allowed {
            return Ok(dev_asset_error(StatusCode::NOT_FOUND, "disallowed_type"));
        }
    }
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

fn theme_asset_resolution_response(
    resolution: ThemeAssetResolution,
    headers: Option<&HeaderMap>,
) -> ApiResult<Response> {
    match resolution {
        ThemeAssetResolution::Asset {
            mime,
            bytes,
            cache_control,
            etag,
        } => build_theme_asset_response(mime, bytes, cache_control, etag.as_deref(), headers),
        ThemeAssetResolution::GoneCacheExpired => Ok((
            StatusCode::GONE,
            [(header::CACHE_CONTROL, "no-store")],
            "Theme asset cache expired",
        )
            .into_response()),
        ThemeAssetResolution::NotFoundCode(code) => {
            Ok(dev_asset_error(StatusCode::NOT_FOUND, code))
        }
    }
}

async fn serve(
    db: &sqlx::SqlitePool,
    root: &std::path::Path,
    id: &str,
    path: &str,
    digest: Option<&str>,
    headers: Option<&HeaderMap>,
) -> ApiResult<Response> {
    let resolution = resolve_theme_package_asset(db, root, id, path, digest).await?;
    theme_asset_resolution_response(resolution, headers)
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
