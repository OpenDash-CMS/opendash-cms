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
            let Some(dispatcher) = extras.hook_dispatcher.as_ref().and_then(|w| w.upgrade())
            else {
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
            let Some(dispatcher) = extras.hook_dispatcher.as_ref().and_then(|w| w.upgrade())
            else {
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
                Ok(done)
                    if done.phase == crate::media_lifecycle::MediaDeletePhase::Finalized =>
                {
                    HostOperationResponse::ok_data(json!({
                        "deleted": true,
                        "media_id": d.media_id,
                    }))
                }
                Ok(_) => HostOperationResponse::err("Media deletion did not finalize."),
                Err(e) => HostOperationResponse::err(e.1.to_string()),
            }
        }
        _ => unreachable!(),
    }
}
