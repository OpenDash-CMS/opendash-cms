use super::*;

#[allow(clippy::too_many_arguments)]
pub async fn execute_host_read_request_for_owner_with_extras(
    db: &SqlitePool,
    owner_kind: ExtensionOwnerKind,
    plugin_id: &str,
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    principal: ExecutionPrincipal,
    action_caps: Option<&[String]>,
    secrets_root: Option<&Path>,
    plugin_db: Option<&crate::storage::plugin_db::PluginDbManager>,
    smtp_service: Option<&crate::smtp::SmtpService>,
    themes_root: Option<&Path>,
    plugins_root: Option<&Path>,
    extras: &HostReadExtras,
    req: HostReadRequest,
) -> HostOperationResponse {
    if !matches!(
        req,
        HostReadRequest::CustomHookEmit(_)
            | HostReadRequest::CustomFilterApply(_)
            | HostReadRequest::MediaUpload(_)
            | HostReadRequest::MediaDelete(_)
            | HostReadRequest::TaxonomyCreate(_)
            | HostReadRequest::TaxonomyUpdate(_)
            | HostReadRequest::TaxonomyDelete(_)
            | HostReadRequest::JobEnqueue(_)
            | HostReadRequest::JobStatus(_)
            | HostReadRequest::MailSend { .. }
            | HostReadRequest::CommerceGetOrder(_)
            | HostReadRequest::CommerceMarkOrderPaid(_)
            | HostReadRequest::CommerceUpdateFulfillment(_)
            | HostReadRequest::CommerceAddOrderNote(_)
            | HostReadRequest::DbExec { .. }
            | HostReadRequest::DbBatch { .. }
            | HostReadRequest::CustomerCreate { .. }
            | HostReadRequest::CustomerUpdate { .. }
    ) {
        return execute_host_read_request_for_owner_with_roots(
            db,
            owner_kind,
            plugin_id,
            manifest,
            execution_mode,
            principal,
            action_caps,
            secrets_root,
            plugin_db,
            smtp_service,
            themes_root,
            plugins_root,
            req,
        )
        .await;
    }

    if matches!(
        req,
        HostReadRequest::CommerceGetOrder(_)
            | HostReadRequest::CommerceMarkOrderPaid(_)
            | HostReadRequest::CommerceUpdateFulfillment(_)
            | HostReadRequest::CommerceAddOrderNote(_)
    ) && owner_kind != ExtensionOwnerKind::Plugin
    {
        return HostOperationResponse::err(
            "permission_denied: commerce APIs are restricted to plugins.",
        );
    }

    if let Err(msg) =
        host_ops::check_read_policy(manifest, execution_mode, principal, action_caps, &req)
    {
        return HostOperationResponse::err(msg);
    }

    let is_public_scope = principal == ExecutionPrincipal::Public
        || execution_mode == HookExecutionMode::FilterProjection;

    match req {
        HostReadRequest::CustomHookEmit(emit) => {
            if extras.dispatch_depth >= host_ops::MAX_CUSTOM_HOOK_DEPTH {
                return HostOperationResponse::err(
                    "recursion_limit_exceeded: maximum custom hook nesting depth (4) exceeded.",
                );
            }
            let Some(dispatcher) = extras.hook_dispatcher.as_ref().and_then(|w| w.upgrade()) else {
                return HostOperationResponse::err("HookDispatcher is unavailable.");
            };
            let emitter = host_ops::RuntimeOwner {
                kind: owner_kind,
                id: plugin_id.to_owned(),
            };
            match dispatcher
                .emit_custom_hook(
                    &emitter,
                    &emit.event,
                    emit.payload,
                    principal,
                    execution_mode,
                    extras.dispatch_depth,
                    extras.mail_hook_depth,
                    extras.remaining_budget,
                )
                .await
            {
                Ok(data) => HostOperationResponse::ok_data(data),
                Err(err) => HostOperationResponse::err(err),
            }
        }
        HostReadRequest::CustomFilterApply(apply) => {
            if extras.dispatch_depth >= host_ops::MAX_CUSTOM_HOOK_DEPTH {
                return HostOperationResponse::err(
                    "recursion_limit_exceeded: maximum custom hook nesting depth (4) exceeded.",
                );
            }
            let Some(dispatcher) = extras.hook_dispatcher.as_ref().and_then(|w| w.upgrade()) else {
                return HostOperationResponse::err("HookDispatcher is unavailable.");
            };
            let emitter = host_ops::RuntimeOwner {
                kind: owner_kind,
                id: plugin_id.to_owned(),
            };
            match dispatcher
                .apply_custom_filters(
                    &emitter,
                    &apply.filter_name,
                    apply.value,
                    apply.context,
                    principal,
                    execution_mode,
                    extras.dispatch_depth,
                    extras.mail_hook_depth,
                    extras.remaining_budget,
                )
                .await
            {
                Ok(value) => HostOperationResponse::ok_data(json!({ "value": value })),
                Err(err) => HostOperationResponse::err(err),
            }
        }
        HostReadRequest::MediaUpload(u) => {
            let (Some(media_store), Some(coordinator)) =
                (extras.media_store.as_ref(), extras.coordinator.as_ref())
            else {
                return HostOperationResponse::err("Media services are unavailable.");
            };
            let (raw_bytes, declared_ct, filename_hint) = if let Some(ref token) = u.upload_token {
                let Some(scope_id) = extras.upload_scope_id.as_deref() else {
                    return HostOperationResponse::err(
                        "upload_token_invalid: no active multipart request scope.",
                    );
                };
                let Some(store) = extras.temp_uploads.as_ref() else {
                    return HostOperationResponse::err("TempUploadStore is unavailable.");
                };
                let Some(entry) = store.take_scoped(scope_id, plugin_id, token) else {
                    return HostOperationResponse::err(
                        "upload_token_invalid: upload token not found or already consumed.",
                    );
                };
                (
                    entry.bytes,
                    u.content_type.unwrap_or(entry.content_type),
                    u.filename.unwrap_or(entry.filename),
                )
            } else if let Some(ref b64) = u.data_base64 {
                let bytes = match crate::media::decode_base64(b64) {
                    Ok(b) => b,
                    Err(e) => return HostOperationResponse::err(e),
                };
                (
                    bytes,
                    u.content_type.unwrap_or_default(),
                    u.filename.unwrap_or_else(|| "upload".to_owned()),
                )
            } else {
                return HostOperationResponse::err(
                    "od.media.upload requires upload_token or data_base64.",
                );
            };
            let asset = match crate::media::upload_image_bytes_for_host(
                db,
                media_store,
                coordinator,
                raw_bytes,
                &declared_ct,
                &filename_hint,
                u.title.as_deref(),
                u.alt_text.as_deref(),
                extras.has_active_mutation_lease,
            )
            .await
            {
                Ok(a) => a,
                Err(e) => return HostOperationResponse::err(e.1.to_string()),
            };
            match media::find_details(db, &asset.id, !is_public_scope).await {
                Ok(Some(details)) => HostOperationResponse::ok_data(
                    host_ops::format_media_details_dto(&details, is_public_scope),
                ),
                Ok(None) => HostOperationResponse::err("Uploaded media record disappeared."),
                Err(e) => HostOperationResponse::err(e.1.to_string()),
            }
        }
        HostReadRequest::MediaDelete(d) => {
            let (Some(media_store), Some(coordinator)) =
                (extras.media_store.as_ref(), extras.coordinator.as_ref())
            else {
                return HostOperationResponse::err("Media services are unavailable.");
            };
            let lease = match coordinator.admit_mutation() {
                Ok(l) => l,
                Err(e) => return HostOperationResponse::err(e.to_string()),
            };
            let mut tx = match db.begin_with("BEGIN IMMEDIATE").await {
                Ok(t) => t,
                Err(e) => return HostOperationResponse::err(format!("DB begin error: {e}")),
            };
            let job = match crate::media_lifecycle::tombstone_media_in_tx(
                &mut tx,
                &d.media_id,
                d.expected_generation,
                d.expected_version,
            )
            .await
            {
                Ok(j) => j,
                Err(crate::media_lifecycle::TombstoneError::Referenced(_)) => {
                    return HostOperationResponse::err(
                        "media_referenced: Media is still referenced and cannot be deleted.",
                    );
                }
                Err(crate::media_lifecycle::TombstoneError::Api(e)) => {
                    return HostOperationResponse::err(e.1.to_string());
                }
            };
            if let Err(e) = tx.commit().await {
                return HostOperationResponse::err(format!("DB commit error: {e}"));
            }
            match crate::media_lifecycle::execute_delete_job(db, media_store, job, &lease).await {
                Ok(done) if done.phase == crate::media_lifecycle::MediaDeletePhase::Finalized => {
                    HostOperationResponse::ok_data(json!({
                        "deleted": true,
                        "media_id": d.media_id,
                    }))
                }
                Ok(_) => HostOperationResponse::err("Media deletion did not finalize."),
                Err(e) => HostOperationResponse::err(e.1.to_string()),
            }
        }
        HostReadRequest::TaxonomyCreate(req) => {
            let Some(coordinator) = extras.coordinator.as_ref() else {
                return HostOperationResponse::err("SiteCoordinator is unavailable.");
            };
            let Ok(actor) = resolve_taxonomy_write_actor(principal, extras.actor_user_id) else {
                return HostOperationResponse::err(
                    "permission_denied: authenticated_actor_required",
                );
            };
            match taxonomy::create_term_for_host(
                db,
                coordinator,
                extras.has_active_mutation_lease,
                actor,
                &req.kind,
                &req.name,
                req.slug.as_deref(),
                req.parent_id,
                req.locale.as_deref(),
                req.description.as_deref(),
                req.sort_order,
                req.featured_image_media_id.as_deref(),
                req.values.as_ref(),
            )
            .await
            {
                Ok(term) => HostOperationResponse::ok_data(json!({ "term": term })),
                Err(e) => HostOperationResponse::err(e.1.to_string()),
            }
        }
        HostReadRequest::TaxonomyUpdate(req) => {
            let Some(coordinator) = extras.coordinator.as_ref() else {
                return HostOperationResponse::err("SiteCoordinator is unavailable.");
            };
            let Ok(actor) = resolve_taxonomy_write_actor(principal, extras.actor_user_id) else {
                return HostOperationResponse::err(
                    "permission_denied: authenticated_actor_required",
                );
            };
            let parent_id = match req.parent_id {
                opendash_core::content::PatchField::Omitted => None,
                opendash_core::content::PatchField::Clear => Some(None),
                opendash_core::content::PatchField::Set(v) => Some(Some(v)),
            };
            let featured_image_media_id = match req.featured_image_media_id {
                opendash_core::content::PatchField::Omitted => None,
                opendash_core::content::PatchField::Clear => Some(None),
                opendash_core::content::PatchField::Set(ref v) => Some(Some(v.as_str())),
            };
            match taxonomy::patch_term_for_host(
                db,
                coordinator,
                extras.has_active_mutation_lease,
                actor,
                req.id,
                req.expected_version,
                req.name.as_deref(),
                req.slug.as_deref(),
                parent_id,
                req.description.as_deref(),
                req.sort_order,
                featured_image_media_id,
                req.values.as_ref(),
            )
            .await
            {
                Ok(term) => HostOperationResponse::ok_data(json!({ "term": term })),
                Err(e) => HostOperationResponse::err(e.1.to_string()),
            }
        }
        HostReadRequest::TaxonomyDelete(req) => {
            let Some(coordinator) = extras.coordinator.as_ref() else {
                return HostOperationResponse::err("SiteCoordinator is unavailable.");
            };
            let Ok(actor) = resolve_taxonomy_write_actor(principal, extras.actor_user_id) else {
                return HostOperationResponse::err(
                    "permission_denied: authenticated_actor_required",
                );
            };
            match taxonomy::delete_term_for_host(
                db,
                coordinator,
                extras.has_active_mutation_lease,
                actor,
                req.id,
                req.expected_version,
            )
            .await
            {
                Ok(()) => HostOperationResponse::ok_data(json!({ "deleted": true, "id": req.id })),
                Err(e) => HostOperationResponse::err(e.1.to_string()),
            }
        }
        req @ HostReadRequest::MailSend { .. } => {
            let Some(smtp) = smtp_service else {
                return HostOperationResponse::err("SMTP mail delivery service is not configured.");
            };
            host_ops::execute_plugin_mail_send_with_depth(
                smtp,
                plugin_id,
                req,
                extras.mail_hook_depth,
            )
            .await
        }
        HostReadRequest::JobEnqueue(_) | HostReadRequest::JobStatus(_) => {
            crate::plugin::jobs::execute_job_host_read(db, plugin_id, principal, extras, req).await
        }
        req @ (HostReadRequest::DbExec { .. }
        | HostReadRequest::DbBatch { .. }
        | HostReadRequest::CustomerCreate { .. }
        | HostReadRequest::CustomerUpdate { .. }) => {
            execute_leased_db_or_customer_write(
                db, owner_kind, plugin_id, manifest, plugin_db, extras, req,
            )
            .await
        }
        HostReadRequest::CommerceGetOrder(_)
        | HostReadRequest::CommerceMarkOrderPaid(_)
        | HostReadRequest::CommerceUpdateFulfillment(_)
        | HostReadRequest::CommerceAddOrderNote(_) => {
            host_ops::execute_commerce_host_op(db, owner_kind, plugin_id, smtp_service, extras, req)
                .await
        }
        _ => unreachable!(),
    }
}

fn resolve_taxonomy_write_actor(
    principal: ExecutionPrincipal,
    actor_user_id: Option<i64>,
) -> Result<taxonomy::TaxonomyWriteActor, ()> {
    match principal {
        ExecutionPrincipal::System => Ok(taxonomy::TaxonomyWriteActor::System),
        ExecutionPrincipal::Admin => Ok(match actor_user_id {
            Some(id) => taxonomy::TaxonomyWriteActor::User {
                id,
                role: crate::auth::Role::Admin,
            },
            None => taxonomy::TaxonomyWriteActor::System,
        }),
        ExecutionPrincipal::Editor => actor_user_id
            .map(|id| taxonomy::TaxonomyWriteActor::User {
                id,
                role: crate::auth::Role::Editor,
            })
            .ok_or(()),
        ExecutionPrincipal::Public => Err(()),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn handle_content_list_read(
    db: &SqlitePool,
    owner_kind: ExtensionOwnerKind,
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    actor_role: FieldRole,
    is_public_scope: bool,
    actor_is_admin: bool,
    type_key: String,
    locale: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    published_only: Option<bool>,
    ext: host_ops::ContentListExtReq,
) -> HostOperationResponse {
    if !opendash_core::content::valid_content_type_key(&type_key) {
        return HostOperationResponse::err("Invalid content type.");
    }
    let effective_opt =
        match crate::storage::content::load_effective_content_schema(db, &type_key).await {
            Ok(opt) => opt,
            Err(e) => return HostOperationResponse::err(e.1.to_string()),
        };
    let Some(effective) = effective_opt else {
        return HostOperationResponse::ok_data(json!({ "items": [], "total": 0 }));
    };
    if is_public_scope
        && (effective.base.status != ProviderStatus::Active
            || !effective.base.descriptor.settings.public)
    {
        return HostOperationResponse::ok_data(json!({ "items": [], "total": 0 }));
    }
    let resolved_locale = match locale {
        Some(raw) => match settings::resolve_requested_locale(db, Some(&raw)).await {
            Ok(l) => Some(l),
            Err(e) => return HostOperationResponse::err(e.1.to_string()),
        },
        None => None,
    };
    let taxonomy_key = ext
        .taxonomy_key
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let term_slug = ext
        .term_slug
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    if taxonomy_key.is_some() != term_slug.is_some() {
        return HostOperationResponse::err(
            "taxonomy_key and term_slug must both be provided when filtering by taxonomy term.",
        );
    }
    if let Some(ref tk) = taxonomy_key
        && !opendash_core::content::valid_content_type_key(tk)
    {
        return HostOperationResponse::err("Invalid taxonomy_key.");
    }
    if let Some(ref ts) = term_slug
        && !opendash_core::id::valid_kebab_segment_with_limit(ts, 64)
    {
        return HostOperationResponse::err("Invalid term_slug.");
    }
    let search = match ext.search {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else if trimmed.chars().count() > 120 {
                return HostOperationResponse::err("search query must not exceed 120 characters.");
            } else {
                Some(trimmed)
            }
        }
        None => None,
    };
    if ext.field_filters.len() > 4 {
        return HostOperationResponse::err("At most 4 field_filters are permitted.");
    }
    let mut validated_filters = Vec::with_capacity(ext.field_filters.len());
    for (key, val) in ext.field_filters {
        let valid_key = !key.is_empty()
            && key
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !valid_key {
            return HostOperationResponse::err("Invalid field_filters key.");
        }
        let Some(fe) = effective.effective_fields.get(&key) else {
            return HostOperationResponse::err("Invalid or inaccessible field in field_filters.");
        };
        let allowed = plugin_can_read_field_for_owner(
            owner_kind,
            manifest,
            action_caps,
            actor_role,
            &type_key,
            fe,
        ) && (!is_public_scope
            || fe.definition.effective_acl().2 == PublicExposure::Public);
        if !allowed {
            return HostOperationResponse::err("Invalid or inaccessible field in field_filters.");
        }
        let scalar = match fe.definition.field_type {
            FieldType::Boolean => match val {
                Value::Bool(b) => entries::HostScalarFilter::Bool(b),
                _ => {
                    return HostOperationResponse::err(
                        "Boolean field_filter requires a boolean value.",
                    );
                }
            },
            FieldType::Number | FieldType::Range => match val.as_f64().filter(|n| n.is_finite()) {
                Some(n) => entries::HostScalarFilter::Number(n),
                None => {
                    return HostOperationResponse::err(
                        "Numeric field_filter requires a finite number.",
                    );
                }
            },
            FieldType::Text
            | FieldType::Textarea
            | FieldType::Select
            | FieldType::RadioButtons
            | FieldType::Email
            | FieldType::Url
            | FieldType::Date
            | FieldType::Datetime
            | FieldType::Time
            | FieldType::Color => match val {
                Value::String(s) => entries::HostScalarFilter::Text(s),
                _ => {
                    return HostOperationResponse::err(
                        "String field_filter requires a string value.",
                    );
                }
            },
            _ => {
                return HostOperationResponse::err(
                    "Unsupported field type in field_filters (only scalar text, number, and boolean fields are supported).",
                );
            }
        };
        validated_filters.push((key, scalar));
    }
    let clamped_limit = limit.unwrap_or(20).clamp(1, 100) as i64;
    let clamped_offset = offset.unwrap_or(0).min(10_000) as i64;
    let eff_published = is_public_scope || published_only.unwrap_or(false);
    let params = entries::HostContentListParams {
        type_key: type_key.clone(),
        locale: resolved_locale,
        limit: clamped_limit,
        offset: clamped_offset,
        published_only: eff_published,
        enforce_public_locale: is_public_scope,
        is_public_scope,
        actor_is_admin,
        taxonomy_key,
        term_slug,
        search,
        sort: ext.sort.unwrap_or_default(),
        field_filters: validated_filters,
    };
    let (rows, total) = match entries::list_host_entries_extended(db, &params).await {
        Ok(result) => result,
        Err(e) => return HostOperationResponse::err(e.1.to_string()),
    };
    let items: Vec<Value> = rows
        .into_iter()
        .map(|entry| {
            super::super::project_entry_for_host(
                owner_kind,
                manifest,
                action_caps,
                actor_role,
                is_public_scope,
                &type_key,
                &effective,
                entry,
            )
        })
        .collect();
    HostOperationResponse::ok_data(json!({ "items": items, "total": total }))
}
