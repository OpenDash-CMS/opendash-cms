use super::{ThemeStoreRoot, package_lifecycle::view};
use crate::l10n::host_extractors::{HostPath, HostQuery};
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
    HostPath((key, path)): HostPath<(String, String)>,
    HostQuery(q): HostQuery<AssetQuery>,
) -> ApiResult<Response> {
    let id = opendash_core::package_storage::decode_id_key(&key).map_err(ApiError::bad_request)?;
    serve(&db, &root.0, &id, &path, q.v.as_deref(), None).await
}
pub async fn readable_asset(
    State(db): State<sqlx::SqlitePool>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let not_found =
        || (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")]).into_response();
    let Some((slug, path)) =
        opendash_core::package_storage::parse_readable_theme_asset_path(uri.path())
    else {
        return Ok(not_found());
    };
    let Some(mime) = crate::theme::theme_asset_mime(path) else {
        return Ok(not_found());
    };
    let max_bytes =
        crate::theme::theme_entry_cap_and_allowlist(path).map_err(ApiError::bad_request)?;
    let _guard = crate::package_fs::gate().read().await;
    let Some(package) = packages::find_by_folder_slug(&db, "theme", slug)
        .await?
        .filter(|p| p.availability == "ready")
    else {
        return Ok(not_found());
    };
    let hashes: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&package.file_digests_json)?;
    let Some(expected) = hashes.get(path) else {
        return Ok(not_found());
    };
    let Some(bytes) =
        crate::package_fs::read_verified_package_asset(&root.0, slug, path, expected, max_bytes)
    else {
        return Ok(not_found());
    };
    let etag = format!("\"{expected}\"");
    let fresh = headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| crate::media::etag_matches_if_none_match(value, &etag));
    let mut response = if fresh {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        (
            [
                (header::CONTENT_TYPE, mime),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            bytes,
        )
            .into_response()
    };
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, no-cache"),
    );
    response.headers_mut().insert(
        header::ETAG,
        HeaderValue::from_str(&etag).map_err(|_| ApiError::internal("Invalid theme asset ETag"))?,
    );
    apply_svg_csp(mime, &mut response);
    apply_font_cors(mime, &mut response);
    Ok(response)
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
        return serve(db, root, &p.package_id, path, Some(digest), None).await;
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
    serve(db, root, &a.package_id, path, None, Some(&a.files)).await
}
async fn serve(
    db: &sqlx::SqlitePool,
    root: &std::path::Path,
    id: &str,
    path: &str,
    digest: Option<&str>,
    alias: Option<&std::collections::BTreeMap<String, String>>,
) -> ApiResult<Response> {
    opendash_core::backup::validate_safe_relative_key(path).map_err(ApiError::bad_request)?;
    let mime = crate::theme::theme_asset_mime(path)
        .ok_or_else(|| ApiError::not_found("Unknown theme asset"))?;
    let _guard = crate::package_fs::gate().read().await;
    let p = packages::find(db, "theme", id)
        .await?
        .ok_or_else(|| ApiError::not_found("Theme not installed"))?;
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
    let mut response = (
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CACHE_CONTROL,
                if digest.is_some() || alias.is_some() {
                    "public, max-age=31536000, immutable"
                } else {
                    "public, no-cache"
                },
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response();
    apply_svg_csp(mime, &mut response);
    apply_font_cors(mime, &mut response);
    Ok(response)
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
