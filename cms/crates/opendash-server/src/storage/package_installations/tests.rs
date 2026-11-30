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
