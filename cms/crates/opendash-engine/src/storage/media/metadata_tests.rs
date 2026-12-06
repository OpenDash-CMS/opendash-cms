use super::*;
use sqlx::sqlite::SqlitePoolOptions;

#[tokio::test]
async fn metadata_cas_preserves_media_version_and_search_counts_whole_library() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let id = "a".repeat(64);
    for (id, filename, size) in [
        (id.clone(), "zebra.png", 123),
        ("b".repeat(64), "apple.png", 456),
    ] {
        sqlx::query("INSERT INTO media_assets (id, kind, filename, mime_type, extension, byte_size, width, height, thumb_width, thumb_height) VALUES (?, 'image', ?, 'image/png', 'png', ?, 10, 10, 10, 10)").bind(id).bind(filename).bind(size).execute(&db).await.unwrap();
    }
    let before = find(&db, &id).await.unwrap().unwrap();
    let updated = update_metadata(&db, &id, 1, Some("Sunset"), Some("Orange sky"))
        .await
        .unwrap();
    assert_eq!(updated.metadata_version, 2);
    assert_eq!(updated.version, before.version);
    assert_eq!(updated.generation, before.generation);
    assert_eq!(
        updated.variants_ready_version,
        before.variants_ready_version
    );
    let stale = update_metadata(&db, &id, 1, Some("Overwrite"), None)
        .await
        .unwrap_err();
    assert_eq!(stale.0.as_u16(), 412);
    assert_eq!(find(&db, &id).await.unwrap().unwrap().title, "Sunset");
    let (items, total) = search(&db, None, "", "name", 1, 0).await.unwrap();
    assert_eq!(total, 2);
    assert_eq!(items[0].filename, "apple.png");
    let (items, total) = search(&db, None, "orange", "newest", 1, 0).await.unwrap();
    assert_eq!(total, 1);
    assert_eq!(items[0].id, id);
    let details = find_details(&db, &id, true).await.unwrap().unwrap();
    assert_eq!(details.asset.alt_text, "Orange sky");
    assert!(details.pins.is_empty());
}

#[tokio::test]
async fn editor_dashboard_omits_admin_operational_statistics() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let editor = crate::storage::dashboard::get_dashboard(&db, false)
        .await
        .unwrap();
    assert_eq!(editor.recent_contact_count, None);
    assert_eq!(editor.recent_404_count, None);
    let admin = crate::storage::dashboard::get_dashboard(&db, true)
        .await
        .unwrap();
    assert_eq!(admin.recent_contact_count, Some(0));
    assert_eq!(admin.recent_404_count, Some(0));
}
