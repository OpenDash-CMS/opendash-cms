//! The site's derived sitemap worker; source writes still own publication rules.
use crate::{config::RecoveryState, operations::SiteCoordinator, storage::seo};
use sqlx::SqlitePool;
use std::{sync::Arc, time::Duration};
pub fn spawn_sitemap_index_worker(
    db: SqlitePool,
    coordinator: Arc<SiteCoordinator>,
    recovery: RecoveryState,
) {
    tokio::spawn(async move {
        let mut shutdown = coordinator.shutdown_rx();
        let mut tick = 0u64;
        let mut failures = 0usize;
        loop {
            if *shutdown.borrow() {
                break;
            }
            tick = tick.wrapping_add(1);
            let worked = seo::run_sitemap_index_chunk(
                &db,
                coordinator.clone(),
                recovery.clone(),
                tick % 2 == 0,
            )
            .await;
            match worked {
                Ok(true) => {
                    failures = 0;
                    tokio::task::yield_now().await
                }
                other => {
                    if other.is_err() && !recovery.is_safe_mode() {
                        // A separate short admission protects even error receipts.
                        if let Ok(_lease) = coordinator.admit_mutation() {
                            let _ = seo::record_sitemap_chunk_error(&db).await;
                        }
                    }
                    let delay = if other.is_err() {
                        let d = [1, 5, 30, 300][failures.min(3)];
                        failures += 1;
                        d
                    } else {
                        1
                    };
                    tokio::select! {_=tokio::time::sleep(Duration::from_secs(delay))=>{},_=shutdown.changed()=>{}}
                }
            }
        }
    });
}
