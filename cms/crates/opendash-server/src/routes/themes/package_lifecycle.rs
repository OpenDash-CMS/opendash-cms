//! Current package HTTP metadata and journaled update/delete endpoints.
use super::ThemeStoreRoot;
use crate::l10n::host_extractors::{HostBytes, HostQuery};
use crate::{
    auth::require_admin_with_csrf,
    error::{ApiError, ApiResult},
    operations::{AdmittedMutation, SiteCoordinator},
    plugin::PluginManager,
    storage::{package_installations as packages, storage_layout},
};
use axum::{
    Json,
    extract::{Extension, Path as RoutePath, State},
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
    pub cleanup_pending: bool,
    pub name: String,
    pub description: Option<String>,
    pub screenshot_url: Option<String>,
    pub hrefs: serde_json::Value,
}
pub fn view(p: packages::InstalledPackage, root: &Path) -> PackageView {
    let id_key = opendash_core::package_storage::id_key(&p.package_id);
    let cleanup_pending = opendash_core::backup::is_valid_sha256_hex(&p.last_transaction_id)
        && root
            .join(".staging")
            .join(&p.last_transaction_id)
            .join("journal.json")
            .is_file();
    let package_href = if p.kind == "theme" {
        format!("/api/admin/themes/package/{id_key}")
    } else {
        format!("/api/admin/plugins/{}/package", p.package_id)
    };
    let base = p.folder_slug.as_deref().map(|slug| root.join(slug));
    let live_manifest: serde_json::Value = if p.kind == "theme"
        && let Some(ref dir) = base
    {
        std::fs::read_to_string(dir.join("theme.json"))
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_else(|| serde_json::from_str(&p.manifest_json).unwrap_or_default())
    } else {
        serde_json::from_str(&p.manifest_json).unwrap_or_default()
    };
    let manifest = live_manifest;
    let live_version = if p.kind == "theme" {
        manifest
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| p.display_version.clone())
    } else {
        p.display_version.clone()
    };
    let mut availability = p.availability;
    let mut error = p.error_code;
    if let Some(ref dir) = base {
        if !dir.is_dir() {
            availability = "missing".into();
            error = Some("files_missing".into());
        } else if p.kind == "theme" {
            if crate::secrets::ensure_no_reparse_or_symlink(dir).is_err()
                || !dir.join("theme.json").is_file()
            {
                availability = "invalid".into();
                error = Some("theme_manifest_missing".into());
            }
        } else if let Ok(hashes) =
            serde_json::from_str::<std::collections::BTreeMap<String, String>>(&p.file_digests_json)
        {
            for (rel, hash) in hashes {
                if opendash_core::backup::validate_safe_relative_key(&rel).is_err()
                    || crate::package_fs::hash_file(&dir.join(rel)).ok().as_ref() != Some(&hash)
                {
                    availability = "invalid".into();
                    error = Some("integrity_changed".into());
                    break;
                }
            }
        }
    } else {
        availability = "missing".into();
        error = Some("files_missing".into());
    }
    let screenshot_rel = manifest
        .get("screenshot")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .or_else(|| {
            base.as_ref().and_then(|dir| {
                [
                    "assets/screenshot.png",
                    "assets/screenshot.jpg",
                    "assets/screenshot.jpeg",
                    "assets/screenshot.webp",
                ]
                .into_iter()
                .find(|candidate| dir.join(candidate).is_file())
                .map(str::to_owned)
            })
        });
    let screenshot_url = screenshot_rel.as_deref().and_then(|asset| {
        if availability != "ready" {
            return None;
        }
        opendash_core::package_storage::readable_theme_asset_url(p.folder_slug.as_deref()?, asset)
    });
    PackageView {
        package_id: p.package_id.clone(),
        id_key: id_key.clone(),
        kind: p.kind.clone(),
        folder_slug: p.folder_slug,
        version: live_version,
        source_origin: p.source_origin,
        availability,
        error_code: error,
        install_generation: p.install_generation,
        content_digest: p.content_digest,
        registered: true,
        cleanup_pending,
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
        hrefs: serde_json::json!({"package":package_href}),
    }
}
pub fn retired() -> Response {
    crate::l10n::error_policy::core_json_error((StatusCode::GONE,Json(serde_json::json!({"code":"package_revision_retired","message":"Package revision history has been retired. Refresh the installed package list.","refresh_url":"/api/admin/themes"}))).into_response(), vec!["/message".to_owned()])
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
    HostBytes(bytes): HostBytes,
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
    Ok((super::headers(None), Json(view(p, &root.0))).into_response())
}
pub async fn delete_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(key): RoutePath<String>,
    HostQuery(query): HostQuery<PackageQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let id = opendash_core::package_storage::decode_id_key(&key).map_err(ApiError::bad_request)?;
    let version = headers
        .get("x-theme-selection-version")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
        .or(query.selection_version)
        .ok_or_else(|| ApiError::precondition_required("Theme selection version required"))?;
    let cleanup_pending = packages::delete_with_preconditions(
        &db,
        &root.0,
        "theme",
        &id,
        packages::DeletePreconditions {
            generation: generation(&headers)?,
            selection_version: Some(version),
            plugin_cas: None,
        },
        true,
    )
    .await?;
    Ok(Json(serde_json::json!({"deleted":true,"package_id":id,"data_preserved":true,"cleanup_pending":cleanup_pending})).into_response())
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
    let version = headers
        .get("x-theme-selection-version")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| ApiError::precondition_required("Theme selection version required"))?;
    packages::delete_with_preconditions(
        &db,
        &root.0,
        "theme",
        &id,
        packages::DeletePreconditions {
            generation: generation(&headers)?,
            selection_version: Some(version),
            plugin_cas: None,
        },
        false,
    )
    .await?;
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
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let expected = generation(&headers)?;
    let pkg = crate::plugin::PluginPackage::from_zip_default_engine(&bytes)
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
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((
        super::headers(None),
        Json(view(p, &coordinator.paths().plugins_dir())),
    )
        .into_response())
}
#[derive(Deserialize, Default)]
pub struct DeletePluginQuery {
    #[serde(default)]
    pub delete_files: Option<bool>,
    #[serde(default)]
    pub purge_data: Option<bool>,
}
pub async fn delete_plugin(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<sqlx::SqlitePool>,
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(manager): State<Arc<PluginManager>>,
    RoutePath(id): RoutePath<String>,
    HostQuery(query): HostQuery<DeletePluginQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let cas = headers
        .get("if-match")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim_matches('"').parse().ok())
        .ok_or_else(|| ApiError::precondition_required("Plugin CAS required"))?;
    let result = crate::storage::plugin::uninstall_plugin_with_files(
        &db,
        &coordinator.paths().plugins_dir(),
        &coordinator.paths().secrets_dir(),
        &id,
        cas,
        query.delete_files.unwrap_or(true),
    )
    .await?;
    manager.invalidate_cache().await;
    crate::cache::SiteCacheEpoch::global().bump();
    let purge_data = query.purge_data.unwrap_or(false) && query.delete_files != Some(false);
    if purge_data {
        let _ = manager.plugin_db().purge_plugin_db(&id).await?;
    } else {
        manager.plugin_db().evict_plugin(&id).await;
    }
    let data_preserved = !purge_data;
    let mut response=Json(if query.delete_files==Some(false) {
        serde_json::json!({"unregistered":true,"package_id":id,"files_preserved":true,"data_preserved":true,"cleanup_pending":result.cleanup_pending})
    } else {serde_json::json!({"deleted":true,"package_id":id,"data_preserved":data_preserved,"cleanup_pending":result.cleanup_pending})}).into_response();
    if query.delete_files == Some(false) {
        response
            .headers_mut()
            .insert("deprecation", axum::http::HeaderValue::from_static("true"));
    }
    Ok(response)
}
pub async fn unregister_plugin(
    lease: AdmittedMutation,
    db: State<sqlx::SqlitePool>,
    coordinator: State<Arc<SiteCoordinator>>,
    manager: State<Arc<PluginManager>>,
    id: RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db.0).await?;
    let mut response = delete_plugin(
        lease,
        db,
        coordinator,
        manager,
        id,
        HostQuery(DeletePluginQuery {
            delete_files: Some(false),
            purge_data: Some(false),
        }),
        headers,
    )
    .await?;
    response.headers_mut().remove("deprecation");
    Ok(response)
}

pub async fn extend_plugin_view(
    db: &sqlx::SqlitePool,
    root: &Path,
    summary: &crate::plugin::PluginSummary,
) -> ApiResult<serde_json::Value> {
    let mut value = serde_json::to_value(summary)?;
    if !storage_layout::is_calendar(db).await? {
        return Ok(value);
    }
    let current = packages::find(db, "plugin", &summary.id)
        .await?
        .filter(|p| p.availability != "removed");
    let metadata = if let Some(p) = current {
        if let Ok((_, assets)) =
            opendash_core::plugin::PluginManifest::from_json_with_package_assets(&p.manifest_json)
            && !assets.is_empty()
        {
            value["public_assets"] = serde_json::to_value(assets)?;
        }
        serde_json::to_value(view(p, root))?
    } else {
        let folder = crate::storage::plugin::scan_folder_plugins(root)
            .into_iter()
            .find(|p| {
                p.manifest
                    .as_ref()
                    .map_or(p.slug == summary.id, |m| m.id == summary.id)
            });
        let (slug, ready) = folder
            .map(|f| {
                if !f.public_assets.is_empty() {
                    value["public_assets"] = serde_json::json!(f.public_assets);
                }
                (Some(f.slug), f.manifest.is_some())
            })
            .unwrap_or((None, false));
        serde_json::json!({"package_id":summary.id,"id_key":opendash_core::package_storage::id_key(&summary.id),"kind":"plugin","folder_slug":slug,"version":summary.version,"source_origin":"folder","availability":if ready {"ready"}else{"invalid"},"error_code":if ready {None}else{Some("manifest_invalid")},"install_generation":0,"content_digest":null,"registered":false,"cleanup_pending":false,"hrefs":if ready {serde_json::json!({"enable":format!("/api/admin/plugins/{}/enable",summary.id)})}else{serde_json::json!({})}})
    };
    for (key, val) in metadata.as_object().into_iter().flatten() {
        value[key] = val.clone();
    }
    Ok(value)
}

pub async fn current_theme_list(db: &sqlx::SqlitePool, root: &Path) -> ApiResult<Response> {
    let current = packages::list(db, "theme").await?;
    let mut items: Vec<_> = current.into_iter().map(|p| view(p, root)).collect();
    for folder in crate::storage::theme::scan_folder_themes(root) {
        if items.iter().any(|p| p.package_id == folder.theme_id) {
            continue;
        }
        let folder_slug = folder.slug.clone();
        if let Some(manifest) = folder.manifest {
            let screenshot_url = manifest.screenshot.as_deref().and_then(|asset| {
                opendash_core::package_storage::readable_theme_asset_url(&folder_slug, asset)
            });
            let mut value = PackageView {
                package_id: manifest.theme_id.clone(),
                id_key: opendash_core::package_storage::id_key(&manifest.theme_id),
                kind: "theme".into(),
                folder_slug: Some(folder_slug),
                version: manifest.version,
                source_origin: "folder".into(),
                availability: "ready".into(),
                error_code: None,
                install_generation: 0,
                content_digest: Some(folder.revision_digest),
                registered: false,
                cleanup_pending: false,
                name: manifest.name,
                description: manifest.description,
                screenshot_url,
                hrefs: serde_json::json!({}),
            };
            value.hrefs = serde_json::json!({"activate":"/api/admin/themes/active"});
            items.push(value);
        }
    }
    let selected = crate::storage::theme::get_active_selection(db).await?;
    Ok((super::headers(Some(selected.version)),Json(serde_json::json!({"items":items,"active":{"theme_id":selected.theme_id,"selection_version":selected.version},"storage_format":2}))).into_response())
}
