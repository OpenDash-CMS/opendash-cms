mod exec;
mod pool;
mod sql_guard;

#[cfg(test)]
mod tests;

pub use exec::{DbBatchStatement, DbExecResult, DbQueryResult, DbStatementOutcome, encode_base64};
pub use pool::PluginDbManager;
pub use sql_guard::{DbSqlAccess, DbSqlCategory, validate_plugin_sql};

use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::error::{ApiError, ApiResult};

pub const MAX_PLUGIN_DB_PAGE_COUNT: u64 = 65_536;
pub const MAX_PLUGIN_DB_QUERY_ROWS: usize = 1000;
pub const MAX_PLUGIN_DB_RESULT_BYTES: usize = 4 * 1024 * 1024;
pub const PLUGIN_DB_QUERY_TIMEOUT: Duration = Duration::from_secs(2);
pub const MAX_PLUGIN_DB_CALLS_PER_INVOCATION: usize = 128;

/// Creates a consistent SQLite snapshot of a plugin DB via `VACUUM main INTO ?`
/// with `trusted_schema = OFF` and verifies `integrity_check` and `foreign_key_check`
/// (without querying `_sqlx_migrations`).
pub async fn vacuum_into_plugin_db_snapshot(src_path: &Path, destination: &Path) -> ApiResult<()> {
    let src_open = crate::paths::sqlite_open_path(src_path);
    let dst_open = crate::paths::sqlite_open_path(destination);
    let dst_str = dst_open
        .to_str()
        .ok_or_else(|| ApiError::internal("Invalid non-UTF-8 plugin DB snapshot path."))?;

    let src_opts = SqliteConnectOptions::new()
        .filename(&src_open)
        .create_if_missing(false)
        .busy_timeout(Duration::from_secs(5))
        .pragma("trusted_schema", "OFF");
    let mut src_conn = SqliteConnection::connect_with(&src_opts)
        .await
        .map_err(|e| ApiError::internal(format!("Could not open plugin DB for snapshot: {e}")))?;

    sqlx::query("VACUUM main INTO ?")
        .bind(dst_str)
        .execute(&mut src_conn)
        .await
        .map_err(|e| ApiError::internal(format!("VACUUM INTO failed for plugin DB: {e}")))?;

    src_conn
        .close()
        .await
        .map_err(|_| ApiError::internal("Could not close source plugin DB after snapshot."))?;

    verify_restored_plugin_db(destination).await
}

/// Validates a snapshotted or restored plugin SQLite file with `trusted_schema = OFF`
/// and runs full `integrity_check` and `foreign_key_check`.
pub async fn verify_restored_plugin_db(db_path: &Path) -> ApiResult<()> {
    let open_path = crate::paths::sqlite_open_path(db_path);
    let opts = SqliteConnectOptions::new()
        .filename(&open_path)
        .create_if_missing(false)
        .read_only(true)
        .pragma("trusted_schema", "OFF")
        .pragma("query_only", "ON");
    let mut conn = SqliteConnection::connect_with(&opts)
        .await
        .map_err(|e| ApiError::bad_request(format!("Invalid plugin DB file: {e}")))?;

    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut conn)
        .await
        .map_err(|e| ApiError::bad_request(format!("Plugin DB integrity check failed: {e}")))?;
    if !integrity.eq_ignore_ascii_case("ok") {
        return Err(ApiError::bad_request(format!(
            "Plugin DB integrity check reported errors: {integrity}"
        )));
    }

    let fk_rows = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut conn)
        .await
        .map_err(|e| ApiError::bad_request(format!("Plugin DB foreign_key_check failed: {e}")))?;
    if !fk_rows.is_empty() {
        return Err(ApiError::bad_request(
            "Plugin DB foreign_key_check found constraint violations.",
        ));
    }

    let _ = conn.close().await;
    Ok(())
}
