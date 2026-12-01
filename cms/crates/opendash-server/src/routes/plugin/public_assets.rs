//! Public delivery and authenticated detail for declared plugin assets.
use std::{collections::BTreeMap, path::Path};

use axum::{
    Json,
    extract::{Path as RoutePath, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::plugin::{
    PluginManifest, parse_public_asset_path, public_asset_href, public_asset_mime,
};
use sqlx::SqlitePool;

use crate::{
    auth::require_admin,
    error::{ApiError, ApiResult},
    state::AppState,
    storage::package_installations::{self as packages, InstalledPackage},
};

pub(crate) async fn serve(
    db: &SqlitePool,
    root: &Path,
    manager: &crate::plugin::PluginManager,
    path: &str,
    method: &Method,
    headers: &HeaderMap,
) -> ApiResult<Option<Response>> {
    let Some((slug, relative_path)) = parse_public_asset_path(path) else {
        return Ok(None);
    };
    let not_found =
        || Some((StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")]).into_response());
    let _guard = crate::package_fs::gate().read().await;
    let Some(package) = packages::find_by_folder_slug(db, "plugin", slug).await? else {
        return Ok(not_found());
    };
    let Ok((manifest, declared)) =
        PluginManifest::from_json_with_package_assets(&package.manifest_json)
    else {
        return Ok(not_found());
    };
    if manifest.id != package.package_id
        || !declared.iter().any(|item| item == relative_path)
        || !enabled_package(db, manager, &package).await?
    {
        return Ok(not_found());
    }
    let Some((expected, bytes)) = verified_asset(root, &package, relative_path) else {
        return Ok(not_found());
    };
    let mime = public_asset_mime(relative_path).expect("verified plugin asset MIME");
    let etag = format!("\"{expected}\"");
    let fresh = headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| crate::media::etag_matches_if_none_match(value, &etag));
    let mut response = if fresh {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        let content_length = bytes.len();
        let body = if method == Method::HEAD {
            Vec::new()
        } else {
            bytes
        };
        (
            [
                (header::CONTENT_TYPE, mime.to_owned()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
                (header::CONTENT_LENGTH, content_length.to_string()),
            ],
            body,
        )
            .into_response()
    };
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, no-cache"),
    );
    response.headers_mut().insert(
        header::ETAG,
        HeaderValue::from_str(&etag)
            .map_err(|_| ApiError::internal("Invalid plugin asset ETag"))?,
    );
    Ok(Some(response))
}

async fn enabled_package(
    db: &SqlitePool,
    manager: &crate::plugin::PluginManager,
    package: &InstalledPackage,
) -> ApiResult<bool> {
    if manager.is_safe_mode() || package.availability != "ready" {
        return Ok(false);
    }
    let mut conn = db.acquire().await?;
    Ok(crate::storage::plugin::is_plugin_generation_active(
        &mut conn,
        &package.package_id,
        package.install_generation,
    )
    .await?)
}

fn verified_asset(
    root: &Path,
    package: &InstalledPackage,
    path: &str,
) -> Option<(String, Vec<u8>)> {
    let slug = package.folder_slug.as_deref()?;
    let max_bytes = crate::plugin::package::public_asset_max_bytes(path)?;
    let hashes: BTreeMap<String, String> = serde_json::from_str(&package.file_digests_json).ok()?;
    let expected = hashes.get(path)?;
    let bytes =
        crate::package_fs::read_verified_package_asset(root, slug, path, expected, max_bytes)?;
    Some((expected.clone(), bytes))
}

pub async fn plugin_detail(
    State(state): State<AppState>,
    RoutePath(id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let root = state.coordinator.paths().plugins_dir();
    let _guard = crate::package_fs::gate().read().await;
    let summary = state
        .plugin_manager
        .get_plugin(&id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Plugin not installed"))?;
    let mut body =
        crate::routes::themes::package_lifecycle::extend_plugin_view(&state.db, &root, &summary)
            .await?;
    if crate::storage::storage_layout::is_calendar(&state.db).await?
        && let Some(package) = packages::find(&state.db, "plugin", &id).await?
        && let Some(slug) = &package.folder_slug
        && let Ok((manifest, paths)) =
            PluginManifest::from_json_with_package_assets(&package.manifest_json)
        && manifest.id == package.package_id
        && !paths.is_empty()
    {
        let enabled = enabled_package(&state.db, &state.plugin_manager, &package).await?;
        let mut links = Vec::with_capacity(paths.len());
        for path in paths {
            let Some(href) = public_asset_href(slug, &path) else {
                continue;
            };
            let conflict = route_conflicts(&state.db, &href).await?;
            let href = (enabled && !conflict && verified_asset(&root, &package, &path).is_some())
                .then_some(href);
            links.push(serde_json::json!({
                "path": path,
                "href": href,
                "error_code": conflict.then_some("route_conflict"),
            }));
        }
        body["public_asset_links"] = serde_json::to_value(links)?;
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response())
}

async fn route_conflicts(db: &SqlitePool, href: &str) -> ApiResult<bool> {
    if crate::storage::permalinks::resolve_public_path(db, href)
        .await?
        .is_some()
    {
        return Ok(true);
    }
    Ok(
        crate::storage::redirects::find_active_manual_redirect(db, href)
            .await
            .map_err(|_| ApiError::internal("Could not check plugin asset redirect conflict"))?
            .is_some(),
    )
}
