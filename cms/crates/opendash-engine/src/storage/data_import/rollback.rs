use std::collections::HashSet;

use opendash_core::import::{
    ImportExecutionSummary, ImportRollbackSummary, ImportWarningItem, ImportWarningSeverity,
    MAX_IMPORT_WARNINGS_STORED,
};
use serde_json::json;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};
use crate::storage::activity_logs::{NewActivityLog, insert_activity_log};
use crate::storage::taxonomy::MAX_CATEGORY_DEPTH;

use super::jobs::get_import_job_detail_in_conn;
use super::rollback_commerce::{
    check_commerce_entry_rollback_protection, rollback_standalone_variants,
};
use super::{
    DataImportJobDetailDto, ERR_JOB_VERSION_MISMATCH, ERR_ROLLBACK_CONFLICT, can_rollback_state,
    is_valid_import_job_id, missing_job_err, push_warn,
};

pub async fn rollback_import_job(
    db: &SqlitePool,
    id: &str,
    actor_user_id: Option<i64>,
    actor_label: &str,
    expected_version: i64,
    confirm: bool,
) -> ApiResult<DataImportJobDetailDto> {
    if !is_valid_import_job_id(id) {
        return Err(missing_job_err());
    }
    if !confirm {
        return Err(ApiError::conflict(ERR_ROLLBACK_CONFLICT));
    }

    let pre = load_and_validate_rollback_target(db, id, expected_version).await?;
    let mut ctx = RollbackCtx {
        summary: ImportRollbackSummary {
            media_retained_count: pre.media_count,
            ..ImportRollbackSummary::default()
        },
        warnings: pre.existing_warnings,
        warnings_total: 0,
    };
    ctx.warnings_total = pre
        .execution_summary
        .as_ref()
        .map_or(0, |s| s.warnings_count)
        .max(ctx.warnings.len());

    for chunk in pre.redirect_ids.chunks(200) {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        let ids_json = serde_json::to_string(chunk)?;
        let res = sqlx::query(
            "DELETE FROM manual_redirects WHERE id IN (SELECT value FROM json_each(?))",
        )
        .bind(ids_json)
        .execute(&mut *tx)
        .await?;
        ctx.summary.redirects_deleted += usize::try_from(res.rows_affected()).unwrap_or(0);
        tx.commit().await?;
    }

    let created_entry_set: HashSet<i64> = pre.entry_ids.iter().copied().collect();
    for chunk in pre.entry_ids.chunks(50) {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        for &entry_id in chunk {
            rollback_single_entry_in_tx(&mut tx, id, entry_id, &created_entry_set, &mut ctx)
                .await?;
        }
        tx.commit().await?;
    }

    rollback_standalone_variants(db, id, &mut ctx).await?;

    let mut remaining_terms = pre.term_ids;
    let mut skipped_terms: HashSet<i64> = HashSet::new();
    let max_passes = usize::try_from(MAX_CATEGORY_DEPTH + 4).unwrap_or(12);
    for _ in 0..max_passes {
        if remaining_terms.is_empty() {
            break;
        }
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        let mut next_remaining = Vec::new();
        let mut made_progress = false;
        for &term_id in &remaining_terms {
            match try_delete_term_in_tx(
                &mut tx,
                id,
                term_id,
                &remaining_terms,
                &mut skipped_terms,
                &mut ctx,
            )
            .await?
            {
                TermRollbackOutcome::Deleted | TermRollbackOutcome::Skipped => made_progress = true,
                TermRollbackOutcome::DeferToNextPass => next_remaining.push(term_id),
            }
        }
        tx.commit().await?;
        remaining_terms = next_remaining;
        if !made_progress {
            break;
        }
    }

    if !remaining_terms.is_empty() {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        for term_id in remaining_terms {
            record_rollback_skip(
                &mut tx,
                id,
                "term",
                term_id,
                "rollback_term_referenced",
                "Retained term because child terms or references remain.",
                &mut ctx,
            )
            .await?;
        }
        tx.commit().await?;
    }

    ctx.summary.warnings_count = ctx.warnings_total;
    ctx.warnings.truncate(MAX_IMPORT_WARNINGS_STORED);
    let summary = ctx.summary;
    let warnings = ctx.warnings;

    let detail = finalize_rollback_transaction(
        db,
        id,
        expected_version,
        &pre.execution_summary,
        &summary,
        &warnings,
    )
    .await?;

    let _ = insert_activity_log(
        db,
        &NewActivityLog {
            actor_type: "user".to_owned(),
            actor_user_id,
            actor_label: actor_label.to_owned(),
            token_id: None,
            token_prefix: None,
            channel: "admin_ui".to_owned(),
            category: "system".to_owned(),
            action: "data_import.rollback".to_owned(),
            target_type: Some("data_import_job".to_owned()),
            target_id: Some(id.to_owned()),
            target_title: Some(detail.original_filename.clone()),
            locale: Some(pre.target_locale),
            outcome: "ok".to_owned(),
            http_status: 200,
            ip_address: None,
            meta_json: serde_json::to_string(&summary).ok(),
        },
    )
    .await;

    crate::cache::SiteCacheEpoch::global().bump();
    Ok(detail)
}

struct RollbackPrecheck {
    target_locale: String,
    execution_summary: Option<ImportExecutionSummary>,
    existing_warnings: Vec<ImportWarningItem>,
    redirect_ids: Vec<i64>,
    entry_ids: Vec<i64>,
    term_ids: Vec<i64>,
    media_count: usize,
}

async fn load_and_validate_rollback_target(
    db: &SqlitePool,
    id: &str,
    expected_version: i64,
) -> ApiResult<RollbackPrecheck> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(i64, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT version, state, target_locale, summary_json, warnings_json
           FROM data_import_jobs
          WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((version, state, target_locale, summary_json, warnings_json)) = row else {
        return Err(missing_job_err());
    };
    let dummy_counts = opendash_core::import::RollbackCreatedCounts {
        redirects: 1,
        ..Default::default()
    };
    if !can_rollback_state(&state, &dummy_counts) {
        return Err(ApiError::conflict(ERR_ROLLBACK_CONFLICT));
    }
    if version != expected_version {
        return Err(ApiError::precondition_failed(ERR_JOB_VERSION_MISMATCH));
    }

    let redirect_ids = load_created_ids(&mut tx, id, "redirect", "target_redirect_id").await?;
    let entry_ids = load_created_ids(&mut tx, id, "entry", "target_entry_id").await?;
    let term_ids = load_created_ids(&mut tx, id, "term", "target_term_id").await?;
    let media_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM data_import_source_map WHERE created_by_job_id = ? AND source_entity_kind = 'media'",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(RollbackPrecheck {
        target_locale,
        execution_summary: summary_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<ImportExecutionSummary>(s).ok()),
        existing_warnings: serde_json::from_str(&warnings_json).unwrap_or_default(),
        redirect_ids,
        entry_ids,
        term_ids,
        media_count: usize::try_from(media_count).unwrap_or(0),
    })
}

pub(super) struct RollbackCtx {
    pub(super) summary: ImportRollbackSummary,
    pub(super) warnings: Vec<ImportWarningItem>,
    pub(super) warnings_total: usize,
}

async fn rollback_single_entry_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    entry_id: i64,
    created_entry_set: &HashSet<i64>,
    ctx: &mut RollbackCtx,
) -> ApiResult<()> {
    let last_job: Option<String> = sqlx::query_scalar(
        "SELECT last_job_id FROM data_import_source_map WHERE created_by_job_id = ? AND source_entity_kind = 'entry' AND target_entry_id = ?",
    )
    .bind(job_id)
    .bind(entry_id)
    .fetch_optional(&mut **tx)
    .await?
    .flatten();
    if last_job.as_deref().is_some_and(|lj| lj != job_id) {
        return record_rollback_skip(
            &mut **tx,
            job_id,
            "entry",
            entry_id,
            "rollback_entry_modified_by_later_job",
            "Retained entry modified by later import job.",
            ctx,
        )
        .await;
    }

    let in_reading: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM site_reading_settings WHERE homepage_page_id = ?1 OR posts_page_id = ?1)",
    )
    .bind(entry_id)
    .fetch_one(&mut **tx)
    .await?;
    if in_reading != 0 {
        return record_rollback_skip(
            &mut **tx,
            job_id,
            "entry",
            entry_id,
            "rollback_entry_in_reading_settings",
            "Retained entry assigned in Reading Settings.",
            ctx,
        )
        .await;
    }

    let in_menu: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM site_menu_items WHERE target_kind = 'entry' AND target_entry_id = ?)",
    )
    .bind(entry_id)
    .fetch_one(&mut **tx)
    .await?;
    if in_menu != 0 {
        return record_rollback_skip(
            &mut **tx,
            job_id,
            "entry",
            entry_id,
            "rollback_entry_in_menu",
            "Retained entry linked in Navigation Menus.",
            ctx,
        )
        .await;
    }

    let child_ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM content_entries WHERE parent_id = ?")
            .bind(entry_id)
            .fetch_all(&mut **tx)
            .await?;
    if child_ids.iter().any(|cid| !created_entry_set.contains(cid)) {
        return record_rollback_skip(
            &mut **tx,
            job_id,
            "entry",
            entry_id,
            "rollback_entry_has_external_children",
            "Retained entry referenced by non-imported children.",
            ctx,
        )
        .await;
    }

    if let Some((code, msg)) = check_commerce_entry_rollback_protection(&mut **tx, entry_id).await?
    {
        return record_rollback_skip(&mut **tx, job_id, "entry", entry_id, code, msg, ctx).await;
    }

    let live_ver: Option<i64> =
        sqlx::query_scalar("SELECT version FROM content_entries WHERE id = ?")
            .bind(entry_id)
            .fetch_optional(&mut **tx)
            .await?;
    let Some(version) = live_ver else {
        detach_source_map_row(&mut **tx, job_id, "target_entry_id", entry_id).await?;
        return Ok(());
    };

    sqlx::query("UPDATE content_entries SET parent_id = NULL WHERE parent_id = ?")
        .bind(entry_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM entry_redirects WHERE entry_id = ?")
        .bind(entry_id)
        .execute(&mut **tx)
        .await?;
    delete_route_history_for_target_in_tx(&mut **tx, "entry", entry_id).await?;
    sqlx::query(
        "DELETE FROM seo_public_media_refs WHERE source_kind = 'entry_seo' AND source_id = ?",
    )
    .bind(entry_id)
    .execute(&mut **tx)
    .await?;
    crate::storage::search::delete_entry_search_index_in_conn(&mut **tx, entry_id).await?;
    crate::storage::plugin_projections::delete_entry_projections_in_tx(tx, entry_id).await?;

    let deleted = sqlx::query("DELETE FROM content_entries WHERE id = ? AND version = ?")
        .bind(entry_id)
        .bind(version)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    if deleted == 1 {
        ctx.summary.entries_deleted += 1;
    }
    Ok(())
}

enum TermRollbackOutcome {
    Deleted,
    Skipped,
    DeferToNextPass,
}

async fn try_delete_term_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    term_id: i64,
    remaining_terms: &[i64],
    skipped_terms: &mut HashSet<i64>,
    ctx: &mut RollbackCtx,
) -> ApiResult<TermRollbackOutcome> {
    let exists: i64 =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM taxonomy_terms WHERE id = ?)")
            .bind(term_id)
            .fetch_one(&mut **tx)
            .await?;
    if exists == 0 {
        detach_source_map_row(&mut **tx, job_id, "target_term_id", term_id).await?;
        return Ok(TermRollbackOutcome::Deleted);
    }

    let referenced: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM entry_terms WHERE term_id = ?1)
             OR EXISTS(SELECT 1 FROM site_menu_items WHERE target_kind = 'term' AND target_term_id = ?1)
             OR EXISTS(SELECT 1 FROM taxonomy_definitions WHERE json_extract(settings_json, '$.default_term_id') = ?1)
             OR EXISTS(SELECT 1 FROM content_entries WHERE primary_category_term_id = ?1)",
    )
    .bind(term_id)
    .fetch_one(&mut **tx)
    .await?;
    if referenced != 0 {
        skipped_terms.insert(term_id);
        record_rollback_skip(
            &mut **tx,
            job_id,
            "term",
            term_id,
            "rollback_term_referenced",
            "Retained term referenced by entries or site settings.",
            ctx,
        )
        .await?;
        return Ok(TermRollbackOutcome::Skipped);
    }

    let child_ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM taxonomy_terms WHERE parent_id = ?")
            .bind(term_id)
            .fetch_all(&mut **tx)
            .await?;
    if !child_ids.is_empty() {
        if child_ids
            .iter()
            .any(|cid| !skipped_terms.contains(cid) && remaining_terms.contains(cid))
        {
            return Ok(TermRollbackOutcome::DeferToNextPass);
        }
        skipped_terms.insert(term_id);
        record_rollback_skip(
            &mut **tx,
            job_id,
            "term",
            term_id,
            "rollback_term_referenced",
            "Retained term referenced by retained child terms.",
            ctx,
        )
        .await?;
        return Ok(TermRollbackOutcome::Skipped);
    }

    sqlx::query(
        "DELETE FROM seo_public_media_refs WHERE source_kind = 'term_seo' AND source_id = ?",
    )
    .bind(term_id)
    .execute(&mut **tx)
    .await?;
    delete_route_history_for_target_in_tx(&mut **tx, "term", term_id).await?;
    sqlx::query("DELETE FROM taxonomy_terms WHERE id = ?")
        .bind(term_id)
        .execute(&mut **tx)
        .await?;
    ctx.summary.terms_deleted += 1;
    Ok(TermRollbackOutcome::Deleted)
}

async fn record_rollback_skip(
    conn: &mut SqliteConnection,
    job_id: &str,
    kind: &str,
    target_id: i64,
    code: &str,
    msg: &str,
    ctx: &mut RollbackCtx,
) -> ApiResult<()> {
    let col = if kind == "entry" {
        ctx.summary.entries_skipped_protected += 1;
        sqlx::query(
            "UPDATE data_import_source_map SET created_by_job_id = NULL WHERE created_by_job_id = ? AND target_variant_id IN (SELECT id FROM commerce_variants WHERE entry_id = ?)",
        )
        .bind(job_id)
        .bind(target_id)
        .execute(&mut *conn)
        .await?;
        "target_entry_id"
    } else {
        ctx.summary.terms_skipped_referenced += 1;
        "target_term_id"
    };
    detach_source_map_row(conn, job_id, col, target_id).await?;
    let ext = format!("{kind}:{target_id}");
    push_warn(
        &mut ctx.warnings,
        &mut ctx.warnings_total,
        code,
        ImportWarningSeverity::Warning,
        Some(&ext),
        format!("{msg} (#{target_id})"),
    );
    Ok(())
}

async fn detach_source_map_row(
    conn: &mut SqliteConnection,
    job_id: &str,
    target_col: &str,
    target_id: i64,
) -> ApiResult<()> {
    let sql = format!(
        "UPDATE data_import_source_map SET created_by_job_id = NULL WHERE created_by_job_id = ? AND {target_col} = ?"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(job_id)
        .bind(target_id)
        .execute(conn)
        .await?;
    Ok(())
}

async fn load_created_ids(
    conn: &mut SqliteConnection,
    job_id: &str,
    entity_kind: &str,
    target_col: &str,
) -> ApiResult<Vec<i64>> {
    let sql = format!(
        "SELECT {target_col} FROM data_import_source_map WHERE created_by_job_id = ? AND source_entity_kind = ? AND {target_col} IS NOT NULL"
    );
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(job_id)
        .bind(entity_kind)
        .fetch_all(conn)
        .await?)
}

async fn delete_route_history_for_target_in_tx(
    conn: &mut SqliteConnection,
    kind: &str,
    id: i64,
) -> ApiResult<()> {
    sqlx::query(
        "DELETE FROM permalink_route_claims WHERE target_kind = ? AND target_id = CAST(? AS TEXT)",
    )
    .bind(kind)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "DELETE FROM permalink_route_redirects WHERE target_kind = ? AND target_id = CAST(? AS TEXT)",
    )
    .bind(kind)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

async fn finalize_rollback_transaction(
    db: &SqlitePool,
    id: &str,
    expected_version: i64,
    exec_summary: &Option<ImportExecutionSummary>,
    rollback_summary: &ImportRollbackSummary,
    warnings: &[ImportWarningItem],
) -> ApiResult<DataImportJobDetailDto> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query(
        "UPDATE data_import_source_map SET created_by_job_id = NULL WHERE created_by_job_id = ? AND source_entity_kind = 'media'",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;

    let summary_json = serde_json::to_string(&json!({
        "execution_summary": exec_summary,
        "rollback_summary": rollback_summary,
    }))?;
    let warnings_json = serde_json::to_string(warnings)?;

    let res = sqlx::query(
        "UPDATE data_import_jobs
            SET state = 'rolled_back',
                summary_json = ?,
                warnings_json = ?,
                rolled_back_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                version = version + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ? AND version = ? AND state IN ('succeeded', 'failed', 'cancelled', 'interrupted')",
    )
    .bind(&summary_json)
    .bind(&warnings_json)
    .bind(id)
    .bind(expected_version)
    .execute(&mut *tx)
    .await?;

    if res.rows_affected() == 0 {
        return Err(ApiError::precondition_failed(ERR_JOB_VERSION_MISMATCH));
    }
    let detail = get_import_job_detail_in_conn(&mut tx, id).await?;
    tx.commit().await?;
    Ok(detail)
}
