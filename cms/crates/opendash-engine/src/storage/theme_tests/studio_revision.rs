use super::*;
use crate::storage::theme::delete_theme_revision;

#[tokio::test]
async fn studio_revision_delete_checks_ownership_cas_active_and_preserves_site_options() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let temp = TempDirGuard::new("studio-revision-delete");
    sqlx::query(
        "INSERT INTO theme_packages(theme_id,display_name) VALUES ('studio-test','Studio Test')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO theme_revisions(revision_id,theme_id,version,revision_digest,manifest_json,provenance_json) VALUES ('studio-r1','studio-test','1.0.0',?, '{}','{}')").bind("a".repeat(64)).execute(&db).await.unwrap();
    let version: i64 = sqlx::query_scalar("SELECT version FROM theme_active_selection WHERE id=1")
        .fetch_one(&db)
        .await
        .unwrap();
    let result = delete_theme_revision(
        &db,
        temp.path(),
        temp.path(),
        Some("wrong-owner"),
        "studio-r1",
        version,
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(result.0.as_u16(), 404);
    let result = delete_theme_revision(
        &db,
        temp.path(),
        temp.path(),
        Some("studio-test"),
        "studio-r1",
        version + 1,
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(result.0.as_u16(), 412);
    sqlx::query("UPDATE theme_active_selection SET revision_id='studio-r1' WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    let result = delete_theme_revision(
        &db,
        temp.path(),
        temp.path(),
        Some("studio-test"),
        "studio-r1",
        version,
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(result.0.as_u16(), 409);
    sqlx::query("UPDATE theme_active_selection SET revision_id=NULL WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO theme_option_values(theme_id,owner_kind,owner_id,option_key,value_json) VALUES ('studio-test','theme','studio-test','brand','\"saved\"')").execute(&db).await.unwrap();
    let secrets = temp.path().join("themes/studio-test");
    fs::create_dir_all(&secrets).unwrap();
    fs::write(secrets.join("preserved"), b"site-owned").unwrap();
    let result = delete_theme_revision(
        &db,
        temp.path(),
        temp.path(),
        Some("studio-test"),
        "studio-r1",
        version,
        true,
    )
    .await
    .unwrap();
    assert!(result.deleted);
    let saved:String = sqlx::query_scalar("SELECT value_json FROM theme_option_values WHERE owner_id='studio-test' AND option_key='brand'").fetch_one(&db).await.unwrap();
    assert_eq!(saved, "\"saved\"");
    assert!(secrets.join("preserved").exists());
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM theme_packages WHERE theme_id='studio-test'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(count, 0);
}
