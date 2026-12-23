//! Options-aware package installation/rollback commits executed under an
//! already-held `package_fs::gate().write()` guard to avoid lock re-entrancy.

use std::{collections::BTreeMap, path::Path};

use opendash_core::registry::ProviderStatus;
use sqlx::SqlitePool;

use super::{
    InstalledPackage, PackageDraft, PublishPackageOptions, find, remove_in_tx,
    save_in_tx_with_options, sync_registered_package_metadata_in_tx,
};
use crate::error::{ApiError, ApiResult};

pub async fn register_with_options(
    db: &SqlitePool,
    draft: &PackageDraft,
    expected: Option<i64>,
    tx_id: &str,
    options: &PublishPackageOptions,
) -> ApiResult<InstalledPackage> {
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let p = register_in_tx(&mut conn, draft, expected, tx_id, options).await?;
    conn.commit().await?;
    Ok(p)
}
async fn register_in_tx(
    mut conn: &mut sqlx::SqliteConnection,
    draft: &PackageDraft,
    expected: Option<i64>,
    tx_id: &str,
    options: &PublishPackageOptions,
) -> ApiResult<InstalledPackage> {
    let p = save_in_tx_with_options(&mut conn, draft, expected, tx_id, options).await?;
    sync_registered_package_metadata_in_tx(&mut conn, draft, &p).await?;
    if let Some((ref pkg_key, ref digest_opt)) = options.official_digest_update {
        crate::storage::updates::upsert_installed_official_digest_in_conn(
            &mut conn,
            pkg_key,
            digest_opt.as_deref(),
        )
        .await?;
    }

    Ok(p)
}

#[allow(clippy::too_many_arguments)]
pub async fn publish_checked_with_gate(
    db: &SqlitePool,
    root: &Path,
    draft: &PackageDraft,
    files: &BTreeMap<String, Vec<u8>>,
    expected: Option<i64>,
    install_only: bool,
    options: &PublishPackageOptions,
    _gate: &tokio::sync::RwLockWriteGuard<'_, ()>,
) -> ApiResult<InstalledPackage> {
    crate::package_fs::require_no_pending_transaction(root, &draft.kind, &draft.package_id)?;
    let old = find(db, &draft.kind, &draft.package_id).await?;
    if install_only && old.as_ref().is_some_and(|p| p.availability != "removed") {
        return Err(ApiError::conflict("package_already_installed"));
    }
    if old.as_ref().is_some_and(|p| {
        p.availability != "removed" && p.folder_slug.as_deref() != Some(&draft.folder_slug)
    }) {
        return Err(ApiError::conflict("Package folder identity changed"));
    }
    let generation = old.as_ref().map_or(0, |p| p.install_generation);
    if expected.unwrap_or(0) != generation {
        return Err(ApiError::precondition_failed("Package generation changed"));
    }
    let adopted_existing = options.allow_adopt_existing_folder
        && (old.is_none() || old.as_ref().is_some_and(|p| p.availability == "removed"))
        && root.join(&draft.folder_slug).exists();
    let operation = if adopted_existing {
        "update"
    } else if generation == 0 || old.as_ref().is_some_and(|p| p.availability == "removed") {
        "install"
    } else {
        "update"
    };
    let journal = crate::package_fs::prepare(
        root,
        &draft.kind,
        &draft.package_id,
        &draft.folder_slug,
        generation,
        operation,
        Some(files),
    )?;
    let result: ApiResult<InstalledPackage> = async {
        let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(g) = &options.feed_guard {
            let (key, _) = options
                .official_digest_update
                .as_ref()
                .ok_or_else(|| ApiError::precondition_failed("Missing package digest"))?;
            g.validate(&mut conn, key).await?;
        }
        let p = register_in_tx(
            &mut conn,
            draft,
            Some(generation),
            &journal.transaction_id,
            options,
        )
        .await?;
        journal.publish()?;
        conn.commit().await?;
        Ok(p)
    }
    .await;
    match result {
        Ok(p) => {
            if let Err(e) = journal.finish() {
                eprintln!("Package cleanup pending: {}", e.1);
            }
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(p)
        }
        Err(e) => {
            journal.rollback()?;
            Err(e)
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn remove_unregistered_rollback_with_gate(
    db: &SqlitePool,
    root: &Path,
    kind: &str,
    id: &str,
    slug: &str,
    expected: i64,
    restored_files: &BTreeMap<String, Vec<u8>>,
    pkg_key: &str,
    _gate: &tokio::sync::RwLockWriteGuard<'_, ()>,
) -> ApiResult<InstalledPackage> {
    crate::package_fs::require_no_pending_transaction(root, kind, id)?;
    let old = find(db, kind, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Package not installed"))?;
    if old.install_generation != expected {
        return Err(ApiError::precondition_failed("Package generation changed"));
    }
    if kind == "theme" && id == crate::builtin_themes::STARTER_THEME_ID {
        return Err(ApiError::conflict("Fallback theme is protected"));
    }
    let journal = crate::package_fs::prepare(
        root,
        kind,
        id,
        slug,
        expected,
        "update",
        Some(restored_files),
    )?;
    let result: ApiResult<InstalledPackage> = async {
        let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
        if kind == "theme" {
            let selected: Option<String> =
                sqlx::query_scalar("SELECT theme_id FROM runtime_theme_selection WHERE id=1")
                    .fetch_optional(&mut *conn)
                    .await?
                    .flatten();
            if selected.as_deref() == Some(id) {
                return Err(ApiError::conflict("Switch themes before deletion"));
            }
        } else {
            let enabled: Option<i64> = sqlx::query_scalar("SELECT enabled FROM plugins WHERE id=?")
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?;
            if enabled == Some(1) {
                return Err(ApiError::conflict("Disable plugin before deletion"));
            }
        }
        journal.publish()?;
        let removed = remove_in_tx(&mut conn, kind, id, expected, &journal.transaction_id).await?;
        crate::storage::admin_extensions::set_owner_status_in_conn(&mut conn, kind, id, false)
            .await?;
        crate::storage::page::set_owner_block_status_in_tx(
            &mut conn,
            kind,
            id,
            ProviderStatus::ProviderInactive,
        )
        .await?;
        sqlx::query("DELETE FROM plugin_entry_projections WHERE owner_kind=? AND plugin_id=?")
            .bind(kind)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        if kind == "plugin" {
            crate::storage::content::set_plugin_cnt_provider_status_in_tx(&mut conn, id, false)
                .await?;
            sqlx::query("DELETE FROM plugin_jobs WHERE plugin_id=?")
                .bind(id)
                .execute(&mut *conn)
                .await?;
            sqlx::query("DELETE FROM plugins WHERE id=?")
                .bind(id)
                .execute(&mut *conn)
                .await?;
        }
        crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await?;
        crate::storage::search::sync_builder_entries_in_conn(&mut conn).await?;
        crate::storage::updates::upsert_installed_official_digest_in_conn(&mut conn, pkg_key, None)
            .await?;
        conn.commit().await?;
        Ok(removed)
    }
    .await;
    match result {
        Ok(removed) => {
            if let Err(e) = journal.finish() {
                eprintln!("Package cleanup pending: {}", e.1);
            }
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(removed)
        }
        Err(e) => {
            journal.rollback()?;
            Err(e)
        }
    }
}
