use super::*;

fn job_enqueue_mode_allowed(execution_mode: HookExecutionMode) -> bool {
    matches!(
        execution_mode,
        HookExecutionMode::Standard
            | HookExecutionMode::ContentAfterSave
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    )
}

pub(super) fn check_job_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if wave1_policy::is_wave1_readonly_mode(execution_mode) {
        return Err("job_forbidden_in_mode: od.jobs is forbidden in this filter execution mode.");
    }
    if !manifest.permissions.jobs_enqueue {
        return Err("permission_denied: jobs_enqueue");
    }
    if !has_p4_scoped_cap(execution_mode, action_caps, "jobs") {
        return Err("permission_denied: capability:jobs");
    }
    match req {
        HostReadRequest::JobEnqueue(r) => {
            if !job_enqueue_mode_allowed(execution_mode) {
                return Err(
                    "job_enqueue_forbidden_in_mode: od.jobs.enqueue is forbidden in GET, before_save, or render/projection hooks.",
                );
            }
            let clean_name = r.job_name.trim();
            let valid_name = (2..=64).contains(&clean_name.len())
                && (opendash_core::id::valid_snake_key(clean_name)
                    || opendash_core::id::valid_package_id(clean_name));
            if !valid_name {
                return Err("Invalid plugin job_name.");
            }
            let payload_bytes =
                serde_json::to_vec(&r.payload).map_err(|_| "Invalid job payload.")?;
            if payload_bytes.len() > 256 * 1024 {
                return Err("payload_too_large: Plugin job payload exceeds 256 KiB.");
            }
            if let Some(delay) = r.delay_secs
                && !(0..=86_400).contains(&delay)
            {
                return Err("Plugin job delay_secs must be between 0 and 86400.");
            }
            if let Some(max_attempts) = r.max_attempts
                && !(1..=10).contains(&max_attempts)
            {
                return Err("Plugin job max_attempts must be between 1 and 10.");
            }
            if let Some(ref key) = r.idempotency_key {
                let t = key.trim();
                if t.chars().count() > 128 || t.chars().any(|c| c.is_control()) {
                    return Err("Invalid plugin job idempotency_key.");
                }
            }
            Ok(())
        }
        HostReadRequest::JobStatus(r) => {
            if matches!(
                execution_mode,
                HookExecutionMode::FilterRender
                    | HookExecutionMode::FilterProjection
                    | HookExecutionMode::ContentBeforeSave
                    | HookExecutionMode::FilterContentPrepareSave
            ) {
                return Err("job_status_forbidden_in_mode");
            }
            if r.job_id.trim().is_empty() || r.job_id.trim().len() > 128 {
                return Err("Invalid plugin job_id.");
            }
            Ok(())
        }
        _ => Err("unsupported_job_request"),
    }
}

pub(super) fn handle_job_op(ctx: &mut HostContext, req: HostReadRequest) -> HostOperationResponse {
    if let Err(msg) = check_job_read_policy(
        &ctx.manifest,
        ctx.execution_mode,
        ctx.action_capabilities.as_deref(),
        &req,
    ) {
        return HostOperationResponse::err(msg);
    }
    let Some(ref ipc) = ctx.read_ipc else {
        return HostOperationResponse::err("jobs_require_host_ipc");
    };
    match ipc(req) {
        Ok(resp) => resp,
        Err(e) => HostOperationResponse::err(format!("IPC job error: {e}")),
    }
}
