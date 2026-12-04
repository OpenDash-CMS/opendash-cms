use super::*;

impl PluginRuntime {
    pub async fn invalidate_worker_pool(&self) {
        self.worker_pool.invalidate_all().await;
    }

    #[allow(dead_code)]
    pub async fn invalidate_plugin_worker(&self, plugin_id: &str) {
        self.worker_pool.invalidate_plugin(plugin_id).await;
    }
}

#[cfg(test)]
pub(crate) static TEST_STAGE_WRITE_BARRIER_HIT: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
pub(crate) static TEST_STAGE_WRITE_PAUSE: AtomicBool = AtomicBool::new(false);
