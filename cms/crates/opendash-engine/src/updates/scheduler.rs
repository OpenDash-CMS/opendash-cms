//! Background periodic update checker and selective compatible auto-updater.

use std::time::Duration;

use opendash_core::updates::{format_policy_package_key, parse_policy_package_key};
use tokio::sync::watch;

use super::{
    apply::{AutoSkipOrApplied, apply_auto_update},
    helpers::{is_dev_overlay_active, write_updates_activity_log},
};
use crate::{state::AppState, storage::updates::record_auto_run_timestamp};

const INITIAL_DELAY: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_secs(6 * 3600);

pub async fn run_scheduler_cycle_once(state: &AppState) {
    if state.updates_service.is_safe_mode() || state.updates_service.is_disabled() {
        return;
    }
    let guard = {
        let _gate = crate::package_fs::gate().read().await;
        let Ok(mut tx) = state.db.begin().await else {
            return;
        };
        let Ok(i) = super::inventory::read(state, &mut tx).await else {
            return;
        };
        i.guard
    };
    let policy = guard.policy;
    if !policy.check_enabled {
        return;
    }

    let snap = match state
        .updates_service
        .get_or_refresh_feed(&state.db, &state.coordinator, false)
        .await
    {
        Ok(s) => s,
        Err(_) => return,
    };

    let mut applied_any = false;
    for raw_key in &policy.auto_update_packages {
        if state.updates_service.is_safe_mode() || state.updates_service.is_disabled() {
            break;
        }
        let Ok((kind, package_id)) = parse_policy_package_key(raw_key) else {
            continue;
        };
        if is_dev_overlay_active(kind, &package_id) {
            continue;
        }
        let target_key = format_policy_package_key(kind, &package_id);
        let in_feed = snap
            .index
            .packages
            .iter()
            .any(|r| format_policy_package_key(r.kind, &r.package_id) == target_key);
        if !in_feed {
            continue;
        }
        let Some(&generation) = guard.generations.get(raw_key) else {
            continue;
        };
        match apply_auto_update(state, kind, &package_id, generation).await {
            Ok(AutoSkipOrApplied::Applied(_)) => {
                applied_any = true;
            }
            Ok(AutoSkipOrApplied::Skipped) => {}
            Err(err) => {
                write_updates_activity_log(
                    state,
                    None,
                    None,
                    "package.auto_updated",
                    kind.as_str(),
                    Some(&package_id),
                    Some(&package_id),
                    "error",
                    i64::from(err.status_u16()),
                    Some(serde_json::json!({ "error": err.to_string() }).to_string()),
                )
                .await;
            }
        }
    }

    if applied_any {
        let now_str = jiff::Timestamp::now().to_string();
        let _ = record_auto_run_timestamp(&state.db, &state.coordinator, &now_str).await;
    }
}

pub fn spawn_updates_scheduler(state: AppState, mut shutdown_rx: watch::Receiver<bool>) {
    tokio::spawn(async move {
        let jitter_ms = (std::process::id() as u64 % 15) * 1000;
        let first_wait = INITIAL_DELAY + Duration::from_millis(jitter_ms);
        tokio::select! {
            _ = tokio::time::sleep(first_wait) => {}
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    return;
                }
            }
        }
        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            run_scheduler_cycle_once(&state).await;
            tokio::select! {
                _ = tokio::time::sleep(POLL_INTERVAL) => {}
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
            }
        }
    });
}
