use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use opendash_core::import::{
    CommerceRunOptions, MAX_WXR_BYTES, WxrParseError, WxrParsedExport, WxrRunOptions,
    WxrStreamParser, decode_percent_utf8_lossy,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::app::AppState;
use crate::auth::{forbid_bearer_token, require_admin, require_admin_with_csrf};
use crate::data_import::{imports_staging_dir, remove_staged_import_file};
use crate::error::{ApiError, ApiResult};
use crate::i18n::{effective_locale_for_error, translate_api_message_with_registry};
use crate::l10n::host_extractors::{HostJson, HostPath, HostQuery};
use crate::storage::data_import::{
    DataImportJobDetailDto, DataImportListResponseDto, ERR_JOB_INVALID_STATE,
    ERR_STAGED_FILE_MISSING, ERR_STAGED_QUOTA_EXCEEDED, ERR_WXR_ENTITY_FORBIDDEN,
    ERR_WXR_INVALID_XML, ERR_WXR_QUOTA_EXCEEDED, StagedJobCreateInput, analyze_wxr_preflight,
    check_import_preflight_eligibility, get_import_job_detail, insert_staged_job, list_import_jobs,
    request_cancel_import_job, rollback_import_job, start_import_job_generic_cas,
};

const WXR_UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_IMPORT_JSON_BYTES: usize = 16 * 1024;
pub(super) static IMPORT_UPLOAD_SEMAPHORE: Semaphore = Semaphore::const_new(2);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WxrPreflightQuery {
    pub target_locale: String,
    #[serde(default)]
    pub source_scope: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartImportRequest {
    pub expected_version: i64,
    #[serde(default)]
    pub options: Option<WxrRunOptions>,
    #[serde(default)]
    pub commerce_options: Option<CommerceRunOptions>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancelImportRequest {
    #[serde(default)]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollbackImportRequest {
    pub expected_version: i64,
    pub confirm: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/operations/imports/wxr/preflight",
            post(crate::routes::operations::data_import::preflight_wxr)
                .layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/admin/operations/imports/woocommerce/preflight",
            post(crate::routes::operations::data_import_commerce::preflight_woocommerce)
                .layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/admin/operations/imports/shopee/preflight",
            post(crate::routes::operations::data_import_commerce::preflight_shopee)
                .layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/admin/operations/imports/shopify/preflight",
            post(crate::routes::operations::data_import_commerce::preflight_shopify)
                .layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/admin/operations/imports",
            get(crate::routes::operations::data_import::list_imports),
        )
        .route(
            "/api/admin/operations/imports/{id}",
            get(crate::routes::operations::data_import::get_import),
        )
        .route(
            "/api/admin/operations/imports/{id}/start",
            post(crate::routes::operations::data_import::start_import)
                .layer(DefaultBodyLimit::max(MAX_IMPORT_JSON_BYTES)),
        )
        .route(
            "/api/admin/operations/imports/{id}/cancel",
            post(crate::routes::operations::data_import::cancel_import)
                .layer(DefaultBodyLimit::max(MAX_IMPORT_JSON_BYTES)),
        )
        .route(
            "/api/admin/operations/imports/{id}/rollback",
            post(crate::routes::operations::data_import::rollback_import)
                .layer(DefaultBodyLimit::max(MAX_IMPORT_JSON_BYTES)),
        )
}

pub async fn list_imports(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    let list = list_import_jobs(&state.db).await?;
    let localized = localize_import_list(list, &state).await;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(localized),
    ))
}

pub async fn get_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    let detail = get_import_job_detail(&state.db, &id).await?;
    let localized = localize_import_detail(detail, &state).await;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(localized),
    ))
}

pub async fn preflight_wxr(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WxrPreflightQuery>,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    ensure_not_safe_mode(&state)?;

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if !matches!(
        content_type.as_str(),
        "application/xml" | "text/xml" | "application/octet-stream"
    ) {
        return Err(ApiError::unsupported_media_type(
            "Chỉ chấp nhận tệp XML WordPress WXR.",
        ));
    }

    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        && len > MAX_WXR_BYTES as u64
    {
        return Err(ApiError(
            StatusCode::PAYLOAD_TOO_LARGE,
            ERR_WXR_QUOTA_EXCEEDED.into(),
        ));
    }

    let target_locale = query.target_locale.trim().to_ascii_lowercase();
    let stale_paths = check_import_preflight_eligibility(
        &state.db,
        Some(&state.coordinator),
        &target_locale,
        false,
    )
    .await?;
    let paths = state.coordinator.paths().clone();
    for rel in stale_paths {
        remove_staged_import_file(&paths, Some(&rel)).await;
    }

    let _permit = tokio::time::timeout(Duration::from_secs(5), IMPORT_UPLOAD_SEMAPHORE.acquire())
        .await
        .map_err(|_| ApiError::too_many_requests(ERR_STAGED_QUOTA_EXCEEDED))?
        .map_err(|_| ApiError::too_many_requests(ERR_STAGED_QUOTA_EXCEEDED))?;

    let job_id = crate::auth::generate_random_token();
    let filename = sanitize_upload_filename(
        headers.get("x-file-name").and_then(|v| v.to_str().ok()),
        "wordpress-export.xml",
    );
    let staging_dir = imports_staging_dir(&paths);
    crate::secrets::ensure_private_directory_tree(&staging_dir)?;

    let part_path = staging_dir.join(format!(".{job_id}.part"));
    let final_rel = format!("{job_id}.wxr.xml");
    let final_path = staging_dir.join(&final_rel);
    let mut part_guard = TempPartCleanup(Some(part_path.clone()));

    let (parsed, file_sha256, file_bytes) =
        stream_and_parse_wxr(&part_path, body, WXR_UPLOAD_TIMEOUT).await?;

    let mut conn = state.db.acquire().await?;
    let preflight = analyze_wxr_preflight(
        &mut conn,
        &parsed,
        &target_locale,
        query.source_scope.as_deref(),
    )
    .await?;
    drop(conn);

    std::fs::rename(&part_path, &final_path)
        .map_err(|_| ApiError::internal(ERR_STAGED_FILE_MISSING))?;
    part_guard.0 = None;

    let _lease = state.coordinator.admit_mutation()?;
    let input = StagedJobCreateInput {
        id: job_id,
        source_kind: "wordpress_wxr".to_owned(),
        source_scope: preflight.resolved_source_scope.clone(),
        target_locale,
        actor_user_id: Some(admin.user.id),
        original_filename: filename,
        file_sha256,
        file_bytes: i64::try_from(file_bytes).unwrap_or(i64::MAX),
        staged_rel_path: final_rel.clone(),
        preflight,
    };
    let (detail, pruned_rel_paths) = match insert_staged_job(&state.db, &input).await {
        Ok(res) => res,
        Err(err) => {
            let _ = std::fs::remove_file(&final_path);
            return Err(err);
        }
    };
    drop(_lease);

    for rel in pruned_rel_paths {
        remove_staged_import_file(&paths, Some(&rel)).await;
    }

    let localized = localize_import_detail(detail, &state).await;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(localized),
    ))
}

pub async fn start_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostJson(req): HostJson<StartImportRequest>,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    ensure_not_safe_mode(&state)?;

    let detail = {
        let _lease = state.coordinator.admit_mutation()?;
        start_import_job_generic_cas(
            &state.db,
            &id,
            req.expected_version,
            req.options,
            req.commerce_options,
        )
        .await?
    };
    state.data_import_wakeup.wake();
    let localized = localize_import_detail(detail, &state).await;
    Ok((
        StatusCode::ACCEPTED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(localized),
    ))
}

pub async fn cancel_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    body: axum::body::Bytes,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    let req: CancelImportRequest = if body.is_empty() {
        CancelImportRequest::default()
    } else {
        serde_json::from_slice(&body).map_err(|_| ApiError::bad_request(ERR_JOB_INVALID_STATE))?
    };

    let (detail, cleanup_rel) = {
        let _lease = state.coordinator.admit_mutation()?;
        request_cancel_import_job(&state.db, &id, req.expected_version).await?
    };
    if let Some(rel) = cleanup_rel {
        remove_staged_import_file(state.coordinator.paths(), Some(&rel)).await;
    }
    let localized = localize_import_detail(detail, &state).await;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(localized),
    ))
}

pub async fn rollback_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostJson(req): HostJson<RollbackImportRequest>,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    ensure_not_safe_mode(&state)?;

    let detail = {
        let _lease = state.coordinator.admit_mutation()?;
        rollback_import_job(
            &state.db,
            &id,
            Some(admin.user.id),
            &admin.user.username,
            req.expected_version,
            req.confirm,
        )
        .await?
    };
    let localized = localize_import_detail(detail, &state).await;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(localized),
    ))
}

pub(super) struct TempPartCleanup(pub(super) Option<PathBuf>);
impl Drop for TempPartCleanup {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

async fn stream_and_parse_wxr(
    part_path: &PathBuf,
    mut body: Body,
    timeout: Duration,
) -> ApiResult<(WxrParsedExport, String, usize)> {
    let mut file = crate::secrets::create_private_file(part_path)?;
    let mut hasher = Sha256::new();
    let mut total_bytes: usize = 0;
    let deadline = tokio::time::Instant::now() + timeout;

    loop {
        let frame_res = tokio::time::timeout_at(
            deadline,
            std::future::poll_fn(|cx| {
                <Body as http_body::Body>::poll_frame(std::pin::Pin::new(&mut body), cx)
            }),
        )
        .await
        .map_err(|_| ApiError(StatusCode::REQUEST_TIMEOUT, ERR_WXR_INVALID_XML.into()))?;

        match frame_res {
            Some(Ok(frame)) => {
                if let Ok(data) = frame.into_data() {
                    let next_total = total_bytes.checked_add(data.len()).unwrap_or(usize::MAX);
                    if next_total > MAX_WXR_BYTES {
                        return Err(ApiError(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            ERR_WXR_QUOTA_EXCEEDED.into(),
                        ));
                    }
                    file.write_all(&data)
                        .map_err(|_| ApiError::internal(ERR_STAGED_FILE_MISSING))?;
                    hasher.update(&data);
                    total_bytes = next_total;
                }
            }
            Some(Err(_)) => return Err(ApiError::unprocessable(ERR_WXR_INVALID_XML)),
            None => break,
        }
    }

    drop(file);
    let digest = format!("{:x}", hasher.finalize());
    let path_for_parse = part_path.clone();
    let parsed = tokio::task::spawn_blocking(move || -> ApiResult<WxrParsedExport> {
        use std::io::Read;
        let mut f = std::fs::File::open(&path_for_parse)
            .map_err(|_| ApiError::internal(ERR_STAGED_FILE_MISSING))?;
        let mut parser = WxrStreamParser::new();
        let mut buf = [0u8; 65_536];
        loop {
            let n = f
                .read(&mut buf)
                .map_err(|_| ApiError::unprocessable(ERR_WXR_INVALID_XML))?;
            if n == 0 {
                break;
            }
            parser.push_chunk(&buf[..n]).map_err(map_parse_api_err)?;
        }
        parser.finish().map_err(map_parse_api_err)
    })
    .await
    .map_err(|_| ApiError::unprocessable(ERR_WXR_INVALID_XML))??;

    Ok((parsed, digest, total_bytes))
}

fn map_parse_api_err(err: WxrParseError) -> ApiError {
    match err {
        WxrParseError::EntityForbidden => ApiError::unprocessable(ERR_WXR_ENTITY_FORBIDDEN),
        WxrParseError::QuotaExceeded(_) => ApiError::unprocessable(ERR_WXR_QUOTA_EXCEEDED),
        WxrParseError::InvalidXml(_) => ApiError::unprocessable(ERR_WXR_INVALID_XML),
    }
}

pub(super) fn ensure_not_safe_mode(state: &AppState) -> ApiResult<()> {
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Chế độ An toàn (Safe Mode) đang bật; thao tác nhập dữ liệu tạm khóa.",
        ));
    }
    Ok(())
}

pub(super) fn sanitize_upload_filename(raw: Option<&str>, default_name: &str) -> String {
    let decoded = raw.map(decode_percent_utf8_lossy).unwrap_or_default();
    let base = decoded.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let clean: String = base
        .chars()
        .filter(|&c| !c.is_control() && c != '/' && c != '\\')
        .take(180)
        .collect();
    if clean.is_empty() {
        default_name.to_owned()
    } else {
        clean
    }
}

pub(super) async fn localize_import_detail(
    mut detail: DataImportJobDetailDto,
    state: &AppState,
) -> DataImportJobDetailDto {
    let locale = effective_locale_for_error(&state.db, &state.ui_locale).await;
    if let Some(ref raw) = detail.error_message
        && detail
            .error_code
            .as_deref()
            .is_some_and(|c| c.starts_with("import."))
    {
        detail.error_message_display = Some(
            translate_api_message_with_registry(raw, &locale, Some(&state.catalog_registry))
                .message,
        );
    }
    detail
}

async fn localize_import_list(
    mut list: DataImportListResponseDto,
    state: &AppState,
) -> DataImportListResponseDto {
    let locale = effective_locale_for_error(&state.db, &state.ui_locale).await;
    let translate_msg = |msg: &Option<String>, code: &Option<String>| {
        if let Some(raw) = msg
            && code.as_deref().is_some_and(|c| c.starts_with("import."))
        {
            Some(
                translate_api_message_with_registry(raw, &locale, Some(&state.catalog_registry))
                    .message,
            )
        } else {
            msg.clone()
        }
    };
    if let Some(ref mut job) = list.active_job {
        job.error_message_display = translate_msg(&job.error_message, &job.error_code);
    }
    for job in &mut list.recent_jobs {
        job.error_message_display = translate_msg(&job.error_message, &job.error_code);
    }
    list
}
