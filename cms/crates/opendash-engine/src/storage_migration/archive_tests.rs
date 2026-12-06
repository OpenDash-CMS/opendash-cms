//! Real format-1 encrypted archives must convert privately before READY is published.
use super::*;
use opendash_core::backup::{
    BackupFileKind, BackupFileRecord, BackupManifestV1, format_flat_entry_name,
};

#[tokio::test]
async fn schema_0068_encrypted_v1_archive_restores_to_calendar_without_mutating_source() {
    let (site, id) = Site::fixture().await;
    let source = db::open_read_only(site.paths.db_path()).await.unwrap();
    let source_digest = db::snapshot_digest(&source).await.unwrap();
    source.close().await;
    let snapshot = site.base.join("archive-snapshot");
    std::fs::create_dir_all(&snapshot).unwrap();
    let db_entry = format_flat_entry_name(1).unwrap();
    let (schema_version, migration_checksums) = crate::storage::backup::vacuum_into_snapshot(
        site.paths.db_path(),
        &snapshot.join(&db_entry),
    )
    .await
    .unwrap();
    assert_eq!(schema_version, 68);
    let mut records = vec![BackupFileRecord {
        entry_name: db_entry.clone(),
        kind: BackupFileKind::Db,
        logical_key: "db/main.sqlite".into(),
        size: std::fs::metadata(snapshot.join(&db_entry)).unwrap().len(),
        sha256: crate::package_fs::hash_file(&snapshot.join(db_entry)).unwrap(),
    }];
    for file in scan_site(&site.paths).unwrap() {
        let (kind, key) = if file.key.starts_with("themes/revisions/") {
            (BackupFileKind::ThemePackageFile, file.key.clone())
        } else if file.key.starts_with("plugins/revisions/") {
            (BackupFileKind::PluginPackageFile, file.key.clone())
        } else if let Some(key) = file.key.strip_prefix("uploads/media/") {
            (
                if key.ends_with(".thumb.png") {
                    BackupFileKind::MediaThumbnail
                } else {
                    BackupFileKind::MediaOriginal
                },
                format!("media/{key}"),
            )
        } else {
            continue;
        };
        let entry_name = format_flat_entry_name(records.len() + 1).unwrap();
        std::fs::copy(
            site.paths.site_root().join(file.key),
            snapshot.join(&entry_name),
        )
        .unwrap();
        records.push(BackupFileRecord {
            entry_name,
            kind,
            logical_key: key,
            size: file.size,
            sha256: file.sha256,
        });
    }
    records.sort_by(|a, b| a.logical_key.cmp(&b.logical_key));
    let manifest = BackupManifestV1 {
        format_version: 1,
        app_version: "0.1.1".into(),
        source_sha: "legacy-fixture".into(),
        schema_version,
        migration_checksums,
        created_at: "1700000000".into(),
        files: records,
        restore_policy_version: 1,
    };
    opendash_core::backup::validate_manifest_v1(&manifest).unwrap();
    let manifest_path = snapshot.join("manifest.json");
    std::fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let receipt = crate::backup::SnapshotReceipt {
        job_id: crate::auth::generate_random_token(),
        snapshot_dir: snapshot,
        manifest_path,
        manifest,
    };
    let password = age::secrecy::SecretString::from("legacy-archive-test-passphrase".to_owned());
    let archive = site.base.join("legacy.odbackup.age");
    crate::backup_archive::write_encrypted_archive(&receipt, &password, &archive).unwrap();
    let validated = crate::backup_archive::decrypt_and_validate_archive(
        &archive,
        &password,
        &site.base.join("decrypted"),
    )
    .unwrap();
    assert_eq!(validated.manifest.format_version, 1);
    let target = site.base.join("restored");
    let policy = crate::restore::RestorePolicy {
        job_id: crate::auth::generate_random_token(),
        source_site_root: site.paths.site_root().into(),
        source_db_path: site.paths.db_path().into(),
        failpoint: None,
    };
    crate::restore::restore_to_new_root(&validated, &policy, &target)
        .await
        .unwrap();
    assert!(target.join("READY.json").is_file());
    let restored = SitePaths::from_parts(target.clone(), target.join("database/opendash.sqlite"));
    check_startup(&restored).await.unwrap();
    let pool = db::open_read_only(restored.db_path()).await.unwrap();
    assert!(db::is_calendar(&pool).await.unwrap());
    let asset = crate::storage::media::find(&pool, &id)
        .await
        .unwrap()
        .unwrap();
    let path = asset.original_relative_path.unwrap();
    assert!(path.contains("phong-khach-") && path.split('/').count() == 3);
    assert_eq!(
        crate::package_fs::hash_file(&target.join("uploads").join(path)).unwrap(),
        id
    );
    assert_eq!(
        fixtures::retained_content(&pool).await.unwrap().0,
        "Bản nháp giữ nguyên"
    );
    assert_eq!(
        fixtures::retained_state(&pool, &id).await.unwrap().2,
        "{\"retained\":true}"
    );
    pool.close().await;
    assert!(!target.join("themes/revisions").exists());
    assert!(!target.join("uploads/media").exists());
    let source = db::open_read_only(site.paths.db_path()).await.unwrap();
    assert_eq!(db::snapshot_digest(&source).await.unwrap(), source_digest);
    assert_eq!(fixtures::schema_object_count(&source).await.unwrap(), 249);
    source.close().await;
}
