//! Cache invalidation must recover without letting old serializers evict newer plans.
use super::*;

#[tokio::test]
async fn persisted_settings_changes_rebuild_without_an_epoch_bump() {
    let root = std::env::temp_dir().join(format!(
        "seo-cache-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let db = crate::storage::init_db(&root.join("site.sqlite"))
        .await
        .unwrap();
    sqlx::query("UPDATE site_public_settings SET public_origin='https://cache.example',indexing_enabled=1,version=version+1 WHERE id=1")
        .execute(&db).await.unwrap();
    let first = sitemap_plan(&db).await.unwrap();
    let hot = sitemap_plan(&db).await.unwrap();
    assert!(Arc::ptr_eq(&first, &hot));
    // Deliberately omit the process-local epoch bump: persisted versions must
    // independently invalidate a plan (including after another process writes).
    sqlx::query("UPDATE site_public_settings SET version=version+1 WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    let public_changed = sitemap_plan(&db).await.unwrap();
    assert!(!Arc::ptr_eq(&first, &public_changed));
    assert_eq!(public_changed.public_version, first.public_version + 1);
    sqlx::query("UPDATE seo_site_state SET version=version+1 WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    let seo_changed = sitemap_plan(&db).await.unwrap();
    assert!(!Arc::ptr_eq(&public_changed, &seo_changed));
    assert_eq!(seo_changed.settings_version, first.settings_version + 1);
    // Check origin independently of version, rather than relying on writers to
    // update both values in every historical database.
    sqlx::query("UPDATE site_public_settings SET public_origin='https://next.example' WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    let origin_changed = sitemap_plan(&db).await.unwrap();
    assert_eq!(origin_changed.origin, "https://next.example");
    let site = site_planner(&db);
    let _ = generation_changed(&site, &first, "test_old_serializer");
    assert!(Arc::ptr_eq(
        &site.cached.lock().unwrap().as_ref().unwrap(),
        &origin_changed
    ));
    let _ = generation_changed(&site, &origin_changed, "test_current_serializer");
    assert!(site.cached.lock().unwrap().is_none());
    let recovered = sitemap_plan(&db).await.unwrap();
    assert!(!Arc::ptr_eq(&origin_changed, &recovered));
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}
