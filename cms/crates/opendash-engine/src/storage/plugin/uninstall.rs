use crate::error::{ApiError, ApiResult};
use sqlx::SqlitePool;
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct PluginDeleteResult {
    pub deleted: bool,
    pub plugin_id: String,
    pub deleted_revisions: i64,
    pub cleanup_pending: bool,
}

pub async fn uninstall_plugin(
    db: &SqlitePool,
    plugins_root: &Path,
    secrets_dir: &Path,
    plugin_id: &str,
    expected_cas: i64,
) -> ApiResult<PluginDeleteResult> {
    uninstall_plugin_with_files(
        db,
        plugins_root,
        secrets_dir,
        plugin_id,
        expected_cas,
        false,
    )
    .await
}

pub async fn uninstall_plugin_with_files(
    db: &SqlitePool,
    plugins_root: &Path,
    _secrets_dir: &Path,
    plugin_id: &str,
    expected_cas: i64,
    delete_files: bool,
) -> ApiResult<PluginDeleteResult> {
    if crate::dev_mode::DevOverlayConfig::global().is_some_and(|dev| dev.has_dev_plugin(plugin_id))
    {
        return Err(ApiError::conflict(
            "Cannot uninstall a plugin running in dev mode (--dev-plugin).",
        ));
    }
    let row: Option<(i64, i64)> =
        sqlx::query_as("SELECT enabled,cas_version FROM plugins WHERE id=?")
            .bind(plugin_id)
            .fetch_optional(db)
            .await?;
    let (enabled, cas) = row.ok_or_else(|| ApiError::not_found("Plugin not installed"))?;
    if cas != expected_cas {
        return Err(ApiError::precondition_failed("Plugin state changed"));
    }
    if enabled != 0 {
        return Err(ApiError::conflict("Disable plugin before deletion"));
    }
    let p = crate::storage::package_installations::find(db, "plugin", plugin_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Plugin not installed"))?;
    let cleanup_pending = crate::storage::package_installations::delete_with_preconditions(
        db,
        plugins_root,
        "plugin",
        plugin_id,
        crate::storage::package_installations::DeletePreconditions {
            generation: p.install_generation,
            plugin_cas: Some(expected_cas),
            selection_version: None,
        },
        delete_files,
    )
    .await?;
    Ok(PluginDeleteResult {
        deleted: true,
        plugin_id: plugin_id.into(),
        deleted_revisions: 0,
        cleanup_pending,
    })
}
