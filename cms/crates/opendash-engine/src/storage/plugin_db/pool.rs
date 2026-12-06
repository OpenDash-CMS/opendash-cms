use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use opendash_core::id::validate_package_id;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use crate::error::{ApiError, ApiResult};
use crate::secrets::{ensure_no_reparse_or_symlink, ensure_private_directory_tree};

const MAX_POOLED_PLUGIN_DBS: usize = 16;
const MAX_CONNS_PER_PLUGIN_DB: u32 = 4;

struct PooledPluginDb {
    plugin_id: String,
    rw_pool: Option<SqlitePool>,
    ro_pool: Option<SqlitePool>,
    last_used: Instant,
}

#[derive(Default)]
struct PluginDbCache {
    entries: VecDeque<PooledPluginDb>,
}

#[derive(Clone)]
pub struct PluginDbManager {
    root_dir: PathBuf,
    cache: Arc<Mutex<PluginDbCache>>,
}

impl PluginDbManager {
    pub fn new(root_dir: PathBuf) -> Self {
        Self {
            root_dir,
            cache: Arc::new(Mutex::new(PluginDbCache::default())),
        }
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn db_file_path(&self, plugin_id: &str) -> ApiResult<PathBuf> {
        validate_package_id(plugin_id).map_err(ApiError::bad_request)?;
        Ok(self.root_dir.join(format!("{plugin_id}.db")))
    }

    fn validate_paths_no_symlink(&self, db_path: &Path) -> ApiResult<()> {
        ensure_private_directory_tree(&self.root_dir)?;
        ensure_no_reparse_or_symlink(&self.root_dir)?;
        if db_path.exists() {
            ensure_no_reparse_or_symlink(db_path)?;
        }
        Ok(())
    }

    async fn connect_rw(db_path: &Path) -> ApiResult<SqlitePool> {
        let open_path = crate::paths::sqlite_open_path(db_path);
        let sync_mode = if crate::config::debug_fast_test_mode() {
            sqlx::sqlite::SqliteSynchronous::Off
        } else {
            SqliteSynchronous::Normal
        };
        let opts = SqliteConnectOptions::new()
            .filename(&open_path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(sync_mode)
            .busy_timeout(Duration::from_secs(5))
            .foreign_keys(true)
            .pragma("trusted_schema", "OFF")
            .pragma("max_page_count", "65536");
        SqlitePoolOptions::new()
            .max_connections(MAX_CONNS_PER_PLUGIN_DB)
            .connect_with(opts)
            .await
            .map_err(|e| ApiError::internal(format!("Could not open plugin DB rw pool: {e}")))
    }

    async fn connect_ro(db_path: &Path) -> ApiResult<SqlitePool> {
        let open_path = crate::paths::sqlite_open_path(db_path);
        let opts = SqliteConnectOptions::new()
            .filename(&open_path)
            .create_if_missing(false)
            .read_only(true)
            .busy_timeout(Duration::from_secs(5))
            .foreign_keys(true)
            .pragma("trusted_schema", "OFF")
            .pragma("query_only", "ON");
        SqlitePoolOptions::new()
            .max_connections(MAX_CONNS_PER_PLUGIN_DB)
            .connect_with(opts)
            .await
            .map_err(|e| ApiError::internal(format!("Could not open plugin DB ro pool: {e}")))
    }

    fn get_cached_pool(&self, plugin_id: &str, read_only: bool) -> Option<SqlitePool> {
        let mut guard = self.cache.lock().ok()?;
        let pos = guard
            .entries
            .iter()
            .position(|e| e.plugin_id == plugin_id)?;
        let mut entry = guard.entries.remove(pos)?;
        entry.last_used = Instant::now();
        let pool = if read_only {
            entry.ro_pool.clone()
        } else {
            entry.rw_pool.clone()
        };
        guard.entries.push_back(entry);
        pool
    }

    async fn store_cached_pool(&self, plugin_id: &str, read_only: bool, pool: SqlitePool) {
        let evicted = {
            let Ok(mut guard) = self.cache.lock() else {
                return;
            };
            if let Some(pos) = guard.entries.iter().position(|e| e.plugin_id == plugin_id)
                && let Some(mut entry) = guard.entries.remove(pos)
            {
                entry.last_used = Instant::now();
                if read_only {
                    entry.ro_pool = Some(pool);
                } else {
                    entry.rw_pool = Some(pool);
                }
                guard.entries.push_back(entry);
                vec![]
            } else {
                let mut drained = Vec::new();
                while guard.entries.len() >= MAX_POOLED_PLUGIN_DBS {
                    if let Some(old) = guard.entries.pop_front() {
                        drained.push(old);
                    }
                }
                guard.entries.push_back(PooledPluginDb {
                    plugin_id: plugin_id.to_owned(),
                    rw_pool: if read_only { None } else { Some(pool.clone()) },
                    ro_pool: if read_only { Some(pool) } else { None },
                    last_used: Instant::now(),
                });
                drained
            }
        };
        for item in evicted {
            if let Some(p) = item.rw_pool {
                p.close().await;
            }
            if let Some(p) = item.ro_pool {
                p.close().await;
            }
        }
    }

    pub async fn pool_rw(&self, plugin_id: &str) -> ApiResult<SqlitePool> {
        let db_path = self.db_file_path(plugin_id)?;
        if let Some(cached) = self.get_cached_pool(plugin_id, false) {
            return Ok(cached);
        }
        self.validate_paths_no_symlink(&db_path)?;
        let pool = Self::connect_rw(&db_path).await?;
        self.store_cached_pool(plugin_id, false, pool.clone()).await;
        Ok(pool)
    }

    /// Returns `Ok(None)` when the `.db` file does not exist yet on disk so read-only
    /// requests never create plugin database files on disk.
    pub async fn pool_ro_existing(&self, plugin_id: &str) -> ApiResult<Option<SqlitePool>> {
        let db_path = self.db_file_path(plugin_id)?;
        if !db_path.exists() {
            return Ok(None);
        }
        if let Some(cached) = self.get_cached_pool(plugin_id, true) {
            return Ok(Some(cached));
        }
        self.validate_paths_no_symlink(&db_path)?;
        let pool = Self::connect_ro(&db_path).await?;
        self.store_cached_pool(plugin_id, true, pool.clone()).await;
        Ok(Some(pool))
    }

    pub async fn evict_plugin(&self, plugin_id: &str) {
        let entry = {
            let Ok(mut guard) = self.cache.lock() else {
                return;
            };
            guard
                .entries
                .iter()
                .position(|e| e.plugin_id == plugin_id)
                .and_then(|pos| guard.entries.remove(pos))
        };
        if let Some(item) = entry {
            if let Some(p) = item.rw_pool {
                p.close().await;
            }
            if let Some(p) = item.ro_pool {
                p.close().await;
            }
        }
    }

    pub async fn evict_all(&self) {
        let drained: Vec<PooledPluginDb> = {
            let Ok(mut guard) = self.cache.lock() else {
                return;
            };
            guard.entries.drain(..).collect()
        };
        for item in drained {
            if let Some(p) = item.rw_pool {
                p.close().await;
            }
            if let Some(p) = item.ro_pool {
                p.close().await;
            }
        }
    }

    /// Evicts cached pools and deletes `<plugin_id>.db` (+ `-wal`/`-shm`) when purging plugin data.
    pub async fn purge_plugin_db(&self, plugin_id: &str) -> ApiResult<bool> {
        let db_path = self.db_file_path(plugin_id)?;
        self.evict_plugin(plugin_id).await;
        let mut removed = false;
        for suffix in ["", "-wal", "-shm"] {
            let target = PathBuf::from(format!("{}{}", db_path.display(), suffix));
            if let Ok(meta) = std::fs::symlink_metadata(&target)
                && !meta.file_type().is_symlink()
                && meta.is_file()
            {
                std::fs::remove_file(&target)
                    .map_err(|e| ApiError::internal(format!("Could not delete plugin DB: {e}")))?;
                if suffix.is_empty() {
                    removed = true;
                }
            }
        }
        Ok(removed)
    }
}
