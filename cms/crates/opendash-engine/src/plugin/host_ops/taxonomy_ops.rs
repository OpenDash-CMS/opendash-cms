use super::*;

fn taxonomy_write_mode_allowed(execution_mode: HookExecutionMode) -> bool {
    matches!(
        execution_mode,
        HookExecutionMode::Standard
            | HookExecutionMode::ContentAfterSave
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    )
}

pub(super) fn check_taxonomy_write_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    principal: ExecutionPrincipal,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if principal == ExecutionPrincipal::Public {
        return Err("permission_denied: taxonomy writes are forbidden on public routes.");
    }
    if !taxonomy_write_mode_allowed(execution_mode) {
        return Err(
            "taxonomy_write_forbidden_in_mode: taxonomy writes are forbidden in read-only/render hooks.",
        );
    }
    if !manifest.permissions.taxonomy_write {
        return Err("permission_denied: taxonomy_write");
    }
    if !has_p4_scoped_cap(execution_mode, action_caps, "taxonomy_write") {
        return Err("permission_denied: capability:taxonomy_write");
    }
    match req {
        HostReadRequest::TaxonomyCreate(r) => {
            if !opendash_core::content::valid_content_type_key(&r.kind) {
                return Err("Invalid taxonomy kind.");
            }
            if r.name.trim().is_empty() || r.name.chars().count() > 120 {
                return Err("Term name must be 1..=120 characters.");
            }
            if let Some(ref s) = r.slug
                && !s.trim().is_empty()
                && !opendash_core::id::valid_kebab_segment_with_limit(s.trim(), 64)
            {
                return Err("Invalid taxonomy term slug.");
            }
            Ok(())
        }
        HostReadRequest::TaxonomyUpdate(r) => {
            if r.id <= 0 || r.expected_version < 1 {
                return Err("Taxonomy update requires valid id and expected_version >= 1.");
            }
            if let Some(ref s) = r.slug
                && !opendash_core::id::valid_kebab_segment_with_limit(s.trim(), 64)
            {
                return Err("Invalid taxonomy term slug.");
            }
            Ok(())
        }
        HostReadRequest::TaxonomyDelete(r) => {
            if r.id <= 0 || r.expected_version < 1 {
                return Err("Taxonomy delete requires valid id and expected_version >= 1.");
            }
            Ok(())
        }
        _ => Err("unsupported_taxonomy_request"),
    }
}

pub(super) fn handle_taxonomy_write_op(
    ctx: &mut HostContext,
    req: HostReadRequest,
) -> HostOperationResponse {
    if let Err(msg) = check_taxonomy_write_policy(
        &ctx.manifest,
        ctx.execution_mode,
        ctx.principal,
        ctx.action_capabilities.as_deref(),
        &req,
    ) {
        return HostOperationResponse::err(msg);
    }
    let Some(ref ipc) = ctx.read_ipc else {
        return HostOperationResponse::err("taxonomy_write_requires_host_ipc");
    };
    match ipc(req) {
        Ok(resp) => resp,
        Err(e) => HostOperationResponse::err(format!("IPC taxonomy write error: {e}")),
    }
}
