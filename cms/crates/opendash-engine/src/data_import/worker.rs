use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use opendash_core::import::{
    ImportExecutionSummary, ImportPhase, ImportProgressSnapshot, ImportWarningItem,
    MAX_IMPORT_WARNINGS_STORED, WxrEntryRecord, WxrParseError, WxrParsedExport, WxrRunOptions,
    WxrStreamParser, clean_wp_html, extract_candidate_image_urls, resolve_image_url,
    rewrite_html_media_urls,
};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::error::ApiError;
use crate::state::AppState;
use crate::storage::data_import::{
    ERR_STAGED_FILE_MISSING, ERR_WXR_ENTITY_FORBIDDEN, ERR_WXR_INVALID_XML, ERR_WXR_QUOTA_EXCEEDED,
    PreparedWxrEntry, QueuedImportExecutionRow, QueuedRunOptions, TermResolutionCache,
    claim_next_queued_import_job, entry_external_id, finish_import_job,
    get_secondary_locale_roots_set, get_site_timezone, is_import_job_cancel_requested,
    load_scope_source_map, resolve_wxr_term_parents_in_tx, sync_permalink_claims_and_bump_cache,
    update_running_progress, upsert_wxr_entry_chunk_in_tx, upsert_wxr_terms_chunk_in_tx,
};

use super::sideload::{MAX_FETCHES_PER_JOB, SideloadContext};
use super::{
    DataImportWakeup, allow_import_loopback, parse_wp_local_datetime_utc,
    remove_staged_import_file, resolve_staged_import_path,
};

const TERM_CHUNK_SIZE: usize = 100;
const ENTRY_CHUNK_SIZE: usize = 25;

pub fn spawn_data_import_worker(
    state: AppState,
    wakeup: Arc<DataImportWakeup>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            if state.coordinator.is_maintenance_active() || state.recovery.is_safe_mode() {
                tokio::select! {
                    _ = shutdown_rx.changed() => continue,
                    _ = tokio::time::sleep(Duration::from_secs(1)) => continue,
                }
            }
            match claim_next_queued_import_job(&state.db).await {
                Ok(Some(job)) => {
                    execute_queued_job(&state, job, &shutdown_rx).await;
                    continue;
                }
                Ok(None) => {}
                Err(_) => {}
            }
            tokio::select! {
                _ = wakeup.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(5)) => {}
                _ = shutdown_rx.changed() => {}
            }
        }
    })
}

async fn execute_queued_job(
    state: &AppState,
    job: QueuedImportExecutionRow,
    shutdown_rx: &watch::Receiver<bool>,
) {
    let wxr_options = match job.queued_options.clone() {
        QueuedRunOptions::Wxr(opts) => opts,
        QueuedRunOptions::Commerce {
            options,
            staged_currency,
        } => {
            super::commerce_worker::execute_commerce_job(
                state,
                job,
                options,
                staged_currency,
                shutdown_rx,
            )
            .await;
            return;
        }
    };

    let paths = state.coordinator.paths().clone();
    let mut progress = ImportProgressSnapshot {
        phase: ImportPhase::Terms,
        warnings_count: job.initial_warnings_total,
        ..ImportProgressSnapshot::default()
    };
    let mut summary = ImportExecutionSummary::default();
    let mut warnings = job.warnings.clone();
    let mut warnings_total = job.initial_warnings_total;

    let staged_full = match resolve_staged_import_path(&paths, &job.staged_rel_path) {
        Ok(p) => p,
        Err(err) => {
            let _ = finish_import_job(
                &state.db,
                &job.id,
                "failed",
                None,
                &progress,
                &warnings,
                Some("import.staged_file_missing"),
                Some(&err.1),
            )
            .await;
            return;
        }
    };

    let parsed = match parse_staged_wxr_verified(staged_full, job.file_sha256.clone()).await {
        Ok(parsed) => parsed,
        Err((code, msg)) => {
            let clean = finish_import_job(
                &state.db,
                &job.id,
                "failed",
                None,
                &progress,
                &warnings,
                Some(code),
                Some(&msg),
            )
            .await
            .ok()
            .flatten();
            remove_staged_import_file(&paths, clean.as_deref()).await;
            return;
        }
    };

    let active_entries: Vec<&WxrEntryRecord> = parsed
        .entries
        .iter()
        .filter(|e| matches!(e.post_type.as_str(), "post" | "page"))
        .collect();
    progress.terms_total = parsed.terms.len();
    progress.entries_total = active_entries.len();
    let _ = update_running_progress(&state.db, &job.id, &progress, &warnings).await;

    let mut did_partial_commit = false;
    let res = run_import_stages(
        state,
        &job,
        &wxr_options,
        &parsed,
        &active_entries,
        &mut progress,
        &mut summary,
        &mut warnings,
        &mut warnings_total,
        &mut did_partial_commit,
        shutdown_rx,
    )
    .await;

    if did_partial_commit {
        let _ = sync_permalink_claims_and_bump_cache(&state.db).await;
    }

    let (terminal_state, final_summary, err_code, err_msg) = match res {
        Ok(JobOutcome::Completed) => {
            summary.warnings_count = warnings_total;
            progress.phase = ImportPhase::Done;
            progress.warnings_count = warnings_total;
            ("succeeded", Some(&summary), None, None)
        }
        Ok(JobOutcome::Cancelled) => {
            summary.warnings_count = warnings_total;
            ("cancelled", Some(&summary), None, None)
        }
        Ok(JobOutcome::Interrupted) => (
            "interrupted",
            None,
            Some("import.interrupted"),
            Some("Tiến trình import bị gián đoạn khi tắt máy chủ.".to_owned()),
        ),
        Err((code, msg)) => ("failed", Some(&summary), Some(code), Some(msg)),
    };

    let mut stored_warnings = warnings;
    stored_warnings.truncate(MAX_IMPORT_WARNINGS_STORED);
    let cleanup = finish_import_job(
        &state.db,
        &job.id,
        terminal_state,
        final_summary,
        &progress,
        &stored_warnings,
        err_code,
        err_msg.as_deref(),
    )
    .await
    .ok()
    .flatten();
    remove_staged_import_file(&paths, cleanup.as_deref()).await;
}

pub(super) enum JobOutcome {
    Completed,
    Cancelled,
    Interrupted,
}

#[allow(clippy::too_many_arguments)]
async fn run_import_stages(
    state: &AppState,
    job: &QueuedImportExecutionRow,
    wxr_options: &WxrRunOptions,
    parsed: &WxrParsedExport,
    active_entries: &[&WxrEntryRecord],
    progress: &mut ImportProgressSnapshot,
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
    did_partial_commit: &mut bool,
    shutdown_rx: &watch::Receiver<bool>,
) -> Result<JobOutcome, (&'static str, String)> {
    let mut source_map = load_scope_source_map(
        &state.db,
        "wordpress_wxr",
        &job.source_scope,
        &job.target_locale,
    )
    .await
    .map_err(|e| ("import.failed", e.1.to_string()))?;
    let site_tz = get_site_timezone(&state.db).await;
    let secondary_roots = get_secondary_locale_roots_set(&state.db)
        .await
        .map_err(|e| ("import.failed", e.1.to_string()))?;
    let mut term_cache = TermResolutionCache::default();

    for chunk in parsed.terms.chunks(TERM_CHUNK_SIZE) {
        if let Some(exit) = wait_if_paused_or_cancelled(state, &job.id, shutdown_rx).await {
            return Ok(exit);
        }
        let _lease = acquire_mutation_when_ready(state, shutdown_rx)
            .await
            .ok_or(("import.interrupted", "Shutdown requested".to_owned()))?;
        let mut tx = state
            .db
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|e| ("import.failed", e.to_string()))?;
        upsert_wxr_terms_chunk_in_tx(
            &mut tx,
            &job.id,
            &job.source_scope,
            &job.target_locale,
            job.actor_user_id,
            wxr_options.conflict_mode,
            chunk,
            &secondary_roots,
            &mut source_map,
            &mut term_cache,
            summary,
            warnings,
            warnings_total,
        )
        .await
        .map_err(map_api_err)?;
        tx.commit()
            .await
            .map_err(|e| ("import.failed", e.to_string()))?;
        *did_partial_commit = true;
        progress.terms_done += chunk.len();
        progress.warnings_count = *warnings_total;
        let _ = update_running_progress(&state.db, &job.id, progress, warnings).await;
    }

    if !parsed.terms.is_empty() {
        if let Some(exit) = wait_if_paused_or_cancelled(state, &job.id, shutdown_rx).await {
            return Ok(exit);
        }
        let _lease = acquire_mutation_when_ready(state, shutdown_rx)
            .await
            .ok_or(("import.interrupted", "Shutdown requested".to_owned()))?;
        let mut tx = state
            .db
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|e| ("import.failed", e.to_string()))?;
        resolve_wxr_term_parents_in_tx(
            &mut tx,
            &job.target_locale,
            &parsed.terms,
            wxr_options.conflict_mode,
            &term_cache,
            warnings,
            warnings_total,
        )
        .await
        .map_err(map_api_err)?;
        tx.commit()
            .await
            .map_err(|e| ("import.failed", e.to_string()))?;
    }

    progress.phase = ImportPhase::Entries;
    let _ = update_running_progress(&state.db, &job.id, progress, warnings).await;

    let mut sideload = SideloadContext {
        db: state.db.clone(),
        media_store: state.media_store.clone(),
        coordinator: state.coordinator.clone(),
        job_id: job.id.clone(),
        source_kind: "wordpress_wxr".to_owned(),
        source_scope: job.source_scope.clone(),
        target_locale: job.target_locale.clone(),
        max_fetches: MAX_FETCHES_PER_JOB,
        allow_loopback: allow_import_loopback(&state.runtime_config),
        allow_external_hosts: wxr_options.sideload_external_images,
        allowed_hosts: SideloadContext::build_allowed_hosts(
            parsed.base_site_url.as_deref(),
            &parsed.attachments,
        ),
        url_cache: BTreeMap::new(),
        failed_urls: Default::default(),
        total_fetches: 0,
        total_bytes: 0,
        host_consecutive_timeouts: Default::default(),
        downloaded_count: 0,
        reused_count: 0,
        failed_count: 0,
    };

    for chunk in active_entries.chunks(ENTRY_CHUNK_SIZE) {
        if let Some(exit) = wait_if_paused_or_cancelled(state, &job.id, shutdown_rx).await {
            return Ok(exit);
        }

        let mut prepared = Vec::with_capacity(chunk.len());
        let base_url = parsed.base_site_url.as_deref();

        for &entry in chunk {
            let ext_id = entry_external_id(&entry.post_type, &entry.post_id);
            let cleaned = clean_wp_html(&entry.body_html, wxr_options.strip_shortcodes);
            let mut url_map = BTreeMap::new();

            if wxr_options.sideload_media {
                for raw in extract_candidate_image_urls(&cleaned, base_url) {
                    if let Some(mid) = sideload
                        .resolve_or_sideload(
                            &raw,
                            None,
                            None,
                            &ext_id,
                            &mut source_map,
                            warnings,
                            warnings_total,
                            shutdown_rx,
                        )
                        .await
                    {
                        url_map.insert(raw, mid);
                    }
                }
            }

            let featured_mid = if wxr_options.sideload_media
                && let Some(att_id) = entry.thumbnail_attachment_id.as_deref()
                && let Some(att) = parsed.attachments.get(att_id)
                && let Some(resolved) = resolve_image_url(&att.url, base_url)
            {
                sideload
                    .resolve_or_sideload(
                        &resolved,
                        Some(&att.title),
                        Some(&att.alt_text),
                        &ext_id,
                        &mut source_map,
                        warnings,
                        warnings_total,
                        shutdown_rx,
                    )
                    .await
            } else {
                None
            };

            let og_mid = if wxr_options.sideload_media {
                if let Some(og_att_id) = entry.seo.og_image_attachment_id.as_deref()
                    && let Some(att) = parsed.attachments.get(og_att_id)
                    && let Some(resolved) = resolve_image_url(&att.url, base_url)
                {
                    sideload
                        .resolve_or_sideload(
                            &resolved,
                            Some(&att.title),
                            Some(&att.alt_text),
                            &ext_id,
                            &mut source_map,
                            warnings,
                            warnings_total,
                            shutdown_rx,
                        )
                        .await
                } else if let Some(og_raw) = entry.seo.og_image_url.as_deref()
                    && let Some(resolved) = resolve_image_url(og_raw, base_url)
                {
                    sideload
                        .resolve_or_sideload(
                            &resolved,
                            None,
                            None,
                            &ext_id,
                            &mut source_map,
                            warnings,
                            warnings_total,
                            shutdown_rx,
                        )
                        .await
                } else {
                    None
                }
            } else {
                None
            };

            let rewritten_body = rewrite_html_media_urls(&cleaned, &url_map, base_url);
            let resolved_date_utc = entry.post_date_gmt.clone().or_else(|| {
                entry
                    .post_date_local
                    .as_deref()
                    .and_then(|raw| parse_wp_local_datetime_utc(raw, &site_tz))
            });

            prepared.push(PreparedWxrEntry {
                entry,
                rewritten_body_html: rewritten_body,
                featured_media_id: featured_mid,
                og_image_media_id: og_mid,
                resolved_date_utc,
            });
        }

        if let Some(exit) = wait_if_paused_or_cancelled(state, &job.id, shutdown_rx).await {
            return Ok(exit);
        }
        let _lease = acquire_mutation_when_ready(state, shutdown_rx)
            .await
            .ok_or(("import.interrupted", "Shutdown requested".to_owned()))?;
        let mut tx = state
            .db
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|e| ("import.failed", e.to_string()))?;
        upsert_wxr_entry_chunk_in_tx(
            &mut tx,
            &job.id,
            &job.source_scope,
            base_url,
            &job.target_locale,
            job.actor_user_id,
            &state.runtime_config,
            state.recovery.is_safe_mode(),
            wxr_options,
            &prepared,
            &mut source_map,
            &term_cache,
            summary,
            warnings,
            warnings_total,
        )
        .await
        .map_err(map_api_err)?;
        tx.commit()
            .await
            .map_err(|e| ("import.failed", e.to_string()))?;
        *did_partial_commit = true;

        summary.media_downloaded = sideload.downloaded_count;
        summary.media_reused = sideload.reused_count;
        summary.media_failed = sideload.failed_count;
        progress.entries_done += chunk.len();
        progress.media_downloaded = sideload.downloaded_count;
        progress.media_reused = sideload.reused_count;
        progress.redirects_created = summary.redirects_created;
        progress.warnings_count = *warnings_total;
        let _ = update_running_progress(&state.db, &job.id, progress, warnings).await;
    }

    Ok(JobOutcome::Completed)
}

pub(super) async fn wait_if_paused_or_cancelled(
    state: &AppState,
    job_id: &str,
    shutdown_rx: &watch::Receiver<bool>,
) -> Option<JobOutcome> {
    loop {
        if *shutdown_rx.borrow() {
            return Some(JobOutcome::Interrupted);
        }
        if is_import_job_cancel_requested(&state.db, job_id)
            .await
            .unwrap_or(false)
        {
            return Some(JobOutcome::Cancelled);
        }
        if !state.coordinator.is_maintenance_active() && !state.recovery.is_safe_mode() {
            return None;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

pub(super) async fn acquire_mutation_when_ready(
    state: &AppState,
    shutdown_rx: &watch::Receiver<bool>,
) -> Option<crate::operations::MutationLease> {
    loop {
        if *shutdown_rx.borrow() {
            return None;
        }
        if let Ok(lease) = state.coordinator.admit_mutation() {
            return Some(lease);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn parse_staged_wxr_verified(
    path: PathBuf,
    expected_sha256: String,
) -> Result<WxrParsedExport, (&'static str, String)> {
    tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::open(&path).map_err(|_| {
            (
                "import.staged_file_missing",
                ERR_STAGED_FILE_MISSING.to_owned(),
            )
        })?;
        let mut hasher = Sha256::new();
        let mut parser = WxrStreamParser::new();
        let mut buf = [0u8; 65_536];
        loop {
            let n = file.read(&mut buf).map_err(|_| {
                (
                    "import.staged_file_missing",
                    ERR_STAGED_FILE_MISSING.to_owned(),
                )
            })?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            parser.push_chunk(&buf[..n]).map_err(map_parse_err)?;
        }
        let actual_sha = format!("{:x}", hasher.finalize());
        if actual_sha != expected_sha256 {
            return Err((
                "import.staged_file_missing",
                ERR_STAGED_FILE_MISSING.to_owned(),
            ));
        }
        parser.finish().map_err(map_parse_err)
    })
    .await
    .map_err(|_| ("import.wxr_invalid_xml", ERR_WXR_INVALID_XML.to_owned()))?
}

fn map_parse_err(err: WxrParseError) -> (&'static str, String) {
    match err {
        WxrParseError::EntityForbidden => (
            "import.wxr_entity_forbidden",
            ERR_WXR_ENTITY_FORBIDDEN.to_owned(),
        ),
        WxrParseError::QuotaExceeded(_) => (
            "import.wxr_quota_exceeded",
            ERR_WXR_QUOTA_EXCEEDED.to_owned(),
        ),
        WxrParseError::InvalidXml(_) => ("import.wxr_invalid_xml", ERR_WXR_INVALID_XML.to_owned()),
    }
}

fn map_api_err(err: ApiError) -> (&'static str, String) {
    ("import.execution_failed", err.1.into_owned())
}
