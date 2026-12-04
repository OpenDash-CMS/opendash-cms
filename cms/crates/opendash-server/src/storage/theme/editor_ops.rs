use std::{collections::BTreeMap, fs, path::Path};

use opendash_core::id::validate_package_id;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    error::{ApiError, ApiResult},
    package::V2ZipError,
    package_fs::{remove_dir_all, sha256_hex},
    theme::{ThemeValidationError, theme_entry_cap_and_allowlist, validate_theme_files_detailed},
};

use super::{
    EditorAuditActor, compute_canonical_file_map_digest, get_active_selection,
    read_folder_theme_files, sync_theme_metadata_after_disk_change, valid_folder_slug,
};

#[derive(Debug, Clone, Serialize)]
pub struct CreatedOrForkedTheme {
    pub theme_id: String,
    pub folder_slug: String,
    pub version: String,
    pub files_count: usize,
    pub content_digest: String,
}

pub fn sanitize_rel_path_str(raw_path: &str) -> ApiResult<String> {
    let lower = raw_path.to_ascii_lowercase();
    if lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%00")
        || lower.contains("%2e%2e")
        || lower.contains('\\')
    {
        return Err(ApiError::bad_request("Đường dẫn file theme không hợp lệ."));
    }
    let trimmed = raw_path.trim_start_matches('/');
    opendash_core::backup::validate_safe_relative_key(trimmed).map_err(ApiError::bad_request)?;
    theme_entry_cap_and_allowlist(trimmed).map_err(ApiError::bad_request)?;
    Ok(trimmed.to_owned())
}

fn is_builtin_theme_slug(slug: &str) -> bool {
    matches!(slug, "opendash-starter")
}

fn write_tree_to_dir(dir: &Path, files: &BTreeMap<String, Vec<u8>>) -> ApiResult<()> {
    fs::create_dir_all(dir).map_err(crate::package_fs::io_error)?;
    for (rel, bytes) in files {
        let target = dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(crate::package_fs::io_error)?;
        }
        fs::write(&target, bytes).map_err(crate::package_fs::io_error)?;
    }
    Ok(())
}

pub fn starter_scaffold_files(slug: &str, name: &str, description: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = serde_json::json!({
        "manifest_version": 1,
        "theme_id": slug,
        "name": name,
        "version": "0.1.0",
        "description": description,
        "author": "AI Theme Author",
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "page", "file": "page.html" },
            { "kind": "single", "file": "single.html" }
        ],
        "template_parts": [
            { "kind": "header", "file": "template-part/header.html" },
            { "kind": "footer", "file": "template-part/footer.html" }
        ],
        "assets": {
            "css": ["assets/style.css"]
        }
    });
    let index_html = "<!doctype html>\n<html lang=\"{{ od_locale() }}\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  {{ od_head() }}\n</head>\n<body>\n  {{ od_part(\"header\") }}\n  <main data-od-layout=\"main\">\n    <h1>{{ site.title }}</h1>\n  </main>\n  {{ od_part(\"footer\") }}\n  {{ od_footer() }}\n</body>\n</html>\n";
    let page_html = "<!doctype html>\n<html lang=\"{{ od_locale() }}\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  {{ od_head() }}\n</head>\n<body>\n  {{ od_part(\"header\") }}\n  <main data-od-layout=\"main\">\n    <article><h1>{{ entry.title }}</h1>{{ od_entry_content() }}</article>\n  </main>\n  {{ od_part(\"footer\") }}\n  {{ od_footer() }}\n</body>\n</html>\n";
    let header_html = "<header class=\"od-site-header\"><a href=\"/\">{{ site.title }}</a></header>\n";
    let footer_html = "<footer class=\"od-site-footer\"><p>&copy; {{ site.title }}</p></footer>\n";
    let style_css = "body { margin: 0; font-family: system-ui, sans-serif; line-height: 1.6; }\n";

    let mut files = BTreeMap::new();
    files.insert(
        "theme.json".to_owned(),
        serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
    );
    files.insert("index.html".to_owned(), index_html.as_bytes().to_vec());
    files.insert("page.html".to_owned(), page_html.as_bytes().to_vec());
    files.insert("single.html".to_owned(), page_html.as_bytes().to_vec());
    files.insert(
        "template-part/header.html".to_owned(),
        header_html.as_bytes().to_vec(),
    );
    files.insert(
        "template-part/footer.html".to_owned(),
        footer_html.as_bytes().to_vec(),
    );
    files.insert("assets/style.css".to_owned(), style_css.as_bytes().to_vec());
    files
}

pub async fn create_folder_theme(
    db: &SqlitePool,
    themes_root: &Path,
    slug: &str,
    name: Option<&str>,
    description: Option<&str>,
    actor: &EditorAuditActor,
) -> ApiResult<CreatedOrForkedTheme> {
    validate_package_id(slug).map_err(ApiError::bad_request)?;
    if !valid_folder_slug(slug) || is_builtin_theme_slug(slug) {
        return Err(ApiError::bad_request("Slug theme không hợp lệ hoặc trùng built-in."));
    }
    let dir = themes_root.join(slug);
    if dir.exists() {
        return Err(ApiError::conflict("Thư mục theme đã tồn tại."));
    }

    let display_name = name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(slug);
    let desc = description.map(str::trim).unwrap_or("");
    let files = starter_scaffold_files(slug, display_name, desc);
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let files_count = files.len();
    let pkg = validate_theme_files_detailed(files.clone())
        .map_err(|e| ApiError::bad_request(e.summary))?;

    {
        let _guard = crate::package_fs::gate().write().await;
        if dir.exists() {
            return Err(ApiError::conflict("Thư mục theme đã tồn tại."));
        }
        write_tree_to_dir(&dir, &files)?;
        sync_theme_metadata_after_disk_change(
            db,
            themes_root,
            slug,
            slug,
            Some((&pkg, &file_digests, &content_digest)),
            actor,
            "theme_create",
            None,
        )
        .await?;
    }

    Ok(CreatedOrForkedTheme {
        theme_id: slug.to_owned(),
        folder_slug: slug.to_owned(),
        version: pkg.manifest.version,
        files_count,
        content_digest,
    })
}

pub async fn fork_theme_to_folder(
    db: &SqlitePool,
    themes_root: &Path,
    source_slug: &str,
    new_slug: &str,
    new_name: Option<&str>,
    actor: &EditorAuditActor,
) -> Result<CreatedOrForkedTheme, Result<ThemeValidationError, ApiError>> {
    validate_package_id(source_slug)
        .map_err(|e| Err(ApiError::bad_request(e)))?;
    validate_package_id(new_slug)
        .map_err(|e| Err(ApiError::bad_request(e)))?;
    if !valid_folder_slug(new_slug) || is_builtin_theme_slug(new_slug) {
        return Err(Err(ApiError::bad_request(
            "Slug theme mới không hợp lệ hoặc trùng built-in.",
        )));
    }
    let dest_dir = themes_root.join(new_slug);
    if dest_dir.exists() {
        return Err(Err(ApiError::conflict("Thư mục theme đích đã tồn tại.")));
    }

    let mut files = {
        let _guard = crate::package_fs::gate().read().await;
        if themes_root.join(source_slug).is_dir() {
            read_folder_theme_files(themes_root, source_slug).map_err(Err)?
        } else if source_slug == "opendash-starter" {
            crate::builtin_themes::builtin_starter_theme_files()
        } else {
            return Err(Err(ApiError::not_found("Không tìm thấy theme nguồn để fork.")));
        }
    };

    let raw_manifest = files
        .get("theme.json")
        .ok_or_else(|| Err(ApiError::bad_request("Theme nguồn thiếu theme.json.")))?;
    let mut manifest_val: serde_json::Value = serde_json::from_slice(raw_manifest)
        .map_err(|e| Err(ApiError::bad_request(format!("theme.json không hợp lệ: {e}"))))?;
    let obj = manifest_val
        .as_object_mut()
        .ok_or_else(|| Err(ApiError::bad_request("theme.json phải là JSON object.")))?;
    obj.insert("theme_id".to_owned(), serde_json::json!(new_slug));
    if let Some(name) = new_name.map(str::trim).filter(|s| !s.is_empty()) {
        obj.insert("name".to_owned(), serde_json::json!(name));
    } else {
        let old_name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(source_slug);
        obj.insert("name".to_owned(), serde_json::json!(format!("{old_name} (Fork)")));
    }
    files.insert(
        "theme.json".to_owned(),
        serde_json::to_vec_pretty(&manifest_val).unwrap_or_default(),
    );

    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    let files_count = files.len();
    let pkg = validate_theme_files_detailed(files.clone()).map_err(Ok)?;

    {
        let _guard = crate::package_fs::gate().write().await;
        if dest_dir.exists() {
            return Err(Err(ApiError::conflict("Thư mục theme đích đã tồn tại.")));
        }
        write_tree_to_dir(&dest_dir, &files).map_err(Err)?;
        sync_theme_metadata_after_disk_change(
            db,
            themes_root,
            new_slug,
            new_slug,
            Some((&pkg, &file_digests, &content_digest)),
            actor,
            "theme_fork",
            None,
        )
        .await
        .map_err(Err)?;
    }

    Ok(CreatedOrForkedTheme {
        theme_id: new_slug.to_owned(),
        folder_slug: new_slug.to_owned(),
        version: pkg.manifest.version,
        files_count,
        content_digest,
    })
}

pub async fn delete_non_active_folder_theme(
    db: &SqlitePool,
    themes_root: &Path,
    slug: &str,
) -> ApiResult<()> {
    validate_package_id(slug).map_err(ApiError::bad_request)?;
    if is_builtin_theme_slug(slug) {
        return Err(ApiError::forbidden("Không thể xóa built-in theme."));
    }
    let active = get_active_selection(db).await?;
    if active.theme_id.as_deref() == Some(slug) {
        return Err(ApiError::conflict("Không thể xóa theme đang kích hoạt."));
    }
    let dir = themes_root.join(slug);
    {
        let _guard = crate::package_fs::gate().write().await;
        if !dir.is_dir() {
            return Err(ApiError::not_found("Không tìm thấy thư mục theme."));
        }
        crate::secrets::ensure_no_reparse_or_symlink(&dir)
            .map_err(|_| ApiError::bad_request("Thư mục theme chứa symlink không hợp lệ."))?;
        remove_dir_all(&dir).map_err(crate::package_fs::io_error)?;
        let _ = sqlx::query(
            "DELETE FROM package_installations WHERE package_kind = 'theme' AND (package_id = ? OR folder_slug = ?)",
        )
        .bind(slug)
        .bind(slug)
        .execute(db)
        .await;
    }
    Ok(())
}

pub fn content_etag(bytes: &[u8]) -> String {
    format!("\"{}\"", sha256_hex(bytes))
}

#[allow(dead_code)]
fn _diag_from_err(err: ApiError) -> ThemeValidationError {
    ThemeValidationError::from_diag(
        err.1.clone(),
        opendash_core::theme::TemplateDiagnostic::new("theme", "theme_error", err.1.clone()),
        V2ZipError::SourceDiagnostic(err.1.to_string()),
    )
}
