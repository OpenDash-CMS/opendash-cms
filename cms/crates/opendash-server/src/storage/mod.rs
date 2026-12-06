pub mod activity_logs;
pub mod admin_extensions;
pub mod api_tokens;
pub mod auth;
pub mod auth_bootstrap;
pub mod auth_security;
pub mod backup;
pub mod blueprint;
pub mod builder;
pub mod cloud_library;
pub mod content;
pub mod customers;
pub mod dashboard;
pub mod entries;
pub mod entry_lifecycle;
pub mod entry_table;
pub mod fields;
pub mod import;
pub mod l10n_compile_sync;
pub mod media;
pub mod media_lifecycle;
pub mod media_refs;
pub mod menu;
pub mod oauth;
pub(crate) mod oauth_clients;
pub mod operations;
pub mod options_pages;
pub mod overrides;
pub mod package_installations;
pub mod page;
pub mod patterns;
pub mod permalinks;
pub mod plugin;
pub mod plugin_db;
pub mod plugin_kv;
pub mod plugin_projections;
pub mod plugin_templates;
pub mod public_content;
pub mod redirects;
pub mod restore;
pub mod restore_auth;
pub mod revisions;
pub mod search;
pub mod seo;
pub mod settings;
pub mod sitemap;
pub mod smtp;
pub mod storage_layout;
pub mod storage_layout_migration;
pub mod taxonomy;
pub mod theme;
pub mod upgrade_checks;

use std::{path::Path, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn init_db(db_path: &Path) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    let db_path = crate::paths::sqlite_open_path(db_path);
    if let Some(parent) = db_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }

    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(5));

    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    // Must run before SQLx migration 0008: never overwrite an existing
    // user/theme/plugin post/page descriptor during bootstrap.
    content::preflight_builtin_key_collisions(&db).await?;
    MIGRATOR.run(&db).await?;
    page::ensure_embedded_core_blocks(&db)
        .await
        .map_err(|e| format!("{}: {}", e.0, e.1))?;
    Ok(db)
}

pub async fn check_db_ready(db: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(db)
        .await?;
    Ok(())
}
pub mod contact;
pub mod contact_sheets;

pub mod media_pin_views;

pub mod auth_users_query;
pub mod contact_triage;

pub mod contact_export;
pub mod secret_refs;
pub mod template_queries;

#[cfg(test)]
pub mod storage_layout_test_support;

pub mod storage_layout_audit;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::SitePaths;
    use sqlx::Connection;

    #[tokio::test]
    async fn concurrent_wal_queries_and_close_on_drop_avoid_locking_protocol() {
        let root = std::env::temp_dir().join(format!(
            "od-wal-conc-{}-{}",
            std::process::id(),
            crate::auth::generate_random_token()
        ));
        let raw_db = root.join("database").join("opendash.sqlite");
        let canon = SitePaths::from_parts(root.clone(), raw_db)
            .canonicalize_for_runtime()
            .expect("canonicalize site paths");
        let pool = init_db(canon.db_path()).await.expect("init_db");

        let mut handles = Vec::with_capacity(6);
        for task_idx in 0..6 {
            let db = pool.clone();
            handles.push(tokio::spawn(async move {
                for iter in 0..25 {
                    let mut conn = db.acquire().await?;
                    if (task_idx + iter) % 2 == 0 {
                        conn.close_on_drop();
                    }
                    let one: i64 = sqlx::query_scalar("SELECT 1").fetch_one(&mut *conn).await?;
                    assert_eq!(one, 1);
                    let tables: i64 = sqlx::query_scalar("SELECT count(*) FROM sqlite_master")
                        .fetch_one(&mut *conn)
                        .await?;
                    assert!(tables > 0);
                    if iter % 5 == 0 {
                        let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
                        sqlx::query("CREATE TABLE IF NOT EXISTS _wal_probe (v INTEGER)")
                            .execute(&mut *tx)
                            .await?;
                        sqlx::query("INSERT INTO _wal_probe(v) VALUES (?)")
                            .bind(iter as i64)
                            .execute(&mut *tx)
                            .await?;
                        tx.commit().await?;
                    }
                }
                Ok::<(), sqlx::Error>(())
            }));
        }
        for handle in handles {
            handle
                .await
                .expect("task join")
                .expect("zero SQLite errors");
        }
        pool.close().await;
        let _ = std::fs::remove_dir_all(&root);
    }
}
