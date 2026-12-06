use super::*;

#[tokio::test]
async fn descriptor_generations_survive_delete_and_reinstall() {
    let root = std::env::temp_dir().join(format!(
        "od-descriptor-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let db = crate::storage::init_db(&root.join("site.sqlite"))
        .await
        .unwrap();
    let draft = PackageDraft {
        kind: "plugin".into(),
        package_id: "test-plugin".into(),
        folder_slug: "test-plugin".into(),
        display_version: "1.0.0".into(),
        source_origin: "folder".into(),
        manifest_json: "{}".into(),
        file_digests_json: "{}".into(),
        content_digest: "a".repeat(64),
        blocks_json: "{}".into(),
    };
    let mut tx = db.begin().await.unwrap();
    let first = save_in_tx(&mut tx, &draft, None, "install").await.unwrap();
    tx.commit().await.unwrap();
    let mut tx = db.begin().await.unwrap();
    let deleted = remove_in_tx(
        &mut tx,
        "plugin",
        "test-plugin",
        first.install_generation,
        "delete",
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(deleted.availability, "removed");
    assert_eq!(deleted.last_transaction_id, "delete");
    let mut tx = db.begin().await.unwrap();
    assert!(
        save_in_tx(&mut tx, &draft, Some(first.install_generation), "stale")
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let mut tx = db.begin().await.unwrap();
    let next = save_in_tx(
        &mut tx,
        &draft,
        Some(deleted.install_generation),
        "reinstall",
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(next.install_generation > deleted.install_generation);
    assert_eq!(next.availability, "ready");
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn verify_current_files_enforces_plugin_sha256_while_allowing_live_theme_folder() {
    let root = std::env::temp_dir().join(format!(
        "od-pkg-integrity-{}",
        crate::auth::generate_random_token()
    ));
    let plugins_dir = root.join("plugins");
    let themes_dir = root.join("themes");
    std::fs::create_dir_all(plugins_dir.join("my-plugin")).unwrap();
    std::fs::create_dir_all(themes_dir.join("my-theme")).unwrap();

    let plugin_js = b"export default function() {}";
    std::fs::write(plugins_dir.join("my-plugin/plugin.js"), plugin_js).unwrap();
    std::fs::write(plugins_dir.join("my-plugin/manifest.json"), b"{}").unwrap();
    let plugin_hashes = serde_json::json!({
        "plugin.js": crate::package_fs::sha256_hex(plugin_js),
        "manifest.json": crate::package_fs::sha256_hex(b"{}"),
    });
    let plugin_pkg = InstalledPackage {
        kind: "plugin".into(),
        package_id: "my-plugin".into(),
        folder_slug: Some("my-plugin".into()),
        display_version: "1.0.0".into(),
        source_origin: "folder".into(),
        manifest_json: "{}".into(),
        file_digests_json: plugin_hashes.to_string(),
        blocks_json: "{}".into(),
        content_digest: Some("a".repeat(64)),
        install_generation: 1,
        availability: "ready".into(),
        last_transaction_id: "install".into(),
        error_code: None,
        created_at: String::new(),
        updated_at: String::new(),
    };
    assert!(verify_current_files(&plugin_pkg, &plugins_dir).is_ok());

    // Tamper plugin file on disk -> MUST still fail closed via SHA-256 check!
    std::fs::write(plugins_dir.join("my-plugin/plugin.js"), b"tampered()").unwrap();
    let err = verify_current_files(&plugin_pkg, &plugins_dir).unwrap_err();
    assert!(err.1.contains("Package integrity changed"), "{}", err.1);

    // Theme folder edited live on disk (even with stale file_digests_json) -> allowed!
    std::fs::write(themes_dir.join("my-theme/theme.json"), b"{}").unwrap();
    std::fs::write(
        themes_dir.join("my-theme/index.html"),
        b"<main>edited</main>",
    )
    .unwrap();
    let theme_pkg = InstalledPackage {
        kind: "theme".into(),
        package_id: "my-theme".into(),
        folder_slug: Some("my-theme".into()),
        display_version: "1.0.0".into(),
        source_origin: "folder".into(),
        manifest_json: "{}".into(),
        file_digests_json:
            r#"{"index.html":"0000000000000000000000000000000000000000000000000000000000000000"}"#
                .into(),
        blocks_json: "{}".into(),
        content_digest: Some("b".repeat(64)),
        install_generation: 1,
        availability: "ready".into(),
        last_transaction_id: "install".into(),
        error_code: None,
        created_at: String::new(),
        updated_at: String::new(),
    };
    assert!(verify_current_files(&theme_pkg, &themes_dir).is_ok());

    std::fs::remove_dir_all(root).unwrap();
}
