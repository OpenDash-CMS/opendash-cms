//! Per-plugin update draining and worker/SQLite eviction barrier.
//! Must be entered BEFORE acquiring `package_fs::gate().write()`.

use std::time::{Duration, Instant};

use super::*;

pub struct PluginUpdateFenceGuard {
    runtime: PluginRuntime,
    plugin_id: String,
}

impl Drop for PluginUpdateFenceGuard {
    fn drop(&mut self) {
        self.runtime.end_plugin_drain(&self.plugin_id);
    }
}

impl PluginManager {
    pub(super) fn ensure_plugin_not_draining(
        &self,
        plugin_id: &str,
        correlation_id: &str,
    ) -> Result<(), (StatusCode, PluginRunResponse)> {
        if self.runtime.is_plugin_draining(plugin_id) {
            return Err((
                StatusCode::CONFLICT,
                PluginRunResponse {
                    core_origin: true,
                    success: false,
                    data: None,
                    error: Some("Plugin is busy updating; retry shortly.".into()),
                    code: Some("plugin_busy".into()),
                    correlation_id: correlation_id.to_owned(),
                    confirmation: None,
                },
            ));
        }
        Ok(())
    }

    pub async fn drain_and_evict_plugin(
        &self,
        plugin_id: &str,
        max_wait: Duration,
    ) -> Result<PluginUpdateFenceGuard, ()> {
        if !self.runtime.try_begin_plugin_drain(plugin_id) {
            return Err(());
        }
        let guard = PluginUpdateFenceGuard {
            runtime: self.runtime.clone(),
            plugin_id: plugin_id.to_owned(),
        };

        let notifier = self.runtime.plugin_drain_notifier();
        let owner = RuntimeOwner::plugin(plugin_id);
        let deadline = Instant::now() + max_wait;

        loop {
            let active_execs = self.runtime.active_plugin_count(plugin_id);
            let active_lease = self
                .active_action_leases
                .lock()
                .map(|leases| leases.contains(&owner))
                .unwrap_or(false);
            if active_execs == 0 && !active_lease {
                break;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(());
            }
            let step = remaining.min(Duration::from_millis(25));
            let _ = tokio::time::timeout(step, notifier.notified()).await;
        }

        self.runtime.invalidate_plugin_worker(plugin_id).await;
        self.plugin_db().evict_plugin(plugin_id).await;
        Ok(guard)
    }
}
