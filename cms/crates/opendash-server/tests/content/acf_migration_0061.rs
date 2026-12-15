#[path = "acf_test_helpers.rs"]
mod helpers;

use helpers::TempDirGuard;
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};

#[tokio::test]
async fn cuj2_0061_migration_preserves_legacy_cpt_term_extensions_and_zero_delta() {
    let dir = TempDirGuard::new("cuj2");
    let db_path = dir.0.join("v1_acf.sqlite");
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(true),
    )
    .await
    .unwrap();
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();

    let post_objects: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_schema WHERE name != '_sqlx_migrations' AND name != 'sqlite_sequence' AND name NOT LIKE 'sqlite_stat%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(post_objects <= opendash_core::backup::MAX_SCHEMA_OBJECTS);

    sqlx::query(
        r#"INSERT INTO content_types(key, definition_json, owner_kind, version)
           VALUES('project', '{"key":"project","label":"Projects","settings":{"public":true,"has_archive":true,"publication":"draft_publish","supports":["editor"]}}', 'user', 1)"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO content_field_groups(group_id, owner_kind, local_key, title, domain, fields_json, location_rules_json)
           VALUES('user:project_fields', 'user', 'project_fields', 'Project Fields', 'content', '[{"key":"excerpt_legacy","label":"Secret Excerpt","type":"text"},{"key":"client","label":"Client","type":"text"}]', '[[{"kind":"post_type","value":"project"}]]')"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO content_entries(content_type_key, slug, title, values_json, publication_status, locale, translation_group_id)
           VALUES('project', 'proj-1', 'Project One', '{"body":"<p>Ok</p>","excerpt_legacy":"Confidential","client":"Acme"}', 'published', 'vi', 'eg-cuj2')"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let term_id: i64 = sqlx::query_scalar(
        "INSERT INTO taxonomy_terms(kind,slug,name,locale,translation_group_id,values_json) VALUES('category','cuj2-cat','CUJ2 Cat','vi','tg-cuj2','{\"badge\":true,\"count\":7}') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk: Vec<(i64, String, i64, i64)> = sqlx::query_as("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(fk.is_empty());

    let proj_def: String =
        sqlx::query_scalar("SELECT definition_json FROM content_types WHERE key='project'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let proj_val: Value = serde_json::from_str(&proj_def).unwrap();
    assert!(proj_val.get("fields").is_none());
    assert!(
        proj_val["settings"]["supports"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "editor")
    );
    let fg_fields_raw: String = sqlx::query_scalar(
        "SELECT fields_json FROM content_field_groups WHERE group_id='user:project_fields'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let fg_fields: Value = serde_json::from_str(&fg_fields_raw).unwrap();
    assert_eq!(fg_fields[0]["key"], "excerpt_legacy");
    assert_eq!(fg_fields[1]["key"], "client");
    let entry_vals_raw: String =
        sqlx::query_scalar("SELECT values_json FROM content_entries WHERE slug='proj-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let entry_vals: Value = serde_json::from_str(&entry_vals_raw).unwrap();
    assert_eq!(entry_vals["excerpt_legacy"], "Confidential");
    assert_eq!(entry_vals["client"], "Acme");

    let term_vals_raw: String =
        sqlx::query_scalar("SELECT values_json FROM taxonomy_terms WHERE id=?")
            .bind(term_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let term_vals: Value = serde_json::from_str(&term_vals_raw).unwrap();
    assert_eq!(term_vals["badge"], json!(true));
    assert_eq!(term_vals["count"], json!(7));
}
