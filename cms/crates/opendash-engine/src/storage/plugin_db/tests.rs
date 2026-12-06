use serde_json::json;

use super::sql_guard::DbSqlAccess;
use super::{
    DbBatchStatement, PluginDbManager, vacuum_into_plugin_db_snapshot, validate_plugin_sql,
    verify_restored_plugin_db,
};

#[test]
fn sql_guard_blocks_dangerous_statements_and_allows_safe_queries() {
    assert!(
        validate_plugin_sql("ATTACH DATABASE '/tmp/x.db' AS x", DbSqlAccess::MigrateDdl).is_err()
    );
    assert!(validate_plugin_sql("PRAGMA trusted_schema = ON", DbSqlAccess::MigrateDdl).is_err());
    assert!(validate_plugin_sql("VACUUM", DbSqlAccess::MigrateDdl).is_err());
    assert!(
        validate_plugin_sql(
            "SELECT load_extension('/tmp/evil.so')",
            DbSqlAccess::MigrateDdl
        )
        .is_err()
    );
    assert!(
        validate_plugin_sql(
            "CREATE VIRTUAL TABLE x USING fts5(a)",
            DbSqlAccess::MigrateDdl
        )
        .is_err()
    );
    assert!(
        validate_plugin_sql(
            "SELECT * FROM items; DROP TABLE items;",
            DbSqlAccess::MigrateDdl
        )
        .is_err()
    );
    assert!(
        validate_plugin_sql(
            "WITH d AS (DELETE FROM items RETURNING *) SELECT * FROM d",
            DbSqlAccess::QueryOnly
        )
        .is_err()
    );
    assert!(validate_plugin_sql("CREATE TABLE t (id INTEGER)", DbSqlAccess::ExecDml).is_err());
    assert!(validate_plugin_sql("SELECT randomblob(2000000)", DbSqlAccess::QueryOnly).is_err());
    assert!(validate_plugin_sql("SELECT randomblob(64)", DbSqlAccess::QueryOnly).is_ok());
    assert!(
        validate_plugin_sql(
            "WITH cte AS (SELECT id FROM orders WHERE status = 'delete') SELECT * FROM cte",
            DbSqlAccess::QueryOnly
        )
        .is_ok()
    );
    assert!(
        validate_plugin_sql(
            "CREATE TABLE IF NOT EXISTS orders (id INTEGER PRIMARY KEY, total INTEGER NOT NULL)",
            DbSqlAccess::MigrateDdl
        )
        .is_ok()
    );
}

#[tokio::test]
async fn plugin_db_batch_rollback_snapshot_and_purge() {
    struct TempDir(std::path::PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir_path = std::env::temp_dir().join(format!(
        "opendash-plugin-db-unit-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir_path).unwrap();
    let _dir = TempDir(dir_path.clone());
    let mgr = PluginDbManager::new(dir_path.clone());

    // RO query when DB doesn't exist should NOT create file on disk
    let empty_res = mgr
        .query_ro("mini-shop", "SELECT 1 AS ok", &[])
        .await
        .unwrap();
    assert_eq!(empty_res.rows[0]["ok"], json!(1));
    assert!(!mgr.db_file_path("mini-shop").unwrap().exists());

    // Create table + insert atomically
    mgr.exec_batch(
        "mini-shop",
        &[
            DbBatchStatement {
                sql: "CREATE TABLE orders (id INTEGER PRIMARY KEY, sku TEXT NOT NULL, qty INTEGER NOT NULL CHECK (qty > 0))".into(),
                params: vec![],
            },
            DbBatchStatement {
                sql: "INSERT INTO orders (sku, qty) VALUES (?, ?)".into(),
                params: vec![json!("tee-1"), json!(2)],
            },
        ],
        true,
    )
    .await
    .unwrap();

    // Failing statement in batch rolls back earlier inserts
    let err = mgr
        .exec_batch(
            "mini-shop",
            &[
                DbBatchStatement {
                    sql: "INSERT INTO orders (sku, qty) VALUES (?, ?)".into(),
                    params: vec![json!("bad-2"), json!(5)],
                },
                DbBatchStatement {
                    sql: "INSERT INTO orders (sku, qty) VALUES (?, ?)".into(),
                    params: vec![json!("bad-3"), json!(0)],
                },
            ],
            false,
        )
        .await;
    assert!(err.is_err());

    let listed = mgr
        .query_ro("mini-shop", "SELECT sku, qty FROM orders ORDER BY id", &[])
        .await
        .unwrap();
    assert_eq!(listed.rows.len(), 1);
    assert_eq!(listed.rows[0]["sku"], json!("tee-1"));

    // Snapshot & integrity verify
    let snap = dir_path.join("snapshot.db");
    vacuum_into_plugin_db_snapshot(&mgr.db_file_path("mini-shop").unwrap(), &snap)
        .await
        .unwrap();
    verify_restored_plugin_db(&snap).await.unwrap();

    assert!(mgr.purge_plugin_db("mini-shop").await.unwrap());
    assert!(!mgr.db_file_path("mini-shop").unwrap().exists());
}
