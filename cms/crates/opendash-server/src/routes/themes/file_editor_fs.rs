//! Filesystem guards, classification, ETag preconditions, and 422 responses for the Theme Code Editor.

use std::{fs, io::Write, path::Path};

use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::{package_storage::readable_theme_asset_url, theme::TemplateDiagnostic};
use serde::{Deserialize, Serialize};

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    package::V2ZipError,
    package_fs::{hash_file, rename},
    storage::theme::{EditorAuditActor, ResolvedEditableTheme},
    theme::{ThemeValidationError, theme_entry_cap_and_allowlist},
};

#[derive(Serialize)]
pub(super) struct ListedThemeFile {
    pub path: String,
    pub kind: &'static str,
    pub size: u64,
    pub editable: bool,
    pub binary: bool,
    pub mtime: Option<u64>,
    pub etag: String,
    pub preview_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PutFileBody {
    pub content: String,
}

#[derive(Debug, Clone)]
pub(super) struct FileClassification {
    pub kind: &'static str,
    pub editable: bool,
    pub binary: bool,
}

pub(super) fn reject_encoded_traversal(uri_path: &str) -> ApiResult<()> {
    let lower = uri_path.to_ascii_lowercase();
    if lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%00")
        || lower.contains("%2e%2e")
        || lower.contains('\\')
    {
        return Err(ApiError::bad_request("Đường dẫn file theme không hợp lệ."));
    }
    Ok(())
}

pub(super) fn sanitize_rel_path(uri_path: &str, raw_path: &str) -> ApiResult<String> {
    reject_encoded_traversal(uri_path)?;
    let trimmed = raw_path.trim_start_matches('/');
    opendash_core::backup::validate_safe_relative_key(trimmed).map_err(ApiError::bad_request)?;
    theme_entry_cap_and_allowlist(trimmed).map_err(ApiError::bad_request)?;
    Ok(trimmed.to_owned())
}

pub(super) fn classify_file(rel: &str) -> FileClassification {
    if rel == "theme.json" {
        return FileClassification {
            kind: "manifest",
            editable: true,
            binary: false,
        };
    }
    if rel == "functions.js" {
        return FileClassification {
            kind: "functions",
            editable: true,
            binary: false,
        };
    }
    if !rel.contains('/') && rel.ends_with(".html") {
        let editable = !matches!(rel, "header.html" | "footer.html");
        return FileClassification {
            kind: "template",
            editable,
            binary: false,
        };
    }
    if !rel.contains('/') && rel.ends_with(".md") {
        return FileClassification {
            kind: "docs",
            editable: false,
            binary: false,
        };
    }
    if rel.starts_with("template-part/") && rel.ends_with(".html") {
        return FileClassification {
            kind: "template_part",
            editable: true,
            binary: false,
        };
    }
    if rel.starts_with("page-layouts/") && rel.ends_with(".html") {
        return FileClassification {
            kind: "page_layout",
            editable: true,
            binary: false,
        };
    }
    if crate::theme::is_loader_template_path(rel) {
        return FileClassification {
            kind: "loader_template",
            editable: true,
            binary: false,
        };
    }
    if rel.starts_with("patterns/") && rel.ends_with(".json") {
        return FileClassification {
            kind: "pattern",
            editable: true,
            binary: false,
        };
    }
    if rel.starts_with("blocks/") && (rel.ends_with("/block.json") || rel.ends_with("/render.html"))
    {
        return FileClassification {
            kind: "block",
            editable: true,
            binary: false,
        };
    }
    if rel.starts_with("icons/") && rel.ends_with(".svg") {
        return FileClassification {
            kind: "icon",
            editable: true,
            binary: false,
        };
    }
    if rel.starts_with("languages/") {
        let binary = rel.ends_with(".mo");
        let editable = rel.ends_with(".po") || rel.ends_with(".pot");
        return FileClassification {
            kind: "l10n",
            editable,
            binary,
        };
    }
    if rel.starts_with("assets/") {
        let ext = rel
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        let text_editable = matches!(
            ext.as_str(),
            "css" | "js" | "mjs" | "json" | "svg" | "txt" | "webmanifest" | "map"
        );
        return FileClassification {
            kind: "asset",
            editable: text_editable,
            binary: !text_editable,
        };
    }
    FileClassification {
        kind: "other",
        editable: false,
        binary: true,
    }
}

pub(super) fn preview_url_for(slug: Option<&str>, rel: &str, binary: bool) -> Option<String> {
    if !binary || !rel.starts_with("assets/") {
        return None;
    }
    slug.and_then(|s| readable_theme_asset_url(s, rel))
}

pub(super) fn validation_error_response(err: ThemeValidationError) -> Response {
    let mut diagnostics = err.diagnostics;
    if diagnostics.is_empty() {
        diagnostics.push(TemplateDiagnostic::new(
            "theme",
            "theme_validation_error",
            err.summary.clone(),
        ));
    }
    let mut resp = (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(serde_json::json!({
            "code": "theme_validation_error",
            "error": err.summary,
            "diagnostics": diagnostics,
        })),
    )
        .into_response();
    resp.extensions_mut()
        .insert(crate::i18n::PrelocalizedErrorResponse);
    resp
}

pub(super) fn diag_err(file: &str, code: &str, msg: impl Into<String>) -> ThemeValidationError {
    let m = msg.into();
    ThemeValidationError::from_diag(
        m.clone(),
        TemplateDiagnostic::new(file, code, m.clone()),
        V2ZipError::SourceDiagnostic(m),
    )
}

pub(super) fn actor_from_session(session: &SessionContext) -> EditorAuditActor {
    EditorAuditActor {
        user_id: Some(session.user.id),
        actor_label: session.user.username.clone(),
        channel: "admin_ui".to_owned(),
        token_id: session.token_id.clone(),
        token_prefix: session.token_prefix.clone(),
    }
}

pub(super) fn ensure_writable(
    resolved: &ResolvedEditableTheme,
    is_safe_mode: bool,
) -> ApiResult<(&str, &Path)> {
    if is_safe_mode || resolved.readonly_reason == Some("safe_mode") {
        return Err(ApiError(
            StatusCode::LOCKED,
            "Safe Mode đang bật; không thể chỉnh sửa file theme.".into(),
        ));
    }
    if resolved.readonly_reason == Some("immutable_revision") || !resolved.editable {
        return Err(ApiError::conflict(
            "Theme revision bất biến hoặc chỉ đọc; không thể chỉnh sửa.",
        ));
    }
    let slug = resolved
        .folder_slug
        .as_deref()
        .ok_or_else(|| ApiError::not_found("Theme folder không tồn tại."))?;
    let dir = resolved
        .theme_dir
        .as_deref()
        .ok_or_else(|| ApiError::not_found("Theme folder không tồn tại."))?;
    Ok((slug, dir))
}

fn header_etag_eq(raw: &str, expected_hex: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed == "*" {
        return true;
    }
    let inner = trimmed
        .strip_prefix("W/")
        .unwrap_or(trimmed)
        .trim()
        .trim_matches('"');
    inner.eq_ignore_ascii_case(expected_hex)
}

pub(super) fn check_preconditions(
    headers: &HeaderMap,
    disk_file: &Path,
) -> ApiResult<Option<String>> {
    let exists = match fs::symlink_metadata(disk_file) {
        Ok(m) => {
            if m.file_type().is_symlink() || !m.is_file() {
                return Err(ApiError::bad_request(
                    "Đường dẫn file theme chứa symlink không hợp lệ.",
                ));
            }
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(ApiError::internal(format!("Lỗi đọc file theme: {e}"))),
    };
    let if_match = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok());
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok());

    if exists {
        let current_hex = hash_file(disk_file)?;
        if if_none_match.is_some() && if_match.is_none() {
            return Err(ApiError::precondition_failed(
                "Tệp theme đã tồn tại trên đĩa.",
            ));
        }
        let provided = if_match.ok_or_else(|| {
            ApiError::precondition_required("Cần header If-Match với ETag hiện tại.")
        })?;
        if !header_etag_eq(provided, &current_hex) {
            return Err(ApiError::precondition_failed(
                "Tệp trên đĩa đã thay đổi (ETag mismatch).",
            ));
        }
        Ok(Some(current_hex))
    } else {
        let inm = if_none_match.ok_or_else(|| {
            if if_match.is_some() {
                ApiError::precondition_failed("Tệp theme không còn tồn tại trên đĩa.")
            } else {
                ApiError::precondition_required("Cần header If-None-Match: * khi tạo tệp mới.")
            }
        })?;
        if inm.trim() != "*" {
            return Err(ApiError::precondition_failed(
                "If-None-Match phải là * khi tạo tệp mới.",
            ));
        }
        Ok(None)
    }
}

pub(super) fn list_dir_entries(
    theme_dir: &Path,
    cur_dir: &Path,
    slug: Option<&str>,
    depth: usize,
    out: &mut Vec<ListedThemeFile>,
) -> ApiResult<()> {
    if depth > crate::theme::MAX_THEME_DIR_DEPTH {
        return Err(ApiError::bad_request(
            "Thư mục theme vượt quá độ sâu cho phép.",
        ));
    }
    let rd =
        fs::read_dir(cur_dir).map_err(|_| ApiError::conflict("Không đọc được thư mục theme."))?;
    for entry in rd {
        let entry = entry.map_err(|_| ApiError::conflict("Lỗi đọc mục trong thư mục theme."))?;
        let path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path)
            .map_err(|_| ApiError::bad_request("Thư mục theme chứa symlink không hợp lệ."))?;
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| ApiError::conflict("Không đọc được metadata mục trong thư mục theme."))?;
        if meta.file_type().is_symlink() {
            return Err(ApiError::bad_request(
                "Thư mục theme chứa symlink không hợp lệ.",
            ));
        }
        let rel = path
            .strip_prefix(theme_dir)
            .ok()
            .and_then(|p| p.to_str())
            .map(|s| s.replace('\\', "/"))
            .ok_or_else(|| ApiError::bad_request("Đường dẫn theme không hợp lệ."))?;
        if crate::theme::is_ignored_theme_entry(&rel, meta.is_dir()) {
            continue;
        }
        if meta.is_dir() {
            list_dir_entries(theme_dir, &path, slug, depth + 1, out)?;
        } else if meta.is_file() {
            let class = classify_file(&rel);
            let etag = format!("\"{}\"", hash_file(&path)?);
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            out.push(ListedThemeFile {
                preview_url: preview_url_for(slug, &rel, class.binary),
                path: rel,
                kind: class.kind,
                size: meta.len(),
                editable: class.editable,
                binary: class.binary,
                mtime,
                etag,
            });
        }
    }
    Ok(())
}

pub(super) fn ensure_safe_parent_dirs(theme_dir: &Path, target: &Path) -> ApiResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| ApiError::bad_request("Đường dẫn file không hợp lệ."))?;
    let rel_parent = parent
        .strip_prefix(theme_dir)
        .map_err(|_| ApiError::bad_request("Đường dẫn vượt khỏi thư mục theme."))?;
    let mut cur = theme_dir.to_path_buf();
    crate::secrets::ensure_no_reparse_or_symlink(&cur)
        .map_err(|_| ApiError::bad_request("Thư mục theme chứa symlink không hợp lệ."))?;
    for comp in rel_parent.components() {
        cur.push(comp);
        if fs::symlink_metadata(&cur).is_ok() {
            crate::secrets::ensure_no_reparse_or_symlink(&cur)
                .map_err(|_| ApiError::bad_request("Thư mục cha chứa symlink không hợp lệ."))?;
            if !cur.is_dir() {
                return Err(ApiError::conflict(
                    "Đường dẫn cha xung đột với tệp hiện có.",
                ));
            }
        } else {
            fs::create_dir(&cur).map_err(crate::package_fs::io_error)?;
        }
    }
    Ok(())
}

pub(super) fn write_file_atomic(target: &Path, bytes: &[u8]) -> ApiResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| ApiError::bad_request("Đường dẫn file không hợp lệ."))?;
    let tmp_name = format!(
        ".opendash-edit-{}.tmp",
        crate::auth::generate_random_token()
    );
    let tmp = parent.join(tmp_name);
    let mut file = fs::File::create(&tmp).map_err(crate::package_fs::io_error)?;
    file.write_all(bytes).map_err(crate::package_fs::io_error)?;
    file.sync_all().map_err(crate::package_fs::io_error)?;
    drop(file);
    rename(&tmp, target).map_err(crate::package_fs::io_error)?;
    Ok(())
}
