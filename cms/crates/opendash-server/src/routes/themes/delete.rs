use super::*;
use crate::l10n::host_extractors::{HostPath, HostQuery};

#[derive(Debug, Default, serde::Deserialize)]
pub struct DeleteThemeQuery {
    #[serde(default)]
    pub delete_files: bool,
}

pub async fn theme_delete(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    HostPath(theme_id): HostPath<String>,
    HostQuery(query): HostQuery<DeleteThemeQuery>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let expected_version = parse_version(&headers)?;
    let res = theme::delete_theme_or_folder(
        &db,
        &themes_root.0,
        &coordinator.paths().secrets_dir(),
        &theme_id,
        expected_version,
        query.delete_files,
    )
    .await?;
    *content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&db).await?;
    crate::cache::SiteCacheEpoch::global().bump();
    let _ = crate::l10n::CatalogRegistry::global()
        .reload_site_with_active_packages(&db, coordinator.paths())
        .await;
    Ok(Json(res).into_response())
}

pub async fn theme_revision_delete(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    HostPath((theme_id, revision_id)): HostPath<(String, String)>,
    HostQuery(query): HostQuery<DeleteThemeQuery>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    if crate::storage::storage_layout::is_calendar(&db).await? {
        return Ok(super::package_lifecycle::retired());
    }
    let expected_version = parse_version(&headers)?;
    theme::delete_theme_revision(
        &db,
        &themes_root.0,
        &coordinator.paths().secrets_dir(),
        Some(&theme_id),
        &revision_id,
        expected_version,
        query.delete_files,
    )
    .await?;
    *content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&db).await?;
    crate::cache::SiteCacheEpoch::global().bump();
    let _ = crate::l10n::CatalogRegistry::global()
        .reload_site_with_active_packages(&db, coordinator.paths())
        .await;
    let list = theme::list_with_folders(&db, Some(&themes_root.0)).await?;
    Ok((
        [(header::ETAG, format!("\"v{}\"", list.version))],
        Json(list),
    )
        .into_response())
}
