//! Recovery of same-name calendar derivatives around the existing replace journal.
use super::*;
use crate::storage::media::MediaReplaceJob;

pub async fn hold_calendar_variants(
    db: &sqlx::SqlitePool,
    store: &MediaStore,
    job: &MediaReplaceJob,
) -> ApiResult<()> {
    if store.location.is_none() {
        return Ok(());
    }
    let rows =
        crate::storage::media::list_variants(db, &job.media_id, job.expected_version).await?;
    let dir = store.quarantine_job_dir(&job.job_id);
    fs::create_dir_all(&dir)
        .await
        .map_err(crate::package_fs::io_error)?;
    let mut paths = Vec::new();
    for row in rows {
        opendash_core::package_storage::validate_calendar_path(&row.relative_path)
            .map_err(ApiError::internal)?;
        if store
            .location
            .as_ref()
            .and_then(|p| p.thumbnail_relative_path.as_ref())
            == Some(&row.relative_path)
        {
            continue;
        }
        let held = format!("variant-{}-{}.bin", row.spec, row.format);
        paths.push((row.relative_path, held));
    }
    crate::package_fs::write_json(&dir.join("calendar-variants.json"), &paths)?;
    for (src, held) in &paths {
        let src = store.uploads_root().join(src);
        let held = dir.join(held);
        if fs::try_exists(&src)
            .await
            .map_err(crate::package_fs::io_error)?
        {
            fs::rename(src, held)
                .await
                .map_err(crate::package_fs::io_error)?;
        }
    }
    crate::package_fs::sync_dir(&dir)
}

pub async fn promote_calendar_variants(
    store: &MediaStore,
    job: &MediaReplaceJob,
    stage: &Path,
    variants: &[opendash_core::media::QueuedMediaVariant],
) -> ApiResult<()> {
    for v in variants {
        opendash_core::package_storage::validate_calendar_path(&v.relative_path)
            .map_err(ApiError::internal)?;
        let target = store.uploads_root().join(&v.relative_path);
        let src = stage.join(&v.staged_rel_path);
        crate::secrets::ensure_no_reparse_or_symlink(&target)?;
        if target.exists() {
            fs::remove_file(&target)
                .await
                .map_err(crate::package_fs::io_error)?;
        }
        fs::rename(src, target)
            .await
            .map_err(crate::package_fs::io_error)?;
    }
    let _ = job;
    Ok(())
}

pub async fn rollback_calendar_disk(store: &MediaStore, job: &MediaReplaceJob) -> ApiResult<()> {
    let uploads = store.uploads_root();
    let dir = store.quarantine_job_dir(&job.job_id);
    let old = &job.old_canonical_rel_path;
    opendash_core::package_storage::validate_calendar_path(old).map_err(ApiError::internal)?;
    let base = old
        .rsplit_once('.')
        .ok_or_else(|| ApiError::internal("Missing extension"))?
        .0;
    let new = format!("{base}.{}", job.new_extension);
    let old_ext = old.rsplit_once('.').unwrap().1;
    let held = dir.join(format!("{}.{}", job.media_id, old_ext));
    if held.exists() {
        if uploads.join(&new).exists() {
            fs::remove_file(uploads.join(&new))
                .await
                .map_err(crate::package_fs::io_error)?;
        }
        fs::rename(held, uploads.join(old))
            .await
            .map_err(crate::package_fs::io_error)?;
    }
    let variants: Vec<opendash_core::media::QueuedMediaVariant> =
        serde_json::from_str(&job.new_variants_json)?;
    let old_journal = dir.join("calendar-variants.json");
    if old_journal.exists() {
        let paths: Vec<(String, String)> = crate::package_fs::read_json(&old_journal)?;
        for v in variants {
            opendash_core::package_storage::validate_calendar_path(&v.relative_path)
                .map_err(ApiError::internal)?;
            let p = uploads.join(&v.relative_path);
            let source = uploads.join(&job.staging_rel_dir).join(&v.staged_rel_path);
            if !source.exists() && p.exists() {
                fs::remove_file(p)
                    .await
                    .map_err(crate::package_fs::io_error)?;
            }
        }
        for (relative, held) in paths {
            opendash_core::package_storage::validate_calendar_path(&relative)
                .map_err(ApiError::internal)?;
            opendash_core::backup::validate_safe_relative_key(&held).map_err(ApiError::internal)?;
            if held.contains('/') {
                return Err(ApiError::internal("Invalid held variant"));
            }
            if dir.join(&held).exists() {
                fs::rename(dir.join(held), uploads.join(relative))
                    .await
                    .map_err(crate::package_fs::io_error)?;
            }
        }
        fs::remove_file(old_journal)
            .await
            .map_err(crate::package_fs::io_error)?;
    }
    if let Some(thumb) = &job.old_thumb_rel_path {
        let held = dir.join(format!("{}.thumb.png", job.media_id));
        if held.exists() {
            opendash_core::package_storage::validate_calendar_path(thumb)
                .map_err(ApiError::internal)?;
            if uploads.join(thumb).exists() {
                fs::remove_file(uploads.join(thumb))
                    .await
                    .map_err(crate::package_fs::io_error)?;
            }
            fs::rename(held, uploads.join(thumb))
                .await
                .map_err(crate::package_fs::io_error)?;
        }
    }
    if uploads.join(&job.staging_rel_dir).exists() {
        fs::remove_dir_all(uploads.join(&job.staging_rel_dir))
            .await
            .map_err(crate::package_fs::io_error)?;
    }
    Ok(())
}
