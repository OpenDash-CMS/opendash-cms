mod read;
mod types;
mod write;

pub use read::*;
pub use types::*;
pub use write::*;

#[cfg(test)]
#[path = "tests/tests.rs"]
mod tests;

pub async fn maybe_spawn_projection_recompute(
    db: &SqlitePool,
    plugins: &crate::plugin::PluginManager,
    hooks: &std::sync::Arc<crate::hooks::HookDispatcher>,
    coordinator: &std::sync::Arc<crate::operations::SiteCoordinator>,
    plugin_id: &str,
) {
    let Some(manifest) = plugins.cached_plugin_manifest(plugin_id).await else {
        return;
    };
    if manifest
        .filters
        .iter()
        .chain(manifest.hooks.iter())
        .any(|h| {
            matches!(
                h.core_event(),
                Some(
                    opendash_core::hooks::HookEvent::FilterSeoHead
                        | opendash_core::hooks::HookEvent::FilterEntryView
                )
            )
        })
    {
        let _handle = spawn_recompute_plugin_projections_batched(
            db.clone(),
            std::sync::Arc::clone(hooks),
            std::sync::Arc::clone(coordinator),
            plugin_id.to_owned(),
            coordinator.maintenance_cancel_rx(),
            coordinator.shutdown_rx(),
        )
        .await;
    }
}
