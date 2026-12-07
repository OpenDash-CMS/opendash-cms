use std::time::Duration;

use super::{cloud_feed::sync_cloud_feed_from_db, is_hub_mode_enabled};
use crate::state::AppState;

const COALESCE_WINDOW: Duration = Duration::from_millis(350);
const MAINTENANCE_RETRY_BACKOFF: Duration = Duration::from_secs(2);

/// Attaches the single coalescing background worker that materializes
/// `<site_root>/cloud-library/v1` whenever `cloud_template` or its taxonomies change.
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
        let mut pending_sync = false;
        loop {
            if !pending_sync {
                tokio::select! {
                    changed = dirty_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        pending_sync = true;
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
            if !worker_state.hooks.has_unsynced_cloud_feed_changes() {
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
            if is_hub_mode_enabled(&worker_state).await.unwrap_or(false) {
                let _ = sync_cloud_feed_from_db(&worker_state).await;
            }
        }
    });
}
