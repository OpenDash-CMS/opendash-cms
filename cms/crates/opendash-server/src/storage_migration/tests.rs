use super::*;
use crate::storage::{storage_layout as db, storage_layout_test_support as fixtures};

struct Site {
    base: PathBuf,
    paths: SitePaths,
}
impl Site {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!(
            "od-calendar-migrate-{}",
            crate::auth::generate_random_token()
        ));
        let root = base.join("site");
        std::fs::create_dir_all(&root).unwrap();
        let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"));
        Self { base, paths }
    }
    async fn fixture() -> (Self, String) {
        let site = Self::new();
        let id = fixtures::legacy_site(site.paths.site_root()).await.unwrap();
        (site, id)
    }
    async fn conversion(&self) -> (MigrationPlan, BackupReceipt, MigrationRun) {
        let plan = plan(&self.paths, &BTreeMap::new()).await.unwrap();
        assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
        let backup = backup(&self.paths, &self.base.join("backup"), Some(&plan))
            .await
            .unwrap();
        let run = migrate(&self.paths, &plan, &backup).await.unwrap();
        (plan, backup, run)
    }
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[tokio::test]
async fn actual_schema_0068_converts_and_preserves_content_ids_files_and_plugin_state() {
    let (site, id) = Site::fixture().await;
    let (plan, backup, mut run) = site.conversion().await;
    if let Some(export) = std::env::var_os("OPENDASH_STORAGE_E2E_FIXTURE") {
        recover_bundle(&backup, Path::new(&export)).await.unwrap();
    }
    let media = plan.media.iter().find(|m| m.id == id).unwrap();
    assert!(
        media
            .location
            .original_relative_path
            .contains("phong-khach-")
    );
    assert!(media.location.original_relative_path.split('/').count() == 3);
    assert!(
        media
            .location
            .thumbnail_relative_path
            .as_ref()
            .unwrap()
            .ends_with("-thumbnail.png")
    );
    assert!(verify(&site.paths, &run).await.is_ok());
    verify_receipt(&backup).unwrap();
    let pool = db::open_read_only(site.paths.db_path()).await.unwrap();
    let state = fixtures::retained_state(&pool, &id).await.unwrap();
    assert_eq!(state.0, "Original title");
    assert_eq!(state.1, "Original alt");
    assert_eq!(state.2, "{\"retained\":true}");
    assert!(state.3 > 7);
    assert_eq!(state.4, 0);
    let selected = crate::storage::theme::get_active_selection(&pool)
        .await
        .unwrap();
    assert_eq!(selected.theme_id.as_deref(), Some("opendash-starter"));
    let asset = crate::storage::media::find(&pool, &id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        asset.original_relative_path.as_ref(),
        Some(&media.location.original_relative_path)
    );
    let store = crate::media::MediaStore::new(site.paths.uploads_dir())
        .for_asset(&asset)
        .unwrap();
    assert!(store.canonical_path(&id, "png").unwrap().is_file());
    let mut c = pool.acquire().await.unwrap();
    assert!(
        !crate::storage::plugin::is_plugin_generation_active(&mut c, "plugin-js-example", 7)
            .await
            .unwrap()
    );
    drop(c);
    pool.close().await;
    finalize(&site.paths, &mut run).await.unwrap();
    assert!(!site.paths.themes_dir().join("revisions").exists());
    assert!(!site.paths.plugins_dir().join("revisions").exists());
    assert!(!site.paths.uploads_dir().join("media").exists());
    assert!(!site.paths.uploads_dir().join("variants").exists());
    let pool = db::open_read_only(site.paths.db_path()).await.unwrap();
    assert_eq!(fixtures::history_count(&pool).await.unwrap(), 0);
    pool.close().await;
    assert_eq!(
        std::fs::read(
            site.paths
                .secrets_dir()
                .join("plugins/plugin-js-example/retained.json")
        )
        .unwrap(),
        b"retained encrypted secret fixture"
    );
}

#[tokio::test]
async fn plan_is_read_only_and_stale_source_or_backup_never_authorizes_cutover() {
    let (site, _) = Site::fixture().await;
    let db_before = std::fs::read(site.paths.db_path()).unwrap();
    let first = plan(&site.paths, &BTreeMap::new()).await.unwrap();
    assert_eq!(std::fs::read(site.paths.db_path()).unwrap(), db_before);
    assert_eq!(first.source_schema, 68);
    let receipt = backup(&site.paths, &site.base.join("backup"), Some(&first))
        .await
        .unwrap();
    let source = &first.source_files[0];
    std::fs::write(site.paths.site_root().join(&source.key), b"changed").unwrap();
    assert!(migrate(&site.paths, &first, &receipt).await.is_err());
    std::fs::write(receipt.bundle.join("db/main.sqlite"), b"corrupt").unwrap();
    assert!(verify_receipt(&receipt).is_err());
}

#[tokio::test]
async fn rerunning_committed_conversion_is_idempotent_and_offline_rollback_restores_old_schema() {
    let (site, _) = Site::fixture().await;
    let (plan, backup, mut run) = site.conversion().await;
    let pool = db::open_read_only(site.paths.db_path()).await.unwrap();
    let before = db::snapshot_digest(&pool).await.unwrap();
    pool.close().await;
    let again = migrate(&site.paths, &plan, &backup).await.unwrap();
    assert_eq!(again.phase, "verified");
    let pool = db::open_read_only(site.paths.db_path()).await.unwrap();
    assert_eq!(db::snapshot_digest(&pool).await.unwrap(), before);
    pool.close().await;
    rollback(&site.paths, &mut run).await.unwrap();
    let pool = db::open_read_only(site.paths.db_path()).await.unwrap();
    let inv = db::inventory(&pool).await.unwrap();
    assert_eq!(inv.schema, 68);
    assert_eq!(inv.format, 1);
    pool.close().await;
    assert!(site.paths.uploads_dir().join("media").exists());
    assert!(rollback(&site.paths, &mut run).await.is_ok());
}

#[tokio::test]
async fn rollback_rejects_post_cutover_writes_instead_of_losing_them() {
    let (site, _) = Site::fixture().await;
    let (_, _, mut run) = site.conversion().await;
    let pool = crate::storage::init_db(site.paths.db_path()).await.unwrap();
    fixtures::insert_dirty_write(&pool).await.unwrap();
    pool.close().await;
    assert!(rollback(&site.paths, &mut run).await.is_err());
    assert_eq!(run.phase, "verified");
}

#[tokio::test]
async fn incomplete_package_or_destination_collision_blocks_before_any_source_deletion() {
    let (site, _) = Site::fixture().await;
    std::fs::create_dir_all(site.paths.themes_dir().join("opendash-starter")).unwrap();
    std::fs::write(
        site.paths.themes_dir().join("opendash-starter/owner.txt"),
        b"keep",
    )
    .unwrap();
    let plan = plan(&site.paths, &BTreeMap::new()).await.unwrap();
    assert!(!plan.conflicts.is_empty());
    assert!(
        backup(&site.paths, &site.base.join("backup"), Some(&plan))
            .await
            .is_err()
    );
    assert_eq!(
        std::fs::read(site.paths.themes_dir().join("opendash-starter/owner.txt")).unwrap(),
        b"keep"
    );
}

#[tokio::test]
async fn private_recovery_bundle_restores_an_independent_root_with_original_database() {
    let (site, _) = Site::fixture().await;
    let receipt = backup(&site.paths, &site.base.join("raw"), None)
        .await
        .unwrap();
    let restored = site.base.join("recovered");
    recover_bundle(&receipt, &restored).await.unwrap();
    let pool = db::open_read_only(&restored.join("database/opendash.sqlite"))
        .await
        .unwrap();
    assert_eq!(db::snapshot_digest(&pool).await.unwrap(), receipt.db_digest);
    pool.close().await;
    assert_eq!(
        std::fs::read(restored.join("database/secrets/plugins/plugin-js-example/retained.json"))
            .unwrap(),
        b"retained encrypted secret fixture"
    );
}
