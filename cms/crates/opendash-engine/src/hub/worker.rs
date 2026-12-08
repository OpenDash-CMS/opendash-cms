use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use opendash_core::hub::HubFullSyncReport;

use super::{
    auto_sign::maybe_auto_sign_updates_feed, cloud_feed::sync_cloud_feed_from_db,
    github_sync::sync_hub_github_entries, is_hub_mode_enabled,
};
use crate::{
    error::{ApiError, ApiResult},
    state::AppState,
};

const COALESCE_WINDOW: Duration = Duration::from_millis(350);
const MAINTENANCE_RETRY_BACKOFF: Duration = Duration::from_secs(2);
const RENEWAL_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

static HUB_SYNC_RUN_MUTEXES: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn hub_sync_run_mutex(site_root: &Path) -> Arc<tokio::sync::Mutex<()>> {
    let key = std::fs::canonicalize(site_root).unwrap_or_else(|_| site_root.to_path_buf());
    let mut map = HUB_SYNC_RUN_MUTEXES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(
        map.entry(key)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
    )
}

/// Runs all 3 Hub sync phases under the per-site outer run lock:
/// Phase 1 GitHub CPT fetch -> Phase 2 Cloud Library feed -> Phase 3 UpdatesV1 auto-sign/renewal.
pub async fn run_full_hub_sync(state: &AppState, force: bool) -> ApiResult<HubFullSyncReport> {
    if !is_hub_mode_enabled(state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    if state.coordinator.is_maintenance_active() {
        return Err(ApiError::service_unavailable(
            "Hub sync is paused during backup/restore maintenance.",
        ));
    }
    let run_mutex = hub_sync_run_mutex(state.coordinator.paths().site_root());
    let _run_guard = run_mutex.lock().await;

    let github = sync_hub_github_entries(state, force).await?;
    let _ = sync_cloud_feed_from_db(state).await?;
    let (auto_signed_sequence, auto_sign_skipped_reason) =
        maybe_auto_sign_updates_feed(state, force).await?;

    Ok(HubFullSyncReport {
        github,
        cloud_feed_synced: true,
        auto_signed_sequence,
        auto_sign_skipped_reason,
    })
}

async fn run_worker_cycle(state: &AppState) {
    if !is_hub_mode_enabled(state).await.unwrap_or(false) {
        return;
    }
    let run_mutex = hub_sync_run_mutex(state.coordinator.paths().site_root());
    let _run_guard = run_mutex.lock().await;
    if crate::config::env_hub_github_auto_sync_enabled() {
        let _ = sync_hub_github_entries(state, false).await;
    }
    let _ = sync_cloud_feed_from_db(state).await;
    let _ = maybe_auto_sign_updates_feed(state, false).await;
}

/// Attaches the single coalescing background worker that syncs GitHub Hub CPTs,
/// `<site_root>/cloud-library/v1`, and optional `<site_root>/updates/v1` auto-signing/renewal.
pub fn ensure_hub_worker_attached(state: &AppState) {
    if !state.coordinator.mark_hub_worker_started() {
        return;
    }
    if tokio::runtime::Handle::try_current().is_err() {
        return;
    }
    let Some(mut dirty_rx) = state.hooks.attach_cloud_feed_notifier() else {
        return;
    };
    let mut maint_rx = state.coordinator.maintenance_cancel_rx();
    let mut shut_rx = state.coordinator.shutdown_rx();
    let worker_state = state.clone();

    tokio::spawn(async move {
        let mut pending_sync = true;
        let mut scheduled_renewal = true;
        let mut renewal_tick = tokio::time::interval(RENEWAL_INTERVAL);
        renewal_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let _ = renewal_tick.tick().await;

        loop {
            if !pending_sync {
                tokio::select! {
                    changed = dirty_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        pending_sync = true;
                    }
                    _ = renewal_tick.tick() => {
                        pending_sync = true;
                        scheduled_renewal = true;
                    }
                    _ = shut_rx.changed() => {
                        if *shut_rx.borrow() {
                            break;
                        }
                    }
                }
            }

            if !pending_sync {
                continue;
            }

            // Coalesce burst edits (e.g. Studio auto-saves, taxonomy + publish commits).
            tokio::select! {
                _ = tokio::time::sleep(COALESCE_WINDOW) => {}
                _ = shut_rx.changed() => {
                    if *shut_rx.borrow() {
                        break;
                    }
                }
            }
            if *shut_rx.borrow() {
                break;
            }
            let _ = dirty_rx.borrow_and_update();
            if !scheduled_renewal && !worker_state.hooks.has_unsynced_cloud_feed_changes() {
                pending_sync = false;
                continue;
            }

            if *maint_rx.borrow() || worker_state.coordinator.is_maintenance_active() {
                tokio::select! {
                    _ = tokio::time::sleep(MAINTENANCE_RETRY_BACKOFF) => {}
                    _ = maint_rx.changed() => {}
                    _ = shut_rx.changed() => {
                        if *shut_rx.borrow() {
                            break;
                        }
                    }
                }
                continue;
            }

            pending_sync = false;
            scheduled_renewal = false;
            run_worker_cycle(&worker_state).await;
        }
    });
}
