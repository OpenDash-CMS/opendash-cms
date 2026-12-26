use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use opendash_core::hooks::ExecutionPrincipal;
use serde_json::json;
use sqlx::SqlitePool;
use tokio::sync::watch;

use crate::{
    config::RecoveryState,
    operations::SiteCoordinator,
    plugin::{
        PluginManager,
        cron::{current_utc_secs, format_utc_rfc3339},
        host_ops::{HostOperationResponse, HostReadRequest},
        runtime::HostReadExtras,
    },
    storage::plugin::{
        PLUGIN_JOB_RETENTION_SECS, PluginJobRecord, claim_next_due_plugin_job,
        cleanup_terminal_plugin_jobs, enqueue_plugin_job, get_plugin_job, mark_plugin_job_failed,
        mark_plugin_job_succeeded, recover_interrupted_plugin_jobs_on_startup,
        release_unrun_plugin_job,
    },
};

pub fn plugin_job_backoff_secs(attempt: i64) -> i64 {
    let shift = attempt.saturating_sub(1).clamp(0, 10) as u32;
    30i64.saturating_mul(1i64 << shift).min(3_600)
}

pub(crate) async fn execute_job_host_read(
    db: &SqlitePool,
    plugin_id: &str,
    principal: ExecutionPrincipal,
    extras: &HostReadExtras,
    req: HostReadRequest,
) -> HostOperationResponse {
    match req {
        HostReadRequest::JobEnqueue(enqueue_req) => {
            let _lease = match crate::plugin::runtime::admit_host_write_lease(extras) {
                Ok(l) => l,
                Err(resp) => return resp,
            };
            let payload_json = match serde_json::to_string(&enqueue_req.payload) {
                Ok(s) => s,
                Err(_) => return HostOperationResponse::err("Invalid job payload."),
            };
            let delay_secs = enqueue_req.delay_secs.unwrap_or(0);
            let max_attempts = enqueue_req.max_attempts.unwrap_or(5);
            let now_secs = current_utc_secs();
            let now_iso = format_utc_rfc3339(now_secs);
            let available_iso = format_utc_rfc3339(now_secs.saturating_add(delay_secs));
            match enqueue_plugin_job(
                db,
                plugin_id,
                &enqueue_req.job_name,
                enqueue_req.idempotency_key.as_deref(),
                &payload_json,
                principal,
                delay_secs,
                max_attempts,
                &now_iso,
                &available_iso,
            )
            .await
            {
                Ok((job, created)) => {
                    if job.status == "pending" && delay_secs == 0 {
                        extras.job_enqueued_flag.store(true, Ordering::Release);
                    }
                    HostOperationResponse::ok_data(json!({
                        "job": job,
                        "deduplicated": !created,
                    }))
                }
                Err(err) => HostOperationResponse::err(err.1.to_string()),
            }
        }
        HostReadRequest::JobStatus(status_req) => {
            match get_plugin_job(db, plugin_id, status_req.job_id.trim()).await {
                Ok(Some(job)) => HostOperationResponse::ok_data(json!({ "job": job })),
                Ok(None) => HostOperationResponse::err("not_found: plugin job not found."),
                Err(err) => HostOperationResponse::err(err.1.to_string()),
            }
        }
        _ => HostOperationResponse::err("unsupported_job_request"),
    }
}

pub(crate) async fn run_claimed_plugin_job(
    db: &SqlitePool,
    plugins: &PluginManager,
    job: PluginJobRecord,
) {
    let outcome = plugins.run_owner_job(&job).await;
    let now_secs = current_utc_secs();
    let now_iso = format_utc_rfc3339(now_secs);
    match outcome {
        Ok(resp) if resp.success => {
            let _ = mark_plugin_job_succeeded(db, &job.id, &now_iso).await;
        }
        Err((_st, ref resp))
            if matches!(
                resp.code.as_deref(),
                Some("concurrency_limit" | "safe_mode" | "disabled")
            ) =>
        {
            let _ = release_unrun_plugin_job(db, &job.id, &now_iso).await;
        }
        Ok(resp) => {
            let next_attempts = job.attempts.saturating_add(1);
            let backoff = plugin_job_backoff_secs(next_attempts);
            let next_avail = format_utc_rfc3339(now_secs.saturating_add(backoff));
            let err_msg = resp
                .error
                .as_deref()
                .unwrap_or("Plugin job reported failure");
            let _ = mark_plugin_job_failed(
                db,
                &job.id,
                err_msg,
                next_attempts,
                job.max_attempts,
                &next_avail,
                &now_iso,
            )
            .await;
        }
        Err((_st, resp)) => {
            let next_attempts = job.attempts.saturating_add(1);
            let backoff = plugin_job_backoff_secs(next_attempts);
            let next_avail = format_utc_rfc3339(now_secs.saturating_add(backoff));
            let err_msg = resp
                .error
                .as_deref()
                .unwrap_or("Plugin job execution failed");
            let _ = mark_plugin_job_failed(
                db,
                &job.id,
                err_msg,
                next_attempts,
                job.max_attempts,
                &next_avail,
                &now_iso,
            )
            .await;
        }
    }
}

pub async fn drain_due_plugin_jobs_once(
    db: &SqlitePool,
    plugins: &PluginManager,
    coordinator: &SiteCoordinator,
    recovery: &RecoveryState,
    maint_rx: &watch::Receiver<bool>,
    shutdown_rx: &watch::Receiver<bool>,
) {
    for _ in 0..128 {
        if recovery.is_safe_mode() || *maint_rx.borrow() || *shutdown_rx.borrow() {
            break;
        }
        let Ok(lease) = coordinator.admit_mutation() else {
            break;
        };
        let now_iso = format_utc_rfc3339(current_utc_secs());
        let Ok(Some(job)) = claim_next_due_plugin_job(db, &now_iso).await else {
            drop(lease);
            break;
        };
        if recovery.is_safe_mode() || *maint_rx.borrow() || *shutdown_rx.borrow() {
            let _ = release_unrun_plugin_job(db, &job.id, &now_iso).await;
            drop(lease);
            break;
        }
        run_claimed_plugin_job(db, plugins, job).await;
        drop(lease);
    }
}

pub fn spawn_plugin_job_worker(
    db: SqlitePool,
    plugins: Arc<PluginManager>,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let mut maint_rx = coordinator.maintenance_cancel_rx();
    let wakeup = plugins.job_wakeup();
    tokio::spawn(async move {
        let _ = recover_interrupted_plugin_jobs_on_startup(&db).await;
        let mut interval = tokio::time::interval(Duration::from_secs(2));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut last_cleanup_secs: i64 = 0;

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = maint_rx.changed() => {}
                _ = wakeup.notified() => {
                    drain_due_plugin_jobs_once(
                        &db,
                        &plugins,
                        &coordinator,
                        &recovery,
                        &maint_rx,
                        &shutdown_rx,
                    )
                    .await;
                }
                _ = interval.tick() => {
                    if *shutdown_rx.borrow() || *maint_rx.borrow() || recovery.is_safe_mode() {
                        continue;
                    }
                    drain_due_plugin_jobs_once(
                        &db,
                        &plugins,
                        &coordinator,
                        &recovery,
                        &maint_rx,
                        &shutdown_rx,
                    )
                    .await;
                    let now_secs = current_utc_secs();
                    if now_secs.saturating_sub(last_cleanup_secs) >= 3_600 {
                        last_cleanup_secs = now_secs;
                        let cutoff = format_utc_rfc3339(now_secs - PLUGIN_JOB_RETENTION_SECS);
                        let _ = cleanup_terminal_plugin_jobs(&db, &cutoff).await;
                    }
                }
            }
        }
    });
}

pub fn spawn_plugin_workers(state: &crate::state::AppState, shutdown_rx: watch::Receiver<bool>) {
    crate::plugin::cron::spawn_cron_scheduler(
        state.db.clone(),
        state.plugin_manager.clone(),
        state.coordinator.clone(),
        crate::plugin::cron::global_cron_guard(),
        shutdown_rx.clone(),
    );
    spawn_plugin_job_worker(
        state.db.clone(),
        state.plugin_manager.clone(),
        state.coordinator.clone(),
        state.recovery.clone(),
        shutdown_rx,
    );
}
