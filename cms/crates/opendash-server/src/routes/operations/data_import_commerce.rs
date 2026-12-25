use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use axum::{
    Json,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use opendash_core::commerce::CurrencyConfig;
use opendash_core::import::{
    CommerceParseError, CommerceParsedCatalog, CommerceWeightUnit, MAX_COMMERCE_UPLOAD_BYTES,
    parse_shopee_csv_bytes, parse_shopee_export_rows, parse_shopify_csv_bytes,
    parse_woocommerce_csv_bytes,
};
use sha2::{Digest, Sha256};

use crate::app::AppState;
use crate::auth::{SessionContext, forbid_bearer_token, require_admin_with_csrf};
use crate::data_import::xlsx_zip::read_shopee_xlsx_bytes;
use crate::data_import::{imports_staging_dir, remove_staged_import_file};
use crate::error::{ApiError, ApiResult};
use crate::l10n::host_extractors::HostQuery;
use crate::storage::data_import::{
    ERR_COMMERCE_CSV_INVALID, ERR_COMMERCE_QUOTA_EXCEEDED, ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN,
    ERR_COMMERCE_XLSX_INVALID, ERR_STAGED_FILE_MISSING, ERR_STAGED_QUOTA_EXCEEDED,
    StagedCommerceJobCreateInput, analyze_commerce_preflight, check_import_preflight_eligibility,
    insert_staged_commerce_job, load_commerce_runtime_state,
};

use super::data_import::{
    IMPORT_UPLOAD_SEMAPHORE, TempPartCleanup, WxrPreflightQuery, ensure_not_safe_mode,
    localize_import_detail, sanitize_upload_filename,
};

const COMMERCE_UPLOAD_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
enum CommerceUploadSource {
    WooCommerceCsv,
    ShopeeExport,
    ShopifyCsv,
}

impl CommerceUploadSource {
    fn source_kind(self) -> &'static str {
        match self {
            Self::WooCommerceCsv => "woocommerce_csv",
            Self::ShopeeExport => "shopee_export",
            Self::ShopifyCsv => "shopify_csv",
        }
    }

    fn staged_ext(self) -> &'static str {
        match self {
            Self::WooCommerceCsv => "wc.csv",
            Self::ShopeeExport => "shopee.bin",
            Self::ShopifyCsv => "shopify.csv",
        }
    }

    fn default_filename(self) -> &'static str {
        match self {
            Self::WooCommerceCsv => "woocommerce-export.csv",
            Self::ShopeeExport => "shopee-export.xlsx",
            Self::ShopifyCsv => "shopify-products.csv",
        }
    }
}

pub async fn preflight_woocommerce(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WxrPreflightQuery>,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    ensure_not_safe_mode(&state)?;
    handle_commerce_preflight(
        state,
        admin,
        headers,
        query,
        body,
        CommerceUploadSource::WooCommerceCsv,
    )
    .await
}

pub async fn preflight_shopee(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WxrPreflightQuery>,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    ensure_not_safe_mode(&state)?;
    handle_commerce_preflight(
        state,
        admin,
        headers,
        query,
        body,
        CommerceUploadSource::ShopeeExport,
    )
    .await
}

pub async fn preflight_shopify(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WxrPreflightQuery>,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&admin)?;
    ensure_not_safe_mode(&state)?;
    handle_commerce_preflight(
        state,
        admin,
        headers,
        query,
        body,
        CommerceUploadSource::ShopifyCsv,
    )
    .await
}

fn validate_commerce_content_type(raw: &str, src: CommerceUploadSource) -> ApiResult<()> {
    let ct = raw
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let ok = match src {
        CommerceUploadSource::WooCommerceCsv | CommerceUploadSource::ShopifyCsv => matches!(
            ct.as_str(),
            "text/csv"
                | "application/csv"
                | "text/plain"
                | "application/vnd.ms-excel"
                | "application/octet-stream"
        ),
        CommerceUploadSource::ShopeeExport => matches!(
            ct.as_str(),
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                | "application/zip"
                | "text/csv"
                | "application/csv"
                | "text/plain"
                | "application/vnd.ms-excel"
                | "application/octet-stream"
        ),
    };
    if !ok {
        let msg = match src {
            CommerceUploadSource::WooCommerceCsv => "Chỉ chấp nhận tệp CSV sản phẩm WooCommerce.",
            CommerceUploadSource::ShopeeExport => {
                "Chỉ chấp nhận tệp bảng tính Shopee XLSX hoặc CSV."
            }
            CommerceUploadSource::ShopifyCsv => "Chỉ chấp nhận tệp CSV sản phẩm Shopify.",
        };
        return Err(ApiError::unsupported_media_type(msg));
    }
    Ok(())
}

async fn handle_commerce_preflight(
    state: AppState,
    admin: SessionContext,
    headers: HeaderMap,
    query: WxrPreflightQuery,
    body: Body,
    src: CommerceUploadSource,
) -> ApiResult<impl IntoResponse> {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    validate_commerce_content_type(ct, src)?;

    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        && len > MAX_COMMERCE_UPLOAD_BYTES as u64
    {
        return Err(ApiError(
            StatusCode::PAYLOAD_TOO_LARGE,
            ERR_COMMERCE_QUOTA_EXCEEDED.into(),
        ));
    }

    let target_locale = query.target_locale.trim().to_ascii_lowercase();
    let stale_paths = check_import_preflight_eligibility(
        &state.db,
        Some(&state.coordinator),
        &target_locale,
        true,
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

    let (_, currency) = load_commerce_runtime_state(&state.db).await?;
    let job_id = crate::auth::generate_random_token();
    let filename = sanitize_upload_filename(
        headers.get("x-file-name").and_then(|v| v.to_str().ok()),
        src.default_filename(),
    );
    let staging_dir = imports_staging_dir(&paths);
    crate::secrets::ensure_private_directory_tree(&staging_dir)?;

    let part_path = staging_dir.join(format!(".{job_id}.part"));
    let final_rel = format!("{job_id}.{}", src.staged_ext());
    let final_path = staging_dir.join(&final_rel);
    let mut part_guard = TempPartCleanup(Some(part_path.clone()));

    let (parsed, file_sha256, file_bytes) =
        stream_and_parse_commerce(&part_path, body, src, currency.clone()).await?;

    let mut conn = state.db.acquire().await?;
    let preflight = analyze_commerce_preflight(
        &mut conn,
        src.source_kind(),
        &parsed,
        &currency,
        &target_locale,
        query.source_scope.as_deref(),
    )
    .await?;
    drop(conn);

    std::fs::rename(&part_path, &final_path)
        .map_err(|_| ApiError::internal(ERR_STAGED_FILE_MISSING))?;
    part_guard.0 = None;

    let _lease = state.coordinator.admit_mutation()?;
    let input = StagedCommerceJobCreateInput {
        id: job_id,
        source_kind: src.source_kind().to_owned(),
        source_scope: preflight.resolved_source_scope.clone(),
        target_locale,
        actor_user_id: Some(admin.user.id),
        original_filename: filename,
        file_sha256,
        file_bytes: i64::try_from(file_bytes).unwrap_or(i64::MAX),
        staged_rel_path: final_rel,
        preflight,
    };
    let (detail, pruned_rel_paths) = match insert_staged_commerce_job(&state.db, &input).await {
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

async fn stream_and_parse_commerce(
    part_path: &PathBuf,
    mut body: Body,
    src: CommerceUploadSource,
    currency: CurrencyConfig,
) -> ApiResult<(CommerceParsedCatalog, String, usize)> {
    let mut file = crate::secrets::create_private_file(part_path)?;
    let mut hasher = Sha256::new();
    let mut total_bytes: usize = 0;
    let deadline = tokio::time::Instant::now() + COMMERCE_UPLOAD_TIMEOUT;
    let timeout_msg = match src {
        CommerceUploadSource::WooCommerceCsv | CommerceUploadSource::ShopifyCsv => {
            ERR_COMMERCE_CSV_INVALID
        }
        CommerceUploadSource::ShopeeExport => ERR_COMMERCE_XLSX_INVALID,
    };

    loop {
        let frame_res = tokio::time::timeout_at(
            deadline,
            std::future::poll_fn(|cx| {
                <Body as http_body::Body>::poll_frame(std::pin::Pin::new(&mut body), cx)
            }),
        )
        .await
        .map_err(|_| ApiError(StatusCode::REQUEST_TIMEOUT, timeout_msg.into()))?;

        match frame_res {
            Some(Ok(frame)) => {
                if let Ok(data) = frame.into_data() {
                    let next_total = total_bytes.checked_add(data.len()).unwrap_or(usize::MAX);
                    if next_total > MAX_COMMERCE_UPLOAD_BYTES {
                        return Err(ApiError(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            ERR_COMMERCE_QUOTA_EXCEEDED.into(),
                        ));
                    }
                    file.write_all(&data)
                        .map_err(|_| ApiError::internal(ERR_STAGED_FILE_MISSING))?;
                    hasher.update(&data);
                    total_bytes = next_total;
                }
            }
            Some(Err(_)) => return Err(ApiError::unprocessable(timeout_msg)),
            None => break,
        }
    }

    drop(file);
    let digest = format!("{:x}", hasher.finalize());
    let path_for_parse = part_path.clone();
    let parsed = tokio::task::spawn_blocking(move || -> ApiResult<CommerceParsedCatalog> {
        let mut f = std::fs::File::open(&path_for_parse)
            .map_err(|_| ApiError::internal(ERR_STAGED_FILE_MISSING))?;
        let mut raw = Vec::new();
        std::io::Read::by_ref(&mut f)
            .take((MAX_COMMERCE_UPLOAD_BYTES + 1) as u64)
            .read_to_end(&mut raw)
            .map_err(|_| ApiError::unprocessable(timeout_msg))?;
        if raw.len() > MAX_COMMERCE_UPLOAD_BYTES {
            return Err(ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                ERR_COMMERCE_QUOTA_EXCEEDED.into(),
            ));
        }
        match src {
            CommerceUploadSource::WooCommerceCsv => {
                parse_woocommerce_csv_bytes(&raw, &currency, CommerceWeightUnit::Grams, true)
                    .map_err(map_parse_err)
            }
            CommerceUploadSource::ShopifyCsv => {
                parse_shopify_csv_bytes(&raw, &currency, true).map_err(map_parse_err)
            }
            CommerceUploadSource::ShopeeExport => {
                if raw.starts_with(b"PK\x03\x04") {
                    let rows = read_shopee_xlsx_bytes(&raw).map_err(map_parse_err)?;
                    parse_shopee_export_rows(&rows, &currency, CommerceWeightUnit::Grams, true)
                        .map_err(map_parse_err)
                } else {
                    parse_shopee_csv_bytes(&raw, &currency, CommerceWeightUnit::Grams)
                        .map_err(map_parse_err)
                }
            }
        }
    })
    .await
    .map_err(|_| ApiError::unprocessable(timeout_msg))??;

    Ok((parsed, digest, total_bytes))
}

fn map_parse_err(err: CommerceParseError) -> ApiError {
    match err {
        CommerceParseError::EntityForbidden => {
            ApiError::unprocessable(ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN)
        }
        CommerceParseError::QuotaExceeded(_) => {
            ApiError::unprocessable(ERR_COMMERCE_QUOTA_EXCEEDED)
        }
        CommerceParseError::XlsxInvalid(_) => ApiError::unprocessable(ERR_COMMERCE_XLSX_INVALID),
        CommerceParseError::CsvInvalid(_) => ApiError::unprocessable(ERR_COMMERCE_CSV_INVALID),
    }
}
