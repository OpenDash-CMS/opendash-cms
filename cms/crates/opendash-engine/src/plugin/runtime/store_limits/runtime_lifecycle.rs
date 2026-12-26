use super::*;

impl PluginRuntime {
    pub fn with_plugin_db_root(mut self, db_root: PathBuf) -> Self {
        self.plugin_db = Arc::new(crate::storage::plugin_db::PluginDbManager::new(db_root));
        self
    }

    pub fn plugin_db(&self) -> &Arc<crate::storage::plugin_db::PluginDbManager> {
        &self.plugin_db
    }

    fn wire_smtp(&self, smtp: &crate::smtp::SmtpService) {
        if let Some(ref lock) = self.hook_dispatcher
            && let Some(weak) = lock.get()
            && let Some(arc) = weak.upgrade()
        {
            smtp.attach_dispatcher(&arc);
        }
        if let Some(ref coord) = self.coordinator {
            smtp.attach_coordinator(coord);
        }
    }

    pub fn attach_smtp_dispatcher(&self, dispatcher: &Arc<crate::hooks::HookDispatcher>) {
        if let Some(ref smtp) = self.smtp_service {
            smtp.attach_dispatcher(dispatcher);
        }
    }

    pub fn with_smtp_service(mut self, smtp: Arc<crate::smtp::SmtpService>) -> Self {
        self.wire_smtp(&smtp);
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
        if let Some(weak) = dispatcher.get()
            && let Some(arc) = weak.upgrade()
            && let Some(ref smtp) = self.smtp_service
        {
            smtp.attach_dispatcher(&arc);
        }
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
        if let Some(ref smtp) = self.smtp_service {
            smtp.attach_coordinator(&coordinator);
        }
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

    pub fn is_plugin_draining(&self, plugin_id: &str) -> bool {
        self.plugin_drain_state
            .lock()
            .map(|guard| guard.draining.contains(plugin_id))
            .unwrap_or(false)
    }

    pub(crate) fn try_begin_plugin_drain(&self, plugin_id: &str) -> bool {
        let Ok(mut guard) = self.plugin_drain_state.lock() else {
            return false;
        };
        guard.draining.insert(plugin_id.to_owned())
    }

    pub(crate) fn end_plugin_drain(&self, plugin_id: &str) {
        if let Ok(mut guard) = self.plugin_drain_state.lock() {
            guard.draining.remove(plugin_id);
        }
        self.plugin_drain_notify.notify_waiters();
    }

    pub(crate) fn active_plugin_count(&self, plugin_id: &str) -> usize {
        self.plugin_drain_state
            .lock()
            .map(|guard| guard.active.get(plugin_id).copied().unwrap_or(0))
            .unwrap_or(0)
    }

    pub(crate) fn plugin_drain_notifier(&self) -> Arc<tokio::sync::Notify> {
        Arc::clone(&self.plugin_drain_notify)
    }

    pub(super) fn acquire_plugin_exec_guard(
        &self,
        owner_kind: ExtensionOwnerKind,
        plugin_id: &str,
    ) -> Result<Option<PluginExecCounterGuard>, PluginError> {
        if owner_kind != ExtensionOwnerKind::Plugin {
            return Ok(None);
        }
        let mut guard = self
            .plugin_drain_state
            .lock()
            .map_err(|_| PluginError::Internal("Plugin drain state poisoned.".into()))?;
        if guard.draining.contains(plugin_id) {
            return Err(PluginError::ConcurrencyLimit);
        }
        let entry = guard.active.entry(plugin_id.to_owned()).or_insert(0);
        *entry += 1;
        Ok(Some(PluginExecCounterGuard {
            state: Arc::clone(&self.plugin_drain_state),
            notify: Arc::clone(&self.plugin_drain_notify),
            plugin_id: plugin_id.to_owned(),
        }))
    }

    pub(super) async fn acquire_exec_permit(
        &self,
        execution_mode: HookExecutionMode,
        principal: ExecutionPrincipal,
        dispatch_depth: u8,
    ) -> Result<tokio::sync::OwnedSemaphorePermit, PluginError> {
        if execution_mode == HookExecutionMode::AsyncPostCommit && dispatch_depth <= 1 {
            // Burst post-commit dispatches (checkout low_stock loops / auto-approve reviews)
            // enter at dispatch_depth <= 1; queue on the 2-permit background pool before
            // nested custom hook checks so they never drop at 0ms on try_acquire_owned().
            tokio::time::timeout(
                Duration::from_secs(8),
                self.background_public_semaphore.clone().acquire_owned(),
            )
            .await
            .map_err(|_| PluginError::ConcurrencyLimit)?
            .map_err(|_| PluginError::ConcurrencyLimit)
        } else if dispatch_depth > 0 {
            self.nested_custom_hook_semaphore
                .clone()
                .try_acquire_owned()
                .map_err(|_| PluginError::ConcurrencyLimit)
        } else if matches!(
            execution_mode,
            HookExecutionMode::FilterRender
                | HookExecutionMode::FilterPublicEdge
                | HookExecutionMode::RouteGet
        ) || (execution_mode == HookExecutionMode::FilterAdminUi
            && principal == ExecutionPrincipal::Public)
        {
            tokio::time::timeout(
                PUBLIC_RENDER_SEMAPHORE_WAIT,
                self.public_render_semaphore.clone().acquire_owned(),
            )
            .await
            .map_err(|_| PluginError::ConcurrencyLimit)?
            .map_err(|_| PluginError::ConcurrencyLimit)
        } else if execution_mode == HookExecutionMode::FilterCommerceCartValidation {
            tokio::time::timeout(
                PUBLIC_RENDER_SEMAPHORE_WAIT,
                self.cart_validation_semaphore.clone().acquire_owned(),
            )
            .await
            .map_err(|_| PluginError::ConcurrencyLimit)?
            .map_err(|_| PluginError::ConcurrencyLimit)
        } else {
            let target_sem = match execution_mode {
                HookExecutionMode::FilterContactBeforeSubmit
                | HookExecutionMode::FilterAuthGuard
                | HookExecutionMode::FilterSeoSitemap => &self.background_public_semaphore,
                HookExecutionMode::FilterMailBeforeSend
                | HookExecutionMode::FilterMediaBeforeUpload
                    if !matches!(
                        principal,
                        ExecutionPrincipal::Admin | ExecutionPrincipal::Editor
                    ) =>
                {
                    &self.background_public_semaphore
                }
                HookExecutionMode::RoutePost if principal == ExecutionPrincipal::Public => {
                    &self.public_route_post_semaphore
                }
                HookExecutionMode::Standard if principal == ExecutionPrincipal::Public => {
                    &self.background_public_semaphore
                }
                _ => &self.admin_semaphore,
            };
            target_sem
                .clone()
                .try_acquire_owned()
                .map_err(|_| PluginError::ConcurrencyLimit)
        }
    }
}

pub(super) struct PluginExecCounterGuard {
    state: Arc<std::sync::Mutex<PluginDrainState>>,
    notify: Arc<tokio::sync::Notify>,
    plugin_id: String,
}

impl Drop for PluginExecCounterGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.state.lock()
            && let Some(cnt) = guard.active.get_mut(&self.plugin_id)
        {
            *cnt = cnt.saturating_sub(1);
            if *cnt == 0 {
                guard.active.remove(&self.plugin_id);
            }
        }
        self.notify.notify_waiters();
    }
}

#[cfg(test)]
pub(crate) static TEST_STAGE_WRITE_BARRIER_HIT: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
pub(crate) static TEST_STAGE_WRITE_PAUSE: AtomicBool = AtomicBool::new(false);
