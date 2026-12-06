use super::*;
#[tokio::test]
async fn export_is_snapshot_consistent_capped_and_disconnect_releases_reader() {
    let root = std::env::temp_dir().join(format!(
        "od-contact-export-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(root.join("test.sqlite"))
                .create_if_missing(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal),
        )
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    sqlx::query("INSERT INTO contact_forms(id,slug,title,status,schema_json,version) VALUES (1,'export','=SUM(1,2)','active','{}',1)").execute(&db).await.unwrap();
    sqlx::query("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<10005) INSERT INTO contact_submissions(form_id,form_version,schema_snapshot_json,values_json) SELECT 1,1,'{}',json_object('message','Row '||i) FROM n").execute(&db).await.unwrap();
    let mut stream = export_csv(&db, None, None, None).await.unwrap();
    sqlx::query("INSERT INTO contact_submissions(form_id,form_version,schema_snapshot_json,values_json) VALUES (1,1,'{}','{\"message\":\"later\"}')").execute(&db).await.unwrap();
    let mut csv = String::new();
    while let Some(chunk) = stream.recv().await {
        csv.push_str(&chunk.unwrap());
    }
    assert_eq!(csv.lines().count(), 10001);
    assert!(csv.lines().nth(1).unwrap().starts_with("10005,"));
    assert!(csv.lines().last().unwrap().starts_with("6,"));
    assert!(!csv.lines().any(|line| line.starts_with("10006,")));
    assert!(csv.contains("\"'=SUM(1,2)\""));
    let mut stream = export_csv(&db, None, None, None).await.unwrap();
    stream.recv().await.unwrap().unwrap();
    drop(stream);
    let a = db.acquire().await.unwrap();
    let b = tokio::time::timeout(std::time::Duration::from_secs(1), db.acquire())
        .await
        .expect("disconnected export retained a database reader")
        .unwrap();
    drop(a);
    drop(b);
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}
