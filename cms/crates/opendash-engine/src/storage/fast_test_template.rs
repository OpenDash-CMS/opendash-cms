use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use tokio::sync::Mutex;

static TEMPLATE_INIT_MUTEX: Mutex<()> = Mutex::const_new(());
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub(super) fn append_os_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = OsString::from(path.as_os_str());
    os.push(suffix);
    PathBuf::from(os)
}

pub(super) fn temp_sibling_path(base: &Path) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    append_os_suffix(base, &format!(".tmp.{}.{}", std::process::id(), seq))
}

pub(super) fn is_not_found(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(err) => Err(err),
    }
}

pub(super) fn create_new_private_file(path: &Path) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

pub(crate) fn compute_template_schema_digest() -> String {
    let mut hasher = Sha256::new();
    for migration in crate::storage::migrator().iter() {
        hasher.update(migration.version.to_le_bytes());
        hasher.update(&(migration.checksum.len() as u64).to_le_bytes());
        hasher.update(&migration.checksum);
    }
    for (block_id, def) in crate::storage::page::embedded_core_block_defs() {
        hasher.update(&(block_id.len() as u64).to_le_bytes());
        hasher.update(block_id.as_bytes());
        hasher.update(&(def.revision_digest.len() as u64).to_le_bytes());
        hasher.update(def.revision_digest.as_bytes());
    }
    hasher.update(b"storage_layout_format=2");
    let hex = format!("{:x}", hasher.finalize());
    hex[..16].to_owned()
}

pub(super) fn resolve_template_cache_dir(raw: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty template db env").into());
    }
    let candidate = PathBuf::from(trimmed);
    let ends_with_sep = trimmed.ends_with('/') || trimmed.ends_with('\\');
    let treat_as_dir = ends_with_sep
        || candidate.is_dir()
        || candidate.extension().is_none_or(|ext| {
            let ext = ext.to_string_lossy();
            !ext.eq_ignore_ascii_case("sqlite") && !ext.eq_ignore_ascii_case("db")
        });

    let parent = if treat_as_dir {
        candidate
    } else {
        candidate
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing parent dir"))?
            .to_path_buf()
    };

    if !parent.exists() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true).mode(0o700);
            builder.create(&parent)?;
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(&parent)?;
        }
    }
    crate::paths::reject_reparse_or_symlink_entry(&parent)?;
    let canon_parent = fs::canonicalize(&parent)?;
    crate::paths::reject_reparse_or_symlink_ancestors(&canon_parent)?;
    crate::paths::reject_reparse_or_symlink_entry(&canon_parent)?;
    Ok(canon_parent)
}

pub(crate) fn resolve_versioned_template_path(
    raw: &str,
    digest: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let canon_parent = resolve_template_cache_dir(raw)?;
    let trimmed = raw.trim();
    let candidate = PathBuf::from(trimmed);
    let ends_with_sep = trimmed.ends_with('/') || trimmed.ends_with('\\');
    let treat_as_dir = ends_with_sep
        || candidate.is_dir()
        || candidate.extension().is_none_or(|ext| {
            let ext = ext.to_string_lossy();
            !ext.eq_ignore_ascii_case("sqlite") && !ext.eq_ignore_ascii_case("db")
        });
    let file_name = if treat_as_dir {
        format!("od-tpl-{digest}.sqlite")
    } else {
        let stem = candidate
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("od-tpl");
        let ext = candidate
            .extension()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("sqlite");
        format!("{stem}-{digest}.{ext}")
    };
    Ok(canon_parent.join(file_name))
}

async fn verify_template_db(tpl_path: &Path) -> bool {
    if is_not_found(tpl_path).unwrap_or(true)
        || !is_not_found(&append_os_suffix(tpl_path, "-wal")).unwrap_or(false)
        || !is_not_found(&append_os_suffix(tpl_path, "-shm")).unwrap_or(false)
    {
        return false;
    }
    if crate::paths::reject_reparse_or_symlink_entry(tpl_path).is_err() {
        return false;
    }
    let opts = SqliteConnectOptions::new()
        .filename(crate::paths::sqlite_open_path(tpl_path))
        .create_if_missing(false)
        .read_only(true)
        .busy_timeout(Duration::from_secs(5));
    let Ok(pool) = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
    else {
        return false;
    };
    let expected_migrations = crate::storage::migrator().iter().count() as i64;
    let expected_blocks = crate::storage::page::embedded_core_block_defs().len() as i64;
    let mig_count: Result<i64, _> = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await;
    let block_count: Result<i64, _> = sqlx::query_scalar(
        "SELECT count(*) FROM builder_block_definitions WHERE owner_kind = 'core'",
    )
    .fetch_one(&pool)
    .await;
    let layout_format: Result<i64, _> =
        sqlx::query_scalar("SELECT format FROM site_storage_layout WHERE id = 1")
            .fetch_one(&pool)
            .await;
    pool.close().await;
    matches!(mig_count, Ok(n) if n >= expected_migrations)
        && matches!(block_count, Ok(n) if n == expected_blocks)
        && matches!(layout_format, Ok(2))
}

async fn build_template_schema(tpl_pool: &SqlitePool) -> Result<(), Box<dyn std::error::Error>> {
    crate::storage::content::preflight_builtin_key_collisions(tpl_pool).await?;
    crate::storage::migrator().run(tpl_pool).await?;
    crate::storage::page::ensure_embedded_core_blocks(tpl_pool)
        .await
        .map_err(|e| io::Error::other(format!("{}: {}", e.0, e.1)))?;
    crate::storage::storage_layout::initialize_new_layout(tpl_pool)
        .await
        .map_err(|e| io::Error::other(format!("{}: {}", e.0, e.1)))?;
    Ok(())
}

async fn ensure_template_ready(tpl_final: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if verify_template_db(tpl_final).await {
        return Ok(());
    }
    let _in_proc = TEMPLATE_INIT_MUTEX.lock().await;
    let lock_path = append_os_suffix(tpl_final, ".lock");
    crate::paths::reject_reparse_or_symlink_entry(&lock_path)?;
    let lock_file = tokio::task::spawn_blocking(move || -> io::Result<File> {
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&lock_path)?;
        crate::paths::reject_reparse_or_symlink_entry(&lock_path)?;
        f.lock()?;
        Ok(f)
    })
    .await??;

    if verify_template_db(tpl_final).await {
        drop(lock_file);
        return Ok(());
    }
    let _ = fs::remove_file(tpl_final);
    let tmp_tpl = temp_sibling_path(tpl_final);
    let _ = create_new_private_file(&tmp_tpl)?;
    let opts = SqliteConnectOptions::new()
        .filename(crate::paths::sqlite_open_path(&tmp_tpl))
        .create_if_missing(false)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Delete)
        .synchronous(SqliteSynchronous::Off)
        .busy_timeout(Duration::from_secs(5));
    let pool = match SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
    {
        Ok(pool) => pool,
        Err(err) => {
            let _ = fs::remove_file(&tmp_tpl);
            drop(lock_file);
            return Err(err.into());
        }
    };
    if let Err(err) = build_template_schema(&pool).await {
        pool.close().await;
        let _ = fs::remove_file(&tmp_tpl);
        drop(lock_file);
        return Err(err);
    }
    let _ = sqlx::query("PRAGMA journal_mode = DELETE")
        .execute(&pool)
        .await;
    pool.close().await;

    let wal_tmp = append_os_suffix(&tmp_tpl, "-wal");
    let shm_tmp = append_os_suffix(&tmp_tpl, "-shm");
    if !is_not_found(&wal_tmp)? || !is_not_found(&shm_tmp)? {
        let _ = fs::remove_file(&tmp_tpl);
        let _ = fs::remove_file(&wal_tmp);
        let _ = fs::remove_file(&shm_tmp);
        drop(lock_file);
        return Err(io::Error::other("template database retained WAL sidecars").into());
    }

    if let Err(err) = crate::package_fs::rename(&tmp_tpl, tpl_final) {
        let _ = fs::remove_file(&tmp_tpl);
        drop(lock_file);
        return Err(err.into());
    }
    drop(lock_file);
    Ok(())
}

pub(crate) async fn try_prepare_db_from_template(
    db_path: &Path,
) -> Result<bool, Box<dyn std::error::Error>> {
    let raw_tpl = std::env::var("OPENDASH_TEST_TEMPLATE_DB").ok();
    try_prepare_db_from_template_at(db_path, raw_tpl.as_deref()).await
}

pub(crate) async fn try_prepare_db_from_template_at(
    db_path: &Path,
    raw_tpl: Option<&str>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let Some(raw_tpl) = raw_tpl.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(false);
    };
    let wal_path = append_os_suffix(db_path, "-wal");
    let shm_path = append_os_suffix(db_path, "-shm");
    if !is_not_found(db_path)? || !is_not_found(&wal_path)? || !is_not_found(&shm_path)? {
        return Ok(false);
    }
    let digest = compute_template_schema_digest();
    let tpl_final = resolve_versioned_template_path(raw_tpl, &digest)?;
    ensure_template_ready(&tpl_final).await?;

    let tmp_db = temp_sibling_path(db_path);
    let mut src = File::open(&tpl_final)?;
    let mut dst = create_new_private_file(&tmp_db)?;
    if let Err(err) = io::copy(&mut src, &mut dst).and_then(|_| dst.flush()) {
        drop(dst);
        let _ = fs::remove_file(&tmp_db);
        return Err(err.into());
    }
    drop(dst);
    drop(src);
    if let Err(err) = crate::package_fs::rename(&tmp_db, db_path) {
        let _ = fs::remove_file(&tmp_db);
        return Err(err.into());
    }
    Ok(true)
}
