//! Packing boundaries use real stored fragments and atomic contribution updates.
use super::{
    sitemap_index::*, sitemap_index_candidates::PreparedIndexRow, sitemap_index_publish::*,
};
use sqlx::{Connection, SqliteConnection};
fn row(id: i64, bytes: usize) -> PreparedIndexRow {
    let mut fragment = format!("<url><loc>https://capacity.example/{id}</loc>");
    fragment.push_str(&" ".repeat(bytes - fragment.len() - 6));
    fragment.push_str("</url>");
    PreparedIndexRow {
        key: IndexRouteKey {
            kind: 2,
            entity_key: id.to_string(),
            locale: "en".into(),
            numeric_id: id,
        },
        fragment: Some(fragment),
        error: None,
        path: Some(format!("/{id}")),
        label: Some(id.to_string()),
        group: Some("post".into()),
        dependencies: vec![],
    }
}
async fn database() -> SqliteConnection {
    let mut c = SqliteConnection::connect("sqlite::memory:").await.unwrap();
    crate::storage::migrator().run(&mut c).await.unwrap();
    c
}
#[tokio::test]
async fn byte_limit_counts_envelope_and_moves_an_existing_row_atomically() {
    let mut c = database().await;
    let mut tx = c.begin().await.unwrap();
    for id in 1..=96 {
        publish_sitemap_row(&mut tx, 1, &row(id, FRAGMENT_LIMIT))
            .await
            .unwrap();
    }
    let parts: Vec<(i64, i64, i64)> =
        sqlx::query_as("SELECT id,stored_count,stored_bytes FROM sitemap_index_parts ORDER BY id")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].1, 95);
    assert_eq!(parts[1].1, 1);
    assert!(parts.iter().all(|p| p.2 <= XML_LIMIT as i64));
    assert_eq!(parts[0].2, 95 * FRAGMENT_LIMIT as i64 + envelope_bytes());
    // Shrinking releases exactly the previous contribution, then deletion
    // releases the replacement without leaving duplicate route identity.
    publish_sitemap_row(&mut tx, 1, &row(1, 128)).await.unwrap();
    let bytes: i64 = sqlx::query_scalar("SELECT stored_bytes FROM sitemap_index_parts WHERE id=1")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(bytes, 94 * FRAGMENT_LIMIT as i64 + 128 + envelope_bytes());
    remove_sitemap_row(&mut tx, &row(1, 128).key).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT SUM(stored_count) FROM sitemap_index_parts")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(count, 95);
    tx.commit().await.unwrap();
}
#[tokio::test]
async fn part_count_and_total_capacity_are_terminal_without_evicting_healthy_rows() {
    let mut c = database().await;
    // Reserved counters exercise the 1M admission boundary without constructing
    // a million fixture bodies; scale support is separately qualified at 100k.
    sqlx::query("WITH RECURSIVE n(x) AS(SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<200) INSERT INTO sitemap_index_parts(id,stored_count,stored_bytes) SELECT x,5000,? FROM n").bind(envelope_bytes()+5000*128).execute(&mut c).await.unwrap();
    let mut tx = c.begin().await.unwrap();
    publish_sitemap_row(&mut tx, 1, &row(1, 128)).await.unwrap();
    let blocked: (String, Option<String>, Option<i64>) = sqlx::query_as(
        "SELECT row_state,error_code,part_id FROM sitemap_index_rows WHERE entity_key='1'",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        blocked,
        (
            "blocked".into(),
            Some("sitemap_capacity_exceeded".into()),
            None
        )
    );
    sqlx::query("UPDATE sitemap_index_parts SET stored_count=4999,stored_bytes=stored_bytes-128 WHERE id=200").execute(&mut *tx).await.unwrap();
    publish_sitemap_row(&mut tx, 1, &row(1, 128)).await.unwrap();
    let ready: (String, i64) =
        sqlx::query_as("SELECT row_state,part_id FROM sitemap_index_rows WHERE entity_key='1'")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(ready, ("ready".into(), 200));
    tx.commit().await.unwrap();
}
