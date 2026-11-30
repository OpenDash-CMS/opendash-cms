use super::*;
use crate::{
    package_fs::{hash_file, io_error},
    storage::storage_layout as db,
};

fn all_copies(plan: &MigrationPlan) -> impl Iterator<Item = &CopyEntry> {
    plan.packages
        .iter()
        .flat_map(|p| &p.copies)
        .chain(plan.media.iter().flat_map(|m| &m.copies))
}
pub async fn migrate(
    paths: &SitePaths,
    plan: &MigrationPlan,
    receipt: &BackupReceipt,
) -> ApiResult<MigrationRun> {
    let path = run_path(paths, &plan.run_id)?;
    let mut run = if path.exists() {
        let old: MigrationRun = read_private(&path)?;
        if digest_json(&old.plan)? != digest_json(plan)?
            || digest_json(&old.backup)? != digest_json(receipt)?
        {
            return Err(ApiError::conflict("Run identity changed"));
        }
        old
    } else {
        verify_receipt(receipt)?;
        if receipt.mode != "prepared"
            || plan.version != 1
            || !plan.conflicts.is_empty()
            || plan.source_root != paths.site_root()
            || plan.source_db != paths.db_path()
            || receipt.source_root != plan.source_root
            || receipt.source_db != plan.source_db
            || receipt.db_digest != plan.source_db_digest
            || receipt.source_inventory_digest != digest_json(&plan.source_files)?
        {
            return Err(ApiError::conflict("Invalid migration plan/backup identity"));
        }
        let pool = db::open_read_only(paths.db_path()).await?;
        if db::snapshot_digest(&pool).await? != plan.source_db_digest
            || digest_json(&scan_site(paths)?)? != digest_json(&plan.source_files)?
        {
            return Err(ApiError::conflict("Source changed since plan"));
        }
        pool.close().await;
        let run = MigrationRun {
            version: 1,
            plan: plan.clone(),
            backup: receipt.clone(),
            phase: "copying".into(),
            copied: vec![],
            cutover_db_digest: None,
            cutover_files: vec![],
            last_error: None,
        };
        write_private(&path, &run)?;
        run
    };
    if matches!(run.phase.as_str(), "verified" | "complete") {
        verify(paths, &run).await?;
        return Ok(run);
    }
    if run.phase == "rolled_back" {
        return Err(ApiError::conflict("Run was rolled back; create a new plan"));
    }
    if run.phase == "copying" {
        let copy_bytes = all_copies(plan).try_fold(0u64, |sum, c| {
            sum.checked_add(c.size)
                .ok_or_else(|| io_error("Migration size overflow"))
        })?;
        require_capacity(paths.site_root(), copy_bytes)?;
        assert_source_files(paths, &run)?;
        let source = db::open_read_only(paths.db_path()).await?;
        let unchanged = db::snapshot_digest(&source).await? == plan.source_db_digest;
        source.close().await;
        if !unchanged {
            return Err(ApiError::conflict(
                "Source database changed during interrupted copy",
            ));
        }
        let copy_count = all_copies(plan).count();
        let mut verified_bytes = 0u64;
        eprintln!("storage migration: copying {copy_count} files ({copy_bytes} bytes)");
        for (index, c) in all_copies(plan).enumerate() {
            validate_key(&c.source)?;
            validate_key(&c.target)?;
            let dst = paths.site_root().join(&c.target);
            if !run.copied.contains(&c.target) {
                // Intent is durable before creating a destination, so restart owns any interrupted copy.
                run.copied.push(c.target.clone());
                write_private(&path, &run)?;
            }
            copy_verified(&paths.site_root().join(&c.source), &dst, &c.sha256, c.size)?;
            verified_bytes += c.size;
            if (index + 1) % 100 == 0 || index + 1 == copy_count {
                eprintln!(
                    "storage migration: verified {}/{} files, {}/{} bytes",
                    index + 1,
                    copy_count,
                    verified_bytes,
                    copy_bytes
                );
            }
            failpoint("after_copy")?;
        }
        for c in all_copies(plan) {
            if hash_file(&paths.site_root().join(&c.target))? != c.sha256 {
                return Err(ApiError::conflict("Pre-cutover hash mismatch"));
            }
        }
        run.phase = "cutover".into();
        write_private(&path, &run)?;
    }
    assert_source_files(paths, &run)?;
    db::verify_preserved_data(paths.db_path(), &receipt.bundle.join("db/main.sqlite")).await?;
    write_aliases(paths, plan)?;
    let pool = crate::storage::init_db(paths.db_path())
        .await
        .map_err(io_error)?;
    let (format, current_run, _) = db::layout_status(&pool).await?;
    if format == 1 {
        db::commit_layout(&pool, plan).await?;
    } else if current_run.as_deref() != Some(&plan.run_id) {
        return Err(ApiError::conflict("Another run owns this layout"));
    }
    failpoint("after_db_commit")?;
    if run.cutover_db_digest.is_none() {
        db::verify_preserved_data(paths.db_path(), &receipt.bundle.join("db/main.sqlite")).await?;
        run.cutover_db_digest = Some(db::snapshot_digest(&pool).await?);
        run.cutover_files = scan_site(paths)?;
    }
    pool.close().await;
    run.phase = "verified".into();
    write_private(&path, &run)?;
    verify(paths, &run).await?;
    Ok(run)
}
pub async fn verify(paths: &SitePaths, run: &MigrationRun) -> ApiResult<serde_json::Value> {
    if run.version != 1
        || run.plan.source_root != paths.site_root()
        || run.plan.source_db != paths.db_path()
    {
        return Err(ApiError::conflict("Run belongs to a different site"));
    }
    let pool = db::open_read_only(paths.db_path()).await?;
    let (format, id, _) = db::layout_status(&pool).await?;
    if format != 2 || id.as_deref() != Some(&run.plan.run_id) {
        return Err(ApiError::conflict("Layout commit missing"));
    }
    for c in all_copies(&run.plan) {
        let p = paths.site_root().join(&c.target);
        if hash_file(&p)? != c.sha256 {
            return Err(ApiError::conflict(format!(
                "Changed migration target {}",
                c.target
            )));
        }
    }
    for m in &run.plan.media {
        let mut conn = pool.acquire().await?;
        if db::location(&mut conn, &m.id).await?.as_ref() != Some(&m.location) {
            return Err(ApiError::conflict("Media mapping does not match migration"));
        }
    }
    let current = crate::storage::theme::get_active_selection(&pool).await?;
    if current.theme_id != run.plan.selected_theme {
        return Err(ApiError::conflict(
            "Theme selection changed during migration",
        ));
    }
    for pkg in &run.plan.packages {
        let p = crate::storage::package_installations::find(
            &pool,
            &pkg.draft.kind,
            &pkg.draft.package_id,
        )
        .await?
        .ok_or_else(|| ApiError::conflict("Current package missing"))?;
        if p.content_digest.as_deref() != Some(&pkg.draft.content_digest) {
            return Err(ApiError::conflict("Current package digest mismatch"));
        }
    }
    db::verify_integrity(&pool).await?;
    pool.close().await;
    Ok(
        serde_json::json!({"verified":true,"run_id":run.plan.run_id,"packages":run.plan.packages.len(),"media":run.plan.media.len(),"copy_targets":run.copied.len()}),
    )
}
pub async fn finalize(paths: &SitePaths, run: &mut MigrationRun) -> ApiResult<()> {
    if run.phase == "complete" {
        return Ok(());
    }
    verify_receipt(&run.backup)?;
    verify(paths, run).await?;
    let targets: std::collections::BTreeSet<_> =
        all_copies(&run.plan).map(|c| c.target.as_str()).collect();
    require_owned_cleanup(&run.plan)?;
    for f in &run.plan.source_files {
        let retired = f.key.starts_with("themes/revisions/")
            || f.key.starts_with("plugins/revisions/")
            || f.key.starts_with("uploads/media/")
            || f.key.starts_with("uploads/variants/");
        if retired && !targets.contains(f.key.as_str()) {
            validate_key(&f.key)?;
            let p = paths.site_root().join(&f.key);
            if p.exists() {
                if hash_file(&p)? != f.sha256 {
                    return Err(ApiError::conflict("Legacy source changed before cleanup"));
                }
                std::fs::remove_file(p).map_err(io_error)?;
                failpoint("during_cleanup")?;
            }
        }
    }
    // Remove only empty legacy directories; never recursively remove unknown files.
    for name in [
        "themes/revisions",
        "plugins/revisions",
        "uploads/media",
        "uploads/variants",
    ] {
        remove_empty_dirs(&paths.site_root().join(name))?;
    }
    let pool = crate::storage::init_db(paths.db_path())
        .await
        .map_err(io_error)?;
    db::finish_layout(&pool, &run.plan.run_id).await?;
    pool.close().await;
    run.phase = "complete".into();
    write_private(&run_path(paths, &run.plan.run_id)?, run)?;
    Ok(())
}
fn remove_empty_dirs(root: &Path) -> ApiResult<()> {
    if !root.exists() {
        return Ok(());
    }
    crate::secrets::ensure_no_reparse_or_symlink(root)?;
    for item in std::fs::read_dir(root).map_err(io_error)? {
        let p = item.map_err(io_error)?.path();
        if p.is_dir() {
            remove_empty_dirs(&p)?;
        }
    }
    match std::fs::remove_dir(root) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::DirectoryNotEmpty => Err(ApiError::conflict(
            "Unknown legacy files remain; reconcile before finalization",
        )),
        Err(e) => Err(io_error(e)),
    }
}
pub async fn rollback(paths: &SitePaths, run: &mut MigrationRun) -> ApiResult<()> {
    if run.phase == "complete" {
        return Err(ApiError::conflict(
            "Finalized migration requires recovery to a new root",
        ));
    }
    if run.phase == "rolled_back" {
        return Ok(());
    }
    verify_receipt(&run.backup)?;
    if let Some(expected) = &run.cutover_db_digest {
        let pool = db::open_read_only(paths.db_path()).await?;
        let actual = db::snapshot_digest(&pool).await?;
        pool.close().await;
        if &actual != expected
            || digest_json(&scan_site(paths)?)? != digest_json(&run.cutover_files)?
        {
            return Err(ApiError::conflict(
                "Persistent changes after cutover; recover to a new root",
            ));
        }
    }
    if run.cutover_db_digest.is_none() {
        if run.phase != "copying" {
            return Err(ApiError::conflict(
                "Resume migration to seal cutover before rollback",
            ));
        }
        assert_source_files(paths, run)?;
        let source = db::open_read_only(paths.db_path()).await?;
        let unchanged = db::snapshot_digest(&source).await? == run.plan.source_db_digest;
        source.close().await;
        if !unchanged {
            return Err(ApiError::conflict(
                "Source database changed; recover to a new root",
            ));
        }
    }
    for c in all_copies(&run.plan) {
        if c.source != c.target && run.copied.contains(&c.target) {
            let path = paths.site_root().join(&c.target);
            if path.exists() {
                if hash_file(&path)? != c.sha256 {
                    return Err(ApiError::conflict(
                        "New destination changed; rollback refused",
                    ));
                }
                std::fs::remove_file(path).map_err(io_error)?;
            }
        }
    }
    // Restore full SQLite snapshot, not a binary-only downgrade. No server holds a connection.
    for suffix in ["-wal", "-shm"] {
        let p = PathBuf::from(format!("{}{suffix}", paths.db_path().display()));
        if p.exists() {
            std::fs::remove_file(p).map_err(io_error)?;
        }
    }
    let temp = paths
        .db_path()
        .with_extension(format!("rollback-{}", run.plan.run_id));
    let db_file = run
        .backup
        .files
        .iter()
        .find(|f| f.key == "db/main.sqlite")
        .ok_or_else(|| ApiError::conflict("Backup missing DB"))?;
    copy_verified(
        &run.backup.bundle.join("db/main.sqlite"),
        &temp,
        &db_file.sha256,
        db_file.size,
    )?;
    std::fs::rename(temp, paths.db_path()).map_err(io_error)?;
    run.phase = "rolled_back".into();
    write_private(&run_path(paths, &run.plan.run_id)?, run)?;
    Ok(())
}

pub async fn convert_restored_root(paths: &SitePaths) -> ApiResult<()> {
    let pool = db::open_read_only(paths.db_path()).await?;
    let calendar = db::is_calendar(&pool).await?;
    pool.close().await;
    if calendar {
        let pool = db::open_legacy_recovery(paths.db_path()).await?;
        db::detach_restored_run(&pool).await?;
        pool.close().await;
        return Ok(());
    }
    let plan = plan(paths, &BTreeMap::new()).await?;
    if !plan.conflicts.is_empty() {
        return Err(ApiError::conflict(
            "Legacy restored layout requires manual conflict resolution",
        ));
    }
    for c in all_copies(&plan) {
        copy_verified(
            &paths.site_root().join(&c.source),
            &paths.site_root().join(&c.target),
            &c.sha256,
            c.size,
        )?;
    }
    write_aliases(paths, &plan)?;
    let pool = crate::storage::init_db(paths.db_path())
        .await
        .map_err(io_error)?;
    db::commit_layout(&pool, &plan).await?;
    db::finish_layout(&pool, &plan.run_id).await?;
    db::detach_restored_run(&pool).await?;
    pool.close().await;
    require_owned_cleanup(&plan)?;
    for f in &plan.source_files {
        if f.key.starts_with("themes/revisions/")
            || f.key.starts_with("plugins/revisions/")
            || f.key.starts_with("uploads/media/")
            || f.key.starts_with("uploads/variants/")
        {
            let path = paths.site_root().join(&f.key);
            if path.exists() {
                std::fs::remove_file(path).map_err(io_error)?;
            }
        }
    }
    for root in [
        "themes/revisions",
        "plugins/revisions",
        "uploads/media",
        "uploads/variants",
    ] {
        remove_empty_dirs(&paths.site_root().join(root))?;
    }
    Ok(())
}

// Ignore only destinations durably owned by this run; any other addition/change blocks resume.
fn assert_source_files(paths: &SitePaths, run: &MigrationRun) -> ApiResult<()> {
    let originals: std::collections::BTreeSet<_> = run
        .plan
        .source_files
        .iter()
        .map(|f| f.key.as_str())
        .collect();
    let owned_temps: std::collections::BTreeSet<_> = all_copies(&run.plan)
        .filter(|c| run.copied.contains(&c.target))
        .map(|c| {
            copy_temp_path(Path::new(&c.target), &c.sha256)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
        })
        .collect::<ApiResult<_>>()?;
    let files: Vec<_> = scan_site(paths)?
        .into_iter()
        .filter(|f| {
            originals.contains(f.key.as_str())
                || (!run.copied.contains(&f.key) && !owned_temps.contains(&f.key))
        })
        .collect();
    if digest_json(&files)? != digest_json(&run.plan.source_files)? {
        return Err(ApiError::conflict(
            "Source files changed during interrupted migration",
        ));
    }
    Ok(())
}

fn require_owned_cleanup(plan: &MigrationPlan) -> ApiResult<()> {
    for f in &plan.source_files {
        if [
            "themes/revisions/",
            "plugins/revisions/",
            "uploads/media/",
            "uploads/variants/",
        ]
        .iter()
        .any(|p| f.key.starts_with(p))
            && !plan.retired_files.contains(&f.key)
        {
            return Err(ApiError::conflict(format!(
                "Unknown legacy file requires explicit reconciliation before cleanup: {}",
                f.key
            )));
        }
    }
    Ok(())
}
