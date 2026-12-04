use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::{
    auth::generate_random_token,
    error::{ApiError, ApiResult},
    package_fs::{remove_dir_all, rename},
    state::AppState,
    theme::{ThemeValidationError, validate_theme_files_detailed},
};

use super::{
    EditorAuditActor, compute_canonical_file_map_digest, read_folder_theme_files,
    resolve_editable_theme, sanitize_rel_path_str, sync_theme_metadata_after_disk_change,
};

pub const MAX_BATCH_FILES: usize = 50;
pub const MAX_BATCH_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchFileOp {
    pub path: String,
    pub content: Option<String>,
    pub delete: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchApplyResult {
    pub theme_id: String,
    pub folder_slug: String,
    pub applied_count: usize,
    pub is_active: bool,
    pub content_digest: String,
    pub warnings: Vec<String>,
}

pub enum BatchApplyError {
    Api(ApiError),
    Validation(ThemeValidationError),
}

impl From<ApiError> for BatchApplyError {
    fn from(e: ApiError) -> Self {
        Self::Api(e)
    }
}

fn write_staged_dir(staging: &Path, files: &BTreeMap<String, Vec<u8>>) -> ApiResult<()> {
    fs::create_dir_all(staging).map_err(crate::package_fs::io_error)?;
    for (rel, bytes) in files {
        let target = staging.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(crate::package_fs::io_error)?;
        }
        fs::write(&target, bytes).map_err(crate::package_fs::io_error)?;
    }
    Ok(())
}

pub async fn apply_theme_files_batch(
    state: &AppState,
    themes_root: &Path,
    theme_id: &str,
    ops: &[BatchFileOp],
    actor: &EditorAuditActor,
) -> Result<BatchApplyResult, BatchApplyError> {
    if ops.is_empty() || ops.len() > MAX_BATCH_FILES {
        return Err(ApiError::bad_request("Batch phải chứa từ 1 đến 50 tệp.").into());
    }
    let resolved = resolve_editable_theme(
        &state.db,
        themes_root,
        theme_id,
        state.recovery.is_safe_mode(),
    )
    .await?;
    if state.recovery.is_safe_mode() || resolved.readonly_reason == Some("safe_mode") {
        return Err(ApiError(
            axum::http::StatusCode::LOCKED,
            "Safe Mode đang bật; không thể chỉnh sửa file theme.".into(),
        )
        .into());
    }
    if resolved.readonly_reason == Some("immutable_revision") || !resolved.editable {
        return Err(ApiError::conflict(
            "Theme revision bất biến hoặc chỉ đọc; không thể chỉnh sửa.",
        )
        .into());
    }
    let slug = resolved
        .folder_slug
        .as_deref()
        .ok_or_else(|| ApiError::not_found("Theme folder không tồn tại."))?;

    let mut seen = BTreeSet::new();
    let mut normalized_ops: Vec<(String, Option<Vec<u8>>)> = Vec::with_capacity(ops.len());
    let mut total_bytes: usize = 0;

    for op in ops {
        let rel = sanitize_rel_path_str(&op.path)?;
        if !seen.insert(rel.clone()) {
            return Err(
                ApiError::bad_request(format!("Trùng đường dẫn trong batch: {rel}")).into(),
            );
        }
        let is_delete = op.delete.unwrap_or(false);
        match (is_delete, &op.content) {
            (true, Some(_)) | (false, None) => {
                return Err(ApiError::bad_request(format!(
                    "Mục '{rel}' phải chỉ định đúng một trong `content` hoặc `delete: true`."
                ))
                .into());
            }
            (true, None) => {
                if rel == "theme.json" {
                    return Err(ApiError::conflict("Không thể xóa theme.json.").into());
                }
                normalized_ops.push((rel, None));
            }
            (false, Some(text)) => {
                total_bytes = total_bytes.saturating_add(text.len());
                if total_bytes > MAX_BATCH_BYTES {
                    return Err(
                        ApiError::bad_request("Tổng kích thước batch vượt quá 4 MiB.").into(),
                    );
                }
                normalized_ops.push((rel, Some(text.as_bytes().to_vec())));
            }
        }
    }

    // 1. Read existing files (including binaries) under read lock, then drop lock before validating.
    let (pre_digest, mut next_files) = {
        let _guard = crate::package_fs::gate().read().await;
        let files = read_folder_theme_files(themes_root, slug)?;
        let (digest, _) = compute_canonical_file_map_digest(&files);
        (digest, files)
    };

    for (rel, maybe_bytes) in &normalized_ops {
        match maybe_bytes {
            Some(bytes) => {
                next_files.insert(rel.clone(), bytes.clone());
            }
            None => {
                next_files.remove(rel);
            }
        }
    }

    let (content_digest, file_digests) = compute_canonical_file_map_digest(&next_files);
    let pkg =
        validate_theme_files_detailed(next_files.clone()).map_err(BatchApplyError::Validation)?;
    if pkg.manifest.theme_id != resolved.theme_id {
        return Err(
            ApiError::conflict("Theme ID trong theme.json không khớp gói đang cài.").into(),
        );
    }

    // 2. Stage to temp dir outside write lock.
    let rand_id = &generate_random_token()[..16];
    let staging_dir = themes_root.join(format!(".staging-{slug}-{rand_id}"));
    let backup_dir = themes_root.join(format!(".bak-{slug}-{rand_id}"));
    let live_dir = themes_root.join(slug);

    if let Err(err) = write_staged_dir(&staging_dir, &next_files) {
        let _ = remove_dir_all(&staging_dir);
        return Err(err.into());
    }

    // 3. Acquire write lock, verify disk digest didn't drift, perform Windows-safe directory swap.
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        let current_files = match read_folder_theme_files(themes_root, slug) {
            Ok(f) => f,
            Err(e) => {
                let _ = remove_dir_all(&staging_dir);
                return Err(e.into());
            }
        };
        let (cur_digest, _) = compute_canonical_file_map_digest(&current_files);
        if cur_digest != pre_digest {
            let _ = remove_dir_all(&staging_dir);
            return Err(ApiError::precondition_failed(
                "Thư mục theme đã bị thay đổi đồng thời; hãy thử lại.",
            )
            .into());
        }

        if let Err(e) = rename(&live_dir, &backup_dir) {
            let _ = remove_dir_all(&staging_dir);
            return Err(crate::package_fs::io_error(e).into());
        }
        if let Err(e) = rename(&staging_dir, &live_dir) {
            let _ = rename(&backup_dir, &live_dir);
            let _ = remove_dir_all(&staging_dir);
            return Err(crate::package_fs::io_error(e).into());
        }
        let _ = remove_dir_all(&backup_dir);

        sync_theme_metadata_after_disk_change(
            &state.db,
            themes_root,
            &resolved.theme_id,
            slug,
            Some((&pkg, &file_digests, &content_digest)),
            actor,
            "theme_batch_save",
            None,
        )
        .await?
    };

    crate::routes::themes::file_editor::refresh_active_theme_runtime(state, is_active).await;

    Ok(BatchApplyResult {
        theme_id: resolved.theme_id,
        folder_slug: slug.to_owned(),
        applied_count: normalized_ops.len(),
        is_active,
        content_digest,
        warnings: pkg.warnings,
    })
}
