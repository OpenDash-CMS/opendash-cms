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
    assert_eq!(fixtures::schema_object_count(&pool).await.unwrap(), 420);
    let state = fixtures::retained_state(&pool, &id).await.unwrap();
    assert_eq!(state.0, "Original title");
    assert_eq!(state.1, "Original alt");
    assert_eq!(state.2, "{\"retained\":true}");
    assert!(state.3 > 7);
    assert_eq!(state.4, 0);
    assert_eq!(
        fixtures::retained_content(&pool).await.unwrap(),
        (
            "Bản nháp giữ nguyên".into(),
            "draft".into(),
            "\"Custom brand\"".into(),
            1
        )
    );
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

#[tokio::test]
async fn invalid_explicit_selection_never_silently_changes_the_chosen_theme() {
    let (site, _) = Site::fixture().await;
    assert!(
        plan(
            &site.paths,
            &BTreeMap::from([("opendash-starter".into(), "does-not-exist".into())])
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn interrupted_copy_rejects_source_writes_for_both_resume_and_rollback() {
    let (site, _) = Site::fixture().await;
    let plan = plan(&site.paths, &BTreeMap::new()).await.unwrap();
    let receipt = backup(&site.paths, &site.base.join("backup"), Some(&plan))
        .await
        .unwrap();
    let mut run = MigrationRun {
        version: 1,
        plan: plan.clone(),
        backup: receipt.clone(),
        phase: "copying".into(),
        copied: vec![],
        cutover_db_digest: None,
        cutover_files: vec![],
        last_error: None,
    };
    write_private(&run_path(&site.paths, &plan.run_id).unwrap(), &run).unwrap();
    let pool = db::open_legacy_recovery(site.paths.db_path())
        .await
        .unwrap();
    fixtures::insert_dirty_write(&pool).await.unwrap();
    pool.close().await;
    assert!(migrate(&site.paths, &plan, &receipt).await.is_err());
    assert!(rollback(&site.paths, &mut run).await.is_err());
    assert_eq!(run.phase, "copying");
}

#[test]
fn insufficient_capacity_is_rejected_without_creating_a_destination() {
    let site = Site::new();
    let target = site.base.join("no-space");
    assert!(require_capacity(&target, u64::MAX).is_err());
    assert!(!target.exists());
}

#[tokio::test]
async fn restored_calendar_site_detaches_source_migration_journal() {
    let (site, _) = Site::fixture().await;
    let (_, _, mut run) = site.conversion().await;
    finalize(&site.paths, &mut run).await.unwrap();
    std::fs::remove_dir_all(site.paths.site_root().join("runtime/storage-migration")).unwrap();
    convert_restored_root(&site.paths).await.unwrap();
    assert!(check_startup(&site.paths).await.is_ok());
}

#[tokio::test]
async fn unknown_legacy_files_block_finalization_and_remain_intact() {
    let (site, _) = Site::fixture().await;
    let unknown = site
        .paths
        .themes_dir()
        .join("revisions/manual-notes/keep.txt");
    std::fs::create_dir_all(unknown.parent().unwrap()).unwrap();
    std::fs::write(&unknown, b"owner notes").unwrap();
    let (_, _, mut run) = site.conversion().await;
    assert!(finalize(&site.paths, &mut run).await.is_err());
    assert_eq!(std::fs::read(unknown).unwrap(), b"owner notes");
}

#[test]
fn url_audit_records_local_paths_without_modifying_opaque_text() {
    let text = r#"{"html":"<img src=\"/uploads/media/aa/asset.png?x=1#part\">"}"#;
    let mut found = Vec::new();
    crate::storage::storage_layout_audit::audit_text("entries.content", text, &mut found).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].url, "/uploads/media/aa/asset.png?x=1#part");
}

#[tokio::test]
async fn partial_streaming_copy_is_owned_and_resumed_without_deleting_unknown_files() {
    let (site, _) = Site::fixture().await;
    let plan = plan(&site.paths, &BTreeMap::new()).await.unwrap();
    let receipt = backup(&site.paths, &site.base.join("backup"), Some(&plan))
        .await
        .unwrap();
    let copy = &plan.packages[0].copies[0];
    let run = MigrationRun {
        version: 1,
        plan: plan.clone(),
        backup: receipt.clone(),
        phase: "copying".into(),
        copied: vec![copy.target.clone()],
        cutover_db_digest: None,
        cutover_files: vec![],
        last_error: None,
    };
    write_private(&run_path(&site.paths, &plan.run_id).unwrap(), &run).unwrap();
    let temp = copy_temp_path(&site.paths.site_root().join(&copy.target), &copy.sha256).unwrap();
    std::fs::create_dir_all(temp.parent().unwrap()).unwrap();
    std::fs::write(&temp, b"interrupted partial stream").unwrap();
    let run = migrate(&site.paths, &plan, &receipt).await.unwrap();
    assert_eq!(run.phase, "verified");
    assert!(!temp.exists());
}

#[tokio::test]
async fn activation_and_plugin_state_changes_wait_for_package_publication() {
    let (site, _) = Site::fixture().await;
    site.conversion().await;
    let pool = crate::storage::init_db(site.paths.db_path()).await.unwrap();
    let selected = crate::storage::theme::get_active_selection(&pool)
        .await
        .unwrap();
    let gate = crate::package_fs::gate().write().await;
    let db = pool.clone();
    let root = site.paths.themes_dir();
    let mut activate = tokio::spawn(async move {
        crate::storage::theme::activate_revision(
            &db,
            &root,
            "current:opendash-starter:1",
            Some(selected.version),
        )
        .await
    });
    let db = pool.clone();
    let plugins_root = site.paths.plugins_dir();
    let mut disable = tokio::spawn(async move {
        crate::storage::plugin::set_plugin_enabled_cas(
            &db,
            "plugin-js-example",
            false,
            None,
            &plugins_root,
        )
        .await
    });
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), &mut activate)
            .await
            .is_err()
    );
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), &mut disable)
            .await
            .is_err()
    );
    drop(gate);
    activate.await.unwrap().unwrap();
    disable.await.unwrap().unwrap();
    pool.close().await;
}

#[tokio::test]
async fn folder_packages_keep_custom_slugs_and_old_runtime_asset_aliases() {
    let (site, _) = Site::fixture().await;
    let alias = fixtures::convert_fixture_packages_to_legacy_folders(site.paths.site_root())
        .await
        .unwrap();
    let (plan, _, mut run) = site.conversion().await;
    assert_eq!(
        plan.aliases.get(&alias).map(String::as_str),
        Some("opendash-starter")
    );
    assert!(
        plan.packages
            .iter()
            .any(|p| p.draft.folder_slug == "legacy_plugin")
    );
    finalize(&site.paths, &mut run).await.unwrap();
    assert!(
        site.paths
            .themes_dir()
            .join("legacy-theme/theme.json")
            .is_file()
    );
    assert!(
        site.paths
            .plugins_dir()
            .join("legacy_plugin/plugin.js")
            .is_file()
    );
    let pool = db::open_read_only(site.paths.db_path()).await.unwrap();
    let resolution = crate::storage::theme::resolve_legacy_theme_asset(
        &pool,
        &site.paths.themes_dir(),
        &alias,
        "assets/style.css",
    )
    .await
    .unwrap();
    match resolution {
        crate::storage::theme::ThemeAssetResolution::Asset { mime, bytes, .. } => {
            assert_eq!(mime, "text/css; charset=utf-8");
            assert!(!bytes.is_empty());
        }
        other => panic!("expected Asset resolution, got {other:?}"),
    }
    pool.close().await;
}

#[tokio::test]
async fn recovery_rejects_lexical_parent_aliases_into_the_source_root() {
    let (site, _) = Site::fixture().await;
    let receipt = backup(&site.paths, &site.base.join("raw"), None)
        .await
        .unwrap();
    let disguised = site.paths.site_root().join("../site/recovery");
    assert!(recover_bundle(&receipt, &disguised).await.is_err());
    assert!(!site.paths.site_root().join("recovery").exists());
}

#[tokio::test]
async fn raw_safety_backup_precedes_real_pre69_pending_delete_recovery() {
    let (site, id) = Site::fixture().await;
    fixtures::begin_legacy_delete(site.paths.site_root(), &id)
        .await
        .unwrap();
    let blocked = plan(&site.paths, &BTreeMap::new()).await.unwrap();
    assert!(
        blocked
            .conflicts
            .iter()
            .any(|s| s.contains("recovery_required"))
    );
    let raw = backup(&site.paths, &site.base.join("raw"), None)
        .await
        .unwrap();
    let recovered = prepare(&site.paths, &raw).await.unwrap();
    assert_eq!(recovered["deleted_jobs"], 1);
    verify_receipt(&raw).unwrap();
    let prepared = plan(&site.paths, &BTreeMap::new()).await.unwrap();
    assert!(prepared.conflicts.is_empty());
    assert!(!prepared.media.iter().any(|m| m.id == id));
    assert_eq!(prepared.source_schema, 68);
}

#[path = "archive_tests.rs"]
mod archive_tests;
#[path = "package_lifecycle_tests.rs"]
mod package_lifecycle_tests;
