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
            "SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version ASC",
        )
        .fetch_all(&mut conn)
        .await
        .map_err(|err| format!("Failed to read _sqlx_migrations: {err}"))?;

        let _ = conn.close().await;

        if rows.is_empty() {
            return Err("Database _sqlx_migrations ledger is empty.".to_owned());
        }

        let has_v1_baseline = expected_versions.contains(&1);
        let baseline_checksum = has_v1_baseline
            .then(|| super::migrator().migrations.first())
            .flatten()
            .filter(|m| m.version == 1)
            .map(|m| m.checksum.as_ref());

        let mut failed_versions = Vec::new();
        let mut incompatible_versions = Vec::new();
        let mut baseline_checksum_mismatch = false;
        let mut max_applied_version = 0i64;

        for row in &rows {
            let ver: i64 = row
                .try_get("version")
                .map_err(|err| format!("Invalid version in _sqlx_migrations: {err}"))?;
            let checksum: Vec<u8> = row
                .try_get("checksum")
                .map_err(|err| format!("Invalid checksum in _sqlx_migrations: {err}"))?;
            let success: bool = row
                .try_get("success")
                .map_err(|err| format!("Invalid success flag in _sqlx_migrations: {err}"))?;
            if !success {
                failed_versions.push(ver);
            }
            if !expected_versions.contains(&ver) {
                incompatible_versions.push(ver);
            } else if ver == 1
                && let Some(expected_cs) = baseline_checksum
                && checksum.as_slice() != expected_cs
            {
                baseline_checksum_mismatch = true;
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
            if has_v1_baseline && incompatible_versions.iter().any(|&v| v >= 72) {
                return Err(format!(
                    "Database contains pre-V1 squashed schema versions {:?} incompatible with V1 baseline migration 0001_v1_baseline (re-initialize a clean site root and re-import via Blueprint).",
                    incompatible_versions
                ));
            }
            return Err(format!(
                "Database contains applied schema versions {:?} absent from target manifest (restore from .odbackup.age into a clean site root instead of rolling back binaries).",
                incompatible_versions
            ));
        }
        if baseline_checksum_mismatch {
            return Err(
                "Database migration version 1 checksum does not match V1 baseline 0001_v1_baseline (pre-V1 databases must be re-initialized cleanly and re-imported via Blueprint)."
                    .to_owned(),
            );
        }

        Ok(DbCompatReport {
            checked_versions: rows.len(),
            max_applied_version,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::{Executor, SqlitePool};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "od-upg-{label}-{}-{nanos}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn v1_baseline_compat_checks_fresh_presquash_and_checksum_mismatch() {
        let db_path = temp_db_path("compat");
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let pool = super::super::init_db(&db_path).await.unwrap();
            pool.close().await;
        });

        let expected: BTreeSet<i64> = super::super::migrator()
            .migrations
            .iter()
            .map(|m| m.version)
            .collect();
        let ok = verify_db_compat_with_manifest_versions(&db_path, &expected).unwrap();
        assert_eq!(ok.checked_versions, expected.len());
        assert_eq!(ok.max_applied_version, *expected.last().unwrap());

        // Simulated pre-squash v2 migration present -> clean-break error
        rt.block_on(async {
            let pool = SqlitePool::connect_with(
                SqliteConnectOptions::new().filename(&db_path),
            )
            .await
            .unwrap();
            pool.execute(
                "INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time)
                 VALUES (86, 'legacy', datetime('now'), 1, X'00', 1)",
            )
            .await
            .unwrap();
            pool.close().await;
        });
        let err = verify_db_compat_with_manifest_versions(&db_path, &expected).unwrap_err();
        assert!(err.contains("pre-V1 squashed"), "{err}");

        // Remove version 86 and corrupt version 1 checksum -> clean-break checksum error
        rt.block_on(async {
            let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&db_path))
                .await
                .unwrap();
            pool.execute("DELETE FROM _sqlx_migrations WHERE version = 86")
                .await
                .unwrap();
            pool.execute("UPDATE _sqlx_migrations SET checksum = X'DEADBEEF' WHERE version = 1")
                .await
                .unwrap();
            pool.close().await;
        });
        let err = verify_db_compat_with_manifest_versions(&db_path, &expected).unwrap_err();
        assert!(err.contains("0001_v1_baseline"), "{err}");
        let _ = std::fs::remove_file(&db_path);
    }
}
