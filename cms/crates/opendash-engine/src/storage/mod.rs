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
pub mod cloud_library_export;
pub mod commerce;
pub mod content;
pub mod customers;
pub mod dashboard;
pub mod data_import;
pub mod entries;
pub mod entry_lifecycle;
pub mod entry_table;
pub mod fields;
pub mod hub;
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
pub mod page_generation;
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
pub mod taxonomy;
pub mod theme;
pub mod updates;
pub mod upgrade_checks;

use std::{path::Path, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub mod fast_test_site_template;
#[cfg(debug_assertions)]
pub mod fast_test_template;

pub use fast_test_site_template::try_bootstrap_fresh_calendar_site;

pub fn migrator() -> &'static sqlx::migrate::Migrator {
    opendash_migrations::migrator()
}

async fn open_runtime_pool(db_path: &Path, fast: bool) -> Result<SqlitePool, sqlx::Error> {
    let sync_mode = if cfg!(debug_assertions) && fast {
        SqliteSynchronous::Off
    } else {
        SqliteSynchronous::Normal
    };
    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(sync_mode)
        .busy_timeout(Duration::from_secs(5));
    SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
}

pub async fn init_db(db_path: &Path) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    init_db_with_options(db_path, crate::config::debug_fast_test_mode(), true, None).await
}

pub async fn init_db_with_template_option(
    db_path: &Path,
    use_template: bool,
) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    init_db_with_options(
        db_path,
        crate::config::debug_fast_test_mode(),
        use_template,
        None,
    )
    .await
}

pub async fn init_preseeded_db(
    db_path: &Path,
    themes_root: &Path,
) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    let db_path_open = crate::paths::sqlite_open_path(db_path);
    let db = open_runtime_pool(&db_path_open, crate::config::debug_fast_test_mode()).await?;
    theme::live_cache::record_db_themes_root(Some(db_path), themes_root);
    Ok(db)
}

#[cfg(test)]
pub(crate) async fn init_db_with_fast_mode(
    db_path: &Path,
    fast: bool,
) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    init_db_with_options(db_path, fast, fast, None).await
}

pub(crate) async fn init_db_with_options(
    db_path: &Path,
    fast: bool,
    use_template: bool,
    _template_override: Option<&str>,
) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    let db_path = crate::paths::sqlite_open_path(db_path);
    let db_existed = db_path.exists();
    if let Some(parent) = db_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }

    let prepared_from_template = if cfg!(debug_assertions) && fast && use_template {
        #[cfg(debug_assertions)]
        {
            if _template_override.is_some() {
                fast_test_template::try_prepare_db_from_template_at(&db_path, _template_override)
                    .await?
            } else {
                fast_test_template::try_prepare_db_from_template(&db_path).await?
            }
        }
        #[cfg(not(debug_assertions))]
        {
            false
        }
    } else {
        false
    };

    let db = open_runtime_pool(&db_path, fast).await?;

    if !prepared_from_template {
        // Must run before SQLx migration 0001_v1_baseline: never overwrite an existing
        // user/theme/plugin post/page descriptor during bootstrap.
        content::preflight_builtin_key_collisions(&db).await?;
        migrator().run(&db).await?;
        page::ensure_embedded_core_blocks(&db)
            .await
            .map_err(|e| format!("{}: {}", e.0, e.1))?;
        if !db_existed {
            storage_layout::initialize_new_layout(&db)
                .await
                .map_err(|e| format!("{}: {}", e.0, e.1))?;
        }
    }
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

    #[tokio::test]
    async fn init_db_default_mode_preserves_normal_sync_and_migrations() {
        let root = std::env::temp_dir().join(format!(
            "od-init-default-{}-{}",
            std::process::id(),
            crate::auth::generate_random_token()
        ));
        let raw_db = root.join("database").join("opendash.sqlite");
        let canon = SitePaths::from_parts(root.clone(), raw_db)
            .canonicalize_for_runtime()
            .expect("canonicalize");
        let pool = init_db_with_fast_mode(canon.db_path(), false)
            .await
            .expect("default init_db");

        let sync_mode: i64 = sqlx::query_scalar("PRAGMA synchronous")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            sync_mode, 1,
            "default mode must keep SqliteSynchronous::Normal"
        );
        let block_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM builder_block_definitions WHERE owner_kind = 'core'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(block_count, page::embedded_core_block_defs().len() as i64);

        pool.close().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn fast_template_init_populates_fresh_db_without_overwriting_existing() {
        let root = std::env::temp_dir().join(format!(
            "od-init-tpl-{}-{}",
            std::process::id(),
            crate::auth::generate_random_token()
        ));
        let tpl_dir = root.join("tpl");
        let digest = fast_test_template::compute_template_schema_digest();
        let resolved_tpl = fast_test_template::resolve_versioned_template_path(
            &tpl_dir.to_string_lossy(),
            &digest,
        )
        .expect("resolve template path");
        let tpl_override = tpl_dir.to_string_lossy().into_owned();

        let site_a = root.join("site-a").join("database").join("opendash.sqlite");
        std::fs::create_dir_all(site_a.parent().unwrap()).unwrap();
        let site_a_canon = SitePaths::from_parts(root.join("site-a"), site_a)
            .canonicalize_for_runtime()
            .unwrap();
        let pool_a = init_db_with_options(site_a_canon.db_path(), true, true, Some(&tpl_override))
            .await
            .expect("fast template init");
        assert!(resolved_tpl.is_file());
        let sync_a: i64 = sqlx::query_scalar("PRAGMA synchronous")
            .fetch_one(&pool_a)
            .await
            .unwrap();
        assert_eq!(sync_a, 0, "debug fast mode uses SqliteSynchronous::Off");
        sqlx::query("CREATE TABLE _template_marker (k TEXT PRIMARY KEY)")
            .execute(&pool_a)
            .await
            .unwrap();
        pool_a.close().await;

        // Re-opening existing site_a must NOT overwrite its existing database.
        let pool_a2 = init_db_with_options(site_a_canon.db_path(), true, true, Some(&tpl_override))
            .await
            .expect("reopen existing db");
        let marker_exists: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='_template_marker'",
        )
        .fetch_one(&pool_a2)
        .await
        .unwrap();
        assert_eq!(marker_exists, 1);
        pool_a2.close().await;
        let _ = std::fs::remove_dir_all(&root);
    }
}
pub mod media_inventory;
pub(crate) mod v1_migration;
