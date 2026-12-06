use opendash_core::plugin::{PluginCronDecl, PluginManifest};
use serde::Serialize;
use sqlx::{Row, SqlitePool};

use crate::error::ApiResult;

#[derive(Debug, Clone, Serialize)]
pub struct PluginCronRunRecord {
    pub job_id: String,
    pub schedule: String,
    pub description: Option<String>,
    pub last_run_at: Option<String>,
    pub next_run_at: Option<String>,
    pub last_status: String,
    pub last_error: Option<String>,
}

pub async fn list_due_cron_jobs(
    db: &SqlitePool,
    now_iso: &str,
) -> Result<Vec<(String, PluginCronDecl)>, sqlx::Error> {
    let plugin_rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, manifest_json FROM plugins WHERE enabled = 1 ORDER BY id")
            .fetch_all(db)
            .await?;

    let mut due = Vec::new();
    for (plugin_id, manifest_json) in plugin_rows {
        let Ok(manifest) = PluginManifest::from_json_str(&manifest_json) else {
            continue;
        };
        if manifest.cron.is_empty() {
            continue;
        }
        for job in manifest.cron {
            let next_run: Option<Option<String>> = sqlx::query_scalar(
                "SELECT next_run_at FROM plugin_cron_runs WHERE plugin_id = ? AND job_id = ?",
            )
            .bind(&plugin_id)
            .bind(&job.id)
            .fetch_optional(db)
            .await?;
            let is_due = match next_run {
                None => true,
                Some(None) => true,
                Some(Some(nr)) => nr.as_str() <= now_iso,
            };
            if is_due {
                due.push((plugin_id.clone(), job));
            }
        }
    }
    Ok(due)
}

pub async fn record_cron_run(
    db: &SqlitePool,
    plugin_id: &str,
    job_id: &str,
    last_run_at: &str,
    next_run_at: &str,
    status: &str,
    last_error: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO plugin_cron_runs (plugin_id, job_id, last_run_at, next_run_at, last_status, last_error)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(plugin_id, job_id) DO UPDATE SET
            last_run_at = excluded.last_run_at,
            next_run_at = excluded.next_run_at,
            last_status = excluded.last_status,
            last_error = excluded.last_error",
    )
    .bind(plugin_id)
    .bind(job_id)
    .bind(last_run_at)
    .bind(next_run_at)
    .bind(status)
    .bind(last_error)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list_plugin_cron_status(
    db: &SqlitePool,
    plugin_id: &str,
) -> ApiResult<Option<Vec<PluginCronRunRecord>>> {
    let manifest_opt: Option<String> =
        sqlx::query_scalar("SELECT manifest_json FROM plugins WHERE id = ?")
            .bind(plugin_id)
            .fetch_optional(db)
            .await?;
    let Some(manifest_json) = manifest_opt else {
        return Ok(None);
    };
    let manifest = PluginManifest::from_json_str(&manifest_json)
        .map_err(|e| crate::error::ApiError::internal(format!("Manifest không hợp lệ: {e}")))?;

    let rows = sqlx::query(
        "SELECT job_id, last_run_at, next_run_at, last_status, last_error
         FROM plugin_cron_runs WHERE plugin_id = ?",
    )
    .bind(plugin_id)
    .fetch_all(db)
    .await?;
    let mut run_map = std::collections::BTreeMap::new();
    for r in rows {
        let jid: String = r.get("job_id");
        run_map.insert(
            jid,
            (
                r.get::<Option<String>, _>("last_run_at"),
                r.get::<Option<String>, _>("next_run_at"),
                r.get::<String, _>("last_status"),
                r.get::<Option<String>, _>("last_error"),
            ),
        );
    }

    let items = manifest
        .cron
        .into_iter()
        .map(|job| {
            let (last_run_at, next_run_at, last_status, last_error) = run_map
                .remove(&job.id)
                .unwrap_or((None, None, "pending".to_string(), None));
            PluginCronRunRecord {
                job_id: job.id,
                schedule: job.schedule,
                description: job.description,
                last_run_at,
                next_run_at,
                last_status,
                last_error,
            }
        })
        .collect();
    Ok(Some(items))
}

pub async fn get_plugin_cron_manifest(
    db: &SqlitePool,
    plugin_id: &str,
) -> Result<Option<(bool, String)>, sqlx::Error> {
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT enabled, manifest_json FROM plugins WHERE id = ?")
            .bind(plugin_id)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|(e, m)| (e == 1, m)))
}
