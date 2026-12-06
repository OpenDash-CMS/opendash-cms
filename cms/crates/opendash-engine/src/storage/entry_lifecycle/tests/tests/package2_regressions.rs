use super::*;
#[tokio::test]
async fn bulk_purge_retains_reading_references_and_pending_confirmation_targets() {
    let pool = setup_db().await;
    let id = seed_entry(&pool, "page", "vi", "assigned-page", "published", "{}").await;
    sqlx::query("UPDATE site_reading_settings SET homepage_page_id = ? WHERE locale = 'vi'")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    assert!(
        crate::storage::entry_lifecycle::bulk_purge_is_protected(&mut conn, id, false)
            .await
            .unwrap()
    );
    assert!(
        crate::storage::entry_lifecycle::bulk_purge_is_protected(&mut conn, id + 1, true)
            .await
            .unwrap()
    );
    assert!(
        !crate::storage::entry_lifecycle::bulk_purge_is_protected(&mut conn, id + 1, false)
            .await
            .unwrap()
    );
}
