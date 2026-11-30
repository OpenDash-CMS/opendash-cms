use crate::error::{ApiError, ApiResult};
use opendash_core::registry::ProviderStatus;
use sqlx::{Row, SqlitePool};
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
    secrets_dir: &Path,
    plugin_id: &str,
    expected_cas: i64,
    delete_files: bool,
) -> ApiResult<PluginDeleteResult> {
    if crate::storage::storage_layout::is_calendar(db).await? {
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
        return Ok(PluginDeleteResult {
            deleted: true,
            plugin_id: plugin_id.into(),
            deleted_revisions: 0,
            cleanup_pending,
        });
    }
    let _package_guard = super::plugin_package_guard().lock().await;
    let folder_slug = super::folder_slug_for_plugin(db, plugin_id).await?;
    if crate::dev_mode::DevOverlayConfig::global().is_some_and(|dev| dev.has_dev_plugin(plugin_id))
    {
        return Err(ApiError::conflict(
            "Không thể gỡ plugin đang chạy ở chế độ dev (--dev-plugin).",
        ));
    }

    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;

    let row = sqlx::query("SELECT enabled, cas_version FROM plugins WHERE id = ?")
        .bind(plugin_id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(row) = row else {
        let _ = conn.rollback().await;
        return Err(ApiError::not_found("Plugin không tồn tại."));
    };

    let enabled: i64 = row.get("enabled");
    let cas_version: i64 = row.get("cas_version");
    if cas_version != expected_cas {
        let _ = conn.rollback().await;
        return Err(ApiError::precondition_failed(
            "Phiên bản trạng thái plugin đã thay đổi (412). Tải lại trước khi gỡ cài đặt.",
        ));
    }
    if enabled != 0 {
        let _ = conn.rollback().await;
        return Err(ApiError::conflict(
            "Hãy vô hiệu hóa plugin trước khi gỡ cài đặt.",
        ));
    }

    let digests: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT revision_digest FROM runtime_plugin_revisions WHERE plugin_id = ?",
    )
    .bind(plugin_id)
    .fetch_all(&mut *conn)
    .await?;

    let tx_res: ApiResult<i64> = async {
        crate::storage::content::set_plugin_cnt_provider_status_in_tx(&mut conn, plugin_id, false)
            .await?;
        crate::storage::admin_extensions::set_owner_status_in_conn(
            &mut conn, "plugin", plugin_id, false,
        )
        .await?;
        crate::storage::page::set_owner_block_status_in_tx(
            &mut conn,
            "plugin",
            plugin_id,
            ProviderStatus::ProviderInactive,
        )
        .await?;

        super::write::delete_plugin_owned_rows_in_tx(&mut conn, plugin_id).await?;
        // User-entered options, versions and references survive uninstall.

        sqlx::query("UPDATE plugins SET active_revision_id = NULL WHERE id = ?")
            .bind(plugin_id)
            .execute(&mut *conn)
            .await?;
        let rev_del = sqlx::query("DELETE FROM plugin_revisions WHERE plugin_id = ?")
            .bind(plugin_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM plugins WHERE id = ?")
            .bind(plugin_id)
            .execute(&mut *conn)
            .await?;

        crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
        crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
        crate::storage::permalinks::sync_claims_in_tx(&mut conn).await?;
        Ok(rev_del.rows_affected() as i64)
    }
    .await;

    let deleted_revisions = match tx_res {
        Ok(count) => {
            conn.commit().await?;
            count
        }
        Err(err) => {
            let _ = conn.rollback().await;
            return Err(err);
        }
    };

    for digest in digests {
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let still_used: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM runtime_plugin_revisions WHERE revision_digest = ? LIMIT 1",
        )
        .bind(&digest)
        .fetch_optional(db)
        .await
        .unwrap_or(Some(1));
        if still_used.is_none() {
            let _ = std::fs::remove_dir_all(plugins_root.join("revisions").join(&digest));
        }
    }
    let _ = std::fs::remove_dir_all(secrets_dir.join("plugins").join(plugin_id));
    if delete_files
        && let Some(slug) = folder_slug
        && super::valid_folder_slug(&slug)
    {
        let dir = plugins_root.join(slug);
        if let Ok(meta) = std::fs::symlink_metadata(&dir)
            && meta.is_dir()
            && !meta.file_type().is_symlink()
        {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    crate::cache::SiteCacheEpoch::global().bump();

    Ok(PluginDeleteResult {
        deleted: true,
        plugin_id: plugin_id.to_owned(),
        deleted_revisions,
        cleanup_pending: false,
    })
}
