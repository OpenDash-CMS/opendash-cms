use std::collections::HashMap;

use opendash_core::import::{
    ImportExecutionSummary, ImportPhase, ImportProgressSnapshot, ImportWarningItem,
    RollbackCreatedCounts, WxrRunOptions,
};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};
use crate::storage::settings::{get_default_locale_code_in_conn, list_enabled_locales_in_conn};

use super::{
    DataImportJobDetailDto, DataImportJobListItemDto, DataImportListResponseDto,
    DataImportLocaleDto, ERR_JOB_ALREADY_RUNNING, ERR_JOB_INVALID_STATE, ERR_JOB_VERSION_MISMATCH,
    ERR_LOCALE_UNAVAILABLE, ERR_STAGED_QUOTA_EXCEEDED, MAX_LIST_IMPORT_JOBS,
    MAX_RECENT_IMPORT_JOBS, MAX_STAGED_IMPORT_JOBS, QueuedImportExecutionRow, RawImportJobRow,
    STALE_STAGED_HOURS, StagedJobCreateInput, build_detail_dto, db_unique_violation,
    detail_to_list_item, is_valid_import_job_id, missing_job_err, source_map,
};

const SELECT_JOB_COLUMNS: &str = "
    id, source_kind, source_scope, target_locale, version, state,
    original_filename, file_bytes, options_json, preflight_json,
    progress_json, summary_json, warnings_json, error_code, error_message,
    created_at, started_at, finished_at, rolled_back_at
";

pub async fn insert_staged_job(
    db: &SqlitePool,
    input: &StagedJobCreateInput,
) -> ApiResult<(DataImportJobDetailDto, Vec<String>)> {
    if !is_valid_import_job_id(&input.id) {
        return Err(missing_job_err());
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;

    let enabled_locales = list_enabled_locales_in_conn(&mut tx).await?;
    if !enabled_locales
        .iter()
        .any(|l| l.code == input.target_locale)
    {
        return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
    }

    let stale_window = format!("-{STALE_STAGED_HOURS} hours");
    let stale_paths: Vec<String> = sqlx::query_scalar(
        "SELECT staged_rel_path
           FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)
            AND staged_rel_path IS NOT NULL",
    )
    .bind(&stale_window)
    .fetch_all(&mut *tx)
    .await?;

    sqlx::query(
        "DELETE FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)",
    )
    .bind(&stale_window)
    .execute(&mut *tx)
    .await?;

    let staged_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM data_import_jobs WHERE state = 'staged'")
            .fetch_one(&mut *tx)
            .await?;
    if staged_count >= MAX_STAGED_IMPORT_JOBS {
        return Err(ApiError::too_many_requests(ERR_STAGED_QUOTA_EXCEEDED));
    }

    let default_options_json = serde_json::to_string(&WxrRunOptions::default())?;
    let preflight_json = serde_json::to_string(&input.preflight)?;
    let progress = ImportProgressSnapshot {
        phase: ImportPhase::Queued,
        terms_done: 0,
        terms_total: input.preflight.counts.categories + input.preflight.counts.tags,
        entries_done: 0,
        entries_total: input.preflight.counts.posts + input.preflight.counts.pages,
        media_downloaded: 0,
        media_reused: 0,
        redirects_created: 0,
        warnings_count: input.preflight.total_warnings,
    };
    let progress_json = serde_json::to_string(&progress)?;
    let warnings_json = serde_json::to_string(&input.preflight.warnings)?;

    sqlx::query(
        "INSERT INTO data_import_jobs (
            id, source_kind, source_scope, target_locale, actor_user_id,
            state, version, original_filename, file_sha256, file_bytes,
            staged_rel_path, options_json, preflight_json, progress_json, warnings_json
        ) VALUES (?, ?, ?, ?, ?, 'staged', 1, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&input.id)
    .bind(&input.source_kind)
    .bind(&input.source_scope)
    .bind(&input.target_locale)
    .bind(input.actor_user_id)
    .bind(&input.original_filename)
    .bind(&input.file_sha256)
    .bind(input.file_bytes)
    .bind(&input.staged_rel_path)
    .bind(&default_options_json)
    .bind(&preflight_json)
    .bind(&progress_json)
    .bind(&warnings_json)
    .execute(&mut *tx)
    .await?;

    let detail = get_import_job_detail_in_conn(&mut tx, &input.id).await?;
    tx.commit().await?;
    Ok((detail, stale_paths))
}

pub(crate) async fn get_import_job_detail_in_conn(
    conn: &mut SqliteConnection,
    id: &str,
) -> ApiResult<DataImportJobDetailDto> {
    if !is_valid_import_job_id(id) {
        return Err(missing_job_err());
    }
    let sql = format!("SELECT {SELECT_JOB_COLUMNS} FROM data_import_jobs WHERE id = ?");
    let row: RawImportJobRow = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(missing_job_err)?;
    let counts = source_map::count_created_entities_for_job_in_conn(&mut *conn, id).await?;
    build_detail_dto(row, counts)
}

pub async fn get_import_job_detail(db: &SqlitePool, id: &str) -> ApiResult<DataImportJobDetailDto> {
    let mut conn = db.acquire().await?;
    get_import_job_detail_in_conn(&mut conn, id).await
}

pub async fn list_import_jobs(db: &SqlitePool) -> ApiResult<DataImportListResponseDto> {
    let mut conn = db.acquire().await?;
    let default_locale = get_default_locale_code_in_conn(&mut conn).await?;
    let enabled_locales = list_enabled_locales_in_conn(&mut conn)
        .await?
        .into_iter()
        .map(|l| DataImportLocaleDto {
            code: l.code,
            label: l.label,
            bcp47_tag: l.bcp47_tag,
            is_default: l.is_default,
        })
        .collect();

    let sql = format!(
        "SELECT {SELECT_JOB_COLUMNS}
           FROM data_import_jobs
          ORDER BY
            CASE WHEN state IN ('queued', 'running') THEN 0 ELSE 1 END ASC,
            created_at DESC,
            id DESC
          LIMIT ?"
    );
    let rows: Vec<RawImportJobRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(MAX_LIST_IMPORT_JOBS + 1)
        .fetch_all(&mut *conn)
        .await?;

    let job_ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    let counts_map: HashMap<String, RollbackCreatedCounts> =
        source_map::count_created_entities_for_jobs_in_conn(&mut conn, &job_ids).await?;

    let mut active_job: Option<DataImportJobListItemDto> = None;
    let mut recent_jobs: Vec<DataImportJobListItemDto> = Vec::new();
    for row in rows {
        let counts = counts_map.get(&row.id).cloned().unwrap_or_default();
        let detail = build_detail_dto(row, counts)?;
        let item = detail_to_list_item(detail);
        if matches!(item.state.as_str(), "queued" | "running") && active_job.is_none() {
            active_job = Some(item);
        } else if recent_jobs.len() < usize::try_from(MAX_LIST_IMPORT_JOBS).unwrap_or(50) {
            recent_jobs.push(item);
        }
    }

    Ok(DataImportListResponseDto {
        active_job,
        recent_jobs,
        default_locale,
        enabled_locales,
    })
}

pub async fn start_import_job_cas(
    db: &SqlitePool,
    id: &str,
    expected_version: i64,
    options: &WxrRunOptions,
) -> ApiResult<DataImportJobDetailDto> {
    if !is_valid_import_job_id(id) {
        return Err(missing_job_err());
    }
    let options_json = serde_json::to_string(options)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;

    let current: Option<(i64, String, String, Option<String>)> = sqlx::query_as(
        "SELECT version, state, target_locale, staged_rel_path
           FROM data_import_jobs
          WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((ver, state, target_locale, staged_rel_path)) = current else {
        return Err(missing_job_err());
    };
    if ver != expected_version {
        return Err(ApiError::precondition_failed(ERR_JOB_VERSION_MISMATCH));
    }
    if state != "staged" {
        return Err(ApiError::conflict(ERR_JOB_INVALID_STATE));
    }
    if staged_rel_path.is_none() {
        return Err(ApiError::conflict(super::ERR_STAGED_FILE_MISSING));
    }

    let enabled_locales = list_enabled_locales_in_conn(&mut tx).await?;
    if !enabled_locales.iter().any(|l| l.code == target_locale) {
        return Err(ApiError::unprocessable(ERR_LOCALE_UNAVAILABLE));
    }

    let active_exists: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM data_import_jobs WHERE state IN ('queued', 'running'))",
    )
    .fetch_one(&mut *tx)
    .await?;
    if active_exists != 0 {
        return Err(ApiError::conflict(ERR_JOB_ALREADY_RUNNING));
    }

    let update_res = sqlx::query(
        "UPDATE data_import_jobs
            SET state = 'queued',
                options_json = ?,
                cancel_requested = 0,
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ? AND version = ? AND state = 'staged'",
    )
    .bind(&options_json)
    .bind(id)
    .bind(expected_version)
    .execute(&mut *tx)
    .await;

    match update_res {
        Err(ref err) if db_unique_violation(err) => {
            return Err(ApiError::conflict(ERR_JOB_ALREADY_RUNNING));
        }
        Err(err) => return Err(err.into()),
        Ok(res) if res.rows_affected() == 0 => {
            return Err(ApiError::precondition_failed(ERR_JOB_VERSION_MISMATCH));
        }
        Ok(_) => {}
    }

    let detail = get_import_job_detail_in_conn(&mut tx, id).await?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn claim_next_queued_import_job(
    db: &SqlitePool,
) -> ApiResult<Option<QueuedImportExecutionRow>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let running: i64 =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM data_import_jobs WHERE state = 'running')")
            .fetch_one(&mut *tx)
            .await?;
    if running != 0 {
        return Ok(None);
    }

    let row: Option<(
        String,
        String,
        String,
        String,
        Option<i64>,
        String,
        Option<String>,
        String,
        String,
        String,
        i64,
    )> = sqlx::query_as(
        "SELECT id, source_kind, source_scope, target_locale, actor_user_id,
                file_sha256, staged_rel_path, options_json, progress_json,
                warnings_json, version
           FROM data_import_jobs
          WHERE state = 'queued'
          ORDER BY created_at ASC, id ASC
          LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some((
        id,
        source_kind,
        source_scope,
        target_locale,
        actor_user_id,
        file_sha256,
        staged_rel_path,
        options_json,
        progress_json,
        warnings_json,
        version,
    )) = row
    else {
        return Ok(None);
    };

    let mut progress: ImportProgressSnapshot =
        serde_json::from_str(&progress_json).unwrap_or_default();
    progress.phase = ImportPhase::Terms;
    let next_progress_json = serde_json::to_string(&progress)?;

    sqlx::query(
        "UPDATE data_import_jobs
            SET state = 'running',
                progress_json = ?,
                started_at = COALESCE(started_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ? AND version = ? AND state = 'queued'",
    )
    .bind(&next_progress_json)
    .bind(&id)
    .bind(version)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let options: WxrRunOptions = serde_json::from_str(&options_json).unwrap_or_default();
    let warnings: Vec<ImportWarningItem> = serde_json::from_str(&warnings_json).unwrap_or_default();
    let initial_warnings_total = progress.warnings_count.max(warnings.len());

    Ok(Some(QueuedImportExecutionRow {
        id,
        source_kind,
        source_scope,
        target_locale,
        actor_user_id,
        file_sha256,
        staged_rel_path: staged_rel_path.unwrap_or_default(),
        options,
        warnings,
        initial_warnings_total,
        version: version + 1,
    }))
}

pub async fn is_import_job_cancel_requested(db: &SqlitePool, id: &str) -> ApiResult<bool> {
    let flag: Option<i64> =
        sqlx::query_scalar("SELECT cancel_requested FROM data_import_jobs WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?;
    Ok(flag.unwrap_or(0) != 0)
}

pub async fn update_running_progress(
    db: &SqlitePool,
    id: &str,
    progress: &ImportProgressSnapshot,
    warnings: &[ImportWarningItem],
) -> ApiResult<()> {
    let progress_json = serde_json::to_string(progress)?;
    let warnings_json = serde_json::to_string(warnings)?;
    sqlx::query(
        "UPDATE data_import_jobs
            SET progress_json = ?,
                warnings_json = ?,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ? AND state = 'running'",
    )
    .bind(&progress_json)
    .bind(&warnings_json)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn finish_import_job(
    db: &SqlitePool,
    id: &str,
    terminal_state: &str,
    summary: Option<&ImportExecutionSummary>,
    progress: &ImportProgressSnapshot,
    warnings: &[ImportWarningItem],
    error_code: Option<&str>,
    error_message: Option<&str>,
) -> ApiResult<Option<String>> {
    let progress_json = serde_json::to_string(progress)?;
    let summary_json = summary.map(serde_json::to_string).transpose()?;
    let warnings_json = serde_json::to_string(warnings)?;

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let prev_staged: Option<String> =
        sqlx::query_scalar("SELECT staged_rel_path FROM data_import_jobs WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();

    sqlx::query(
        "UPDATE data_import_jobs
            SET state = ?,
                staged_rel_path = NULL,
                progress_json = ?,
                summary_json = COALESCE(?, summary_json),
                warnings_json = ?,
                error_code = ?,
                error_message = ?,
                finished_at = COALESCE(finished_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?",
    )
    .bind(terminal_state)
    .bind(&progress_json)
    .bind(summary_json.as_deref())
    .bind(&warnings_json)
    .bind(error_code)
    .bind(error_message)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    prune_old_terminal_jobs_in_tx(&mut tx).await?;
    tx.commit().await?;
    Ok(prev_staged)
}

pub async fn request_cancel_import_job(
    db: &SqlitePool,
    id: &str,
    expected_version: Option<i64>,
) -> ApiResult<(DataImportJobDetailDto, Option<String>)> {
    if !is_valid_import_job_id(id) {
        return Err(missing_job_err());
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(i64, String, Option<String>)> =
        sqlx::query_as("SELECT version, state, staged_rel_path FROM data_import_jobs WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((ver, state, staged_rel_path)) = row else {
        return Err(missing_job_err());
    };
    if let Some(exp) = expected_version
        && exp != ver
    {
        return Err(ApiError::precondition_failed(ERR_JOB_VERSION_MISMATCH));
    }

    let cleanup_path = match state.as_str() {
        "staged" | "queued" => {
            sqlx::query(
                "UPDATE data_import_jobs
                    SET state = 'cancelled',
                        cancel_requested = 1,
                        staged_rel_path = NULL,
                        finished_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                        version = version + 1,
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                  WHERE id = ? AND version = ?",
            )
            .bind(id)
            .bind(ver)
            .execute(&mut *tx)
            .await?;
            staged_rel_path
        }
        "running" => {
            sqlx::query(
                "UPDATE data_import_jobs
                    SET cancel_requested = 1,
                        version = version + 1,
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                  WHERE id = ? AND version = ?",
            )
            .bind(id)
            .bind(ver)
            .execute(&mut *tx)
            .await?;
            None
        }
        _ => return Err(ApiError::conflict(ERR_JOB_INVALID_STATE)),
    };

    let detail = get_import_job_detail_in_conn(&mut tx, id).await?;
    tx.commit().await?;
    Ok((detail, cleanup_path))
}

pub async fn recover_interrupted_imports(db: &SqlitePool) -> ApiResult<(usize, Vec<String>)> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let interrupted = sqlx::query(
        "UPDATE data_import_jobs
            SET state = 'interrupted',
                staged_rel_path = NULL,
                error_code = COALESCE(error_code, 'import.interrupted'),
                error_message = COALESCE(error_message, 'Tiến trình import bị gián đoạn khi khởi động lại.'),
                finished_at = COALESCE(finished_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE state IN ('queued', 'running')",
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();

    let stale_window = format!("-{STALE_STAGED_HOURS} hours");
    sqlx::query(
        "DELETE FROM data_import_jobs
          WHERE state = 'staged'
            AND created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?)",
    )
    .bind(&stale_window)
    .execute(&mut *tx)
    .await?;

    let retained_staged: Vec<String> = sqlx::query_scalar(
        "SELECT staged_rel_path
           FROM data_import_jobs
          WHERE state = 'staged' AND staged_rel_path IS NOT NULL",
    )
    .fetch_all(&mut *tx)
    .await?;

    prune_old_terminal_jobs_in_tx(&mut tx).await?;
    tx.commit().await?;
    Ok((usize::try_from(interrupted).unwrap_or(0), retained_staged))
}

async fn prune_old_terminal_jobs_in_tx(conn: &mut SqliteConnection) -> ApiResult<()> {
    sqlx::query(
        "DELETE FROM data_import_jobs
          WHERE state IN ('succeeded', 'failed', 'cancelled', 'interrupted', 'rolled_back')
            AND id NOT IN (
                SELECT id
                  FROM data_import_jobs
                 WHERE state IN ('succeeded', 'failed', 'cancelled', 'interrupted', 'rolled_back')
                 ORDER BY COALESCE(finished_at, created_at) DESC, id DESC
                 LIMIT ?
            )",
    )
    .bind(MAX_RECENT_IMPORT_JOBS)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
