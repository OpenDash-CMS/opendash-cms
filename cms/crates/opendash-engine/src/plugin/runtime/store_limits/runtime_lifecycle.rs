use super::*;

impl PluginRuntime {
    pub fn with_plugin_db_root(mut self, db_root: PathBuf) -> Self {
        self.plugin_db = Arc::new(crate::storage::plugin_db::PluginDbManager::new(db_root));
        self
    }

    pub fn plugin_db(&self) -> &Arc<crate::storage::plugin_db::PluginDbManager> {
        &self.plugin_db
    }

    pub fn with_smtp_service(mut self, smtp: Arc<crate::smtp::SmtpService>) -> Self {
        self.smtp_service = Some(smtp);
        self
    }

    pub fn with_plugins_root(mut self, plugins_root: PathBuf) -> Self {
        self.plugins_root = Some(plugins_root);
        self
    }

    pub fn with_themes_root(mut self, themes_root: PathBuf) -> Self {
        self.themes_root = Some(themes_root);
        self
    }

    pub fn with_hook_dispatcher(
        mut self,
        dispatcher: Arc<std::sync::OnceLock<std::sync::Weak<crate::hooks::HookDispatcher>>>,
    ) -> Self {
        self.hook_dispatcher = Some(dispatcher);
        self
    }

    pub fn with_temp_uploads(
        mut self,
        temp_uploads: Arc<crate::plugin::temp_uploads::TempUploadStore>,
    ) -> Self {
        self.temp_uploads = Some(temp_uploads);
        self
    }

    pub fn with_media_services(
        mut self,
        media_store: Arc<crate::media::MediaStore>,
        coordinator: Arc<crate::operations::SiteCoordinator>,
    ) -> Self {
        self.media_store = Some(media_store);
        self.coordinator = Some(coordinator);
        self
    }

    pub fn with_recovery_state(mut self, recovery: crate::config::RecoveryState) -> Self {
        self.recovery = Some(recovery);
        self
    }

    pub fn with_public_origin(mut self, public_origin: String) -> Self {
        self.public_origin = Some(public_origin);
        self
    }

    pub fn job_wakeup(&self) -> Arc<tokio::sync::Notify> {
        Arc::clone(&self.job_wakeup)
    }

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
