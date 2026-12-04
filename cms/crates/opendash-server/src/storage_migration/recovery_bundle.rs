use super::*;
use crate::{
    package_fs::{hash_file, io_error},
    storage::{backup::vacuum_into_snapshot, storage_layout as db},
};

pub async fn backup(
    paths: &SitePaths,
    destination: &Path,
    plan: Option<&MigrationPlan>,
) -> ApiResult<BackupReceipt> {
    ensure_external_destination(paths, destination)?;
    if destination.exists() {
        return Err(ApiError::conflict("Backup destination must not exist"));
    }
    let pool = db::open_read_only(paths.db_path()).await?;
    let digest = db::snapshot_digest(&pool).await?;
    let files = scan_site(paths)?;
    if let Some(plan) = plan {
        if !plan.conflicts.is_empty()
            || plan.source_root != paths.site_root()
            || plan.source_db != paths.db_path()
            || plan.source_db_digest != digest
            || digest_json(&plan.source_files)? != digest_json(&files)?
        {
            return Err(ApiError::conflict(
                "Plan is stale or has unresolved conflicts",
            ));
        }
    }
    let payload_size = files.iter().try_fold(
        std::fs::metadata(paths.db_path()).map_err(io_error)?.len(),
        |sum, f| {
            sum.checked_add(f.size)
                .ok_or_else(|| io_error("Backup size overflow"))
        },
    )?;
    require_capacity(destination, payload_size.saturating_mul(2))?;
    crate::secrets::ensure_private_directory_tree(destination)?;
    let data_dir = destination.join("db");
    crate::secrets::ensure_private_directory_tree(&data_dir)?;
    vacuum_into_snapshot(paths.db_path(), &data_dir.join("main.sqlite")).await?;
    let snapshot = db::open_read_only(&data_dir.join("main.sqlite")).await?;
    if db::snapshot_digest(&snapshot).await? != digest {
        return Err(ApiError::conflict("DB changed during snapshot"));
    }
    snapshot.close().await;
    let mut copied = Vec::new();
    for item in &files {
        validate_key(&item.key)?;
        copy_verified(
            &paths.site_root().join(&item.key),
            &destination.join(&item.key),
            &item.sha256,
            item.size,
        )?;
        copied.push(item.clone());
    }
    let p = data_dir.join("main.sqlite");
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&p)
        .and_then(|f| f.sync_all())
        .map_err(io_error)?;
    crate::package_fs::sync_dir(&data_dir)?;
    crate::package_fs::sync_dir(destination)?;
    if let Some(parent) = destination.parent() {
        crate::package_fs::sync_dir(parent)?;
    }
    copied.push(FileEntry {
        key: "db/main.sqlite".into(),
        sha256: hash_file(&p)?,
        size: std::fs::metadata(p).map_err(io_error)?.len(),
    });
    let receipt = BackupReceipt {
        version: 1,
        mode: if plan.is_some() { "prepared" } else { "raw" }.into(),
        bundle: std::fs::canonicalize(destination).map_err(io_error)?,
        source_root: paths.site_root().into(),
        source_db: paths.db_path().into(),
        db_digest: digest,
        source_inventory_digest: digest_json(&files)?,
        manifest_sha256: digest_json(&copied)?,
        files: copied,
    };
    write_private(&destination.join("recovery-manifest.json"), &receipt)?;
    verify_receipt(&receipt)?;
    write_private(&destination.join("receipt.json"), &receipt)?;
    Ok(receipt)
}
pub fn verify_receipt(receipt: &BackupReceipt) -> ApiResult<()> {
    if receipt.version != 1
        || !matches!(receipt.mode.as_str(), "raw" | "prepared")
        || digest_json(&receipt.files)? != receipt.manifest_sha256
    {
        return Err(ApiError::conflict("Invalid recovery receipt"));
    }
    let manifest: BackupReceipt = read_private(&receipt.bundle.join("recovery-manifest.json"))?;
    if digest_json(&manifest)? != digest_json(receipt)? {
        return Err(ApiError::conflict("Recovery receipt/manifest mismatch"));
    }
    verify_entries(&receipt.bundle, &receipt.files)
}
pub async fn prepare(paths: &SitePaths, receipt: &BackupReceipt) -> ApiResult<serde_json::Value> {
    verify_receipt(receipt)?;
    if receipt.mode != "raw"
        || receipt.source_root != paths.site_root()
        || receipt.source_db != paths.db_path()
    {
        return Err(ApiError::conflict(
            "Prepare requires a matching raw safety receipt",
        ));
    }
    let pool = db::open_legacy_recovery(paths.db_path()).await?;
    if db::snapshot_digest(&pool).await? != receipt.db_digest
        || digest_json(&scan_site(paths)?)? != receipt.source_inventory_digest
    {
        return Err(ApiError::conflict("Raw safety receipt is stale"));
    }
    let store = crate::media::MediaStore::new(paths.uploads_dir());
    let replaced = crate::media::recover_pending_replace_jobs_on_startup(&pool, &store).await?;
    let deleted =
        crate::media_lifecycle::recover_pending_delete_jobs_on_startup(&pool, &store).await?;
    crate::storage::import::recover_orphaned_import_runs(&pool, &paths.uploads_dir()).await?;
    pool.close().await;
    Ok(
        serde_json::json!({"prepared":true,"replaced_jobs":replaced,"deleted_jobs":deleted,"next":"create a new plan and prepared backup"}),
    )
}
pub async fn recover_bundle(receipt: &BackupReceipt, destination: &Path) -> ApiResult<()> {
    verify_receipt(receipt)?;
    let destination = canonical_destination(destination)?;
    if destination.exists() {
        return Err(ApiError::conflict("Recovery destination must not exist"));
    }
    let bundle = canonical_destination(&receipt.bundle)?;
    let source_root =
        canonical_destination(&receipt.source_root).unwrap_or_else(|_| receipt.source_root.clone());
    if destination.starts_with(&bundle)
        || bundle.starts_with(&destination)
        || destination.starts_with(&source_root)
        || destination.starts_with(&receipt.source_root)
    {
        return Err(ApiError::bad_request(
            "Recovery destination overlaps source/bundle",
        ));
    }
    crate::secrets::ensure_private_directory_tree(&destination)?;
    for f in &receipt.files {
        let target = if f.key == "db/main.sqlite" {
            destination.join("database/opendash.sqlite")
        } else {
            destination.join(&f.key)
        };
        copy_verified(&receipt.bundle.join(&f.key), &target, &f.sha256, f.size)?;
    }
    let pool = db::open_read_only(&destination.join("database/opendash.sqlite")).await?;
    if db::snapshot_digest(&pool).await? != receipt.db_digest {
        return Err(ApiError::conflict(
            "Restored DB does not match recovery snapshot",
        ));
    }
    pool.close().await;
    Ok(())
}
