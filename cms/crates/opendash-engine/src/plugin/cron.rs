use std::{
    collections::HashSet,
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use opendash_core::plugin::parse_cron_schedule;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, watch};

use crate::{
    operations::{MutationLease, SiteCoordinator},
    plugin::{PluginManager, manager::PluginRunResponse},
    storage::plugin::{list_due_cron_jobs, record_cron_run},
};

#[derive(Clone, Default)]
pub struct InFlightCronGuard {
    active: Arc<Mutex<HashSet<(String, String)>>>,
}

static CRON_GUARD: OnceLock<InFlightCronGuard> = OnceLock::new();

pub fn global_cron_guard() -> InFlightCronGuard {
    CRON_GUARD.get_or_init(InFlightCronGuard::default).clone()
}

impl InFlightCronGuard {
    pub async fn try_acquire(&self, plugin_id: &str, job_id: &str) -> Option<CronJobGuardToken> {
        let mut set = self.active.lock().await;
        let key = (plugin_id.to_string(), job_id.to_string());
        if set.contains(&key) {
            return None;
        }
        set.insert(key.clone());
        Some(CronJobGuardToken {
            active: self.active.clone(),
            key,
        })
    }
}

pub struct CronJobGuardToken {
    active: Arc<Mutex<HashSet<(String, String)>>>,
    key: (String, String),
}

impl Drop for CronJobGuardToken {
    fn drop(&mut self) {
        if let Ok(mut set) = self.active.try_lock() {
            set.remove(&self.key);
        }
    }
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    // Howard Hinnant's civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

pub fn current_utc_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub async fn execute_cron_job_with_lease(
    db: &SqlitePool,
    plugins: &PluginManager,
    _lease: &MutationLease,
    plugin_id: &str,
    job_id: &str,
    schedule: &str,
) -> Result<PluginRunResponse, String> {
    let now_secs = current_utc_secs();
    let now_iso = format_utc_rfc3339(now_secs);
    let next_secs = parse_cron_schedule(schedule)
        .map(|s| s.next_run_after_secs(now_secs))
        .unwrap_or(now_secs + 300);
    let next_iso = format_utc_rfc3339(next_secs);

    match plugins
        .run_owner_cron(plugin_id, job_id, schedule, &now_iso)
        .await
    {
        Ok(resp) => {
            let status = if resp.success { "ok" } else { "error" };
            let _ = record_cron_run(
                db,
                plugin_id,
                job_id,
                &now_iso,
                &next_iso,
                status,
                resp.error.as_deref(),
            )
            .await;
            Ok(resp)
        }
        Err((_status, resp)) => {
            let err_msg = resp.error.as_deref().unwrap_or("Cron execution failed");
            let _ = record_cron_run(
                db,
                plugin_id,
                job_id,
                &now_iso,
                &next_iso,
                "error",
                Some(err_msg),
            )
            .await;
            Err(err_msg.to_string())
        }
    }
}

pub fn spawn_cron_scheduler(
    db: SqlitePool,
    plugins: Arc<PluginManager>,
    coordinator: Arc<SiteCoordinator>,
    guard: InFlightCronGuard,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let mut maint_rx = coordinator.maintenance_cancel_rx();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = maint_rx.changed() => {}
                _ = interval.tick() => {
                    if *shutdown_rx.borrow() || *maint_rx.borrow() {
                        continue;
                    }
                    let now_iso = format_utc_rfc3339(current_utc_secs());
                    let Ok(due_jobs) = list_due_cron_jobs(&db, &now_iso).await else {
                        continue;
                    };
                    for (plugin_id, job) in due_jobs {
                        if *shutdown_rx.borrow() || *maint_rx.borrow() {
                            break;
                        }
                        let Some(_job_token) = guard.try_acquire(&plugin_id, &job.id).await else {
                            continue;
                        };
                        let Ok(lease) = coordinator.admit_mutation() else {
                            break;
                        };
                        let _ = execute_cron_job_with_lease(
                            &db,
                            &plugins,
                            &lease,
                            &plugin_id,
                            &job.id,
                            &job.schedule,
                        )
                        .await;
                    }
                }
            }
        }
    });
}
