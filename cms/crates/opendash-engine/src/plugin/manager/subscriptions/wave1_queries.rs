use super::*;

impl PluginManager {
    /// Returns enabled healthy subscribers (`last_error IS NULL` for DB plugins) that
    /// subscribe to `event` and have read permission on `type_key`.
    pub async fn owner_batch_content_filter_subscriptions(
        &self,
        event: HookEvent,
        type_key: &str,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        let mut subs = Vec::new();
        let cache = self.ensure_manifest_cache().await?;
        let healthy_ids =
            crate::storage::admin_extensions::load_healthy_enabled_plugin_ids(&self.db_pool)
                .await
                .map_err(|e| e.1.to_string())?;
        let dev_overlay = crate::dev_mode::DevOverlayConfig::global();

        for (id, item) in cache {
            let is_healthy = dev_overlay.as_ref().is_some_and(|d| d.has_dev_plugin(&id))
                || healthy_ids.contains(&id);
            if is_healthy
                && item.manifest.can_read_content_type(type_key)
                && let Some(priority) = item.manifest.filter_priority_for_core(event)
            {
                subs.push(ExtensionSubscriber {
                    priority,
                    owner: RuntimeOwner::plugin(id),
                    theme_fence: None,
                });
            }
        }
        if let Some(theme) = self.ensure_active_theme_cache().await?
            && theme.manifest.can_read_content_type(type_key)
            && let Some(priority) = theme.manifest.filter_priority_for_core(event)
        {
            subs.push(ExtensionSubscriber {
                priority,
                owner: RuntimeOwner::theme(theme.theme_id),
                theme_fence: Some((theme.revision_id, theme.selection_version)),
            });
        }
        subs.sort_by(|a, b| (a.priority, &a.owner).cmp(&(b.priority, &b.owner)));
        Ok(subs)
    }

    pub async fn cached_healthy_plugin_manifest(&self, plugin_id: &str) -> Option<PluginManifest> {
        let is_dev = crate::dev_mode::DevOverlayConfig::global()
            .is_some_and(|d| d.has_dev_plugin(plugin_id));
        if !is_dev {
            let healthy = crate::storage::admin_extensions::is_plugin_enabled_and_healthy(
                &self.db_pool,
                plugin_id,
            )
            .await
            .ok()?;
            if !healthy {
                return None;
            }
        }
        self.cached_plugin_manifest(plugin_id).await
    }
}
