use super::*;
use crate::l10n::host_extractors::HostBytes;

pub async fn theme_install(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    require_admin_with_csrf(&request_headers, &db).await?;
    let content_type = request_headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    if !is_valid_zip_content_type(content_type, true) {
        return Err(ApiError::unsupported_media_type("Cần gói application/zip."));
    }

    let pkg = parse_theme_zip(&bytes).map_err(map_v2_zip_error)?;
    if crate::storage::storage_layout::is_calendar(&db).await?
        && crate::storage::package_installations::find(&db, "theme", &pkg.manifest.theme_id)
            .await?
            .is_some_and(|p| p.availability != "removed")
    {
        return Err(ApiError::conflict("package_already_installed"));
    }
    crate::storage::settings::parse_theme_options_schema(&pkg.manifest_json)
        .map_err(ApiError::bad_request)?;
    let provenance_json = serde_json::json!({
        "source": "admin_upload",
        "zip_bytes": bytes.len(),
    })
    .to_string();
    let outcome = theme::stage_and_commit_revision(
        &db,
        &themes_root.0,
        &next_run_uuid(),
        &pkg.manifest.theme_id,
        &pkg.manifest.name,
        &pkg.manifest.version,
        &pkg.manifest_json,
        &provenance_json,
        &pkg.files,
    )
    .await?;
    let (status, rec) = match outcome {
        RevisionInstallOutcome::Installed(rec) => (StatusCode::CREATED, rec),
        RevisionInstallOutcome::AlreadyExists(rec) => (StatusCode::OK, rec),
    };
    if crate::storage::storage_layout::is_calendar(&db).await? {
        let current = crate::storage::package_installations::find(&db, "theme", &rec.theme_id)
            .await?
            .ok_or_else(|| ApiError::internal("Installed theme metadata missing"))?;
        let mut body =
            serde_json::to_value(super::package_lifecycle::view(current, &themes_root.0))?;
        body["revision_id"] = serde_json::json!(rec.revision_id);
        body["revision_digest"] = serde_json::json!(rec.revision_digest);
        body["theme_id"] = serde_json::json!(rec.theme_id);
        body["source_format"] = serde_json::json!("v1");
        body["activated"] = serde_json::json!(false);
        return Ok((status, headers(None), Json(body)).into_response());
    }
    Ok((
        status,
        headers(None),
        Json(ThemeInstallResponse {
            revision_id: rec.revision_id,
            theme_id: rec.theme_id,
            version: rec.version,
            revision_digest: rec.revision_digest,
            source_format: "v1",
            activated: false,
        }),
    )
        .into_response())
}

pub async fn theme_activate(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<crate::plugin::PluginManager>>,
    State(hooks): State<Arc<crate::hooks::HookDispatcher>>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    Extension(recovery): Extension<crate::config::RecoveryState>,
    request_headers: HeaderMap,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    input: Result<Json<ActivateInput>, JsonRejection>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&request_headers, &db).await?;
    let version = if crate::storage::storage_layout::is_calendar(&db).await? {
        request_headers
            .get("if-match")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim_matches('"').strip_prefix("theme-selection-"))
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| ApiError::precondition_required("Theme selection If-Match required"))?
    } else {
        parse_version(&request_headers)?
    };
    let Json(mut input) =
        input.map_err(|_| ApiError::bad_request("Dữ liệu kích hoạt không hợp lệ."))?;

    if crate::storage::storage_layout::is_calendar(&db).await? {
        let Some(id) = input.theme_id.as_deref() else {
            return Ok(super::package_lifecycle::retired());
        };
        let mut installed = crate::storage::package_installations::find(&db, "theme", id).await?;
        if installed
            .as_ref()
            .is_none_or(|p| p.availability == "removed")
        {
            let _registration = crate::package_fs::gate().write().await;
            installed = crate::storage::package_installations::find(&db, "theme", id).await?;
            if installed
                .as_ref()
                .is_none_or(|p| p.availability == "removed")
            {
                let discovered = theme::scan_folder_themes(&themes_root.0)
                    .into_iter()
                    .find(|f| f.theme_id == id && f.manifest.is_some())
                    .ok_or_else(|| ApiError::not_found("Theme not found"))?;
                let (pkg, _, _) =
                    theme::read_folder_theme_package(&themes_root.0, &discovered.slug)?;
                if pkg.manifest.theme_id != id {
                    return Err(ApiError::conflict("Discovered theme identity changed"));
                }
                crate::package_fs::require_no_pending_transaction(&themes_root.0, "theme", id)?;
                let draft = crate::storage::package_installations::theme_draft(
                    &pkg,
                    &discovered.slug,
                    "folder",
                )?;
                installed = Some(
                    crate::storage::package_installations::register(
                        &db,
                        &draft,
                        installed.as_ref().map(|p| p.install_generation),
                        &crate::auth::generate_random_token(),
                    )
                    .await?,
                );
            }
        }
        let current = installed.unwrap();
        input.revision_id = format!("current:{}:{}", id, current.install_generation);
    }
    match input.revision_id {
        revision_id if !revision_id.trim().is_empty() => {
            let (option_warnings, outcome) = if let Some(slug) = revision_id.strip_prefix("folder:")
            {
                let (pkg, _, _) = theme::read_folder_theme_package(&themes_root.0, slug)?;
                let warnings = crate::storage::settings::check_theme_options_compatibility(
                    &db,
                    &pkg.manifest.theme_id,
                    &pkg.manifest_json,
                )
                .await?;
                let outcome =
                    theme::activate_folder_theme(&db, &themes_root.0, slug, Some(version)).await?;
                (warnings, outcome)
            } else {
                let rev = find_revision_by_id(&db, &revision_id)
                    .await?
                    .ok_or_else(|| ApiError::not_found("Revision theme chưa được cài đặt."))?;
                let live_slug = rev
                    .registered_folder_slug()
                    .or_else(|| theme::parse_folder_provenance(&rev.provenance_json));
                let manifest_for_compat = if let Some(ref slug) = live_slug {
                    theme::read_folder_theme_package(&themes_root.0, slug)?
                        .0
                        .manifest_json
                } else {
                    rev.manifest_json
                };
                let warnings = crate::storage::settings::check_theme_options_compatibility(
                    &db,
                    &rev.theme_id,
                    &manifest_for_compat,
                )
                .await?;
                let outcome =
                    theme::activate_revision(&db, &themes_root.0, &revision_id, Some(version))
                        .await?;
                (warnings, outcome)
            };
            match outcome {
                RevisionActivationOutcome::Activated(selection) => {
                    *content_registry.write().await =
                        crate::storage::content::load_content_type_catalog(&db).await?;
                    plugins.invalidate_active_theme_cache().await;
                    coordinator.store_active_theme_is_hub(
                        crate::cache::SiteCacheEpoch::global().current(),
                        selection.theme_id.as_deref()
                            == Some(opendash_core::hub::OPENDASHCMS_THEME_ID),
                    );
                    if !recovery.is_safe_mode() {
                        if let Some((theme_id, rev_id, sel_ver, runtime_manifest)) =
                            plugins.active_theme_manifest().await
                        {
                            if runtime_manifest
                                .has_core_hook(opendash_core::hooks::HookEvent::ThemeAfterActivate)
                            {
                                hooks.enqueue_async(crate::hooks::AsyncHookJob {
                                    event: opendash_core::hooks::HookEvent::ThemeAfterActivate,
                                    principal: opendash_core::hooks::ExecutionPrincipal::Admin,
                                    locale: None,
                                    type_key: None,
                                    payload: serde_json::json!({
                                        "theme_id": &theme_id,
                                        "revision_id": &rev_id,
                                        "selection_version": sel_ver,
                                    }),
                                    dispatch_depth: 0,
                                    lease: lease.clone(),
                                });
                            }
                            if runtime_manifest.filters.iter().any(|f| {
                                matches!(
                                    f.core_event(),
                                    Some(
                                        opendash_core::hooks::HookEvent::FilterSeoHead
                                            | opendash_core::hooks::HookEvent::FilterEntryView
                                    )
                                )
                            }) {
                                let _handle = crate::storage::plugin_projections::spawn_recompute_owner_projections_batched(
                                    db.clone(),
                                    Arc::clone(&hooks),
                                    Arc::clone(&coordinator),
                                    opendash_core::hooks::ExtensionOwnerKind::Theme,
                                    theme_id,
                                    Some((rev_id, sel_ver)),
                                    coordinator.maintenance_cancel_rx(),
                                    coordinator.shutdown_rx(),
                                )
                                .await;
                            }
                        }
                    }
                    let _ = crate::l10n::CatalogRegistry::global()
                        .reload_site_with_active_packages(&db, coordinator.paths())
                        .await;
                    let sel_ver = selection.version;
                    let mut body = serde_json::to_value(&selection).map_err(|_| {
                        ApiError::internal("Could not serialize the theme activation result.")
                    })?;
                    if crate::storage::storage_layout::is_calendar(&db).await? {
                        body["selection_version"] = serde_json::json!(sel_ver);
                        let current = crate::storage::package_installations::find(
                            &db,
                            "theme",
                            selection.theme_id.as_deref().unwrap_or(""),
                        )
                        .await?;
                        body["package_generation"] =
                            serde_json::json!(current.map(|p| p.install_generation));
                    }
                    if let Some(obj) = body.as_object_mut() {
                        obj.insert(
                            "option_warnings".to_string(),
                            serde_json::to_value(&option_warnings).unwrap_or(serde_json::json!([])),
                        );
                    }
                    Ok((headers(Some(sel_ver)), Json(body)).into_response())
                }
                RevisionActivationOutcome::NotFound => {
                    Err(ApiError::not_found("Revision theme chưa được cài đặt."))
                }
                RevisionActivationOutcome::MissingExpectedVersion => Err(
                    ApiError::precondition_required("Cần If-Match để kích hoạt theme."),
                ),
                RevisionActivationOutcome::Stale => Err(ApiError::precondition_failed(
                    "Theme đã thay đổi ở phiên khác (412). Tải lại trạng thái trước khi thử tiếp.",
                )),
                RevisionActivationOutcome::CorruptRevision(_) => Err(ApiError::conflict(
                    "Revision trên đĩa bị thiếu hoặc không khớp .complete/digest.",
                )),
            }
        }
        _ => Err(ApiError::bad_request("Cần revision_id theme v1.")),
    }
}
