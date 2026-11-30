//! Current package HTTP metadata and journaled update/delete endpoints.
use super::ThemeStoreRoot;
use crate::{
    auth::require_admin_with_csrf,
    error::{ApiError, ApiResult},
    operations::{AdmittedMutation, SiteCoordinator},
    plugin::PluginManager,
    storage::{package_installations as packages, storage_layout},
};
use axum::{
    Json,
    body::Bytes,
    extract::{Extension, Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};

#[derive(Debug, Serialize)]
pub struct PackageView {
    pub package_id: String,
    pub id_key: String,
    pub kind: String,
    pub folder_slug: Option<String>,
    pub version: String,
    pub source_origin: String,
    pub availability: String,
    pub error_code: Option<String>,
    pub install_generation: i64,
    pub content_digest: Option<String>,
    pub registered: bool,
    pub name: String,
    pub description: Option<String>,
    pub screenshot_url: Option<String>,
    pub hrefs: serde_json::Value,
}
pub fn view(p: packages::InstalledPackage, root: &Path) -> PackageView {
    let id_key = opendash_core::package_storage::id_key(&p.package_id);
    let manifest: serde_json::Value = serde_json::from_str(&p.manifest_json).unwrap_or_default();
    let base = root.join(p.folder_slug.as_deref().unwrap_or(""));
    let mut availability = p.availability;
    let mut error = p.error_code;
    if !base.is_dir() {
        availability = "missing".into();
        error = Some("files_missing".into());
    } else if let Ok(hashes) =
        serde_json::from_str::<std::collections::BTreeMap<String, String>>(&p.file_digests_json)
    {
        for (rel, hash) in hashes {
            if opendash_core::backup::validate_safe_relative_key(&rel).is_err()
                || crate::package_fs::hash_file(&base.join(rel)).ok().as_ref() != Some(&hash)
            {
                availability = "invalid".into();
                error = Some("integrity_changed".into());
                break;
            }
        }
    }
    let screenshot_url = manifest
        .get("screenshot")
        .and_then(|v| v.as_str())
        .map(|s| {
            format!(
                "/theme/package/{id_key}/{s}?v={}",
                p.content_digest.as_deref().unwrap_or("")
            )
        });
    PackageView {
        package_id: p.package_id.clone(),
        id_key: id_key.clone(),
        kind: p.kind.clone(),
        folder_slug: p.folder_slug,
        version: p.display_version,
        source_origin: p.source_origin,
        availability,
        error_code: error,
        install_generation: p.install_generation,
        content_digest: p.content_digest,
        registered: true,
        name: manifest
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&p.package_id)
            .into(),
        description: manifest
            .get("description")
            .and_then(|v| v.as_str())
            .map(str::to_owned),
        screenshot_url,
        hrefs: serde_json::json!({"package":format!("/api/admin/themes/package/{id_key}")}),
    }
}
pub fn retired() -> Response {
    (StatusCode::GONE,Json(serde_json::json!({"code":"package_revision_retired","message":"Package revision history has been retired. Refresh the installed package list.","refresh_url":"/api/admin/themes"}))).into_response()
}
pub fn generation(headers: &HeaderMap) -> ApiResult<i64> {
    let s = headers
        .get("if-match")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::precondition_required("Package If-Match is required"))?;
    s.trim_matches('"')
        .strip_prefix("pkg-")
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| ApiError::precondition_failed("Invalid package generation"))
}
#[derive(Deserialize, Default)]
pub struct PackageQuery {
    #[serde(default)]
    pub selection_version: Option<i64>,
}

pub async fn update_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    State(manager): State<Arc<PluginManager>>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(key): RoutePath<String>,
    headers: HeaderMap,
    bytes: Bytes,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let id = opendash_core::package_storage::decode_id_key(&key).map_err(ApiError::bad_request)?;
    let expected = generation(&headers)?;
    let pkg = crate::theme::parse_theme_zip(&bytes)
        .map_err(|_| ApiError::bad_request("Invalid theme ZIP"))?;
    if pkg.manifest.theme_id != id {
        return Err(ApiError::conflict(
            "Package ID does not match update target",
        ));
    }
    let old = packages::find(&db, "theme", &id)
        .await?
        .ok_or_else(|| ApiError::not_found("Theme not installed"))?;
    let draft = packages::theme_draft(
        &pkg,
        old.folder_slug
            .as_deref()
            .ok_or_else(|| ApiError::not_found("Theme not installed"))?,
        "zip",
    )?;
    let p = packages::publish(&db, &root.0, &draft, &pkg.files, Some(expected)).await?;
    manager.invalidate_active_theme_cache().await;
    Ok(Json(view(p, &root.0)).into_response())
}
pub async fn delete_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(key): RoutePath<String>,
    Query(query): Query<PackageQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let id = opendash_core::package_storage::decode_id_key(&key).map_err(ApiError::bad_request)?;
    let selected = crate::storage::theme::get_active_selection(&db).await?;
    let version = headers
        .get("x-theme-selection-version")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
        .or(query.selection_version)
        .ok_or_else(|| ApiError::precondition_required("Theme selection version required"))?;
    if selected.version != version {
        return Err(ApiError::precondition_failed("Theme selection changed"));
    }
    packages::delete(&db, &root.0, "theme", &id, generation(&headers)?, true).await?;
    Ok(Json(serde_json::json!({"deleted":true,"package_id":id,"data_preserved":true,"cleanup_pending":false})).into_response())
}
pub async fn unregister_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(key): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let id = opendash_core::package_storage::decode_id_key(&key).map_err(ApiError::bad_request)?;
    packages::delete(&db, &root.0, "theme", &id, generation(&headers)?, false).await?;
    Ok(
        Json(serde_json::json!({"unregistered":true,"files_preserved":true,"data_preserved":true}))
            .into_response(),
    )
}
pub async fn update_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(manager): State<Arc<PluginManager>>,
    RoutePath(id): RoutePath<String>,
    headers: HeaderMap,
    bytes: Bytes,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let expected = generation(&headers)?;
    let pkg = crate::plugin::PluginPackage::from_zip(&bytes, &wasmi::Engine::default())
        .map_err(ApiError::bad_request)?;
    if pkg.manifest.id != id {
        return Err(ApiError::conflict("Plugin ID does not match update target"));
    }
    let old = packages::find(&db, "plugin", &id)
        .await?
        .ok_or_else(|| ApiError::not_found("Plugin not installed"))?;
    let before = serde_json::to_value(
        opendash_core::plugin::PluginManifest::from_json_str(&old.manifest_json)
            .map_err(ApiError::bad_request)?,
    )?;
    let after = serde_json::to_value(&pkg.manifest)?;
    if before.get("permissions") != after.get("permissions") {
        return Err(ApiError::conflict(
            "Plugin permissions changed; uninstall and explicitly reinstall the reviewed package",
        ));
    }
    let files = packages::plugin_files(&pkg)?;
    let draft = packages::plugin_draft(
        &pkg,
        old.folder_slug
            .as_deref()
            .ok_or_else(|| ApiError::not_found("Plugin removed"))?,
        "zip",
        &files,
    )?;
    let p = packages::publish(
        &db,
        &coordinator.paths().plugins_dir(),
        &draft,
        &files,
        Some(expected),
    )
    .await?;
    manager.invalidate_cache().await;
    Ok(Json(view(p, &coordinator.paths().plugins_dir())).into_response())
}
#[derive(Deserialize, Default)]
pub struct DeletePluginQuery {
    #[serde(default)]
    pub delete_files: Option<bool>,
}
pub async fn delete_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(manager): State<Arc<PluginManager>>,
    RoutePath(id): RoutePath<String>,
    Query(query): Query<DeletePluginQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let cas = headers
        .get("if-match")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim_matches('"').parse().ok())
        .ok_or_else(|| ApiError::precondition_required("Plugin CAS required"))?;
    crate::storage::plugin::uninstall_plugin_with_files(
        &db,
        &coordinator.paths().plugins_dir(),
        &coordinator.paths().secrets_dir(),
        &id,
        cas,
        query.delete_files.unwrap_or(true),
    )
    .await?;
    manager.invalidate_cache().await;
    Ok(
        Json(serde_json::json!({"deleted":true,"package_id":id,"data_preserved":true}))
            .into_response(),
    )
}
pub async fn current_theme_list(db: &sqlx::SqlitePool, root: &Path) -> ApiResult<Response> {
    let current = packages::list(db, "theme").await?;
    let mut items: Vec<_> = current.into_iter().map(|p| view(p, root)).collect();
    for folder in crate::storage::theme::scan_folder_themes(root) {
        if items.iter().any(|p| p.package_id == folder.theme_id) {
            continue;
        }
        if let Some(manifest) = folder.manifest {
            let mut value = PackageView {
                package_id: manifest.theme_id.clone(),
                id_key: opendash_core::package_storage::id_key(&manifest.theme_id),
                kind: "theme".into(),
                folder_slug: Some(folder.slug),
                version: manifest.version,
                source_origin: "folder".into(),
                availability: "ready".into(),
                error_code: None,
                install_generation: 0,
                content_digest: Some(folder.revision_digest),
                registered: false,
                name: manifest.name,
                description: manifest.description,
                screenshot_url: None,
                hrefs: serde_json::json!({}),
            };
            value.hrefs = serde_json::json!({"activate":"/api/admin/themes/active"});
            items.push(value);
        }
    }
    let selected = crate::storage::theme::get_active_selection(db).await?;
    Ok(Json(serde_json::json!({"items":items,"active":{"theme_id":selected.theme_id,"selection_version":selected.version},"storage_format":2})).into_response())
}
