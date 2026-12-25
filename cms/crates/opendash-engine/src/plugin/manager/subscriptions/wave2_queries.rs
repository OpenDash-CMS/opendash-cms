//! Healthy subscription queries for Wave 2 content render, navigation,
//! media, taxonomy, and SEO/public edge hooks and filters.

use super::*;

impl PluginManager {
    async fn collect_healthy_subscribers(
        &self,
        event: HookEvent,
        plugin_pred: impl Fn(&PluginManifest) -> bool,
        theme_pred: impl Fn(&PluginManifest) -> bool,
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
                && plugin_pred(&item.manifest)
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
            && theme_pred(&theme.manifest)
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

    async fn collect_permission_hooks(
        &self,
        event: HookEvent,
        plugin_pred: impl Fn(&PluginManifest) -> bool,
        theme_pred: impl Fn(&PluginManifest) -> bool,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        let mut subs = Vec::new();
        let cache = self.ensure_manifest_cache().await?;
        for (id, item) in cache {
            if plugin_pred(&item.manifest)
                && let Some(priority) = item.manifest.hook_priority_for_core(event)
            {
                subs.push(ExtensionSubscriber {
                    priority,
                    owner: RuntimeOwner::plugin(id),
                    theme_fence: None,
                });
            }
        }
        if let Some(theme) = self.ensure_active_theme_cache().await?
            && theme_pred(&theme.manifest)
            && let Some(priority) = theme.manifest.hook_priority_for_core(event)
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

    /// Returns enabled healthy subscribers (`filter:content/render_html`) gated
    /// by `can_read_content_type(type_key)`.
    pub async fn owner_render_content_filter_subscriptions(
        &self,
        event: HookEvent,
        type_key: &str,
    ) -> Result<Vec<RenderFilterSubscriber>, String> {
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
                let revision_key = item
                    .revision_digest
                    .unwrap_or_else(|| format!("gen:{}", item.revision_generation));
                subs.push(RenderFilterSubscriber {
                    priority,
                    owner: RuntimeOwner::plugin(id),
                    revision_key,
                    render_cache: item.manifest.render_cache,
                });
            }
        }
        if let Some(theme) = self.ensure_active_theme_cache().await?
            && theme.manifest.can_read_content_type(type_key)
            && let Some(priority) = theme.manifest.filter_priority_for_core(event)
        {
            subs.push(RenderFilterSubscriber {
                priority,
                owner: RuntimeOwner::theme(theme.theme_id),
                revision_key: format!("{}:v{}", theme.revision_digest, theme.selection_version),
                render_cache: theme.manifest.render_cache,
            });
        }
        subs.sort_by(|a, b| (a.priority, &a.owner).cmp(&(b.priority, &b.owner)));
        Ok(subs)
    }

    pub async fn owner_media_filter_subscriptions(
        &self,
        event: HookEvent,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        self.collect_healthy_subscribers(
            event,
            |m| m.permissions.media_read,
            |m| m.permissions.media_read,
        )
        .await
    }

    pub async fn owner_media_hook_subscriptions(
        &self,
        event: HookEvent,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        self.collect_permission_hooks(
            event,
            |m| m.permissions.media_read,
            |m| m.permissions.media_read,
        )
        .await
    }

    pub async fn owner_taxonomy_filter_subscriptions(
        &self,
        event: HookEvent,
        is_public: bool,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        self.collect_healthy_subscribers(
            event,
            |m| m.permissions.taxonomy_read,
            |m| is_public && m.permissions.taxonomy_read,
        )
        .await
    }

    pub async fn owner_taxonomy_hook_subscriptions(
        &self,
        event: HookEvent,
        is_public: bool,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        self.collect_permission_hooks(
            event,
            |m| m.permissions.taxonomy_read,
            |m| is_public && m.permissions.taxonomy_read,
        )
        .await
    }

    pub async fn owner_healthy_filter_subscriptions(
        &self,
        event: HookEvent,
    ) -> Result<Vec<ExtensionSubscriber>, String> {
        self.collect_healthy_subscribers(event, |_| true, |_| true)
            .await
    }
}
