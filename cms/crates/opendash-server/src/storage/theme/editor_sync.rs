//! In-place folder theme DB metadata resync for restore and Code Editor / CLI operations.

use std::{collections::BTreeMap, path::Path};

use opendash_core::registry::ProviderStatus;
use sqlx::SqlitePool;

use super::*;
use crate::error::{ApiError, ApiResult};

struct RestoredFolderSync {
    package_id: String,
    slug: String,
    display_version: String,
    manifest_json: String,
    file_digests_json: String,
    blocks_json: String,
    content_digest: String,
    declarations: crate::theme::ThemeDeclarations,
    blocks: Vec<(opendash_core::block_schema::BlockSchema, String)>,
    extension_decls: Option<opendash_core::admin_extensions::AdminExtensions>,
    theme_action_ids: Vec<String>,
}

/// Refreshes DB package metadata and active declarations/blocks for live-editable folder themes
/// after snapshot restoration, preserving `install_generation` and leaving plugins untouched.
pub async fn sync_restored_folder_themes_in_db(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<()> {
    let _package_guard = crate::package_fs::gate().write().await;
    let packages = crate::storage::package_installations::list(db, "theme").await?;
    let active_sel = get_active_selection(db).await?;

    let mut prepared = Vec::new();
    for pkg_row in packages {
        let Some(ref slug) = pkg_row.folder_slug else {
            continue;
        };
        if !valid_folder_slug(slug) {
            continue;
        }
        let Ok((pkg, file_digests, content_digest)) = read_folder_theme_package(themes_root, slug)
        else {
            continue;
        };
        if pkg.manifest.theme_id != pkg_row.package_id {
            continue;
        }
        let Ok(declarations) = crate::theme::parse_theme_declarations(&pkg.manifest_json) else {
            continue;
        };
        let Ok(blocks) = crate::theme::collect_package_blocks(&pkg.files, &pkg.manifest.theme_id)
        else {
            continue;
        };
        let block_schemas: BTreeMap<String, _> = blocks
            .iter()
            .map(|(schema, _)| (schema.id.clone(), schema.clone()))
            .collect();
        let extension_manifest: serde_json::Value =
            serde_json::from_str(&pkg.manifest_json).unwrap_or_default();
        let extension_decls: Option<opendash_core::admin_extensions::AdminExtensions> =
            extension_manifest
                .get("admin_extensions")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok());
        let theme_action_ids: Vec<String> = pkg
            .manifest
            .functions
            .as_ref()
            .map(|f| f.actions.iter().map(|a| a.id.clone()).collect())
            .unwrap_or_default();
        prepared.push(RestoredFolderSync {
            package_id: pkg.manifest.theme_id,
            slug: slug.clone(),
            display_version: pkg.manifest.version,
            manifest_json: pkg.manifest_json,
            file_digests_json: serde_json::to_string(&file_digests)?,
            blocks_json: serde_json::to_string(&block_schemas)?,
            content_digest,
            declarations,
            blocks,
            extension_decls,
            theme_action_ids,
        });
    }

    if prepared.is_empty() {
        super::live_cache::invalidate_live_theme_cache(Some(themes_root), None);
        crate::page::BlockTemplateCache::global().clear();
        crate::template_sec::ThemeCompositionCache::global().clear();
        crate::cache::SiteCacheEpoch::global().bump();
        return Ok(());
    }

    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    let tx_res: ApiResult<()> = async {
        let mut active_synced = false;
        for item in &prepared {
            sqlx::query(
                "UPDATE installed_packages
                    SET display_version = ?, manifest_json = ?, file_digests_json = ?,
                        blocks_json = ?, content_digest = ?, availability = 'ready',
                        error_code = NULL, updated_at = datetime('now')
                  WHERE kind = 'theme' AND package_id = ? AND availability != 'removed'",
            )
            .bind(&item.display_version)
            .bind(&item.manifest_json)
            .bind(&item.file_digests_json)
            .bind(&item.blocks_json)
            .bind(&item.content_digest)
            .bind(&item.package_id)
            .execute(&mut *conn)
            .await?;

            if active_sel.theme_id.as_deref() == Some(item.package_id.as_str()) {
                crate::storage::page::sync_owner_blocks_in_tx(
                    &mut conn,
                    "theme",
                    &item.package_id,
                    ProviderStatus::Active,
                    &item.content_digest,
                    &item.blocks,
                )
                .await?;
                crate::storage::content::sync_theme_declarations_in_tx(
                    &mut conn,
                    &item.package_id,
                    &item.declarations,
                )
                .await?;
                crate::storage::admin_extensions::require_capacity_in_conn(
                    &mut conn,
                    "theme",
                    &item.package_id,
                    item.extension_decls.as_ref(),
                )
                .await?;
                crate::storage::admin_extensions::sync_owner_in_conn(
                    &mut conn,
                    "theme",
                    &item.package_id,
                    item.extension_decls.as_ref(),
                    "active",
                    &item.theme_action_ids,
                )
                .await?;
                if active_sel
                    .revision_id
                    .as_deref()
                    .is_some_and(|r| r.starts_with("folder:"))
                {
                    let db_ver = format!("{}@folder:{}", item.display_version, item.slug);
                    sqlx::query(
                        "UPDATE theme_revisions
                            SET version = ?, manifest_json = ?, file_digests_json = ?
                          WHERE revision_id = ?",
                    )
                    .bind(&db_ver)
                    .bind(&item.manifest_json)
                    .bind(&item.file_digests_json)
                    .bind(format!("folder:{}", item.slug))
                    .execute(&mut *conn)
                    .await?;
                }
                active_synced = true;
            }
        }
        if active_synced {
            crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
            crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
        }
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

    super::live_cache::invalidate_live_theme_cache(Some(themes_root), None);
    crate::page::BlockTemplateCache::global().clear();
    crate::template_sec::ThemeCompositionCache::global().clear();
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}
