use super::*;
use crate::{
    auth::{hash_password_blocking, validate_password, verify_password_blocking},
    storage::customers::{self, CustomerUpdateParams, normalize_and_validate_email},
};

fn customer_write_mode_allowed(execution_mode: HookExecutionMode) -> bool {
    matches!(
        execution_mode,
        HookExecutionMode::Standard
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::RoutePost
    )
}

fn check_customer_perm_and_cap(
    manifest: &PluginManifest,
    action_caps: Option<&[String]>,
    write: bool,
) -> Result<(), &'static str> {
    if write {
        if !manifest.permissions.customer_write {
            return Err("permission_denied: customer_write");
        }
        if let Some(caps) = action_caps
            && !caps.iter().any(|c| c == "customer_write")
        {
            return Err("permission_denied: action:customer_write");
        }
    } else {
        if !manifest.permissions.customer_read {
            return Err("permission_denied: customer_read");
        }
        if let Some(caps) = action_caps
            && !caps.iter().any(|c| c == "customer_read")
        {
            return Err("permission_denied: action:customer_read");
        }
    }
    Ok(())
}

pub(super) fn check_customer_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if matches!(
        execution_mode,
        HookExecutionMode::FilterAdminUi
            | HookExecutionMode::FilterMailBeforeSend
            | HookExecutionMode::FilterPublicEdge
            | HookExecutionMode::FilterSeoSitemap
            | HookExecutionMode::FilterMediaBeforeUpload
            | HookExecutionMode::FilterTaxonomyPrepareSave
    ) {
        return Err("od.customer APIs are forbidden in this filter execution mode.");
    }
    match req {
        HostReadRequest::CustomerGet { id, email } => {
            check_customer_perm_and_cap(manifest, action_caps, false)?;
            if id.is_none() && email.as_deref().map(str::trim).is_none_or(str::is_empty) {
                return Err("od.customer.get requires id or email.");
            }
            if let Some(em) = email {
                normalize_and_validate_email(em)?;
            }
        }
        HostReadRequest::CustomerList { .. } => {
            check_customer_perm_and_cap(manifest, action_caps, false)?;
        }
        HostReadRequest::CustomerVerifyPassword { email, password } => {
            if matches!(
                execution_mode,
                HookExecutionMode::FilterAuthGuard
                    | HookExecutionMode::FilterCommerceCartValidation
            ) {
                return Err(
                    "od.customer.verifyPassword is forbidden in auth/cart guard filters.",
                );
            }
            check_customer_perm_and_cap(manifest, action_caps, false)?;
            normalize_and_validate_email(email)?;
            if password.is_empty() || password.len() > 128 {
                return Err("Invalid customer password length.");
            }
        }
        HostReadRequest::CustomerCreate {
            email, password, ..
        } => {
            if !customer_write_mode_allowed(execution_mode) {
                return Err("od.customer.create is forbidden in read-only hooks or GET routes.");
            }
            check_customer_perm_and_cap(manifest, action_caps, true)?;
            normalize_and_validate_email(email)?;
            validate_password(password)?;
        }
        HostReadRequest::CustomerUpdate { id, .. } => {
            if !customer_write_mode_allowed(execution_mode) {
                return Err("od.customer.update is forbidden in read-only hooks or GET routes.");
            }
            check_customer_perm_and_cap(manifest, action_caps, true)?;
            if *id <= 0 {
                return Err("Invalid customer id.");
            }
        }
        _ => return Err("Unsupported customer host request."),
    }
    Ok(())
}

pub async fn execute_plugin_customer_request(
    db: &SqlitePool,
    req: HostReadRequest,
) -> HostOperationResponse {
    match req {
        HostReadRequest::CustomerGet { id, email } => {
            let res = if let Some(cid) = id {
                customers::get_customer_by_id(db, cid).await
            } else if let Some(em) = email {
                customers::get_customer_by_email(db, &em).await
            } else {
                return HostOperationResponse::err("od.customer.get requires id or email.");
            };
            match res {
                Ok(c) => HostOperationResponse::ok_data(json!({ "customer": c })),
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        HostReadRequest::CustomerList {
            search,
            status,
            limit,
            offset,
        } => {
            match customers::list_customers(
                db,
                search.as_deref(),
                status.as_deref(),
                limit.unwrap_or(50),
                offset.unwrap_or(0),
            )
            .await
            {
                Ok((items, total)) => {
                    HostOperationResponse::ok_data(json!({ "items": items, "total": total }))
                }
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        HostReadRequest::CustomerCreate {
            email,
            password,
            display_name,
            meta,
        } => {
            if let Err(msg) = validate_password(&password) {
                return HostOperationResponse::err(msg);
            }
            let hash = match hash_password_blocking(password).await {
                Ok(h) => h,
                Err(e) => return HostOperationResponse::err(e.1),
            };
            match customers::create_customer(
                db,
                &email,
                &hash,
                display_name.as_deref().unwrap_or(""),
                meta.as_ref(),
            )
            .await
            {
                Ok(c) => HostOperationResponse::ok_data(json!({ "customer": c })),
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        HostReadRequest::CustomerUpdate {
            id,
            display_name,
            status,
            email_verified,
            meta,
            merge_meta,
        } => {
            match customers::update_customer(
                db,
                id,
                CustomerUpdateParams {
                    display_name,
                    status,
                    email_verified,
                    meta,
                    merge_meta: merge_meta.unwrap_or(false),
                    new_password_hash: None,
                },
            )
            .await
            {
                Ok(c) => HostOperationResponse::ok_data(json!({ "customer": c })),
                Err(e) => HostOperationResponse::err(e.1),
            }
        }
        HostReadRequest::CustomerVerifyPassword { email, password } => {
            let found = match customers::find_customer_auth_by_email(db, &email).await {
                Ok(v) => v,
                Err(e) => return HostOperationResponse::err(e.1),
            };
            let Some((customer, hash)) = found else {
                return HostOperationResponse::ok_data(
                    json!({ "valid": false, "customer": Value::Null }),
                );
            };
            if customer.status != "active" {
                return HostOperationResponse::ok_data(
                    json!({ "valid": false, "customer": Value::Null }),
                );
            }
            let valid = verify_password_blocking(password, hash)
                .await
                .unwrap_or(false);
            HostOperationResponse::ok_data(json!({
                "valid": valid,
                "customer": if valid { serde_json::to_value(customer).unwrap_or(Value::Null) } else { Value::Null },
            }))
        }
        _ => HostOperationResponse::err("Unsupported customer host request."),
    }
}

pub(super) fn try_dispatch_customer_host_op(
    ctx: &mut HostContext,
    req: HostOperationRequest,
) -> Result<HostOperationResponse, HostOperationRequest> {
    let read_req = match req {
        HostOperationRequest::CustomerGet { id, email } => {
            HostReadRequest::CustomerGet { id, email }
        }
        HostOperationRequest::CustomerList {
            search,
            status,
            limit,
            offset,
        } => HostReadRequest::CustomerList {
            search,
            status,
            limit,
            offset,
        },
        HostOperationRequest::CustomerCreate {
            email,
            password,
            display_name,
            meta,
        } => HostReadRequest::CustomerCreate {
            email,
            password,
            display_name,
            meta,
        },
        HostOperationRequest::CustomerUpdate {
            id,
            display_name,
            status,
            email_verified,
            meta,
            merge_meta,
        } => HostReadRequest::CustomerUpdate {
            id,
            display_name,
            status,
            email_verified,
            meta,
            merge_meta,
        },
        HostOperationRequest::CustomerVerifyPassword { email, password } => {
            HostReadRequest::CustomerVerifyPassword { email, password }
        }
        other => return Err(other),
    };
    Ok(dispatch_host_read(ctx, read_req))
}
