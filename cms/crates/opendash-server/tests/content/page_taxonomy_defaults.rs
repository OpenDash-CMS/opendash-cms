//! M7-S16-T03 forward taxonomy eligibility: preserve old Page links and
//! non-Core declarations without modifying private/owner databases.
use sqlx::sqlite::SqlitePoolOptions;

#[tokio::test]
async fn core_post_defaults_and_page_absent_on_clean_install() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("../../migrations").run(&db).await.unwrap();
    let eligible: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT content_type_key,taxonomy_kind,owner_kind
         FROM content_type_taxonomy_eligibility
         WHERE declaration_state='declared' AND provider_status='active'
         ORDER BY content_type_key,taxonomy_kind",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        eligible,
        vec![
            ("post".into(), "category".into(), "core".into()),
            ("post".into(), "tag".into(), "core".into()),
        ]
    );
}

#[tokio::test]
async fn upgrade_withdraws_only_core_page_default_and_preserves_legacy_links() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("../../migrations").run(&db).await.unwrap();
    sqlx::raw_sql(
        r#"
        INSERT INTO taxonomy_terms(id,kind,name,slug,locale,translation_group_id)
        VALUES (11,'category','Cat11','cat11','vi','tg-11'),(12,'tag','Tag12','tag12','vi','tg-12');
        INSERT INTO content_entries(id,content_type_key,slug,title,values_json,publication_status,locale,translation_group_id)
        VALUES (47,'page','page-47','Page 47','{}','draft','vi','eg-47');
        INSERT INTO content_type_taxonomy_eligibility
            (content_type_key,taxonomy_kind,owner_kind,declaration_state,provider_status)
        VALUES ('page','category','core','withdrawn','active'),
               ('page','tag','user','declared','active');
        INSERT INTO entry_terms(entry_id,term_id) VALUES (47,11),(47,12);
    "#,
    )
    .execute(&db)
    .await
    .unwrap();
    let entries: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT content_type_key,taxonomy_kind,owner_kind,declaration_state
         FROM content_type_taxonomy_eligibility ORDER BY content_type_key,taxonomy_kind",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        entries,
        vec![
            (
                "page".into(),
                "category".into(),
                "core".into(),
                "withdrawn".into()
            ),
            (
                "page".into(),
                "tag".into(),
                "user".into(),
                "declared".into()
            ),
            (
                "post".into(),
                "category".into(),
                "core".into(),
                "declared".into()
            ),
            (
                "post".into(),
                "tag".into(),
                "core".into(),
                "declared".into()
            ),
        ]
    );
    let old_links: Vec<i64> =
        sqlx::query_scalar("SELECT term_id FROM entry_terms WHERE entry_id = 47 ORDER BY term_id")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(old_links, vec![11, 12]);
}
