//! The site's derived sitemap worker; source writes still own publication rules.
use crate::{
    config::RecoveryState,
    hooks::HookDispatcher,
    operations::SiteCoordinator,
    storage::seo::{self, StagedExtSitemapBatch},
};
use sqlx::SqlitePool;
use std::{sync::Arc, time::Duration};
pub fn spawn_sitemap_index_worker(
    db: SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
    hooks: Option<Arc<HookDispatcher>>,
) {
    tokio::spawn(async move {
        let mut shutdown = coordinator.shutdown_rx();
        let mut tick = 0u64;
        let mut failures = 0usize;
        let mut staged_ext = StagedExtSitemapBatch::default();
        loop {
            if *shutdown.borrow() {
                break;
            }
            tick = tick.wrapping_add(1);
            let worked = seo::run_sitemap_index_chunk_with_hooks(
                &db,
                coordinator.clone(),
                recovery.clone(),
                tick % 2 == 0,
                hooks.as_deref(),
                Some(&mut staged_ext),
            )
            .await;
            match worked {
                Ok(true) => {
                    failures = 0;
                    tokio::task::yield_now().await
                }
                other => {
                    let delay = if other.is_err() {
                        let d = [1, 5, 30, 300][failures.min(3)];
                        failures += 1;
                        d
                    } else {
                        failures = 0;
                        1
                    };
                    tokio::select! {_=tokio::time::sleep(Duration::from_secs(delay))=>{},_=shutdown.changed()=>{}}
                }
            }
        }
    });
}
