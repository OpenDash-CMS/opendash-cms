use super::*;
#[tokio::test]
async fn uninstall_keeps_entered_options_and_entries_and_enforces_cas() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::MIGRATOR.run(&db).await.unwrap();
    sqlx::query("INSERT INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES ('preserve-plugin','1.0.0','Preserve','{}',X'00',0)").execute(&db).await.unwrap();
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
