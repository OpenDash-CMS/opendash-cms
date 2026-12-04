pub mod activity_logs;
pub mod admin_extensions;
pub mod api_tokens;
pub mod auth;
pub mod auth_bootstrap;
pub mod backup;
pub mod blueprint;
pub mod builder;
pub mod content;
pub mod dashboard;
pub mod entries;
pub mod entry_lifecycle;
pub mod entry_table;
pub mod fields;
pub mod import;
pub mod media;
pub mod media_lifecycle;
pub mod media_refs;
pub mod menu;
pub mod oauth;
pub mod operations;
pub mod options_pages;
pub mod overrides;
pub mod package_installations;
pub mod page;
pub mod patterns;
pub mod permalinks;
pub mod plugin;
pub mod plugin_kv;
pub mod plugin_projections;
pub mod public_content;
pub mod redirects;
pub mod restore;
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

use std::{path::Path, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn init_db(db_path: &Path) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    if let Some(parent) = db_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }

    let options = SqliteConnectOptions::new()
        .filename(db_path)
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
