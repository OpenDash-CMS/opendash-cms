use super::*;
use crate::l10n::host_extractors::HostJson;

pub async fn create_restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(req): HostJson<CreateRestoreRequest>,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    let source_id = req.source_id()?.to_owned();
    if req.passphrase.is_empty() {
        return Err(ApiError::bad_request("Passphrase không được để trống."));
    }
    let request_id = match req.request_id {
        Some(raw) => {
            if !crate::storage::operations::is_valid_job_id(&raw) {
                return Err(ApiError::bad_request("request_id phải là 64 ký tự hex."));
            }
            raw
        }
        None => crate::auth::generate_random_token(),
    };

    let paths = state.coordinator.paths().clone();
    let artifact_gate = state.backup_registry.artifact_access.read().await;
    let artifact_lease = req
        .artifact_id
        .as_ref()
        .map(|id| state.backup_registry.acquire_download_lease(id));
    let upload_path = if let Some(ref id) = req.artifact_id {
        let job = crate::storage::operations::get_job(&state.db, id)
            .await?
            .ok_or_else(|| ApiError::not_found("Backup not found."))?;
        let meta: crate::backup::BackupSummaryMetadata = job
            .summary_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .ok_or_else(|| ApiError::not_found("Backup metadata not found."))?;
        if job.kind != OperationKind::Backup
            || job.state != crate::storage::operations::OperationState::Succeeded
            || meta.deleted
        {
            return Err(ApiError::not_found("Backup not available."));
        }
        let root = paths.backups_artifacts_dir();
        crate::secrets::ensure_no_reparse_or_symlink(&root)?;
        let path = crate::backup::artifact_path_for_job(&paths, id);
        crate::secrets::ensure_no_reparse_or_symlink(&path)?;
        let canonical = std::fs::canonicalize(&path)
            .map_err(|_| ApiError::not_found("Backup file not found."))?;
        let root = std::fs::canonicalize(root)
            .map_err(|_| ApiError::not_found("Backup directory not found."))?;
        if !canonical.starts_with(&root) {
            return Err(ApiError::bad_request(
                "Backup path escapes artifact directory.",
            ));
        }
        canonical
    } else {
        paths
            .backups_staging_dir()
            .join("restore-uploads")
            .join(format!("{}.odbackup.age", source_id))
    };
    crate::secrets::ensure_no_reparse_or_symlink(&upload_path)?;
    if !upload_path.is_file() {
        return Err(ApiError::not_found("Backup file not found."));
    }
    drop(artifact_gate);
    let mutation_lease = state.coordinator.admit_mutation()?;

    let job_id = crate::auth::generate_random_token();
    let job = crate::storage::operations::create_job(
        &state.db,
        crate::storage::operations::JobCreateInput {
            id: job_id.clone(),
            kind: OperationKind::Restore,
            actor_user_id: Some(admin.user.id.to_string()),
            reason: req.reason,
        },
    )
    .await?;

    let running_job = crate::storage::operations::transition_job_cas(
        &state.db,
        &job_id,
        crate::storage::operations::JobTransitionInput {
            expected_version: job.version,
            next_state: crate::storage::operations::OperationState::Running,
            summary_json: None,
            error_code: None,
            error_message: None,
        },
    )
    .await?;

    drop(mutation_lease);
    let target_root = paths.backups_restored_dir().join(&job_id);
    let private_dir = paths
        .backups_staging_dir()
        .join(format!("restore-{job_id}"));
    let db_clone = state.db.clone();
    let reg_clone = std::sync::Arc::clone(&state.backup_registry);
    let job_id_clone = job_id.clone();
    let upload_id_clone = req.upload_id.clone();
    let artifact_id_clone = req.artifact_id.clone();
    let coordinator = std::sync::Arc::clone(&state.coordinator);
    let running_version = running_job.version;

    let worker_req = crate::backup_worker::RestoreWorkerRequest {
        input_path: upload_path.clone(),
        private_dir: private_dir.clone(),
        generated_target: target_root.clone(),
        source_site_root: paths.site_root().to_path_buf(),
        source_db_path: paths.db_path().to_path_buf(),
        job_id: job_id.clone(),
        passphrase: req.passphrase,
        failpoint: None,
    };

    let cancel_flag = state.backup_registry.register_cancel_flag(&job_id);
    let cancel_flag_task = std::sync::Arc::clone(&cancel_flag);
    let handle = tokio::spawn(async move {
        let _artifact_lease = artifact_lease;
        let res = spawn_restore_worker_process(
            worker_req,
            std::time::Duration::from_secs(300),
            std::sync::Arc::clone(&cancel_flag_task),
        )
        .await;
        let _ = std::fs::remove_dir_all(&private_dir);
        if upload_id_clone.is_some() {
            let _ = std::fs::remove_file(&upload_path);
        }
        // Worker I/O holds no MutationLease. Acquire only for the receipt write.
        let completion_lease = loop {
            if let Ok(lease) = coordinator.admit_mutation() {
                break lease;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        };
        if cancel_flag_task.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = std::fs::remove_dir_all(&target_root);
            let _ = crate::storage::operations::transition_job_cas(
                &db_clone,
                &job_id_clone,
                crate::storage::operations::JobTransitionInput {
                    expected_version: running_version,
                    next_state: crate::storage::operations::OperationState::Cancelled,
                    summary_json: None,
                    error_code: Some("cancelled_by_admin".into()),
                    error_message: Some("Tác vụ đã bị hủy bởi Admin.".into()),
                },
            )
            .await;
        } else {
            match res {
                Ok(resp) => {
                    let summary = RestoreSummaryMetadata {
                        upload_id: upload_id_clone,
                        artifact_id: artifact_id_clone,
                        request_id,
                        target_root: resp
                            .target_root
                            .unwrap_or(target_root)
                            .to_string_lossy()
                            .into_owned(),
                        schema_version: resp.schema_version.unwrap_or(0),
                        db_sha256: resp.db_sha256.unwrap_or_default(),
                        file_count: resp.file_count.unwrap_or(0),
                    };
                    let _ = crate::storage::operations::transition_job_cas(
                        &db_clone,
                        &job_id_clone,
                        crate::storage::operations::JobTransitionInput {
                            expected_version: running_version,
                            next_state: crate::storage::operations::OperationState::Succeeded,
                            summary_json: Some(serde_json::to_string(&summary).unwrap_or_default()),
                            error_code: None,
                            error_message: None,
                        },
                    )
                    .await;
                }
                Err(err) => {
                    let _ = crate::storage::operations::transition_job_cas(
                        &db_clone,
                        &job_id_clone,
                        crate::storage::operations::JobTransitionInput {
                            expected_version: running_version,
                            next_state: crate::storage::operations::OperationState::Failed,
                            summary_json: None,
                            error_code: Some("restore_failed".into()),
                            error_message: Some(err.1.into_owned()),
                        },
                    )
                    .await;
                }
            }
        }
        drop(completion_lease);
        reg_clone.clear_job(&job_id_clone);
    });
    state
        .backup_registry
        .register_task_handle(&job_id, handle)
        .await;

    Ok((
        StatusCode::ACCEPTED,
        Json(super::job_i18n::localize_operation_job(running_job, &state).await),
    ))
}

impl CreateRestoreRequest {
    fn source_id(&self) -> ApiResult<&str> {
        let id = match (&self.upload_id, &self.artifact_id) {
            (Some(id), None) | (None, Some(id)) => id,
            _ => {
                return Err(ApiError::bad_request(
                    "Choose exactly one upload_id or artifact_id.",
                ));
            }
        };
        if !crate::storage::operations::is_valid_job_id(id) {
            return Err(ApiError::bad_request(
                "Backup source ID must be 64 hexadecimal characters.",
            ));
        }
        Ok(id)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_source_requires_one_valid_identity() {
        let id = "a".repeat(64);
        for value in [
            serde_json::json!({"passphrase":"secret"}),
            serde_json::json!({"passphrase":"secret","artifact_id":id,"upload_id":id}),
            serde_json::json!({"passphrase":"secret","artifact_id":"../bad"}),
        ] {
            let req: CreateRestoreRequest = serde_json::from_value(value).unwrap();
            assert!(req.source_id().is_err());
        }
        let req: CreateRestoreRequest =
            serde_json::from_value(serde_json::json!({"passphrase":"secret","artifact_id":id}))
                .unwrap();
        assert_eq!(req.source_id().unwrap(), id);
    }
}
