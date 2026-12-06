use super::*;
use crate::l10n::host_extractors::{HostBytes, HostPath, HostQuery};

pub(crate) async fn maybe_spawn_projection_recompute(
    db: &SqlitePool,
    plugins: &PluginManager,
    hooks: &Arc<HookDispatcher>,
    coordinator: &Arc<crate::operations::SiteCoordinator>,
    plugin_id: &str,
) {
    let Some(manifest) = plugins.cached_plugin_manifest(plugin_id).await else {
        return;
    };
    if manifest
        .filters
        .iter()
        .chain(manifest.hooks.iter())
        .any(|h| {
            matches!(
                h.core_event(),
                Some(
                    opendash_core::hooks::HookEvent::FilterSeoHead
                        | opendash_core::hooks::HookEvent::FilterEntryView
                )
            )
        })
    {
        let _handle =
            crate::storage::plugin_projections::spawn_recompute_plugin_projections_batched(
                db.clone(),
                Arc::clone(hooks),
                Arc::clone(coordinator),
                plugin_id.to_owned(),
                coordinator.maintenance_cancel_rx(),
                coordinator.shutdown_rx(),
            )
            .await;
    }
}

pub async fn plugin_install(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    State(hooks): State<Arc<HookDispatcher>>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    headers: HeaderMap,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    if !is_valid_zip_content_type(content_type, false) {
        return Err(ApiError::bad_request("Content-Type phải là file ZIP."));
    }

    let summary = plugins
        .install_plugin_checked(&bytes)
        .await
        .map_err(map_plugin_storage_err)?;
    *content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&db).await?;
    if summary.enabled {
        maybe_spawn_projection_recompute(&db, &plugins, &hooks, &coordinator, &summary.id).await;
    }
    let _ = crate::l10n::CatalogRegistry::global()
        .reload_site_with_active_packages(&db, coordinator.paths())
        .await;
    let value = crate::routes::themes::package_lifecycle::extend_plugin_view(
        &db,
        &coordinator.paths().plugins_dir(),
        &summary,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(value)).into_response())
}

pub async fn plugin_list(
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let _session = require_admin(&headers, &db).await?;
    let list = plugins.list_plugins().await.map_err(ApiError::internal)?;
    if crate::storage::storage_layout::is_calendar(&db).await? {
        let root = crate::paths::SitePaths::from_env()
            .map_err(|_| ApiError::internal("Site root unavailable"))?
            .plugins_dir();
        let mut items = Vec::new();
        for item in list {
            items.push(
                crate::routes::themes::package_lifecycle::extend_plugin_view(&db, &root, &item)
                    .await?,
            );
        }
        return Ok(Json(items).into_response());
    }
    Ok(Json(list).into_response())
}

pub async fn plugin_run(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;

    let input_val: Value = if bytes.is_empty() {
        serde_json::json!({})
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => {
                return Ok(crate::l10n::error_policy::core_json_error(
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({
                            "success": false,
                            "data": null,
                            "error": format!("Dữ liệu đầu vào không phải JSON hợp lệ: {e}"),
                            "code": "invalid_input",
                            "correlation_id": ""
                        })),
                    )
                        .into_response(),
                    vec!["/error".to_owned()],
                ));
            }
        }
    };

    match hooks.dispatch_plugin_run(&id, input_val).await {
        Ok(resp) => Ok((StatusCode::OK, Json(resp)).into_response()),
        Err((status, resp)) => Ok(crate::l10n::error_policy::plugin_error_response(
            (status, Json(&resp)).into_response(),
            resp.code.as_deref(),
            resp.core_origin,
        )),
    }
}

pub async fn plugin_disable(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    State(hooks): State<Arc<HookDispatcher>>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;

    let expected_cas = parse_optional_if_match(&headers)?;
    let next_cas = plugins
        .disable_plugin_cas(&id, expected_cas)
        .await
        .map_err(map_plugin_storage_err)?;
    *content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&db).await?;
    let _ = crate::l10n::CatalogRegistry::global()
        .reload_site_with_active_packages(&db, coordinator.paths())
        .await;
    hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event: opendash_core::hooks::HookEvent::PluginAfterDisable,
        principal: opendash_core::hooks::ExecutionPrincipal::Admin,
        locale: None,
        type_key: None,
        payload: serde_json::json!({
            "plugin_id": &id,
            "cas_version": next_cas,
        }),
        dispatch_depth: 0,
        lease,
    });
    let summary = plugins
        .get_plugin(&id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Plugin not installed"))?;
    let mut body = crate::routes::themes::package_lifecycle::extend_plugin_view(
        &db,
        &coordinator.paths().plugins_dir(),
        &summary,
    )
    .await?;
    body["message"] = serde_json::json!("Plugin deactivated.");
    body["cas_version"] = serde_json::json!(next_cas);
    Ok(Json(body).into_response())
}

pub async fn plugin_enable(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    State(hooks): State<Arc<HookDispatcher>>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;

    let expected_cas = parse_optional_if_match(&headers)?;
    let next_cas = match plugins.enable_plugin_cas(&id, expected_cas).await {
        Ok(cas) => cas,
        Err(crate::storage::plugin::PluginStorageError::NotFound(_)) => {
            let plugins_root = coordinator.paths().site_root().join("plugins");
            let found = crate::storage::plugin::scan_folder_plugins(&plugins_root)
                .into_iter()
                .find(|f| f.slug == id || f.manifest.as_ref().is_some_and(|m| m.id == id));
            if let Some(folder) = found {
                crate::storage::plugin::activate_folder_plugin(
                    &db,
                    &plugins_root,
                    &folder.slug,
                    true,
                )
                .await
                .map_err(ApiError::unprocessable)?;
                plugins.invalidate_cache().await;
                plugins
                    .get_plugin(&id)
                    .await
                    .map_err(ApiError::internal)?
                    .ok_or_else(|| ApiError::not_found("Plugin not installed"))?
                    .cas_version
            } else {
                return Err(ApiError::not_found("Không tìm thấy plugin."));
            }
        }
        Err(err) => return Err(map_plugin_storage_err(err)),
    };
    *content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&db).await?;
    maybe_spawn_projection_recompute(&db, &plugins, &hooks, &coordinator, &id).await;
    let _ = crate::l10n::CatalogRegistry::global()
        .reload_site_with_active_packages(&db, coordinator.paths())
        .await;
    hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event: opendash_core::hooks::HookEvent::PluginAfterEnable,
        principal: opendash_core::hooks::ExecutionPrincipal::Admin,
        locale: None,
        type_key: None,
        payload: serde_json::json!({
            "plugin_id": &id,
            "cas_version": next_cas,
        }),
        dispatch_depth: 0,
        lease,
    });
    let summary = plugins
        .get_plugin(&id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Plugin not installed"))?;
    let mut body = crate::routes::themes::package_lifecycle::extend_plugin_view(
        &db,
        &coordinator.paths().plugins_dir(),
        &summary,
    )
    .await?;
    body["message"] = serde_json::json!("Plugin activated.");
    body["cas_version"] = serde_json::json!(next_cas);
    Ok(Json(body).into_response())
}

pub(super) fn parse_optional_if_match(headers: &HeaderMap) -> ApiResult<Option<i64>> {
    let Some(raw) = headers.get(header::IF_MATCH) else {
        return Ok(None);
    };
    let s = raw
        .to_str()
        .map_err(|_| ApiError::bad_request("Header If-Match không hợp lệ."))?
        .trim()
        .trim_matches('"');
    let parsed = s
        .parse::<i64>()
        .map_err(|_| ApiError::bad_request("Header If-Match phải là số nguyên."))?;
    Ok(Some(parsed))
}

pub(super) fn parse_required_cas_if_match(headers: &HeaderMap) -> ApiResult<i64> {
    let raw = headers.get(header::IF_MATCH).ok_or_else(|| {
        ApiError::precondition_required("The If-Match header is required for this operation.")
    })?;
    let s = raw
        .to_str()
        .map_err(|_| ApiError::bad_request("Header If-Match không hợp lệ."))?
        .trim()
        .trim_matches('"');
    let s = s.strip_prefix('v').unwrap_or(s);
    s.parse::<i64>()
        .map_err(|_| ApiError::bad_request("The If-Match header must be a valid version number."))
}

#[derive(serde::Deserialize, Default)]
pub struct PluginDeleteQuery {
    #[serde(default)]
    pub delete_files: bool,
    #[serde(default)]
    pub purge_data: bool,
}

pub async fn plugin_delete(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostQuery(query): HostQuery<PluginDeleteQuery>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let plugins_root = coordinator.paths().site_root().join("plugins");
    let secrets_dir = coordinator.paths().secrets_dir();
    let expected_cas = parse_required_cas_if_match(&headers)?;
    crate::storage::plugin::uninstall_plugin_with_files(
        &db,
        &plugins_root,
        &secrets_dir,
        &id,
        expected_cas,
        query.delete_files,
    )
    .await?;
    plugins.invalidate_cache().await;
    if query.purge_data {
        let _ = plugins.plugin_db().purge_plugin_db(&id).await?;
    } else {
        plugins.plugin_db().evict_plugin(&id).await;
    }
    *content_registry.write().await =
        crate::storage::content::load_content_type_catalog(&db).await?;
    let _ = crate::l10n::CatalogRegistry::global()
        .reload_site_with_active_packages(&db, coordinator.paths())
        .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(super) fn contains_disallowed_markup(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains('<') || lower.contains('>') || lower.contains("javascript:")
}
