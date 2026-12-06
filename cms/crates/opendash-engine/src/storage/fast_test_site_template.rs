//! Debug/test-only pre-seeded calendar site + Starter theme + FTS5 cache.
//! Disabled and compiled to `Ok(false)` in `--release` builds.

#[cfg(debug_assertions)]
mod debug_impl {
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use sha2::{Digest, Sha256};
    use sqlx::SqlitePool;
    use sqlx::sqlite::{
        SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous,
    };
    use tokio::sync::Mutex;

    use super::super::fast_test_template::{
        append_os_suffix, create_new_private_file, is_not_found, resolve_template_cache_dir,
        temp_sibling_path,
    };
    use crate::paths::{SitePaths, reject_reparse_or_symlink_entry, sqlite_open_path};
    use crate::secrets::ensure_private_directory_tree;

    static SITE_TEMPLATE_INIT_MUTEX: Mutex<()> = Mutex::const_new(());
    static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn compute_site_template_digest() -> String {
        let mut hasher = Sha256::new();
        hasher
            .update(super::super::fast_test_template::compute_template_schema_digest().as_bytes());
        for (rel_path, bytes) in crate::builtin_themes::builtin_starter_theme_files() {
            hasher.update(rel_path.as_bytes());
            hasher.update(&(bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
        }
        let hex = format!("{:x}", hasher.finalize());
        hex[..16].to_owned()
    }

    struct SiteTemplatePaths {
        final_db: PathBuf,
        final_themes: PathBuf,
        lock_path: PathBuf,
        complete_marker: PathBuf,
    }

    fn resolve_site_template_paths(
        raw_tpl: &str,
        digest: &str,
    ) -> Result<SiteTemplatePaths, Box<dyn std::error::Error>> {
        let cache_dir = resolve_template_cache_dir(raw_tpl)?;
        let stem = format!("od-site-tpl-{digest}");
        let final_themes = cache_dir.join(format!("{stem}.themes"));
        Ok(SiteTemplatePaths {
            final_db: cache_dir.join(format!("{stem}.sqlite")),
            complete_marker: final_themes.join(".complete"),
            final_themes,
            lock_path: cache_dir.join(format!("{stem}.lock")),
        })
    }

    fn reject_reparse_or_symlink_tree(root: &Path) -> io::Result<()> {
        reject_reparse_or_symlink_entry(root)?;
        let meta = match fs::symlink_metadata(root) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        if !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected template directory",
            ));
        }
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            reject_reparse_or_symlink_entry(&path)?;
            if entry.file_type()?.is_dir() {
                reject_reparse_or_symlink_tree(&path)?;
            }
        }
        Ok(())
    }

    fn copy_tree_filtered(
        src_dir: &Path,
        dst_dir: &Path,
        skip_name: Option<&str>,
    ) -> io::Result<()> {
        fs::create_dir_all(dst_dir)?;
        for entry in fs::read_dir(src_dir)? {
            let entry = entry?;
            let name = entry.file_name();
            if skip_name.is_some_and(|skip| name.to_str() == Some(skip)) {
                continue;
            }
            let src_path = entry.path();
            reject_reparse_or_symlink_entry(&src_path)?;
            let dst_path = dst_dir.join(&name);
            let ftype = entry.file_type()?;
            if ftype.is_symlink() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("symlink not allowed: {}", src_path.display()),
                ));
            }
            if ftype.is_dir() {
                copy_tree_filtered(&src_path, &dst_path, None)?;
            } else if ftype.is_file() {
                let mut reader = File::open(&src_path)?;
                let mut writer = create_new_private_file(&dst_path)?;
                io::copy(&mut reader, &mut writer)?;
                writer.flush()?;
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("unsupported entry in template dir: {}", src_path.display()),
                ));
            }
        }
        Ok(())
    }

    async fn verify_site_template(tpl: &SiteTemplatePaths) -> bool {
        if !tpl.complete_marker.is_file()
            || !tpl.final_themes.is_dir()
            || is_not_found(&tpl.final_db).unwrap_or(true)
            || !is_not_found(&append_os_suffix(&tpl.final_db, "-wal")).unwrap_or(false)
            || !is_not_found(&append_os_suffix(&tpl.final_db, "-shm")).unwrap_or(false)
            || reject_reparse_or_symlink_entry(&tpl.final_db).is_err()
            || reject_reparse_or_symlink_tree(&tpl.final_themes).is_err()
        {
            return false;
        }
        let starter_dir = tpl
            .final_themes
            .join(crate::builtin_themes::STARTER_THEME_ID);
        if !starter_dir.join("theme.json").is_file() {
            return false;
        }
        let opts = SqliteConnectOptions::new()
            .filename(sqlite_open_path(&tpl.final_db))
            .create_if_missing(false)
            .read_only(true)
            .journal_mode(SqliteJournalMode::Delete)
            .busy_timeout(Duration::from_secs(5));
        let Ok(pool) = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
        else {
            return false;
        };
        let format_ok =
            sqlx::query_scalar::<_, i64>("SELECT format FROM site_storage_layout WHERE id = 1")
                .fetch_optional(&pool)
                .await
                .ok()
                .flatten()
                == Some(2);
        let pkg_ok = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM installed_packages WHERE kind = 'theme' AND package_id = ? AND availability = 'ready'",
        )
        .bind(crate::builtin_themes::STARTER_THEME_ID)
        .fetch_one(&pool)
        .await
        .ok()
            == Some(1);
        let active_ok = sqlx::query_scalar::<_, Option<String>>(
            "SELECT theme_id FROM theme_active_selection WHERE id = 1",
        )
        .fetch_optional(&pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .as_deref()
            == Some(crate::builtin_themes::STARTER_THEME_ID);
        pool.close().await;
        format_ok && pkg_ok && active_ok
    }

    async fn build_site_template_contents(
        pool: &SqlitePool,
        themes_root: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        crate::storage::content::preflight_builtin_key_collisions(pool).await?;
        crate::storage::migrator().run(pool).await?;
        crate::storage::page::ensure_embedded_core_blocks(pool)
            .await
            .map_err(|e| io::Error::other(format!("{}: {}", e.0, e.1)))?;
        crate::storage::storage_layout::initialize_new_layout(pool)
            .await
            .map_err(|e| io::Error::other(e.1.to_string()))?;
        crate::storage::theme::ensure_default_starter_theme(pool, themes_root)
            .await
            .map_err(|e| io::Error::other(format!("{}: {}", e.0, e.1)))?;
        crate::storage::builder::migrate_demo_entry_builder_docs_on_startup(pool)
            .await
            .map_err(|e| io::Error::other(format!("{}: {}", e.0, e.1)))?;
        crate::storage::search::ensure_search_index_bootstrapped(pool)
            .await
            .map_err(|e| io::Error::other(format!("{}: {}", e.0, e.1)))?;
        Ok(())
    }

    async fn open_lock_file(lock_path: &Path, shared: bool) -> io::Result<File> {
        reject_reparse_or_symlink_entry(lock_path)?;
        let path = lock_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> io::Result<File> {
            let mut opts = OpenOptions::new();
            opts.read(true).write(true).create(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let f = opts.open(&path)?;
            reject_reparse_or_symlink_entry(&path)?;
            if shared {
                f.lock_shared()?
            } else {
                f.lock()?
            }
            Ok(f)
        })
        .await
        .map_err(io::Error::other)?
    }

    async fn finalize_delete_mode(db_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        use sqlx::Connection;
        let opts = SqliteConnectOptions::new()
            .filename(sqlite_open_path(db_path))
            .create_if_missing(false)
            .journal_mode(SqliteJournalMode::Delete)
            .synchronous(SqliteSynchronous::Off)
            .busy_timeout(Duration::from_secs(5));
        let mut conn = sqlx::SqliteConnection::connect_with(&opts).await?;
        let ckpt = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&mut conn)
            .await;
        let mode_res = match ckpt {
            Ok(_) => {
                sqlx::query_scalar::<_, String>("PRAGMA journal_mode = DELETE")
                    .fetch_one(&mut conn)
                    .await
            }
            Err(err) => Err(err),
        };
        let _ = conn.close().await;
        let mode = mode_res?;
        if !mode.eq_ignore_ascii_case("delete") {
            return Err(io::Error::other(format!("unexpected journal_mode: {mode}")).into());
        }
        Ok(())
    }

    async fn build_and_publish_site_template(
        tpl: &SiteTemplatePaths,
        tmp_db: &Path,
        tmp_themes: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        ensure_private_directory_tree(tmp_themes).map_err(|e| io::Error::other(e.1.to_string()))?;
        create_new_private_file(tmp_db)?;
        let opts = SqliteConnectOptions::new()
            .filename(sqlite_open_path(tmp_db))
            .create_if_missing(false)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Off)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(opts)
            .await?;
        let build_res = build_site_template_contents(&pool, tmp_themes).await;
        pool.close().await;
        build_res?;
        finalize_delete_mode(tmp_db).await?;
        let wal_tmp = append_os_suffix(tmp_db, "-wal");
        let shm_tmp = append_os_suffix(tmp_db, "-shm");
        if !is_not_found(&wal_tmp)? || !is_not_found(&shm_tmp)? {
            return Err(io::Error::other("site template database retained WAL sidecars").into());
        }
        crate::package_fs::rename(tmp_db, &tpl.final_db)?;
        crate::package_fs::rename(tmp_themes, &tpl.final_themes)?;
        let mut marker = create_new_private_file(&tpl.complete_marker)?;
        marker.write_all(b"ok")?;
        marker.flush()?;
        Ok(())
    }

    async fn ensure_site_template_ready(
        tpl: &SiteTemplatePaths,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let _in_proc = SITE_TEMPLATE_INIT_MUTEX.lock().await;
        let lock_file = open_lock_file(&tpl.lock_path, false).await?;

        if verify_site_template(tpl).await {
            drop(lock_file);
            return Ok(());
        }

        reject_reparse_or_symlink_entry(&tpl.final_themes)?;
        if tpl.final_themes.exists() {
            fs::remove_dir_all(&tpl.final_themes)?;
        }
        let _ = fs::remove_file(&tpl.final_db);
        let _ = fs::remove_file(append_os_suffix(&tpl.final_db, "-wal"));
        let _ = fs::remove_file(append_os_suffix(&tpl.final_db, "-shm"));

        let tmp_db = temp_sibling_path(&tpl.final_db);
        let tmp_themes = temp_sibling_path(&tpl.final_themes);
        let res = build_and_publish_site_template(tpl, &tmp_db, &tmp_themes).await;
        if let Err(err) = res {
            let _ = fs::remove_file(&tmp_db);
            let _ = fs::remove_file(append_os_suffix(&tmp_db, "-wal"));
            let _ = fs::remove_file(append_os_suffix(&tmp_db, "-shm"));
            let _ = fs::remove_dir_all(&tmp_themes);
            if !tpl.complete_marker.is_file() {
                let _ = fs::remove_file(&tpl.final_db);
                let _ = fs::remove_dir_all(&tpl.final_themes);
            }
            drop(lock_file);
            return Err(err);
        }
        drop(lock_file);
        Ok(())
    }

    pub(crate) async fn try_bootstrap_fresh_calendar_site_at(
        paths: &SitePaths,
        has_dev_flags: bool,
        raw_tpl: Option<&str>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if !crate::config::debug_fast_test_mode() || has_dev_flags {
            return Ok(false);
        }
        let Some(raw_tpl) = raw_tpl.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(false);
        };
        let db_path = sqlite_open_path(paths.db_path());
        if !is_not_found(&db_path)?
            || !is_not_found(&append_os_suffix(&db_path, "-wal"))?
            || !is_not_found(&append_os_suffix(&db_path, "-shm"))?
        {
            return Ok(false);
        }
        let themes_dir = paths.themes_dir();
        reject_reparse_or_symlink_entry(&themes_dir)?;
        if themes_dir.exists() {
            let meta = fs::symlink_metadata(&themes_dir)?;
            if !meta.is_dir() || fs::read_dir(&themes_dir)?.next().is_some() {
                return Ok(false);
            }
        }

        let digest = compute_site_template_digest();
        let tpl = resolve_site_template_paths(raw_tpl, &digest)?;
        let _shared_lock = {
            let mut held = None;
            for _ in 0..4 {
                let shared = open_lock_file(&tpl.lock_path, true).await?;
                if verify_site_template(&tpl).await {
                    held = Some(shared);
                    break;
                }
                drop(shared);
                ensure_site_template_ready(&tpl).await?;
            }
            held.ok_or_else(|| io::Error::other("site template cache failed verification"))?
        };

        ensure_private_directory_tree(&paths.database_dir())
            .map_err(|e| io::Error::other(e.1.to_string()))?;
        ensure_private_directory_tree(&themes_dir)
            .map_err(|e| io::Error::other(e.1.to_string()))?;

        let starter_id = crate::builtin_themes::STARTER_THEME_ID;
        let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
        let staging_dir = themes_dir.join(format!(".bootstrap.tmp.{}.{}", std::process::id(), seq));
        let staged_starter = staging_dir.join(starter_id);
        let dst_starter = themes_dir.join(starter_id);
        if let Err(err) = copy_tree_filtered(
            &tpl.final_themes.join(starter_id),
            &staged_starter,
            Some(".complete"),
        ) {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err.into());
        }
        if let Err(err) = crate::package_fs::rename(&staged_starter, &dst_starter) {
            let _ = fs::remove_dir_all(&staging_dir);
            let _ = fs::remove_dir_all(&dst_starter);
            return Err(err.into());
        }
        let _ = fs::remove_dir_all(&staging_dir);

        let tmp_db = temp_sibling_path(&db_path);
        if let Err(err) = fs::copy(&tpl.final_db, &tmp_db) {
            let _ = fs::remove_file(&tmp_db);
            let _ = fs::remove_dir_all(&dst_starter);
            return Err(err.into());
        }
        if let Err(err) = crate::package_fs::rename(&tmp_db, &db_path) {
            let _ = fs::remove_file(&tmp_db);
            let _ = fs::remove_dir_all(&dst_starter);
            return Err(err.into());
        }
        Ok(true)
    }
}

pub async fn try_bootstrap_fresh_calendar_site(
    paths: &crate::paths::SitePaths,
    has_dev_flags: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    try_bootstrap_fresh_calendar_site_at(
        paths,
        has_dev_flags,
        std::env::var("OPENDASH_TEST_TEMPLATE_DB").ok().as_deref(),
    )
    .await
}

pub(crate) async fn try_bootstrap_fresh_calendar_site_at(
    _paths: &crate::paths::SitePaths,
    _has_dev_flags: bool,
    _raw_tpl: Option<&str>,
) -> Result<bool, Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    {
        debug_impl::try_bootstrap_fresh_calendar_site_at(_paths, _has_dev_flags, _raw_tpl).await
    }
    #[cfg(not(debug_assertions))]
    {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::SitePaths;

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn bootstraps_fresh_calendar_site_and_reuses_cache() {
        let root = std::env::temp_dir().join(format!(
            "od-site-tpl-cache-{}-{}",
            std::process::id(),
            crate::auth::generate_random_token()
        ));
        let tpl_dir = root.join("tpl");
        let tpl_env = tpl_dir
            .join("template.sqlite")
            .to_string_lossy()
            .into_owned();
        unsafe { std::env::set_var("OPENDASH_DEBUG_FAST_TEST", "1") };

        let site_a_root = root.join("site-a");
        let site_a_paths = SitePaths::from_parts(
            site_a_root.clone(),
            site_a_root.join("database/opendash.sqlite"),
        );
        assert!(
            try_bootstrap_fresh_calendar_site_at(&site_a_paths, false, Some(&tpl_env))
                .await
                .unwrap()
        );
        assert!(
            site_a_paths
                .themes_dir()
                .join(crate::builtin_themes::STARTER_THEME_ID)
                .join("theme.json")
                .is_file()
        );
        assert!(
            !site_a_paths
                .themes_dir()
                .join(crate::builtin_themes::STARTER_THEME_ID)
                .join(".complete")
                .exists()
        );
        let db_a =
            crate::storage::init_preseeded_db(site_a_paths.db_path(), &site_a_paths.themes_dir())
                .await
                .unwrap();
        assert!(
            crate::storage::storage_layout::is_calendar(&db_a)
                .await
                .unwrap()
        );
        let active = crate::storage::theme::get_active_selection(&db_a)
            .await
            .unwrap();
        assert_eq!(
            active.theme_id.as_deref(),
            Some(crate::builtin_themes::STARTER_THEME_ID)
        );
        let blocks: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM builder_block_definitions WHERE owner_kind = 'core'",
        )
        .fetch_one(&db_a)
        .await
        .unwrap();
        assert_eq!(
            blocks,
            crate::storage::page::embedded_core_block_defs().len() as i64
        );
        db_a.close().await;

        // Second fresh site hits existing cache and skips when dev flags or populated themes exist.
        assert!(
            !try_bootstrap_fresh_calendar_site_at(&site_a_paths, false, Some(&tpl_env))
                .await
                .unwrap()
        );
        let site_b_root = root.join("site-b");
        let site_b_paths = SitePaths::from_parts(
            site_b_root.clone(),
            site_b_root.join("database/opendash.sqlite"),
        );
        assert!(
            !try_bootstrap_fresh_calendar_site_at(&site_b_paths, true, Some(&tpl_env))
                .await
                .unwrap()
        );
        assert!(
            try_bootstrap_fresh_calendar_site_at(&site_b_paths, false, Some(&tpl_env))
                .await
                .unwrap()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(not(debug_assertions))]
    #[tokio::test]
    async fn release_builds_ignore_fast_test_template_env() {
        let root = std::env::temp_dir().join(format!(
            "od-site-tpl-rel-{}-{}",
            std::process::id(),
            crate::auth::generate_random_token()
        ));
        let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"));
        let tpl_env = root
            .join("tpl/template.sqlite")
            .to_string_lossy()
            .into_owned();
        let bootstrapped = try_bootstrap_fresh_calendar_site_at(&paths, false, Some(&tpl_env))
            .await
            .unwrap();
        assert!(!bootstrapped);
        assert!(!paths.db_path().exists());
        assert!(!paths.themes_dir().exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
