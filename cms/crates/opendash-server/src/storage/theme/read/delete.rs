use super::*;
use crate::storage::theme::read::folder::{parse_folder_provenance, valid_folder_slug};
use opendash_core::registry::ProviderStatus;
use sqlx::{Row, SqliteConnection, SqlitePool};
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ThemeDeleteResult {
    pub deleted: bool,
    pub theme_id: Option<String>,
    pub deleted_revisions: Vec<String>,
}

async fn check_active_and_cas_in_tx(
    conn: &mut SqliteConnection,
    expected_version: i64,
    target_theme_id: Option<&str>,
    target_revision_id: Option<&str>,
) -> ApiResult<()> {
    let active_row = sqlx::query(
        "SELECT a.revision_id, a.version, r.theme_id
           FROM runtime_theme_selection a
           LEFT JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1",
    )
    .fetch_optional(&mut *conn)
    .await?;

    let Some(row) = active_row else {
        return Err(ApiError::internal(
            "The theme_active_selection state was not found.",
        ));
    };
    let current_ver: i64 = row.get("version");
    if current_ver != expected_version {
        return Err(ApiError::precondition_failed(
            "The theme selection version has changed (412). Reload before deleting.",
        ));
    }
    let active_rev: Option<String> = row.get("revision_id");
    let active_theme: Option<String> = row.get("theme_id");
    if let Some(tid) = target_theme_id
        && active_theme.as_deref() == Some(tid)
    {
        return Err(ApiError::conflict(
            "Cannot delete the theme currently active on the site.",
        ));
    }
    if let Some(rid) = target_revision_id
        && active_rev.as_deref() == Some(rid)
    {
        return Err(ApiError::conflict(
            "Cannot delete the active theme revision.",
        ));
    }
    Ok(())
}

async fn cleanup_theme_owner_data_in_tx(
    conn: &mut SqliteConnection,
    theme_id: &str,
) -> ApiResult<()> {
    crate::storage::admin_extensions::set_owner_status_in_conn(conn, "theme", theme_id, false)
        .await?;
    crate::storage::page::set_owner_block_status_in_tx(
        conn,
        "theme",
        theme_id,
        ProviderStatus::ProviderInactive,
    )
    .await?;
    for sql in [
        "DELETE FROM owner_template_selections WHERE owner_kind = 'theme' AND owner_id = ?",
        "DELETE FROM plugin_kv WHERE owner_kind = 'theme' AND plugin_id = ?",
        "DELETE FROM plugin_entry_projections WHERE owner_kind = 'theme' AND plugin_id = ?",
        "DELETE FROM plugin_logs WHERE owner_kind = 'theme' AND plugin_id = ?",
        "DELETE FROM theme_option_media_refs WHERE owner_kind IN ('theme', 'theme_functions') AND owner_id = ?",
        "DELETE FROM theme_option_locale_values WHERE owner_kind IN ('theme', 'theme_functions') AND owner_id = ?",
        "DELETE FROM theme_option_locale_versions WHERE owner_kind IN ('theme', 'theme_functions') AND owner_id = ?",
        "DELETE FROM theme_option_values WHERE owner_kind IN ('theme', 'theme_functions') AND owner_id = ?",
        "DELETE FROM theme_option_versions WHERE owner_kind IN ('theme', 'theme_functions') AND owner_id = ?",
    ] {
        sqlx::query(sql).bind(theme_id).execute(&mut *conn).await?;
    }
    Ok(())
}

async fn post_commit_cleanup_files(
    db: &SqlitePool,
    themes_root: &Path,
    secrets_dir: &Path,
    deleted_theme_id: Option<&str>,
    digests_and_prov: Vec<(String, String)>,
    delete_files: bool,
) {
    for (digest, provenance_json) in digests_and_prov {
        if let Some(slug) = parse_folder_provenance(&provenance_json) {
            if delete_files && valid_folder_slug(&slug) {
                let _ = std::fs::remove_dir_all(themes_root.join(slug));
            }
            continue;
        }
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let still_used: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM runtime_theme_revisions WHERE revision_digest = ? LIMIT 1",
        )
        .bind(&digest)
        .fetch_optional(db)
        .await
        .unwrap_or(Some(1));
        if still_used.is_none() {
            let _ = std::fs::remove_dir_all(themes_root.join("revisions").join(&digest));
        }
    }
    if let Some(tid) = deleted_theme_id {
        let _ = std::fs::remove_dir_all(secrets_dir.join("themes").join(tid));
    }
    crate::template_sec::ThemeCompositionCache::global().clear();
    crate::cache::SiteCacheEpoch::global().bump();
}

pub async fn delete_theme_or_folder(
    db: &SqlitePool,
    themes_root: &Path,
    secrets_dir: &Path,
    target_id: &str,
    expected_version: i64,
    delete_files: bool,
) -> ApiResult<ThemeDeleteResult> {
    if crate::storage::storage_layout::is_calendar(db).await? {
        let selection = super::get_active_selection(db).await?;
        if selection.version != expected_version {
            return Err(ApiError::precondition_failed("Theme selection changed"));
        }
        let p = crate::storage::package_installations::find(db, "theme", target_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Theme not installed"))?;
        crate::storage::package_installations::delete(
            db,
            themes_root,
            "theme",
            target_id,
            p.install_generation,
            delete_files,
        )
        .await?;
        return Ok(ThemeDeleteResult {
            deleted: true,
            theme_id: Some(target_id.into()),
            deleted_revisions: vec![],
        });
    }
    if target_id == "opendash-starter" {
        return Err(ApiError::conflict(
            "Cannot delete the default opendash-starter theme.",
        ));
    }
    if crate::dev_mode::DevOverlayConfig::global()
        .is_some_and(|d| d.dev_theme_id() == Some(target_id))
    {
        return Err(ApiError::conflict(
            "Cannot delete a theme mounted in dev mode (--dev-theme).",
        ));
    }

    if let Some(slug) = target_id.strip_prefix("folder:") {
        return delete_theme_revision(
            db,
            themes_root,
            secrets_dir,
            None,
            target_id,
            expected_version,
            delete_files,
        )
        .await
        .or_else(|err| {
            if err.0 == axum::http::StatusCode::NOT_FOUND && delete_files && valid_folder_slug(slug)
            {
                let dir = themes_root.join(slug);
                if dir.is_dir() {
                    crate::secrets::ensure_no_reparse_or_symlink(&dir).map_err(|_| {
                        ApiError::bad_request("The theme folder contains an invalid symlink.")
                    })?;
                    std::fs::remove_dir_all(&dir).map_err(|e| {
                        ApiError::internal(format!("Could not delete theme directory: {e}"))
                    })?;
                    crate::template_sec::ThemeCompositionCache::global().clear();
                    crate::cache::SiteCacheEpoch::global().bump();
                    return Ok(ThemeDeleteResult {
                        deleted: true,
                        theme_id: None,
                        deleted_revisions: Vec::new(),
                    });
                }
            }
            Err(err)
        });
    }

    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let revs: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT revision_id, revision_digest, provenance_json FROM runtime_theme_revisions WHERE theme_id = ?",
    )
    .bind(target_id)
    .fetch_all(&mut *conn)
    .await?;

    let pkg_exists: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM theme_packages WHERE theme_id = ? LIMIT 1")
            .bind(target_id)
            .fetch_optional(&mut *conn)
            .await?;

    if revs.is_empty() && pkg_exists.is_none() {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        if delete_files && valid_folder_slug(target_id) && themes_root.join(target_id).is_dir() {
            check_active_and_cas_in_tx(&mut conn, expected_version, Some(target_id), None).await?;
            let dir = themes_root.join(target_id);
            crate::secrets::ensure_no_reparse_or_symlink(&dir).map_err(|_| {
                ApiError::bad_request("The theme folder contains an invalid symlink.")
            })?;
            std::fs::remove_dir_all(&dir).map_err(|e| {
                ApiError::internal(format!("Could not delete theme directory: {e}"))
            })?;
            crate::template_sec::ThemeCompositionCache::global().clear();
            crate::cache::SiteCacheEpoch::global().bump();
            return Ok(ThemeDeleteResult {
                deleted: true,
                theme_id: Some(target_id.to_owned()),
                deleted_revisions: Vec::new(),
            });
        }
        return Err(ApiError::not_found("The theme to delete was not found."));
    }

    let deleted_revisions: Vec<String> = revs.iter().map(|(id, _, _)| id.clone()).collect();
    let digests_and_prov: Vec<(String, String)> =
        revs.into_iter().map(|(_, d, p)| (d, p)).collect();

    let tx_res: ApiResult<()> = async {
        check_active_and_cas_in_tx(&mut conn, expected_version, Some(target_id), None).await?;
        cleanup_theme_owner_data_in_tx(&mut conn, target_id).await?;
        sqlx::query("DELETE FROM theme_revisions WHERE theme_id = ?")
            .bind(target_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM theme_packages WHERE theme_id = ?")
            .bind(target_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query("UPDATE theme_active_selection SET version = version + 1 WHERE id = 1")
            .execute(&mut *conn)
            .await?;
        crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
        crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
        Ok(())
    }
    .await;

    match tx_res {
        Ok(()) => sqlx::query("COMMIT").execute(&mut *conn).await?,
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    };
    drop(conn);

    post_commit_cleanup_files(
        db,
        themes_root,
        secrets_dir,
        Some(target_id),
        digests_and_prov,
        delete_files,
    )
    .await;

    Ok(ThemeDeleteResult {
        deleted: true,
        theme_id: Some(target_id.to_owned()),
        deleted_revisions,
    })
}

pub async fn delete_theme_revision(
    db: &SqlitePool,
    themes_root: &Path,
    secrets_dir: &Path,
    expected_theme_id: Option<&str>,
    revision_id: &str,
    expected_version: i64,
    delete_files: bool,
) -> ApiResult<ThemeDeleteResult> {
    let _files_guard = super::revision_files_guard().await;
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let row = sqlx::query(
        "SELECT theme_id, revision_digest, provenance_json FROM runtime_theme_revisions WHERE revision_id = ?",
    )
    .bind(revision_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(row) = row else {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::not_found("The theme revision was not found."));
    };
    let theme_id: String = row.get("theme_id");
    if expected_theme_id.is_some_and(|id| theme_id != id) {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::not_found(
            "Theme revision does not belong to this theme.",
        ));
    }
    let digest: String = row.get("revision_digest");
    let provenance_json: String = row.get("provenance_json");

    if theme_id == "opendash-starter" {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::conflict(
            "Cannot delete a revision of the default opendash-starter theme.",
        ));
    }
    if crate::dev_mode::DevOverlayConfig::global()
        .is_some_and(|d| d.dev_theme_id() == Some(theme_id.as_str()))
    {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(ApiError::conflict(
            "Cannot delete a theme mounted in dev mode (--dev-theme).",
        ));
    }

    let tx_res: ApiResult<bool> = async {
        check_active_and_cas_in_tx(&mut conn, expected_version, None, Some(revision_id)).await?;
        sqlx::query("DELETE FROM theme_revisions WHERE revision_id = ?")
            .bind(revision_id)
            .execute(&mut *conn)
            .await?;
        let remaining: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM runtime_theme_revisions WHERE theme_id = ?")
                .bind(&theme_id)
                .fetch_one(&mut *conn)
                .await?;
        if remaining == 0 {
            // Revision removal preserves site-owned options, secrets and content.
            sqlx::query("DELETE FROM theme_packages WHERE theme_id = ?")
                .bind(&theme_id)
                .execute(&mut *conn)
                .await?;
        }
        sqlx::query("UPDATE theme_active_selection SET version = version + 1 WHERE id = 1")
            .execute(&mut *conn)
            .await?;
        crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
        crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
        Ok(remaining == 0)
    }
    .await;

    let _deleted_last = match tx_res {
        Ok(last) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            last
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    };
    drop(conn);

    post_commit_cleanup_files(
        db,
        themes_root,
        secrets_dir,
        None,
        vec![(digest, provenance_json)],
        delete_files,
    )
    .await;

    Ok(ThemeDeleteResult {
        deleted: true,
        theme_id: Some(theme_id),
        deleted_revisions: vec![revision_id.to_owned()],
    })
}
