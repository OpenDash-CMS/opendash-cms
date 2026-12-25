use super::*;

fn custom_hook_mode_allowed(execution_mode: HookExecutionMode) -> bool {
    !wave1_policy::is_wave1_readonly_mode(execution_mode)
        && matches!(
            execution_mode,
            HookExecutionMode::Standard
                | HookExecutionMode::ContentAfterSave
                | HookExecutionMode::AsyncPostCommit
                | HookExecutionMode::RouteGet
                | HookExecutionMode::RoutePost
        )
}

pub(super) fn check_custom_hook_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if !custom_hook_mode_allowed(execution_mode) {
        return Err(
            "custom_hook_forbidden_in_mode: custom hooks/filters cannot run in content/before_save, render, projection, or contact/before_submit hooks.",
        );
    }
    if !has_p4_scoped_cap(execution_mode, action_caps, "custom_hooks") {
        return Err("permission_denied: capability:custom_hooks");
    }
    match req {
        HostReadRequest::CustomHookEmit(emit) => {
            if !opendash_core::hooks::valid_custom_hook_name(&emit.event) {
                return Err("invalid_custom_hook_name");
            }
            if !manifest.can_emit_custom_hook(&emit.event) {
                return Err("permission_denied: custom_hooks_emit");
            }
            let bytes = serde_json::to_vec(&emit.payload).map_err(|_| "invalid_payload")?;
            if bytes.len() > MAX_CUSTOM_HOOK_PAYLOAD_BYTES {
                return Err("payload_too_large: custom hook payload exceeds 256 KiB.");
            }
            Ok(())
        }
        HostReadRequest::CustomFilterApply(apply) => {
            if !opendash_core::hooks::valid_custom_filter_name(&apply.filter_name) {
                return Err("invalid_custom_filter_name");
            }
            if !manifest.can_emit_custom_hook(&apply.filter_name) {
                return Err("permission_denied: custom_hooks_emit");
            }
            let v_bytes = serde_json::to_vec(&apply.value).map_err(|_| "invalid_payload")?;
            let c_bytes = match &apply.context {
                Some(c) => serde_json::to_vec(c).map_err(|_| "invalid_payload")?,
                None => Vec::new(),
            };
            if v_bytes.len().saturating_add(c_bytes.len()) > MAX_CUSTOM_HOOK_PAYLOAD_BYTES {
                return Err("payload_too_large: custom filter payload exceeds 256 KiB.");
            }
            Ok(())
        }
        _ => Err("unsupported_custom_hook_request"),
    }
}

pub(super) fn check_p4_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    principal: ExecutionPrincipal,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    match req {
        HostReadRequest::CustomHookEmit(_) | HostReadRequest::CustomFilterApply(_) => {
            check_custom_hook_read_policy(manifest, execution_mode, action_caps, req)
        }
        HostReadRequest::MediaUpload(_) | HostReadRequest::MediaDelete(_) => {
            media_ops::check_media_write_policy(
                manifest,
                execution_mode,
                principal,
                action_caps,
                req,
            )
        }
        HostReadRequest::TaxonomyCreate(_)
        | HostReadRequest::TaxonomyUpdate(_)
        | HostReadRequest::TaxonomyDelete(_) => taxonomy_ops::check_taxonomy_write_policy(
            manifest,
            execution_mode,
            principal,
            action_caps,
            req,
        ),
        HostReadRequest::JobEnqueue(_) | HostReadRequest::JobStatus(_) => {
            job_ops::check_job_read_policy(manifest, execution_mode, action_caps, req)
        }
        _ => Err("unsupported_p4_host_request"),
    }
}

fn dispatch_via_ipc(ctx: &mut HostContext, req: HostReadRequest) -> HostOperationResponse {
    if let Err(msg) = check_custom_hook_read_policy(
        &ctx.manifest,
        ctx.execution_mode,
        ctx.action_capabilities.as_deref(),
        &req,
    ) {
        return HostOperationResponse::err(msg);
    }
    if ctx.dispatch_depth >= MAX_CUSTOM_HOOK_DEPTH {
        return HostOperationResponse::err(
            "recursion_limit_exceeded: maximum custom hook nesting depth (4) exceeded.",
        );
    }
    if ctx.p4_counters.custom_hook_calls >= MAX_CUSTOM_HOOK_CALLS {
        return HostOperationResponse::err(
            "quota_exceeded: maximum custom hook calls per invocation (16) exceeded.",
        );
    }
    let Some(ref ipc) = ctx.read_ipc else {
        return HostOperationResponse::err("custom_hook_dispatch_requires_host_ipc");
    };
    ctx.p4_counters.custom_hook_calls += 1;
    match ipc(req) {
        Ok(resp) => resp,
        Err(e) => HostOperationResponse::err(format!("IPC custom hook error: {e}")),
    }
}

pub(super) fn try_dispatch_ext_host_op(
    ctx: &mut HostContext,
    req: HostOperationRequest,
) -> Result<HostOperationResponse, HostOperationRequest> {
    match req {
        HostOperationRequest::CustomHookEmit(r) => {
            Ok(dispatch_via_ipc(ctx, HostReadRequest::CustomHookEmit(r)))
        }
        HostOperationRequest::CustomFilterApply(r) => {
            Ok(dispatch_via_ipc(ctx, HostReadRequest::CustomFilterApply(r)))
        }
        HostOperationRequest::MediaUpload(r) => Ok(media_ops::handle_media_op(
            ctx,
            HostReadRequest::MediaUpload(r),
        )),
        HostOperationRequest::MediaDelete(r) => Ok(media_ops::handle_media_op(
            ctx,
            HostReadRequest::MediaDelete(r),
        )),
        HostOperationRequest::TaxonomyCreate(r) => Ok(taxonomy_ops::handle_taxonomy_write_op(
            ctx,
            HostReadRequest::TaxonomyCreate(r),
        )),
        HostOperationRequest::TaxonomyUpdate(r) => Ok(taxonomy_ops::handle_taxonomy_write_op(
            ctx,
            HostReadRequest::TaxonomyUpdate(r),
        )),
        HostOperationRequest::TaxonomyDelete(r) => Ok(taxonomy_ops::handle_taxonomy_write_op(
            ctx,
            HostReadRequest::TaxonomyDelete(r),
        )),
        HostOperationRequest::JobEnqueue(r) => {
            Ok(job_ops::handle_job_op(ctx, HostReadRequest::JobEnqueue(r)))
        }
        HostOperationRequest::JobStatus(r) => {
            Ok(job_ops::handle_job_op(ctx, HostReadRequest::JobStatus(r)))
        }
        other => Err(other),
    }
}
