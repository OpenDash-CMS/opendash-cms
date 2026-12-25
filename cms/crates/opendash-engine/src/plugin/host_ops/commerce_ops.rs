use super::*;
use crate::plugin::runtime::HostReadExtras;
use crate::storage::commerce::{
    GatewayFulfillmentInput, GatewayMarkPaidInput, add_order_note_from_gateway,
    get_order_for_gateway, mark_order_paid_from_gateway, update_fulfillment_from_gateway,
    validate_order_lookup_args,
};

fn write_mode_allowed(execution_mode: HookExecutionMode) -> bool {
    matches!(
        execution_mode,
        HookExecutionMode::Standard
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    )
}

pub(super) fn check_commerce_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if wave1_policy::is_wave1_readonly_mode(execution_mode)
        && !(execution_mode == HookExecutionMode::FilterCommerceCartValidation
            && matches!(req, HostReadRequest::CommerceGetOrder(_)))
    {
        return Err(
            "permission_denied: Commerce APIs are forbidden in this filter execution mode.",
        );
    }
    match req {
        HostReadRequest::CommerceGetOrder(r) => {
            if !manifest.permissions.commerce_read && !manifest.permissions.commerce_write {
                return Err("permission_denied: commerce_read");
            }
            let cap_ok = has_p4_scoped_cap(execution_mode, action_caps, "commerce_read")
                || has_p4_scoped_cap(execution_mode, action_caps, "commerce_write");
            if !cap_ok {
                return Err("permission_denied: action:commerce_read");
            }
            validate_order_lookup_args(r.id, r.order_number.as_deref())?;
            Ok(())
        }
        HostReadRequest::CommerceMarkOrderPaid(_)
        | HostReadRequest::CommerceUpdateFulfillment(_)
        | HostReadRequest::CommerceAddOrderNote(_) => {
            if !write_mode_allowed(execution_mode) {
                return Err(
                    "permission_denied: Commerce mutations are forbidden in read-only hooks, filters, or GET routes.",
                );
            }
            if !manifest.permissions.commerce_write {
                return Err("permission_denied: commerce_write");
            }
            if !has_p4_scoped_cap(execution_mode, action_caps, "commerce_write") {
                return Err("permission_denied: action:commerce_write");
            }
            Ok(())
        }
        _ => Err("Unsupported commerce host request."),
    }
}

pub(super) fn try_dispatch_customer_or_commerce_host_op(
    ctx: &mut HostContext,
    req: HostOperationRequest,
) -> Result<HostOperationResponse, HostOperationRequest> {
    let rest = match customer_ops::try_dispatch_customer_host_op(ctx, req) {
        Ok(resp) => return Ok(resp),
        Err(other) => other,
    };
    let read_req = match rest {
        HostOperationRequest::CommerceGetOrder(r) => HostReadRequest::CommerceGetOrder(r),
        HostOperationRequest::CommerceMarkOrderPaid(r) => HostReadRequest::CommerceMarkOrderPaid(r),
        HostOperationRequest::CommerceUpdateFulfillment(r) => {
            HostReadRequest::CommerceUpdateFulfillment(r)
        }
        HostOperationRequest::CommerceAddOrderNote(r) => HostReadRequest::CommerceAddOrderNote(r),
        other => return Err(other),
    };
    if ctx.owner.kind != ExtensionOwnerKind::Plugin {
        return Ok(HostOperationResponse::err(
            "permission_denied: commerce APIs are restricted to plugins.",
        ));
    }
    Ok(dispatch_host_read(ctx, read_req))
}

fn admit_commerce_write_lease(
    extras: &HostReadExtras,
) -> Result<Option<crate::operations::MutationLease>, HostOperationResponse> {
    if extras.recovery.as_ref().is_some_and(|r| r.is_safe_mode()) {
        return Err(HostOperationResponse::err(
            "service_unavailable: Hệ thống đang ở chế độ an toàn; tạm dừng ghi Commerce.",
        ));
    }
    if let Some(ref existing) = extras.active_mutation_lease {
        return Ok(Some(existing.clone()));
    }
    if extras.has_active_mutation_lease {
        return Ok(None);
    }
    if let Some(ref coord) = extras.coordinator {
        return coord
            .admit_mutation()
            .map(Some)
            .map_err(|e| HostOperationResponse::err(format!("service_unavailable: {e}")));
    }
    Ok(None)
}

async fn resolve_public_origin(db: &SqlitePool, extras: &HostReadExtras) -> String {
    if let Some(ref origin) = extras.public_origin {
        return origin.clone();
    }
    crate::storage::settings::get_public(db)
        .await
        .ok()
        .and_then(|s| s.public_origin)
        .unwrap_or_default()
}

fn dispatch_post_commit_effects(
    smtp_service: Option<&crate::smtp::SmtpService>,
    extras: &HostReadExtras,
    lease_opt: Option<crate::operations::MutationLease>,
    mail_job: Option<crate::smtp::CommerceOrderEmailJob>,
    hook_event: Option<&'static str>,
    hook_payload: Option<Value>,
) {
    if mail_job.is_none() && hook_event.is_none() {
        return;
    }
    let Some(post_lease) = lease_opt.or_else(|| {
        extras
            .coordinator
            .as_ref()
            .and_then(|c| c.admit_mutation().ok())
    }) else {
        return;
    };
    if let (Some(job), Some(smtp)) = (mail_job, smtp_service) {
        smtp.spawn_commerce_order_email(job, post_lease.clone());
    }
    if let (Some(event), Some(payload), Some(dispatcher)) = (
        hook_event,
        hook_payload,
        extras.hook_dispatcher.as_ref().and_then(|w| w.upgrade()),
    ) {
        dispatcher.spawn_commerce_custom_hook_with_depth(
            event,
            payload,
            extras.dispatch_depth,
            post_lease,
        );
    }
}

pub async fn execute_commerce_host_op(
    db: &SqlitePool,
    owner_kind: ExtensionOwnerKind,
    plugin_id: &str,
    smtp_service: Option<&crate::smtp::SmtpService>,
    extras: &HostReadExtras,
    req: HostReadRequest,
) -> HostOperationResponse {
    if owner_kind != ExtensionOwnerKind::Plugin {
        return HostOperationResponse::err(
            "permission_denied: commerce APIs are restricted to plugins.",
        );
    }
    match req {
        HostReadRequest::CommerceGetOrder(r) => {
            match get_order_for_gateway(db, r.id, r.order_number.as_deref()).await {
                Ok(bundle) => HostOperationResponse::ok_data(json!({
                    "order": bundle.order,
                    "items": bundle.items,
                })),
                Err(msg) => HostOperationResponse::err(msg),
            }
        }
        HostReadRequest::CommerceMarkOrderPaid(r) => {
            let lease_opt = match admit_commerce_write_lease(extras) {
                Ok(l) => l,
                Err(resp) => return resp,
            };
            let origin = resolve_public_origin(db, extras).await;
            let input = GatewayMarkPaidInput {
                id: r.id,
                order_number: r.order_number,
                expected_amount_minor: r.expected_amount_minor,
                currency_code: r.currency_code,
                gateway_id: r.gateway_id,
                transaction_ref: r.transaction_ref,
                note: r.note,
            };
            match mark_order_paid_from_gateway(db, plugin_id, &origin, input).await {
                Ok(out) => {
                    if !out.idempotent {
                        dispatch_post_commit_effects(
                            smtp_service,
                            extras,
                            lease_opt,
                            out.mail_job,
                            Some("commerce/order_paid"),
                            out.hook_payload,
                        );
                    }
                    HostOperationResponse::ok_data(json!({
                        "ok": true,
                        "idempotent": out.idempotent,
                        "order": out.order,
                        "items": out.items,
                    }))
                }
                Err(msg) => HostOperationResponse::err(msg),
            }
        }
        HostReadRequest::CommerceUpdateFulfillment(r) => {
            let lease_opt = match admit_commerce_write_lease(extras) {
                Ok(l) => l,
                Err(resp) => return resp,
            };
            let input = GatewayFulfillmentInput {
                id: r.id,
                order_number: r.order_number,
                status: r.status,
                tracking_number: r.tracking_number,
                tracking_url: r.tracking_url,
                restock: r.restock,
                note: r.note,
            };
            match update_fulfillment_from_gateway(db, plugin_id, input).await {
                Ok(out) => {
                    dispatch_post_commit_effects(
                        smtp_service,
                        extras,
                        lease_opt,
                        out.mail_job,
                        out.hook_event,
                        Some(out.hook_payload),
                    );
                    HostOperationResponse::ok_data(json!({
                        "ok": true,
                        "order": out.order,
                        "items": out.items,
                        "restocked": out.restocked,
                    }))
                }
                Err(msg) => HostOperationResponse::err(msg),
            }
        }
        HostReadRequest::CommerceAddOrderNote(r) => {
            let _lease_opt = match admit_commerce_write_lease(extras) {
                Ok(l) => l,
                Err(resp) => return resp,
            };
            match add_order_note_from_gateway(
                db,
                plugin_id,
                r.id,
                r.order_number.as_deref(),
                &r.message,
            )
            .await
            {
                Ok((order_id, event_id)) => HostOperationResponse::ok_data(json!({
                    "ok": true,
                    "order_id": order_id,
                    "event_id": event_id,
                })),
                Err(msg) => HostOperationResponse::err(msg),
            }
        }
        _ => HostOperationResponse::err("Unsupported commerce host request."),
    }
}
