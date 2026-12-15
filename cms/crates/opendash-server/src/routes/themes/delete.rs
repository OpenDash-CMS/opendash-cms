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
    State(_coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    State(_content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    Extension(_themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    HostPath((_theme_id, _revision_id)): HostPath<(String, String)>,
    HostQuery(_query): HostQuery<DeleteThemeQuery>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    Ok(super::package_lifecycle::retired())
}
