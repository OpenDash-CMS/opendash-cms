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
            return HostOperationResponse::err("Plugin isolated SQLite manager is not available.");
        };
        host_ops::execute_plugin_db_request(mgr, plugin_id, manifest, req).await
    } else {
        host_ops::execute_plugin_customer_request(db, req).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn write_lease_blocks_unleased_writes_in_safe_mode_and_isolates_public_post_sem() {
        let safe = crate::config::RecoveryState::new(true);
        let mut extras = HostReadExtras::default();
        extras.recovery = Some(safe.clone());
        extras.has_active_mutation_lease = false;
        assert!(admit_host_write_lease(&extras).is_err());
        assert!(admit_staged_commit_lease(Some(&safe), None, false, None).is_err());
        assert!(admit_staged_commit_lease(Some(&safe), None, true, None).is_ok());

        let rt = PluginRuntime::with_secrets_root(std::env::temp_dir().join("od_sec12_sem_test"));
        let p1 = rt
            .public_route_post_semaphore()
            .clone()
            .try_acquire_owned()
            .unwrap();
        let p2 = rt
            .public_route_post_semaphore()
            .clone()
            .try_acquire_owned()
            .unwrap();
        let p3 = rt
            .public_route_post_semaphore()
            .clone()
            .try_acquire_owned()
            .unwrap();
        let p4 = rt
            .public_route_post_semaphore()
            .clone()
            .try_acquire_owned()
            .unwrap();
        assert!(rt.public_route_post_semaphore().try_acquire().is_err());
        assert!(
            rt.background_public_semaphore().try_acquire().is_ok(),
            "exhausting public_route_post_semaphore must not starve background_public_semaphore"
        );
        drop((p1, p2, p3, p4));
    }
}
