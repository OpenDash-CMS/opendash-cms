use std::collections::BTreeMap;

use opendash_core::commerce::CurrencyConfig;
use opendash_core::content::EffectiveContentSchema;
use opendash_core::import::{
    CommercePreflightReport, CommerceRunOptions, ImportPhase, ImportProgressSnapshot,
    ImportWarningItem, MAX_IMPORT_WARNINGS_STORED, WxrPreflightReport, WxrRunOptions,
};
use serde_json::Value;
use sqlx::{SqlitePool, Transaction};

use crate::error::{ApiError, ApiResult};
use crate::storage::settings::list_enabled_locales_in_conn;

use super::commerce_preflight::is_commerce_import_ready_in_conn;
use super::commerce_write::PreparedCommerceProduct;
use super::{
    DataImportJobDetailDto, ERR_COMMERCE_DISABLED, ERR_CURRENCY_CHANGED, ERR_JOB_ALREADY_RUNNING,
    ERR_JOB_INVALID_STATE, ERR_JOB_VERSION_MISMATCH, ERR_LOCALE_UNAVAILABLE,
    ERR_STAGED_QUOTA_EXCEEDED, ERR_START_OPTIONS_MISMATCH, MAX_STAGED_IMPORT_JOBS,
    STALE_STAGED_HOURS, db_unique_violation, is_valid_import_job_id,
    jobs::get_import_job_detail_in_conn, missing_job_err,
};

#[derive(Debug, Clone)]
pub enum StagedPreflightPayload<'a> {
    Wxr(&'a WxrPreflightReport),
    Commerce(&'a CommercePreflightReport),
}

#[derive(Debug, Clone)]
pub struct StagedCommerceJobCreateInput {
    pub id: String,
    pub source_kind: String,
    pub source_scope: String,
    pub target_locale: String,
    pub actor_user_id: Option<i64>,
    pub original_filename: String,
    pub file_sha256: String,
    pub file_bytes: i64,
    pub staged_rel_path: String,
    pub preflight: CommercePreflightReport,
}

#[derive(Debug, Clone)]
pub enum JobRunOptionsPayload<'a> {
    Wxr(&'a WxrRunOptions),
    Commerce(&'a CommerceRunOptions),
}

#[derive(Debug, Clone)]
pub enum QueuedRunOptions {
    Wxr(WxrRunOptions),
    Commerce {
        options: CommerceRunOptions,
        staged_currency: Option<CurrencyConfig>,
    },
}

pub async fn insert_staged_import_payload(
    db: &SqlitePool,
    id: &str,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    actor_user_id: Option<i64>,
    original_filename: &str,
    file_sha256: &str,
    file_bytes: i64,
    staged_rel_path: &str,
    payload: StagedPreflightPayload<'_>,
) -> ApiResult<(DataImportJobDetailDto, Vec<String>)> {
    if !is_valid_import_job_id(id) {
        return Err(missing_job_err());
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;

    let enabled_locales = list_enabled_locales_in_conn(&mut tx).await?;
    if !enabled_locales.iter().any(|l| l.code == target_locale) {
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

    let (options_json, preflight_json, progress, warnings) = match payload {
        StagedPreflightPayload::Wxr(report) => {
            let p = ImportProgressSnapshot {
                phase: ImportPhase::Queued,
                terms_done: 0,
                terms_total: report.counts.categories + report.counts.tags,
                entries_done: 0,
                entries_total: report.counts.posts + report.counts.pages,
                media_downloaded: 0,
                media_reused: 0,
                redirects_created: 0,
                warnings_count: report.total_warnings,
            };
            (
                serde_json::to_string(&WxrRunOptions::default())?,
                serde_json::to_string(report)?,
                p,
                report.warnings.clone(),
            )
        }
        StagedPreflightPayload::Commerce(report) => {
            let p = ImportProgressSnapshot {
                phase: ImportPhase::Queued,
                terms_done: 0,
                terms_total: report.counts.categories + report.counts.tags,
                entries_done: 0,
                entries_total: report.counts.products,
                media_downloaded: 0,
                media_reused: 0,
                redirects_created: 0,
                warnings_count: report.total_warnings,
            };
            (
                serde_json::to_string(&CommerceRunOptions::default())?,
                serde_json::to_string(report)?,
                p,
                report.warnings.clone(),
            )
        }
    };

    let progress_json = serde_json::to_string(&progress)?;
    let mut stored_warnings = warnings;
    stored_warnings.truncate(MAX_IMPORT_WARNINGS_STORED);
    let warnings_json = serde_json::to_string(&stored_warnings)?;

    sqlx::query(
        "INSERT INTO data_import_jobs (
            id, source_kind, source_scope, target_locale, actor_user_id,
            state, version, original_filename, file_sha256, file_bytes,
            staged_rel_path, options_json, preflight_json, progress_json, warnings_json
        ) VALUES (?, ?, ?, ?, ?, 'staged', 1, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(source_kind)
    .bind(source_scope)
    .bind(target_locale)
    .bind(actor_user_id)
    .bind(original_filename)
    .bind(file_sha256)
    .bind(file_bytes)
    .bind(staged_rel_path)
    .bind(&options_json)
    .bind(&preflight_json)
    .bind(&progress_json)
    .bind(&warnings_json)
    .execute(&mut *tx)
    .await?;

    let detail = get_import_job_detail_in_conn(&mut tx, id).await?;
    tx.commit().await?;
    Ok((detail, stale_paths))
}

pub async fn insert_staged_commerce_job(
    db: &SqlitePool,
    input: &StagedCommerceJobCreateInput,
) -> ApiResult<(DataImportJobDetailDto, Vec<String>)> {
    insert_staged_import_payload(
        db,
        &input.id,
        &input.source_kind,
        &input.source_scope,
        &input.target_locale,
        input.actor_user_id,
        &input.original_filename,
        &input.file_sha256,
        input.file_bytes,
        &input.staged_rel_path,
        StagedPreflightPayload::Commerce(&input.preflight),
    )
    .await
}

pub async fn start_import_job_generic_cas(
    db: &SqlitePool,
    id: &str,
    expected_version: i64,
    options: Option<WxrRunOptions>,
    commerce_options: Option<CommerceRunOptions>,
) -> ApiResult<DataImportJobDetailDto> {
    if !is_valid_import_job_id(id) {
        return Err(missing_job_err());
    }
    if options.is_some() && commerce_options.is_some() {
        return Err(ApiError::unprocessable(ERR_START_OPTIONS_MISMATCH));
    }

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let current: Option<(i64, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT version, state, source_kind, target_locale, staged_rel_path, preflight_json
           FROM data_import_jobs
          WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((ver, state, source_kind, target_locale, staged_rel_path, preflight_json)) = current
    else {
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

    let options_json = if source_kind == "wordpress_wxr" {
        if commerce_options.is_some() {
            return Err(ApiError::unprocessable(ERR_START_OPTIONS_MISMATCH));
        }
        serde_json::to_string(&options.unwrap_or_default())?
    } else if matches!(
        source_kind.as_str(),
        "woocommerce_csv" | "shopee_export" | "shopify_csv"
    ) {
        if options.is_some() {
            return Err(ApiError::unprocessable(ERR_START_OPTIONS_MISMATCH));
        }
        if !is_commerce_import_ready_in_conn(&mut tx).await? {
            return Err(ApiError::conflict(ERR_COMMERCE_DISABLED));
        }
        let staged_currency = serde_json::from_str::<CommercePreflightReport>(&preflight_json)
            .ok()
            .map(|p| p.currency);
        let (live_settings, _) =
            crate::storage::settings::get_commerce_settings_in_conn(&mut tx).await?;
        if let Some(staged_curr) = staged_currency
            && (staged_curr.code != live_settings.currency.code
                || staged_curr.decimal_digits != live_settings.currency.decimal_digits)
        {
            return Err(ApiError::conflict(ERR_CURRENCY_CHANGED));
        }
        serde_json::to_string(&commerce_options.unwrap_or_default())?
    } else {
        return Err(ApiError::conflict(ERR_JOB_INVALID_STATE));
    };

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

pub(crate) fn decode_queued_run_options(
    source_kind: &str,
    options_json: &str,
    preflight_json: &str,
) -> QueuedRunOptions {
    if source_kind == "wordpress_wxr" {
        QueuedRunOptions::Wxr(serde_json::from_str(options_json).unwrap_or_default())
    } else {
        let options: CommerceRunOptions = serde_json::from_str(options_json).unwrap_or_default();
        let staged_currency = serde_json::from_str::<CommercePreflightReport>(preflight_json)
            .ok()
            .map(|p| p.currency);
        QueuedRunOptions::Commerce {
            options,
            staged_currency,
        }
    }
}

pub(crate) fn parse_warnings_slice(raw: &str) -> Vec<ImportWarningItem> {
    serde_json::from_str(raw).unwrap_or_default()
}

pub(super) async fn sync_product_refs(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    entry_id: i64,
    schema: &EffectiveContentSchema,
    values: &BTreeMap<String, Value>,
    prev_body: Option<&str>,
) -> ApiResult<()> {
    crate::storage::entries::sync_entry_body_refs_in_conn(
        &mut **tx,
        entry_id,
        schema,
        values,
        prev_body,
        opendash_core::content::FieldRole::Admin,
        true,
    )
    .await?;
    crate::storage::entries::sync_entry_field_media_refs_in_conn(
        &mut **tx, entry_id, schema, values,
    )
    .await
}

pub(super) fn apply_product_values(
    values: &mut BTreeMap<String, Value>,
    schema: &EffectiveContentSchema,
    item: &PreparedCommerceProduct<'_>,
    cover_media_id: Option<&str>,
) {
    if schema.effective_fields.contains_key("body") {
        values.insert(
            "body".to_owned(),
            Value::String(item.rewritten_body_html.clone()),
        );
    }
    if schema.effective_fields.contains_key("excerpt") {
        if item.product.excerpt.is_empty() {
            values.remove("excerpt");
        } else {
            values.insert(
                "excerpt".to_owned(),
                Value::String(item.product.excerpt.clone()),
            );
        }
    }
    if let Some(mid) = cover_media_id
        && schema.effective_fields.contains_key("featured_image")
    {
        values.insert("featured_image".to_owned(), Value::String(mid.to_owned()));
    }
}
