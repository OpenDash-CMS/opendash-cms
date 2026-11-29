use crate::error::{ApiError, ApiResult};
use opendash_core::registry::ProviderStatus;
use sqlx::{Row, SqlitePool};
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct PluginDeleteResult {
    pub deleted: bool,
    pub plugin_id: String,
    pub deleted_revisions: i64,
}

pub async fn uninstall_plugin(
    db: &SqlitePool,
    plugins_root: &Path,
    secrets_dir: &Path,
    plugin_id: &str,
    expected_cas: i64,
) -> ApiResult<PluginDeleteResult> {
    if crate::dev_mode::DevOverlayConfig::global().is_some_and(|dev| dev.has_dev_plugin(plugin_id))
    {
        return Err(ApiError::conflict(
            "Không thể gỡ plugin đang chạy ở chế độ dev (--dev-plugin).",
        ));
    }

    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let row = sqlx::query("SELECT enabled, cas_version FROM plugins WHERE id = ?")
        .bind(plugin_id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(row) = row else {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::not_found("Plugin không tồn tại."));
    };

    let enabled: i64 = row.get("enabled");
    let cas_version: i64 = row.get("cas_version");
    if cas_version != expected_cas {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::precondition_failed(
            "Phiên bản trạng thái plugin đã thay đổi (412). Tải lại trước khi gỡ cài đặt.",
        ));
    }
    if enabled != 0 {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::conflict(
            "Hãy vô hiệu hóa plugin trước khi gỡ cài đặt.",
        ));
    }

    let digests: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT revision_digest FROM plugin_revisions WHERE plugin_id = ?",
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
        for sql in [
            "DELETE FROM owner_template_selections WHERE owner_kind = 'plugin' AND owner_id = ?",
            "DELETE FROM theme_option_media_refs WHERE owner_kind = 'plugin' AND owner_id = ?",
            "DELETE FROM theme_option_locale_values WHERE owner_kind = 'plugin' AND owner_id = ?",
            "DELETE FROM theme_option_locale_versions WHERE owner_kind = 'plugin' AND owner_id = ?",
            "DELETE FROM theme_option_values WHERE owner_kind = 'plugin' AND owner_id = ?",
            "DELETE FROM theme_option_versions WHERE owner_kind = 'plugin' AND owner_id = ?",
        ] {
            sqlx::query(sql).bind(plugin_id).execute(&mut *conn).await?;
        }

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
        Ok(rev_del.rows_affected() as i64)
    }
    .await;

    let deleted_revisions = match tx_res {
        Ok(count) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            count
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    };
    drop(conn);

    for digest in digests {
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let still_used: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM plugin_revisions WHERE revision_digest = ? LIMIT 1")
                .bind(&digest)
                .fetch_optional(db)
                .await
                .unwrap_or(Some(1));
        if still_used.is_none() {
            let _ = std::fs::remove_dir_all(plugins_root.join("revisions").join(&digest));
        }
    }
    let _ = std::fs::remove_dir_all(secrets_dir.join("plugins").join(plugin_id));
    crate::cache::SiteCacheEpoch::global().bump();

    Ok(PluginDeleteResult {
        deleted: true,
        plugin_id: plugin_id.to_owned(),
        deleted_revisions,
    })
}
