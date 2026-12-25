use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;

use opendash_core::commerce::CurrencyConfig;
use opendash_core::import::{
    CommerceParseError, CommerceParsedCatalog, CommerceRunOptions, ImportExecutionSummary,
    ImportPhase, ImportProgressSnapshot, ImportWarningItem, MAX_COMMERCE_IMAGE_FETCHES_PER_JOB,
    MAX_COMMERCE_UPLOAD_BYTES, MAX_IMPORT_WARNINGS_STORED, extract_candidate_image_urls,
    parse_shopee_csv_bytes, parse_shopee_export_rows, parse_woocommerce_csv_bytes,
    rewrite_html_media_urls,
};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use crate::error::ApiError;
use crate::state::AppState;
use crate::storage::data_import::{
    ERR_COMMERCE_CSV_INVALID, ERR_COMMERCE_DISABLED, ERR_COMMERCE_QUOTA_EXCEEDED,
    ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN, ERR_COMMERCE_XLSX_INVALID, ERR_CURRENCY_CHANGED,
    ERR_STAGED_FILE_MISSING, PreparedCommerceProduct, QueuedImportExecutionRow, ScopeSourceMap,
    finish_import_job, get_secondary_locale_roots_set, is_active_image_asset,
    load_commerce_runtime_state, load_global_sku_owner_map_in_conn, load_scope_source_map,
    media_external_id, sync_permalink_claims_and_bump_cache, update_running_progress,
    upsert_commerce_product_chunk_in_tx, upsert_commerce_terms_chunk_in_tx,
};

use super::sideload::SideloadContext;
use super::worker::{JobOutcome, acquire_mutation_when_ready, wait_if_paused_or_cancelled};
use super::xlsx_zip::read_shopee_xlsx_bytes;
use super::{allow_import_loopback, remove_staged_import_file, resolve_staged_import_path};

const COMMERCE_PRODUCT_CHUNK_SIZE: usize = 15;
const COMMERCE_TERM_CHUNK_SIZE: usize = 100;

pub(super) async fn execute_commerce_job(
    state: &AppState,
    job: QueuedImportExecutionRow,
    options: CommerceRunOptions,
    staged_currency: Option<CurrencyConfig>,
    shutdown_rx: &watch::Receiver<bool>,
) {
    let paths = state.coordinator.paths().clone();
    let mut progress = ImportProgressSnapshot {
        phase: ImportPhase::Terms,
        warnings_count: job.initial_warnings_total,
        ..ImportProgressSnapshot::default()
    };
    let mut summary = ImportExecutionSummary::default();
    let mut warnings = job.warnings.clone();
    let mut warnings_total = job.initial_warnings_total;

    let fail = |code: &'static str,
                msg: String,
                prog: ImportProgressSnapshot,
                warns: Vec<ImportWarningItem>| {
        let db = state.db.clone();
        let jid = job.id.clone();
        let paths = paths.clone();
        async move {
            let mut sw = warns;
            sw.truncate(MAX_IMPORT_WARNINGS_STORED);
            let clean = finish_import_job(
                &db,
                &jid,
                "failed",
                None,
                &prog,
                &sw,
                Some(code),
                Some(&msg),
            )
            .await
            .ok()
            .flatten();
            remove_staged_import_file(&paths, clean.as_deref()).await;
        }
    };

    let Ok((enabled, live_currency)) = load_commerce_runtime_state(&state.db).await else {
        fail(
            "import.execution_failed",
            "Failed loading Commerce settings.".into(),
            progress,
            warnings,
        )
        .await;
        return;
    };
    if !enabled {
        fail(
            "import.commerce_disabled",
            ERR_COMMERCE_DISABLED.into(),
            progress,
            warnings,
        )
        .await;
        return;
    }
    if let Some(ref staged_curr) = staged_currency
        && (staged_curr.code != live_currency.code
            || staged_curr.decimal_digits != live_currency.decimal_digits)
    {
        fail(
            "import.currency_changed",
            ERR_CURRENCY_CHANGED.into(),
            progress,
            warnings,
        )
        .await;
        return;
    }

    let staged_full = match resolve_staged_import_path(&paths, &job.staged_rel_path) {
        Ok(p) => p,
        Err(err) => {
            fail(
                "import.staged_file_missing",
                err.1.into_owned(),
                progress,
                warnings,
            )
            .await;
            return;
        }
    };

    let catalog = match parse_staged_commerce_verified(
        staged_full,
        job.file_sha256.clone(),
        job.source_kind.clone(),
        live_currency,
        options.clone(),
    )
    .await
    {
        Ok(c) => c,
        Err((code, msg)) => {
            fail(code, msg, progress, warnings).await;
            return;
        }
    };

    for w in &catalog.warnings {
        warnings_total += 1;
        if warnings.len() < MAX_IMPORT_WARNINGS_STORED {
            warnings.push(w.clone());
        }
    }
    progress.terms_total = catalog.categories.len() + catalog.tags.len();
    progress.entries_total = catalog.products.len();
    progress.warnings_count = warnings_total;
    let _ = update_running_progress(&state.db, &job.id, &progress, &warnings).await;

    let mut did_partial_commit = false;
    let res = run_commerce_stages(
        state,
        &job,
        &options,
        &catalog,
        &mut progress,
        &mut summary,
        &mut warnings,
        &mut warnings_total,
        &mut did_partial_commit,
        shutdown_rx,
    )
    .await;

    if did_partial_commit {
        if let Some(_lease) = acquire_mutation_when_ready(state, shutdown_rx).await {
            let _ = sync_permalink_claims_and_bump_cache(&state.db).await;
        } else {
            let _ = sync_permalink_claims_and_bump_cache(&state.db).await;
        }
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
        Err((code, msg)) => {
            summary.warnings_count = warnings_total;
            ("failed", Some(&summary), Some(code), Some(msg))
        }
    };

    let mut stored_warnings = warnings;
    stored_warnings.truncate(MAX_IMPORT_WARNINGS_STORED);
    let clean = finish_import_job(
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
    remove_staged_import_file(&paths, clean.as_deref()).await;
}

#[allow(clippy::too_many_arguments)]
async fn run_commerce_stages(
    state: &AppState,
    job: &QueuedImportExecutionRow,
    options: &CommerceRunOptions,
    catalog: &CommerceParsedCatalog,
    progress: &mut ImportProgressSnapshot,
    summary: &mut ImportExecutionSummary,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
    did_partial_commit: &mut bool,
    shutdown_rx: &watch::Receiver<bool>,
) -> Result<JobOutcome, (&'static str, String)> {
    let mut source_map = load_scope_source_map(
        &state.db,
        &job.source_kind,
        &job.source_scope,
        &job.target_locale,
    )
    .await
    .map_err(|e| ("import.failed", e.1.to_string()))?;
    let secondary_roots = get_secondary_locale_roots_set(&state.db)
        .await
        .map_err(|e| ("import.failed", e.1.to_string()))?;
    let mut conn = state
        .db
        .acquire()
        .await
        .map_err(|e| ("import.failed", e.to_string()))?;
    let mut sku_owner_map = load_global_sku_owner_map_in_conn(&mut conn)
        .await
        .map_err(|e| ("import.failed", e.1.to_string()))?;
    drop(conn);

    let mut term_ext_to_id: HashMap<String, i64> = HashMap::new();
    let all_terms: Vec<_> = catalog
        .categories
        .iter()
        .chain(catalog.tags.iter())
        .cloned()
        .collect();
    for chunk in all_terms.chunks(COMMERCE_TERM_CHUNK_SIZE) {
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
        upsert_commerce_terms_chunk_in_tx(
            &mut tx,
            &job.id,
            &job.source_kind,
            &job.source_scope,
            &job.target_locale,
            job.actor_user_id,
            options.conflict_mode,
            chunk,
            &secondary_roots,
            &mut source_map,
            &mut term_ext_to_id,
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

    progress.phase = ImportPhase::Entries;
    let _ = update_running_progress(&state.db, &job.id, progress, warnings).await;

    let mut sideload = SideloadContext {
        db: state.db.clone(),
        media_store: state.media_store.clone(),
        coordinator: state.coordinator.clone(),
        job_id: job.id.clone(),
        source_kind: job.source_kind.clone(),
        source_scope: job.source_scope.clone(),
        target_locale: job.target_locale.clone(),
        max_fetches: MAX_COMMERCE_IMAGE_FETCHES_PER_JOB,
        allow_loopback: allow_import_loopback(&state.runtime_config),
        allow_external_hosts: true,
        allowed_hosts: HashSet::new(),
        url_cache: BTreeMap::new(),
        failed_urls: HashSet::new(),
        total_fetches: 0,
        total_bytes: 0,
        host_consecutive_timeouts: HashMap::new(),
        downloaded_count: 0,
        reused_count: 0,
        failed_count: 0,
    };

    for chunk in catalog.products.chunks(COMMERCE_PRODUCT_CHUNK_SIZE) {
        if let Some(exit) = wait_if_paused_or_cancelled(state, &job.id, shutdown_rx).await {
            return Ok(exit);
        }

        let mut prepared = Vec::with_capacity(chunk.len());
        for prod in chunk {
            let cover_mid = if let Some(ref u) = prod.cover_image_url {
                resolve_commerce_media(
                    u,
                    options.sideload_images,
                    Some(&prod.title),
                    &prod.external_id,
                    &mut sideload,
                    &mut source_map,
                    warnings,
                    warnings_total,
                    shutdown_rx,
                )
                .await
            } else {
                None
            };

            let mut gallery_mids = Vec::with_capacity(prod.gallery_image_urls.len());
            for g in &prod.gallery_image_urls {
                if let Some(mid) = resolve_commerce_media(
                    g,
                    options.sideload_images,
                    Some(&prod.title),
                    &prod.external_id,
                    &mut sideload,
                    &mut source_map,
                    warnings,
                    warnings_total,
                    shutdown_rx,
                )
                .await
                {
                    gallery_mids.push(mid);
                }
            }

            let mut var_mids = Vec::with_capacity(prod.variants.len());
            for v in &prod.variants {
                let mid = if let Some(ref u) = v.image_url {
                    resolve_commerce_media(
                        u,
                        options.sideload_images,
                        Some(&prod.title),
                        &v.external_id,
                        &mut sideload,
                        &mut source_map,
                        warnings,
                        warnings_total,
                        shutdown_rx,
                    )
                    .await
                } else {
                    None
                };
                var_mids.push(mid);
            }

            let mut body_url_map = BTreeMap::new();
            for raw in extract_candidate_image_urls(&prod.description_html, None) {
                if let Some(mid) = resolve_commerce_media(
                    &raw,
                    options.sideload_images,
                    Some(&prod.title),
                    &prod.external_id,
                    &mut sideload,
                    &mut source_map,
                    warnings,
                    warnings_total,
                    shutdown_rx,
                )
                .await
                {
                    body_url_map.insert(raw, mid);
                }
            }
            let rewritten_body =
                rewrite_html_media_urls(&prod.description_html, &body_url_map, None);

            let mut term_ids = Vec::new();
            let mut primary_cat = None;
            for ext in &prod.category_external_ids {
                if let Some(&tid) = term_ext_to_id
                    .get(ext)
                    .or_else(|| source_map.terms.get(ext))
                {
                    if primary_cat.is_none() {
                        primary_cat = Some(tid);
                    }
                    if !term_ids.contains(&tid) {
                        term_ids.push(tid);
                    }
                }
            }
            for ext in &prod.tag_external_ids {
                if let Some(&tid) = term_ext_to_id
                    .get(ext)
                    .or_else(|| source_map.terms.get(ext))
                    && !term_ids.contains(&tid)
                {
                    term_ids.push(tid);
                }
            }

            prepared.push(PreparedCommerceProduct {
                product: prod,
                rewritten_body_html: rewritten_body,
                cover_media_id: cover_mid,
                gallery_media_ids: gallery_mids,
                variant_media_ids: var_mids,
                term_ids,
                primary_category_term_id: primary_cat,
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
        upsert_commerce_product_chunk_in_tx(
            &mut tx,
            &job.id,
            &job.source_kind,
            &job.source_scope,
            &job.target_locale,
            job.actor_user_id,
            &state.runtime_config,
            state.recovery.is_safe_mode(),
            options,
            &prepared,
            &mut source_map,
            &mut sku_owner_map,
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
        summary.images_failed = sideload.failed_count;
        progress.entries_done += chunk.len();
        progress.media_downloaded = sideload.downloaded_count;
        progress.media_reused = sideload.reused_count;
        progress.warnings_count = *warnings_total;
        let _ = update_running_progress(&state.db, &job.id, progress, warnings).await;
    }

    Ok(JobOutcome::Completed)
}

#[allow(clippy::too_many_arguments)]
async fn resolve_commerce_media(
    raw_url: &str,
    sideload_images: bool,
    title_hint: Option<&str>,
    ext_id: &str,
    sideload: &mut SideloadContext,
    source_map: &mut ScopeSourceMap,
    warnings: &mut Vec<ImportWarningItem>,
    warnings_total: &mut usize,
    shutdown_rx: &watch::Receiver<bool>,
) -> Option<String> {
    if !sideload_images {
        let Some(canonical) = super::sideload::normalize_candidate_url(raw_url) else {
            return None;
        };
        let key = media_external_id(&canonical);
        if let Some(mapped) = source_map.media.get(&key)
            && is_active_image_asset(&sideload.db, mapped)
                .await
                .unwrap_or(false)
        {
            sideload.reused_count += 1;
            return Some(mapped.clone());
        }
        return None;
    }
    sideload
        .resolve_or_sideload(
            raw_url,
            title_hint,
            None,
            ext_id,
            source_map,
            warnings,
            warnings_total,
            shutdown_rx,
        )
        .await
}

async fn parse_staged_commerce_verified(
    path: PathBuf,
    expected_sha256: String,
    source_kind: String,
    currency: CurrencyConfig,
    options: CommerceRunOptions,
) -> Result<CommerceParsedCatalog, (&'static str, String)> {
    tokio::task::spawn_blocking(move || {
        let mut f = std::fs::File::open(&path).map_err(|_| {
            (
                "import.staged_file_missing",
                ERR_STAGED_FILE_MISSING.to_owned(),
            )
        })?;
        let mut raw = Vec::new();
        f.by_ref()
            .take((MAX_COMMERCE_UPLOAD_BYTES + 1) as u64)
            .read_to_end(&mut raw)
            .map_err(|_| {
                (
                    "import.staged_file_missing",
                    ERR_STAGED_FILE_MISSING.to_owned(),
                )
            })?;
        if raw.len() > MAX_COMMERCE_UPLOAD_BYTES {
            return Err((
                "import.commerce_quota_exceeded",
                ERR_COMMERCE_QUOTA_EXCEEDED.to_owned(),
            ));
        }
        let actual_sha = format!("{:x}", Sha256::digest(&raw));
        if actual_sha != expected_sha256 {
            return Err((
                "import.staged_file_missing",
                ERR_STAGED_FILE_MISSING.to_owned(),
            ));
        }
        match source_kind.as_str() {
            "woocommerce_csv" => parse_woocommerce_csv_bytes(
                &raw,
                &currency,
                options.default_weight_unit,
                options.strip_shortcodes,
            )
            .map_err(map_commerce_parse_err),
            "shopee_export" => {
                if raw.starts_with(b"PK\x03\x04") {
                    let rows = read_shopee_xlsx_bytes(&raw).map_err(map_commerce_parse_err)?;
                    parse_shopee_export_rows(&rows, &currency, options.default_weight_unit, true)
                        .map_err(map_commerce_parse_err)
                } else {
                    parse_shopee_csv_bytes(&raw, &currency, options.default_weight_unit)
                        .map_err(map_commerce_parse_err)
                }
            }
            _ => Err((
                "import.execution_failed",
                "Unsupported commerce import source kind.".to_owned(),
            )),
        }
    })
    .await
    .map_err(|_| {
        (
            "import.execution_failed",
            "Failed running Commerce parser worker task.".to_owned(),
        )
    })?
}

fn map_commerce_parse_err(err: CommerceParseError) -> (&'static str, String) {
    match err {
        CommerceParseError::EntityForbidden => (
            "import.xlsx_entity_forbidden",
            ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN.to_owned(),
        ),
        CommerceParseError::QuotaExceeded(_) => (
            "import.commerce_quota_exceeded",
            ERR_COMMERCE_QUOTA_EXCEEDED.to_owned(),
        ),
        CommerceParseError::XlsxInvalid(_) => {
            ("import.xlsx_invalid", ERR_COMMERCE_XLSX_INVALID.to_owned())
        }
        CommerceParseError::CsvInvalid(_) => {
            ("import.csv_invalid", ERR_COMMERCE_CSV_INVALID.to_owned())
        }
    }
}

fn map_api_err(err: ApiError) -> (&'static str, String) {
    if err.1 == ERR_COMMERCE_DISABLED {
        ("import.commerce_disabled", ERR_COMMERCE_DISABLED.to_owned())
    } else {
        ("import.execution_failed", err.1.into_owned())
    }
}
