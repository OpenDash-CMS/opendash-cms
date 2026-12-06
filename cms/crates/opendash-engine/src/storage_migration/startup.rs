use super::*;
pub async fn check_startup(paths: &SitePaths) -> ApiResult<bool> {
    let fresh_site = !paths.db_path().exists();
    if !fresh_site {
        let read = crate::storage::storage_layout::open_read_only(paths.db_path()).await?;
        if !crate::storage::storage_layout::is_calendar(&read).await? {
            return Err(ApiError::service_unavailable(
                "Storage layout upgrade required: run opendash storage help and create a backup",
            ));
        }
        let (_, run, phase) = crate::storage::storage_layout::layout_status(&read).await?;
        if let Some(run) = run {
            let path = super::run_path(&paths, &run)?;
            let state: super::MigrationRun = super::read_private(&path)?;
            if !matches!(state.phase.as_str(), "verified" | "complete")
                || !matches!(phase.as_str(), "cleanup_pending" | "complete")
            {
                return Err(ApiError::service_unavailable(
                    "Storage migration interrupted; resume with storage migrate",
                ));
            }
        }
        read.close().await;
    }

    Ok(fresh_site)
}
