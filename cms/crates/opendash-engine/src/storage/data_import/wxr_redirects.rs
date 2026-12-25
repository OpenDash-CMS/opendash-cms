use std::collections::HashSet;

use opendash_core::import::{ImportExecutionSummary, ImportWarningItem, ImportWarningSeverity};
use opendash_core::redirects::MAX_MANUAL_REDIRECTS_TOTAL;
use sqlx::Transaction;

use crate::error::ApiResult;
use crate::storage::redirects::{load_graph_state_in_conn, resolve_site_origin_in_conn};

use super::push_warn;
use super::source_map::{SourceMapTarget, redirect_external_id, upsert_source_map_in_tx};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply_chunk_redirects_in_tx(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    job_id: &str,
    source_scope: &str,
    target_locale: &str,
    candidates: &[(i64, String, String)],
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
) -> ApiResult<()> {
    let origin_opt = resolve_site_origin_in_conn(&mut **tx, None)
        .await
        .map_err(|_| crate::error::ApiError::not_found(super::ERR_JOB_NOT_FOUND))?;
    let eff_origin = origin_opt.as_deref();
    let mut graph = load_graph_state_in_conn(&mut **tx, None, eff_origin)
        .await
        .map_err(|_| crate::error::ApiError::not_found(super::ERR_JOB_NOT_FOUND))?;

    let mut total_redirects: usize =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM manual_redirects")
            .fetch_one(&mut **tx)
            .await?
            .try_into()
            .unwrap_or(0);
    let existing_sources: HashSet<String> =
        sqlx::query_scalar::<_, String>("SELECT source_path FROM manual_redirects")
            .fetch_all(&mut **tx)
            .await?
            .into_iter()
            .collect();

    let paths: Vec<String> = candidates.iter().map(|(_, _, p)| p.clone()).collect();
    let live_claims =
        crate::storage::permalinks::find_live_claim_kinds_for_paths_in_conn(&mut **tx, &paths)
            .await?;

    let mut created_in_chunk = HashSet::new();
    for (entry_id, ext_id, wp_path) in candidates {
        let Some(target_path) =
            crate::storage::permalinks::canonical_entry_path_in_tx(&mut **tx, *entry_id).await?
        else {
            continue;
        };
        if &target_path == wp_path {
            continue;
        }
        if live_claims.contains_key(wp_path) {
            push_warn(
                warnings,
                warnings_total,
                "redirect_live_claim_skipped",
                ImportWarningSeverity::Info,
                Some(ext_id),
                format!("Skipped 301 for '{wp_path}' because a live route claims it."),
            );
            continue;
        }
        if existing_sources.contains(wp_path) || !created_in_chunk.insert(wp_path.clone()) {
            push_warn(
                warnings,
                warnings_total,
                "redirect_conflict_skipped",
                ImportWarningSeverity::Info,
                Some(ext_id),
                format!("Skipped 301 for '{wp_path}' because a redirect already exists."),
            );
            continue;
        }
        if total_redirects >= MAX_MANUAL_REDIRECTS_TOTAL {
            push_warn(
                warnings,
                warnings_total,
                "redirect_quota_skipped",
                ImportWarningSeverity::Warning,
                Some(ext_id),
                "Manual redirect quota reached; skipped additional auto-redirects.",
            );
            continue;
        }
        if !graph.check_edge(wp_path, &target_path, eff_origin) {
            push_warn(
                warnings,
                warnings_total,
                "redirect_cycle_skipped",
                ImportWarningSeverity::Warning,
                Some(ext_id),
                format!(
                    "Skipped 301 '{wp_path}' -> '{target_path}' to avoid redirect cycle/chain."
                ),
            );
            continue;
        }

        let note = format!("WordPress import ({job_id})");
        let rid = sqlx::query(
            "INSERT INTO manual_redirects (source_path, target_url, status_code, enabled, note)
             VALUES (?, ?, 301, 1, ?)",
        )
        .bind(wp_path)
        .bind(&target_path)
        .bind(&note)
        .execute(&mut **tx)
        .await?
        .last_insert_rowid();

        graph.apply_manual_rule(wp_path, &target_path, true, eff_origin);
        total_redirects += 1;
        summary.redirects_created += 1;

        upsert_source_map_in_tx(
            &mut *tx,
            "wordpress_wxr",
            source_scope,
            target_locale,
            &redirect_external_id(wp_path),
            SourceMapTarget::Redirect(rid),
            Some(job_id),
            job_id,
        )
        .await?;
    }
    Ok(())
}
