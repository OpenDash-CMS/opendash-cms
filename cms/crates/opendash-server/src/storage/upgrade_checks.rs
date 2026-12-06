use std::{collections::BTreeSet, path::Path};

use sqlx::{Connection, Row, SqliteConnection, sqlite::SqliteConnectOptions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbCompatReport {
    pub checked_versions: usize,
    pub max_applied_version: i64,
}

/// Runs forward SQLx + startup migrations on an isolated SQLite copy outside `site_root`.
pub fn dry_run_migration_on_copy(copy_db_path: &Path) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| format!("Failed to initialize Tokio runtime: {err}"))?;
    rt.block_on(async {
        let pool = super::init_db(copy_db_path)
            .await
            .map_err(|err| format!("Dry-run migration failed: {err}"))?;
        pool.close().await;
        Ok(())
    })
}

/// Opens the live SQLite database strictly read-only and verifies every applied
/// `_sqlx_migrations` version exists in the target manifest's version set.
pub fn verify_db_compat_with_manifest_versions(
    db_path: &Path,
    expected_versions: &BTreeSet<i64>,
) -> Result<DbCompatReport, String> {
    if expected_versions.is_empty() {
        return Err("Target release manifest contains no migration versions.".to_owned());
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| format!("Failed to initialize Tokio runtime: {err}"))?;
    rt.block_on(async {
        let opts = SqliteConnectOptions::new()
            .filename(crate::paths::sqlite_open_path(db_path))
            .create_if_missing(false)
            .read_only(true);
        let mut conn = SqliteConnection::connect_with(&opts)
            .await
            .map_err(|err| format!("Failed to open database read-only: {err}"))?;

        sqlx::query("PRAGMA trusted_schema = OFF")
            .execute(&mut conn)
            .await
            .map_err(|err| format!("Failed to set PRAGMA trusted_schema = OFF: {err}"))?;

        let rows = sqlx::query(
            "SELECT version, success FROM _sqlx_migrations ORDER BY version ASC",
        )
        .fetch_all(&mut conn)
        .await
        .map_err(|err| format!("Failed to read _sqlx_migrations: {err}"))?;

        let _ = conn.close().await;

        if rows.is_empty() {
            return Err("Database _sqlx_migrations ledger is empty.".to_owned());
        }

        let mut failed_versions = Vec::new();
        let mut incompatible_versions = Vec::new();
        let mut max_applied_version = 0i64;

        for row in &rows {
            let ver: i64 = row
                .try_get("version")
                .map_err(|err| format!("Invalid version in _sqlx_migrations: {err}"))?;
            let success: bool = row
                .try_get("success")
                .map_err(|err| format!("Invalid success flag in _sqlx_migrations: {err}"))?;
            if !success {
                failed_versions.push(ver);
            }
            if !expected_versions.contains(&ver) {
                incompatible_versions.push(ver);
            }
            if ver > max_applied_version {
                max_applied_version = ver;
            }
        }

        if !failed_versions.is_empty() {
            return Err(format!(
                "Database contains incomplete migrations (success = 0): versions {:?}.",
                failed_versions
            ));
        }
        if !incompatible_versions.is_empty() {
            return Err(format!(
                "Database contains applied schema versions {:?} absent from target manifest (restore from .odbackup.age into a clean site root instead of rolling back binaries).",
                incompatible_versions
            ));
        }

        Ok(DbCompatReport {
            checked_versions: rows.len(),
            max_applied_version,
        })
    })
}
