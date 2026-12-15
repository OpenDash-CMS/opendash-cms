use super::*;
#[tokio::test]
async fn uninstall_keeps_entered_options_and_entries_and_enforces_cas() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    sqlx::query("INSERT INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES ('preserve-plugin','1.0.0','Preserve','{}',X'00',0)").execute(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO installed_packages(kind,package_id,folder_slug,display_version,source_origin,manifest_json,file_digests_json,blocks_json,content_digest,install_generation,availability,last_transaction_id)
         VALUES ('plugin','preserve-plugin','preserve-plugin','1.0.0','zip','{}','{}','{}',?,1,'ready','tx-preserve')",
    )
    .bind("0".repeat(64))
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO theme_option_values(theme_id,owner_kind,owner_id,option_key,value_json) VALUES ('preserve-plugin','plugin','preserve-plugin','user_text','\"keep me\"')").execute(&db).await.unwrap();
    let root = std::env::temp_dir().join(format!(
        "od-uninstall-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    assert_eq!(
        uninstall_plugin(&db, &root, &root, "preserve-plugin", 2)
            .await
            .unwrap_err()
            .0
            .as_u16(),
        412
    );
    uninstall_plugin(&db, &root, &root, "preserve-plugin", 1)
        .await
        .unwrap();
    let saved:String=sqlx::query_scalar("SELECT value_json FROM theme_option_values WHERE owner_id='preserve-plugin' AND option_key='user_text'").fetch_one(&db).await.unwrap();
    assert_eq!(saved, "\"keep me\"");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM plugins WHERE id='preserve-plugin'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn package_publication_and_uninstall_wait_for_lifecycle_guard() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let root = std::env::temp_dir().join(format!(
        "od-package-lock-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let raw = r#"{"id":"locked-plugin","version":"1.0.0","api_version":1,"manifest_schema":4,"min_host_version":"0.4.0","name":"Locked","entrypoint":"plugin.js","permissions":{}}"#;
    let manifest = opendash_core::plugin::PluginManifest::from_json_str(raw).unwrap();
    let guard = crate::package_fs::gate().write().await;
    let mut install = Box::pin(install_plugin_revision(
        &db,
        &root,
        &manifest,
        raw,
        b"// fixture",
        None,
        &[],
    ));
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(1), &mut install)
            .await
            .is_err(),
        "install published while the lifecycle guard was held"
    );
    drop(guard);
    install.await.unwrap();
    let installed = crate::storage::package_installations::find(&db, "plugin", "locked-plugin")
        .await
        .unwrap()
        .unwrap();
    let slug = installed.folder_slug.unwrap();
    assert!(root.join(&slug).is_dir());
    sqlx::query("UPDATE plugins SET enabled=0 WHERE id='locked-plugin'")
        .execute(&db)
        .await
        .unwrap();
    let cas: i64 = sqlx::query_scalar("SELECT cas_version FROM plugins WHERE id='locked-plugin'")
        .fetch_one(&db)
        .await
        .unwrap();
    let guard = crate::package_fs::gate().write().await;
    let mut uninstall = Box::pin(uninstall_plugin_with_files(
        &db,
        &root,
        &root,
        "locked-plugin",
        cas,
        true,
    ));
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(1), &mut uninstall)
            .await
            .is_err(),
        "uninstall cleaned files while lifecycle guard was held"
    );
    drop(guard);
    uninstall.await.unwrap();
    assert!(!root.join(&slug).exists());
    let _ = std::fs::remove_dir_all(root);
}
