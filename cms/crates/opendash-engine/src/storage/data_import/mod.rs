//! Persistent SQLite storage for Data Import Pipeline (Wave 1 WXR & Wave 2 Commerce).

pub mod commerce_jobs;
pub mod commerce_preflight;
pub mod commerce_write;
pub mod jobs;
pub mod rollback;
pub mod rollback_commerce;
pub mod source_map;
pub mod wxr_entry_meta;
pub mod wxr_preflight;
pub mod wxr_redirects;
pub mod wxr_terms;
pub mod wxr_write;

pub use commerce_jobs::*;
pub use commerce_preflight::*;
pub use commerce_write::*;
pub use jobs::*;
pub use rollback::*;
pub use source_map::*;
pub use wxr_preflight::*;
pub use wxr_terms::*;
pub use wxr_write::*;

use opendash_core::commerce::CurrencyConfig;
use opendash_core::import::{
    CommercePreflightReport, CommerceRunOptions, ImportExecutionSummary, ImportProgressSnapshot,
    ImportRollbackSummary, ImportWarningItem, ImportWarningSeverity, MAX_IMPORT_WARNINGS_STORED,
    RollbackCreatedCounts, WxrPreflightReport, WxrRunOptions,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};

pub const MAX_STAGED_IMPORT_JOBS: i64 = 5;
pub const STALE_STAGED_HOURS: i64 = 24;
pub const MAX_RECENT_IMPORT_JOBS: i64 = 100;
pub const MAX_LIST_IMPORT_JOBS: i64 = 50;

pub const ERR_WXR_INVALID_XML: &str = "Tệp XML WordPress WXR không hợp lệ hoặc bị hỏng.";
pub const ERR_WXR_ENTITY_FORBIDDEN: &str = "Tệp XML chứa khai báo DTD hoặc ENTITY không được phép.";
pub const ERR_WXR_QUOTA_EXCEEDED: &str = "Tệp WXR vượt quá giới hạn mục hoặc dung lượng cho phép.";
pub const ERR_SOURCE_SCOPE_REQUIRED: &str =
    "Tệp WXR thiếu URL nguồn; vui lòng nhập mã định danh nguồn.";
pub const ERR_LOCALE_UNAVAILABLE: &str = "Ngôn ngữ đích chưa được bật hoặc không hợp lệ.";
pub const ERR_STAGED_QUOTA_EXCEEDED: &str =
    "Có quá nhiều tệp import đang chờ xử lý; hãy xóa bớt trước khi tải thêm.";
pub const ERR_JOB_ALREADY_RUNNING: &str = "Đang có một tiến trình import khác hoạt động.";
pub const ERR_JOB_INVALID_STATE: &str =
    "Trạng thái tiến trình import không cho phép thực hiện thao tác này.";
pub const ERR_STAGED_FILE_MISSING: &str =
    "Tệp XML tạm đã bị xóa hoặc không còn nguyên vẹn; vui lòng tải lại.";
pub const ERR_ROLLBACK_CONFLICT: &str =
    "Không thể hoàn tác tiến trình import đang chạy hoặc thiếu xác nhận.";
pub const ERR_COMMERCE_DISABLED: &str =
    "Tính năng Thương mại điện tử đang tắt; hãy bật Commerce trước khi import sản phẩm.";
pub const ERR_CURRENCY_CHANGED: &str =
    "Đơn vị tiền tệ của cửa hàng đã thay đổi sau bước phân tích tệp; hãy tải lên lại tệp import.";
pub const ERR_COMMERCE_CSV_INVALID: &str = "Tệp CSV sản phẩm không hợp lệ hoặc thiếu cột bắt buộc.";
pub const ERR_COMMERCE_XLSX_INVALID: &str = "Tệp bảng tính XLSX không hợp lệ hoặc bị hỏng.";
pub const ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN: &str =
    "Tệp XLSX chứa khai báo XML DTD hoặc ENTITY không được phép.";
pub const ERR_COMMERCE_QUOTA_EXCEEDED: &str =
    "Tệp import sản phẩm vượt quá giới hạn dòng hoặc dung lượng cho phép.";
pub const ERR_START_OPTIONS_MISMATCH: &str =
    "Tùy chọn khởi chạy không khớp với loại nguồn dữ liệu của tiến trình import.";
pub const ERR_JOB_NOT_FOUND: &str = "Không tìm thấy tác vụ vận hành.";
pub const ERR_JOB_VERSION_MISMATCH: &str = "Phiên bản tác vụ đã thay đổi (CAS mismatch).";
pub const ERR_ADMIN_NOT_FOUND: &str = "Không tìm thấy tài khoản Admin hiện tại.";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DataImportLocaleDto {
    pub code: String,
    pub label: String,
    pub bcp47_tag: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataImportJobListItemDto {
    pub id: String,
    pub source_kind: String,
    pub source_scope: String,
    pub target_locale: String,
    pub version: i64,
    pub state: String,
    pub original_filename: String,
    pub file_bytes: i64,
    pub progress: ImportProgressSnapshot,
    pub summary: Option<ImportExecutionSummary>,
    pub rollback_summary: Option<ImportRollbackSummary>,
    pub warnings_count: usize,
    pub can_rollback: bool,
    pub rollback_created_counts: RollbackCreatedCounts,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub error_message_display: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub rolled_back_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataImportJobDetailDto {
    pub id: String,
    pub source_kind: String,
    pub source_scope: String,
    pub target_locale: String,
    pub version: i64,
    pub state: String,
    pub original_filename: String,
    pub file_bytes: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<WxrRunOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preflight: Option<WxrPreflightReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commerce_options: Option<CommerceRunOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commerce_preflight: Option<CommercePreflightReport>,
    pub progress: ImportProgressSnapshot,
    pub summary: Option<ImportExecutionSummary>,
    pub rollback_summary: Option<ImportRollbackSummary>,
    pub warnings: Vec<ImportWarningItem>,
    pub warnings_total: usize,
    pub can_rollback: bool,
    pub rollback_created_counts: RollbackCreatedCounts,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub error_message_display: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub rolled_back_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataImportListResponseDto {
    pub active_job: Option<DataImportJobListItemDto>,
    pub recent_jobs: Vec<DataImportJobListItemDto>,
    pub default_locale: String,
    pub enabled_locales: Vec<DataImportLocaleDto>,
    pub commerce_enabled: bool,
    pub currency: CurrencyConfig,
}

#[derive(Debug, Clone)]
pub struct QueuedImportExecutionRow {
    pub id: String,
    pub source_kind: String,
    pub source_scope: String,
    pub target_locale: String,
    pub actor_user_id: Option<i64>,
    pub file_sha256: String,
    pub staged_rel_path: String,
    pub queued_options: QueuedRunOptions,
    pub warnings: Vec<ImportWarningItem>,
    pub initial_warnings_total: usize,
    pub version: i64,
}

#[derive(Debug, Clone)]
pub struct StagedJobCreateInput {
    pub id: String,
    pub source_kind: String,
    pub source_scope: String,
    pub target_locale: String,
    pub actor_user_id: Option<i64>,
    pub original_filename: String,
    pub file_sha256: String,
    pub file_bytes: i64,
    pub staged_rel_path: String,
    pub preflight: WxrPreflightReport,
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RawImportJobRow {
    pub(crate) id: String,
    pub(crate) source_kind: String,
    pub(crate) source_scope: String,
    pub(crate) target_locale: String,
    pub(crate) version: i64,
    pub(crate) state: String,
    pub(crate) original_filename: String,
    pub(crate) file_bytes: i64,
    pub(crate) options_json: String,
    pub(crate) preflight_json: String,
    pub(crate) progress_json: String,
    pub(crate) summary_json: Option<String>,
    pub(crate) warnings_json: String,
    pub(crate) error_code: Option<String>,
    pub(crate) error_message: Option<String>,
    pub(crate) created_at: String,
    pub(crate) started_at: Option<String>,
    pub(crate) finished_at: Option<String>,
    pub(crate) rolled_back_at: Option<String>,
}

pub fn is_valid_import_job_id(id: &str) -> bool {
    crate::storage::operations::is_valid_job_id(id)
}

pub fn push_warning_capped(
    warnings: &mut Vec<ImportWarningItem>,
    total_count: &mut usize,
    item: ImportWarningItem,
) {
    *total_count += 1;
    if warnings.len() < MAX_IMPORT_WARNINGS_STORED {
        warnings.push(item);
    }
}

pub(crate) fn push_warn(
    warnings: &mut Vec<ImportWarningItem>,
    total_count: &mut usize,
    code: &str,
    severity: ImportWarningSeverity,
    external_id: Option<&str>,
    message: impl Into<String>,
) {
    push_warning_capped(
        warnings,
        total_count,
        ImportWarningItem {
            code: code.to_owned(),
            severity,
            external_id: external_id.map(str::to_owned),
            message: message.into(),
        },
    );
}

pub fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format!("{digest:x}")
}

pub fn compact_bounded_scope(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized =
        opendash_core::import::normalize_source_scope_url(trimmed).unwrap_or_else(|| {
            trimmed
                .chars()
                .filter(|c| !c.is_control())
                .collect::<String>()
                .trim()
                .to_ascii_lowercase()
        });
    if normalized.is_empty() {
        return None;
    }
    if normalized.len() <= opendash_core::import::MAX_SOURCE_SCOPE_BYTES {
        return Some(normalized);
    }
    let digest = sha256_hex_bytes(normalized.as_bytes());
    let host_part = normalized.split('/').next().unwrap_or("site");
    let max_host = 255usize.saturating_sub(17);
    let prefix = truncate_utf8_bytes(host_part, max_host);
    Some(format!("{prefix}#{}", &digest[..16]))
}

pub(crate) fn truncate_utf8_bytes(raw: &str, max_bytes: usize) -> &str {
    if raw.len() <= max_bytes {
        return raw;
    }
    let mut end = max_bytes;
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    &raw[..end]
}

pub(crate) fn can_rollback_state(state: &str, counts: &RollbackCreatedCounts) -> bool {
    matches!(state, "succeeded" | "failed" | "cancelled" | "interrupted")
        && (counts.redirects + counts.entries + counts.terms + counts.variants > 0)
}

pub(crate) fn parse_rollback_summary(raw: Option<&str>) -> Option<ImportRollbackSummary> {
    raw.and_then(|s| serde_json::from_str::<ImportRollbackSummary>(s).ok())
}

pub(crate) fn build_detail_dto(
    row: RawImportJobRow,
    created_counts: RollbackCreatedCounts,
) -> ApiResult<DataImportJobDetailDto> {
    let RawImportJobRow {
        id,
        source_kind,
        source_scope,
        target_locale,
        version,
        state,
        original_filename,
        file_bytes,
        options_json,
        preflight_json,
        progress_json,
        summary_json,
        warnings_json,
        error_code,
        error_message,
        created_at,
        started_at,
        finished_at,
        rolled_back_at,
    } = row;
    let is_wxr = source_kind == "wordpress_wxr";
    let (options, preflight, commerce_options, commerce_preflight) = if is_wxr {
        (
            Some(serde_json::from_str::<WxrRunOptions>(&options_json).unwrap_or_default()),
            Some(serde_json::from_str::<WxrPreflightReport>(&preflight_json).unwrap_or_default()),
            None,
            None,
        )
    } else {
        (
            None,
            None,
            Some(serde_json::from_str::<CommerceRunOptions>(&options_json).unwrap_or_default()),
            Some(
                serde_json::from_str::<CommercePreflightReport>(&preflight_json)
                    .unwrap_or_default(),
            ),
        )
    };
    let progress: ImportProgressSnapshot = serde_json::from_str(&progress_json).unwrap_or_default();
    let mut rollback_summary = None;
    let summary = match summary_json.as_deref() {
        Some(raw) if state == "rolled_back" => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
                rollback_summary = val
                    .get("rollback_summary")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .or_else(|| parse_rollback_summary(Some(raw)));
                val.get("execution_summary")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .or_else(|| serde_json::from_str::<ImportExecutionSummary>(raw).ok())
            } else {
                None
            }
        }
        Some(raw) => serde_json::from_str::<ImportExecutionSummary>(raw).ok(),
        None => None,
    };
    let warnings: Vec<ImportWarningItem> = serde_json::from_str(&warnings_json).unwrap_or_default();
    let preflight_warns = preflight
        .as_ref()
        .map(|p| p.total_warnings)
        .or_else(|| commerce_preflight.as_ref().map(|p| p.total_warnings))
        .unwrap_or(0);
    let warnings_total = summary
        .as_ref()
        .map(|s| s.warnings_count)
        .unwrap_or(0)
        .max(rollback_summary.as_ref().map_or(0, |r| r.warnings_count))
        .max(progress.warnings_count)
        .max(preflight_warns)
        .max(warnings.len());
    let can_rollback = can_rollback_state(&state, &created_counts);
    let error_message_display = error_message.clone();
    Ok(DataImportJobDetailDto {
        id,
        source_kind,
        source_scope,
        target_locale,
        version,
        state,
        original_filename,
        file_bytes,
        options,
        preflight,
        commerce_options,
        commerce_preflight,
        progress,
        summary,
        rollback_summary,
        warnings,
        warnings_total,
        can_rollback,
        rollback_created_counts: created_counts,
        error_code,
        error_message,
        error_message_display,
        created_at,
        started_at,
        finished_at,
        rolled_back_at,
    })
}

pub(crate) fn detail_to_list_item(detail: DataImportJobDetailDto) -> DataImportJobListItemDto {
    DataImportJobListItemDto {
        id: detail.id,
        source_kind: detail.source_kind,
        source_scope: detail.source_scope,
        target_locale: detail.target_locale,
        version: detail.version,
        state: detail.state,
        original_filename: detail.original_filename,
        file_bytes: detail.file_bytes,
        progress: detail.progress,
        summary: detail.summary,
        rollback_summary: detail.rollback_summary,
        warnings_count: detail.warnings_total,
        can_rollback: detail.can_rollback,
        rollback_created_counts: detail.rollback_created_counts,
        error_code: detail.error_code,
        error_message: detail.error_message,
        error_message_display: detail.error_message_display,
        created_at: detail.created_at,
        started_at: detail.started_at,
        finished_at: detail.finished_at,
        rolled_back_at: detail.rolled_back_at,
    }
}

pub(crate) fn db_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(e) if e.is_unique_violation())
}

pub(crate) fn missing_job_err() -> ApiError {
    ApiError::not_found(ERR_JOB_NOT_FOUND)
}

pub async fn get_site_timezone(db: &sqlx::SqlitePool) -> String {
    sqlx::query_scalar::<_, Option<String>>(
        "SELECT timezone FROM site_general_settings WHERE id = 1",
    )
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .flatten()
    .filter(|tz| !tz.trim().is_empty())
    .unwrap_or_else(|| "UTC".to_owned())
}

pub async fn get_secondary_locale_roots_set(
    db: &sqlx::SqlitePool,
) -> ApiResult<std::collections::HashSet<String>> {
    let mut conn = db.acquire().await?;
    let vec_roots =
        crate::storage::permalinks::load_secondary_locale_roots_in_conn(&mut conn).await?;
    Ok(vec_roots.into_iter().collect())
}

pub async fn sync_permalink_claims_and_bump_cache(db: &sqlx::SqlitePool) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}

pub async fn is_active_image_asset(db: &sqlx::SqlitePool, media_id: &str) -> ApiResult<bool> {
    let exists: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM media_assets WHERE id = ? AND kind = 'image' AND lifecycle_state = 'active')",
    )
    .bind(media_id)
    .fetch_one(db)
    .await?;
    Ok(exists != 0)
}

pub async fn record_media_source_map_entry(
    _lease: &crate::operations::MutationLease,
    db: &sqlx::SqlitePool,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    external_id: &str,
    media_id: &str,
    created_by_job_id: Option<&str>,
    last_job_id: &str,
) -> ApiResult<()> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    upsert_source_map_in_tx(
        &mut tx,
        source_kind,
        source_scope,
        target_locale,
        external_id,
        SourceMapTarget::Media(media_id),
        created_by_job_id,
        last_job_id,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
