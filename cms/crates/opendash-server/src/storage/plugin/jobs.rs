use opendash_core::hooks::{ExecutionPrincipal, sanitize_plain_text};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{ApiError, ApiResult};

pub const MAX_PLUGIN_JOB_PAYLOAD_BYTES: usize = 256 * 1024;
pub const MAX_PLUGIN_JOB_DELAY_SECS: i64 = 86_400;
pub const MAX_ACTIVE_JOBS_PER_PLUGIN: i64 = 1_000;
pub const PLUGIN_JOB_RETENTION_SECS: i64 = 7 * 86_400;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PluginJobRecord {
    pub id: String,
    pub plugin_id: String,
    pub job_name: String,
    pub idempotency_key: Option<String>,
    pub payload_json: String,
    pub enqueued_by_principal: String,
    pub status: String,
    pub attempts: i64,
    pub max_attempts: i64,
    pub available_at: String,
    pub locked_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn valid_plugin_job_name(raw: &str) -> bool {
    let t = raw.trim();
    (2..=64).contains(&t.len())
        && (opendash_core::id::valid_snake_key(t) || opendash_core::id::valid_package_id(t))
}

fn principal_str(principal: ExecutionPrincipal) -> &'static str {
    match principal {
        ExecutionPrincipal::Admin => "admin",
        ExecutionPrincipal::Editor => "editor",
        ExecutionPrincipal::Public => "public",
        ExecutionPrincipal::System => "system",
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn enqueue_plugin_job(
    db: &SqlitePool,
    plugin_id: &str,
    job_name: &str,
    idempotency_key: Option<&str>,
    payload_json: &str,
    principal: ExecutionPrincipal,
    delay_secs: i64,
    max_attempts: i64,
    now_iso: &str,
    available_iso: &str,
) -> ApiResult<(PluginJobRecord, bool)> {
    let clean_name = job_name.trim();
    if !valid_plugin_job_name(clean_name) {
        return Err(ApiError::bad_request(
            "Invalid plugin job_name (expected 2..=64 snake_case or kebab-case identifier).",
        ));
    }
    if payload_json.len() > MAX_PLUGIN_JOB_PAYLOAD_BYTES {
        return Err(ApiError::bad_request(
            "payload_too_large: Plugin job payload exceeds 256 KiB limit.",
        ));
    }
    if !(0..=MAX_PLUGIN_JOB_DELAY_SECS).contains(&delay_secs) {
        return Err(ApiError::bad_request(
            "Plugin job delay_secs must be between 0 and 86400 seconds.",
        ));
    }
    let clamped_max_attempts = max_attempts.clamp(1, 10);
    let clean_idem = match idempotency_key {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else if trimmed.chars().count() > 128 || trimmed.chars().any(|c| c.is_control()) {
                return Err(ApiError::bad_request(
                    "Plugin job idempotency_key must be at most 128 non-control characters.",
                ));
            } else {
                Some(trimmed.to_owned())
            }
        }
        None => None,
    };

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if let Some(ref key) = clean_idem
        && let Some(existing) = sqlx::query_as::<_, PluginJobRecord>(
            "SELECT * FROM plugin_jobs WHERE plugin_id = ? AND job_name = ? AND idempotency_key = ? LIMIT 1",
        )
        .bind(plugin_id)
        .bind(clean_name)
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?
    {
        tx.commit().await?;
        return Ok((existing, false));
    }

    let active_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM plugin_jobs WHERE plugin_id = ? AND status IN ('pending', 'running')",
    )
    .bind(plugin_id)
    .fetch_one(&mut *tx)
    .await?;
    if active_count >= MAX_ACTIVE_JOBS_PER_PLUGIN {
        return Err(ApiError::conflict(
            "quota_exceeded: maximum queued plugin jobs (1000) reached for this plugin.",
        ));
    }

    let job_id = crate::storage::settings::generate_translation_group_id("job");
    sqlx::query(
        "INSERT INTO plugin_jobs (id, plugin_id, job_name, idempotency_key, payload_json, enqueued_by_principal, status, attempts, max_attempts, available_at, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, 'pending', 0, ?, ?, ?, ?)",
    )
    .bind(&job_id)
    .bind(plugin_id)
    .bind(clean_name)
    .bind(clean_idem.as_deref())
    .bind(payload_json)
    .bind(principal_str(principal))
    .bind(clamped_max_attempts)
    .bind(available_iso)
    .bind(now_iso)
    .bind(now_iso)
    .execute(&mut *tx)
    .await?;

    let created = sqlx::query_as::<_, PluginJobRecord>("SELECT * FROM plugin_jobs WHERE id = ?")
        .bind(&job_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((created, true))
}

pub async fn get_plugin_job(
    db: &SqlitePool,
    plugin_id: &str,
    job_id: &str,
) -> ApiResult<Option<PluginJobRecord>> {
    Ok(sqlx::query_as::<_, PluginJobRecord>(
        "SELECT * FROM plugin_jobs WHERE plugin_id = ? AND id = ?",
    )
    .bind(plugin_id)
    .bind(job_id)
    .fetch_optional(db)
    .await?)
}

pub async fn list_plugin_jobs(
    db: &SqlitePool,
    plugin_id: &str,
    status_filter: Option<&str>,
    limit: i64,
) -> ApiResult<Option<Vec<PluginJobRecord>>> {
    let exists: Option<String> = sqlx::query_scalar("SELECT id FROM plugins WHERE id = ?")
        .bind(plugin_id)
        .fetch_optional(db)
        .await?;
    if exists.is_none() {
        return Ok(None);
    }
    let clamped_limit = limit.clamp(1, 50);
    let rows = match status_filter {
        Some(st) => {
            sqlx::query_as::<_, PluginJobRecord>(
                "SELECT * FROM plugin_jobs WHERE plugin_id = ? AND status = ?
                 ORDER BY CASE status WHEN 'running' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END, available_at DESC, created_at DESC
                 LIMIT ?",
            )
            .bind(plugin_id)
            .bind(st)
            .bind(clamped_limit)
            .fetch_all(db)
            .await?
        }
        None => {
            sqlx::query_as::<_, PluginJobRecord>(
                "SELECT * FROM plugin_jobs WHERE plugin_id = ?
                 ORDER BY CASE status WHEN 'running' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END, available_at DESC, created_at DESC
                 LIMIT ?",
            )
            .bind(plugin_id)
            .bind(clamped_limit)
            .fetch_all(db)
            .await?
        }
    };
    Ok(Some(rows))
}

pub async fn retry_plugin_job(
    db: &SqlitePool,
    plugin_id: &str,
    job_id: &str,
    now_iso: &str,
) -> ApiResult<PluginJobRecord> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let enabled: Option<bool> = sqlx::query_scalar("SELECT enabled = 1 FROM plugins WHERE id = ?")
        .bind(plugin_id)
        .fetch_optional(&mut *tx)
        .await?;
    match enabled {
        None => return Err(ApiError::not_found("Không tìm thấy plugin.")),
        Some(false) => return Err(ApiError::conflict("The plugin is disabled.")),
        Some(true) => {}
    }
    let current = sqlx::query_as::<_, PluginJobRecord>(
        "SELECT * FROM plugin_jobs WHERE plugin_id = ? AND id = ?",
    )
    .bind(plugin_id)
    .bind(job_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Plugin job not found."))?;
    if current.status == "running" {
        return Err(ApiError::conflict("Plugin job is currently running."));
    }
    sqlx::query(
        "UPDATE plugin_jobs
            SET status = 'pending',
                attempts = 0,
                available_at = ?,
                locked_at = NULL,
                last_error = NULL,
                updated_at = ?
          WHERE id = ? AND plugin_id = ?",
    )
    .bind(now_iso)
    .bind(now_iso)
    .bind(job_id)
    .bind(plugin_id)
    .execute(&mut *tx)
    .await?;
    let updated = sqlx::query_as::<_, PluginJobRecord>("SELECT * FROM plugin_jobs WHERE id = ?")
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn recover_interrupted_plugin_jobs_on_startup(db: &SqlitePool) -> ApiResult<u64> {
    let res = sqlx::query(
        "UPDATE plugin_jobs
            SET status = 'pending',
                locked_at = NULL,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE status = 'running'",
    )
    .execute(db)
    .await?;
    Ok(res.rows_affected())
}

pub async fn claim_next_due_plugin_job(
    db: &SqlitePool,
    now_iso: &str,
) -> ApiResult<Option<PluginJobRecord>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(mut job) = sqlx::query_as::<_, PluginJobRecord>(
        "SELECT j.*
           FROM plugin_jobs j
           JOIN plugins p ON p.id = j.plugin_id
          WHERE j.status = 'pending'
            AND j.available_at <= ?
            AND p.enabled = 1
          ORDER BY j.available_at ASC, j.created_at ASC, j.id ASC
          LIMIT 1",
    )
    .bind(now_iso)
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(None);
    };
    sqlx::query(
        "UPDATE plugin_jobs
            SET status = 'running', locked_at = ?, updated_at = ?
          WHERE id = ? AND status = 'pending'",
    )
    .bind(now_iso)
    .bind(now_iso)
    .bind(&job.id)
    .execute(&mut *tx)
    .await?;
    job.status = "running".into();
    job.locked_at = Some(now_iso.into());
    job.updated_at = now_iso.into();
    tx.commit().await?;
    Ok(Some(job))
}

pub async fn release_unrun_plugin_job(
    db: &SqlitePool,
    job_id: &str,
    now_iso: &str,
) -> ApiResult<()> {
    sqlx::query(
        "UPDATE plugin_jobs SET status = 'pending', locked_at = NULL, updated_at = ? WHERE id = ? AND status = 'running'",
    )
    .bind(now_iso)
    .bind(job_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn mark_plugin_job_succeeded(
    db: &SqlitePool,
    job_id: &str,
    now_iso: &str,
) -> ApiResult<()> {
    sqlx::query(
        "UPDATE plugin_jobs SET status = 'succeeded', locked_at = NULL, last_error = NULL, updated_at = ? WHERE id = ?",
    )
    .bind(now_iso)
    .bind(job_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn mark_plugin_job_failed(
    db: &SqlitePool,
    job_id: &str,
    err_msg: &str,
    next_attempts: i64,
    max_attempts: i64,
    next_available_iso: &str,
    now_iso: &str,
) -> ApiResult<()> {
    let next_status = if next_attempts < max_attempts {
        "pending"
    } else {
        "failed"
    };
    let clean_err = sanitize_plain_text(err_msg, 512);
    sqlx::query(
        "UPDATE plugin_jobs
            SET status = ?,
                attempts = ?,
                available_at = ?,
                locked_at = NULL,
                last_error = ?,
                updated_at = ?
          WHERE id = ?",
    )
    .bind(next_status)
    .bind(next_attempts)
    .bind(next_available_iso)
    .bind(clean_err)
    .bind(now_iso)
    .bind(job_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn cleanup_terminal_plugin_jobs(db: &SqlitePool, cutoff_iso: &str) -> ApiResult<u64> {
    let res = sqlx::query(
        "DELETE FROM plugin_jobs
          WHERE id IN (
              SELECT id FROM plugin_jobs
               WHERE status IN ('succeeded', 'failed') AND updated_at < ?
               ORDER BY updated_at ASC
               LIMIT 500
          )",
    )
    .bind(cutoff_iso)
    .execute(db)
    .await?;
    Ok(res.rows_affected())
}
