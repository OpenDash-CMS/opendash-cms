use super::resolve_product_urls_in_conn;
use crate::storage::seo::{
    resolve_public_entry_path_in_tx, resolve_public_entry_paths_by_entry_ids_in_conn,
};
use sqlx::{Connection, SqliteConnection};

async fn fixture() -> SqliteConnection {
    let mut conn = SqliteConnection::connect("sqlite::memory:").await.unwrap();
    // Minimal schema deliberately permits corrupt definitions for the fallback test.
    sqlx::raw_sql(r#"
        CREATE TABLE content_types(key TEXT PRIMARY KEY, provider_status TEXT, definition_json TEXT);
        CREATE TABLE content_entries(id INTEGER PRIMARY KEY, content_type_key TEXT, locale TEXT, trashed_at INTEGER, publication_status TEXT);
        CREATE TABLE site_locales(code TEXT PRIMARY KEY, enabled INTEGER, deleted_at INTEGER, is_default INTEGER);
        CREATE TABLE site_locales_state(id INTEGER PRIMARY KEY, multilingual_enabled INTEGER);
        CREATE TABLE permalink_route_claims(target_kind TEXT, target_id TEXT, locale TEXT, path TEXT);
        INSERT INTO content_types VALUES
            ('product','active','{}'), ('hidden','active','{"settings":{"public":false}}'),
            ('off','inactive','{}'), ('broken','active','{');
        INSERT INTO site_locales VALUES ('vi',1,NULL,1),('en',1,NULL,0),('fr',0,NULL,0),('de',1,1,0);
        INSERT INTO site_locales_state VALUES (1,0);
        INSERT INTO content_entries VALUES
            (1,'product','vi',NULL,'published'), (2,'product','vi',NULL,'draft'),
            (3,'product','vi',1,'published'), (4,'product','hidden-locale',NULL,'published'),
            (5,'hidden','vi',NULL,'published'), (6,'off','vi',NULL,'published'),
            (7,'product','vi',NULL,'published'), (8,'product','vi',NULL,'published'),
            (9,'product','en',NULL,'published'), (10,'product','fr',NULL,'published'),
            (11,'product','de',NULL,'published'), (12,'product','vi',NULL,'published'),
            (13,'broken','vi',NULL,'published');
        INSERT INTO permalink_route_claims
            SELECT 'entry', CAST(id AS TEXT), CASE WHEN id=8 THEN 'en' ELSE locale END,
                   '/' || locale || '/item-' || id FROM content_entries WHERE id<>7;
    "#).execute(&mut conn).await.unwrap();
    conn
}

#[tokio::test]
async fn public_links_match_single_resolution_across_locales() {
    let mut conn = fixture().await;
    assert!(
        resolve_product_urls_in_conn(&mut conn, &[])
            .await
            .is_empty()
    );
    let ids = [12, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 1, 999];
    for multilingual in [false, true] {
        sqlx::query("UPDATE site_locales_state SET multilingual_enabled=?")
            .bind(multilingual)
            .execute(&mut conn)
            .await
            .unwrap();
        let batch = resolve_public_entry_paths_by_entry_ids_in_conn(&mut conn, &ids)
            .await
            .unwrap();
        let links = resolve_product_urls_in_conn(&mut conn, &ids).await;
        assert_eq!(links.len(), if multilingual { 3 } else { 2 });
        assert_eq!(links[&1], "/vi/item-1");
        assert_eq!(links.contains_key(&9), multilingual);
        for id in ids {
            let single = resolve_public_entry_path_in_tx(&mut conn, id)
                .await
                .unwrap();
            assert_eq!(batch.get(&id), single.as_ref());
            assert_eq!(links.get(&id), single.as_ref());
        }
    }
}

#[tokio::test]
async fn second_chunk_error_keeps_valid_links_from_both_chunks() {
    let mut conn = fixture().await;
    let mut ids = vec![1; 500];
    ids.push(12);
    assert_eq!(resolve_product_urls_in_conn(&mut conn, &ids).await.len(), 2);
    ids.extend([13, 5]);
    assert!(
        resolve_public_entry_paths_by_entry_ids_in_conn(&mut conn, &ids)
            .await
            .is_err()
    );
    let links = resolve_product_urls_in_conn(&mut conn, &ids).await;
    assert_eq!(links.len(), 2);
    assert_eq!(links[&1], "/vi/item-1");
    assert_eq!(links[&12], "/vi/item-12");
}

#[test]
fn summarize_variant_pricing_handles_unequal_equal_and_invalid_prices() {
    let unequal_single =
        super::summarize_variant_pricing([(200_000, Some(250_000)), (300_000, None)]);
    assert_eq!(unequal_single.price_min_minor, 200_000);
    assert_eq!(unequal_single.price_max_minor, 300_000);
    assert_eq!(unequal_single.compare_at_min_minor, None);
    assert_eq!(unequal_single.discount_percent, Some(20));

    let unequal_multi =
        super::summarize_variant_pricing([(180_000, Some(200_000)), (300_000, Some(500_000))]);
    assert_eq!(unequal_multi.price_min_minor, 180_000);
    assert_eq!(unequal_multi.price_max_minor, 300_000);
    assert_eq!(unequal_multi.compare_at_min_minor, None);
    assert_eq!(unequal_multi.discount_percent, Some(40));

    let equal =
        super::summarize_variant_pricing([(200_000, Some(250_000)), (200_000, Some(300_000))]);
    assert_eq!(equal.price_min_minor, 200_000);
    assert_eq!(equal.price_max_minor, 200_000);
    assert_eq!(equal.compare_at_min_minor, Some(250_000));
    assert_eq!(equal.discount_percent, Some(20));

    let invalid = super::summarize_variant_pricing([
        (200_000, Some(200_000)),
        (200_000, Some(150_000)),
        (0, Some(100_000)),
    ]);
    assert_eq!(invalid.compare_at_min_minor, None);
    assert_eq!(invalid.discount_percent, None);

    let empty = super::summarize_variant_pricing(std::iter::empty::<(i64, Option<i64>)>());
    assert_eq!(empty.price_min_minor, 0);
    assert_eq!(empty.price_max_minor, 0);
    assert_eq!(empty.compare_at_min_minor, None);
    assert_eq!(empty.discount_percent, None);
}
