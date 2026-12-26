use super::*;

pub(crate) fn admit_host_write_lease(
    extras: &HostReadExtras,
) -> Result<Option<crate::operations::MutationLease>, HostOperationResponse> {
    if extras.recovery.as_ref().is_some_and(|r| r.is_safe_mode()) {
        return Err(HostOperationResponse::err(
            "service_unavailable: Site is in safe mode; writes are temporarily locked.",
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

pub(super) fn admit_staged_commit_lease(
    recovery: Option<&crate::config::RecoveryState>,
    coordinator: Option<&Arc<crate::operations::SiteCoordinator>>,
    has_active_mutation_lease: bool,
    active_mutation_lease: Option<&crate::operations::MutationLease>,
) -> Result<Option<crate::operations::MutationLease>, PluginError> {
    if let Some(existing) = active_mutation_lease {
        return Ok(Some(existing.clone()));
    }
    if has_active_mutation_lease {
        return Ok(None);
    }
    if recovery.is_some_and(|r| r.is_safe_mode()) {
        return Err(PluginError::Internal(
            "Site is in safe mode; staged writes rejected.".into(),
        ));
    }
    match coordinator {
        Some(coord) => coord
            .admit_mutation()
            .map(Some)
            .map_err(|e| PluginError::Internal(format!("Mutation lease unavailable: {e}"))),
        None => Ok(None),
    }
}

pub(super) async fn execute_leased_db_or_customer_write(
    db: &SqlitePool,
    owner_kind: ExtensionOwnerKind,
    plugin_id: &str,
    manifest: &PluginManifest,
    plugin_db: Option<&crate::storage::plugin_db::PluginDbManager>,
    extras: &HostReadExtras,
    req: HostReadRequest,
) -> HostOperationResponse {
    let is_db = matches!(
        req,
        HostReadRequest::DbExec { .. } | HostReadRequest::DbBatch { .. }
    );
    if owner_kind != ExtensionOwnerKind::Plugin {
        let msg = if is_db {
            "od.db is only available to plugins."
        } else {
            "od.customer is only available to plugins."
        };
        return HostOperationResponse::err(msg);
    }
    let _lease = match admit_host_write_lease(extras) {
        Ok(l) => l,
        Err(resp) => return resp,
    };
    if is_db {
        let Some(mgr) = plugin_db else {
            return HostOperationResponse::err(
                "Plugin isolated SQLite manager is not available.",
            );
        };
        host_ops::execute_plugin_db_request(mgr, plugin_id, manifest, req).await
    } else {
        host_ops::execute_plugin_customer_request(db, req).await
    }
}
