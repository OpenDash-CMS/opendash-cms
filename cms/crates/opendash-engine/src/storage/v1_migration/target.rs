use super::transfer::*;
use super::*;
use crate::operations::SiteCoordinator;
use crate::paths::SitePaths;
use crate::storage;
use sqlx::SqlitePool;

async fn import(src: &mut SqliteConnection, db: &SqlitePool, p: &Profile) -> Result<()> {
    let mut tx = db.begin().await.map_err(|_| "begin")?;
    let dst = &mut *tx;
    sqlx::query("PRAGMA defer_foreign_keys=ON")
        .execute(&mut *dst)
        .await
        .map_err(|_| "defer")?;
    // Delete only seed rows on the newly migrated private target. Leave Core blocks
    // and the empty sitemap state. No business trigger is suspended.
    for t in p.tables.iter().rev() {
        if matches!(
            t.rule,
            Disposition::Sequence
                | Disposition::Registrations
                | Disposition::Derive
                | Disposition::New
                | Disposition::Expire
        ) {
            continue;
        }
        sqlx::query(AssertSqlSafe(format!("DELETE FROM [{}]", t.name)))
            .execute(&mut *dst)
            .await
            .map_err(|_| "seed_conflict")?;
    }
    sqlx::query("DELETE FROM permalink_route_claims")
        .execute(&mut *dst)
        .await
        .map_err(|_| "seed_routes")?;
    compare(src, dst, p, true).await?;
    restore_links(src, dst).await?;
    sequence(src, dst, p, true).await?;
    compare(src, dst, p, false).await?;
    let triggers: Vec<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_schema WHERE type='trigger' ORDER BY name")
            .fetch_all(&mut *dst)
            .await
            .map_err(|_| "trigger_set")?;
    require(triggers == p.triggers, "trigger_set")?;
    storage::restore_auth::sanitize_and_verify_restored_auth_in_conn(dst)
        .await
        .map_err(|_| "auth")?;
    storage::permalinks::sync_claims_in_tx(dst)
        .await
        .map_err(|_| "routes")?;
    integrity(dst).await?;
    tx.commit().await.map_err(|_| "commit")
}
pub(crate) async fn build(version: i64, source: &Path, root: &Path) -> Result<()> {
    let p = profile(version)?;
    let mut src = readonly(&source.join(DB)).await?;
    let paths = SitePaths::resolve_from(Some(root.as_os_str().to_owned()), None, root);
    let owner =
        std::sync::Arc::new(SiteCoordinator::acquire(paths).map_err(|_| "destination_lock")?);
    let _lease = owner.admit_mutation().map_err(|_| "lease")?;
    let file = root.join(DB);
    require(
        !file.try_exists().map_err(|_| "destination")?,
        "existing_db",
    )?;
    let db = storage::init_db_with_options(&file, false, false, None)
        .await
        .map_err(|_| "baseline_init")?;
    let result = async {
        import(&mut src, &db, &p).await?;
        super::packages::sync_folder_hashes(&db, root).await?;
        storage::theme::refresh_theme_source_media(&db, &root.join("themes"))
            .await
            .map_err(|_| "theme_media")?;
        storage::search::rebuild_search_index(&db)
            .await
            .map_err(|_| "search")?;
        storage::seo::request_sitemap_rebuild(&db)
            .await
            .map_err(|_| "sitemap")?;
        let recovery = crate::config::RecoveryState::new(false);
        for _ in 0..10000 {
            if !storage::seo::run_sitemap_index_chunk(&db, owner.clone(), recovery.clone(), true)
                .await
                .map_err(|_| "sitemap_chunk")?
            {
                break;
            }
        }
        let (busy, _, _): (i64, i64, i64) = sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
            .fetch_one(&db)
            .await
            .map_err(|_| "checkpoint")?;
        require(busy == 0, "checkpoint")
    }
    .await;
    db.close().await;
    result?;
    src.close().await.map_err(|_| "close")?;
    Ok(())
}
pub(crate) async fn verify(version: i64, source: &Path, root: &Path) -> Result<()> {
    let p = profile(version)?;
    let mut src = readonly(&source.join(DB)).await?;
    let file = root.join(DB);
    let mut dst = readonly(&file).await?;
    integrity(&mut dst).await?;
    let expected_count = storage::migrator().migrations.len() as i64;
    require(
        number(&mut dst, "SELECT count(*) FROM _sqlx_migrations".into()).await? == expected_count,
        "ledger_count",
    )?;
    storage::restore::validate_restored_db_read_only(&file)
        .await
        .map_err(|_| "target_schema")?;
    compare(&mut src, &mut dst, &p, false).await?;
    sequence(&mut src, &mut dst, &p, false).await?;
    storage::restore::verify_restored_db_references(&file, root)
        .await
        .map_err(|_| "target_references")?;
    Ok(())
}
