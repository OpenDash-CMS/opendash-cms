use super::*;

fn media_upload_mode_allowed(execution_mode: HookExecutionMode) -> bool {
    matches!(
        execution_mode,
        HookExecutionMode::Standard
            | HookExecutionMode::ContentAfterSave
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    )
}

pub(super) fn check_media_write_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    principal: ExecutionPrincipal,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if !manifest.permissions.media_write {
        return Err("permission_denied: media_write");
    }
    if !has_p4_scoped_cap(execution_mode, action_caps, "media_write") {
        return Err("permission_denied: capability:media_write");
    }
    match req {
        HostReadRequest::MediaUpload(u) => {
            if !media_upload_mode_allowed(execution_mode) {
                return Err(
                    "media_upload_forbidden_in_mode: media upload is forbidden in GET or render hooks.",
                );
            }
            let has_token = u
                .upload_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty());
            let has_b64 = u
                .data_base64
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty());
            if !has_token && !has_b64 {
                return Err("od.media.upload requires upload_token or data_base64.");
            }
            if let Some(t) = u.title.as_deref()
                && t.chars().count() > 200
            {
                return Err("Media title must not exceed 200 characters.");
            }
            if let Some(a) = u.alt_text.as_deref()
                && a.chars().count() > 500
            {
                return Err("Media alt_text must not exceed 500 characters.");
            }
            Ok(())
        }
        HostReadRequest::MediaDelete(d) => {
            if principal == ExecutionPrincipal::Public {
                return Err("permission_denied: media_delete is forbidden on public routes.");
            }
            if execution_mode != HookExecutionMode::Standard {
                return Err(
                    "permission_denied: media_delete is only permitted in admin/editor action mode.",
                );
            }
            if !crate::storage::media::valid_media_id(&d.media_id) {
                return Err("Invalid media_id.");
            }
            if d.expected_generation < 1 || d.expected_version < 1 {
                return Err("expected_generation and expected_version must be >= 1.");
            }
            Ok(())
        }
        _ => Err("unsupported_media_request"),
    }
}

pub(super) fn handle_media_op(
    ctx: &mut HostContext,
    req: HostReadRequest,
) -> HostOperationResponse {
    if let Err(msg) = check_media_write_policy(
        &ctx.manifest,
        ctx.execution_mode,
        ctx.principal,
        ctx.action_capabilities.as_deref(),
        &req,
    ) {
        return HostOperationResponse::err(msg);
    }
    if matches!(req, HostReadRequest::MediaUpload(_)) {
        if ctx.p4_counters.media_uploads >= MAX_MEDIA_UPLOADS_PER_RUN {
            return HostOperationResponse::err(
                "quota_exceeded: maximum media uploads per invocation (5) exceeded.",
            );
        }
        ctx.p4_counters.media_uploads += 1;
    }
    let Some(ref ipc) = ctx.read_ipc else {
        return HostOperationResponse::err("media_write_requires_host_ipc");
    };
    match ipc(req) {
        Ok(resp) => resp,
        Err(e) => HostOperationResponse::err(format!("IPC media error: {e}")),
    }
}

pub(crate) fn format_media_details_dto(
    details: &crate::storage::media::MediaAssetDetails,
    is_public_scope: bool,
) -> Value {
    let prefix = if is_public_scope {
        "/media"
    } else {
        "/api/admin/media"
    };
    let version = details.asset.version.max(1);
    let url = format!("{prefix}/{}/file?v={version}", details.asset.id);
    let thumbnail_url = (details.asset.kind == "image")
        .then(|| format!("{prefix}/{}/thumbnail?v={version}", details.asset.id));
    json!({
        "media": {
            "id": details.asset.id,
            "filename": details.asset.filename,
            "title": details.asset.title,
            "alt": details.asset.alt_text,
            "alt_text": details.asset.alt_text,
            "mime_type": details.asset.mime_type,
            "kind": details.asset.kind,
            "version": version,
            "generation": details.asset.generation,
            "content_sha256": details.asset.content_sha256,
            "url": url,
            "thumbnail_url": thumbnail_url,
            "width": Some(details.asset.width),
            "height": Some(details.asset.height),
            "variants": details.variants,
            "webp_srcset": details.webp_srcset,
            "fallback_srcset": details.fallback_srcset,
        }
    })
}
