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
        HostReadRequest::CustomHookEmit(_) | HostReadRequest::CustomFilterApply(_)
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

    match req {
        HostReadRequest::CustomHookEmit(emit) => match dispatcher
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
        },
        HostReadRequest::CustomFilterApply(apply) => match dispatcher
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
        },
        _ => unreachable!(),
    }
}
