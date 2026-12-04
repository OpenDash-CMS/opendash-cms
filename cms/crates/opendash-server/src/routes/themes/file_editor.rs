//! Admin Theme Code Editor HTTP endpoints (`files`, read/put/delete file, reload).

use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::Path,
};

use axum::{
    Json,
    body::Bytes,
    extract::{Extension, OriginalUri, Path as RoutePath, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::{
    ThemeStoreRoot,
    file_editor_validation::{
        classify_file, preview_url_for, sanitize_rel_path, validate_delete_candidate,
        validate_put_candidate, validation_error_response,
    },
};
use crate::{
    auth::{SessionContext, require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    package::V2_MAX_THEME_ASSET_TEXT_BYTES,
    package_fs::{hash_file, read_bounded_owned_file, remove_file, rename, sha256_hex},
    state::AppState,
    storage::theme::{
        EditorAuditActor, ResolvedEditableTheme, compute_canonical_file_map_digest,
        resolve_editable_theme, sync_theme_metadata_after_disk_change,
    },
};

#[derive(Serialize)]
struct ListedThemeFile {
    path: String,
    kind: &'static str,
    size: u64,
    editable: bool,
    binary: bool,
    mtime: Option<u64>,
    etag: String,
    preview_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PutFileBody {
    content: String,
}

fn actor_from_session(session: &SessionContext) -> EditorAuditActor {
    EditorAuditActor {
        user_id: Some(session.user.id),
        actor_label: session.user.username.clone(),
        channel: "admin_ui".to_owned(),
        token_id: session.token_id.clone(),
        token_prefix: session.token_prefix.clone(),
    }
}

fn ensure_writable(resolved: &ResolvedEditableTheme, is_safe_mode: bool) -> ApiResult<(&str, &Path)> {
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
    let inner = trimmed.strip_prefix("W/").unwrap_or(trimmed).trim().trim_matches('"');
    inner.eq_ignore_ascii_case(expected_hex)
}

fn check_preconditions(
    headers: &HeaderMap,
    disk_file: &Path,
) -> ApiResult<Option<String>> {
    let exists = match fs::symlink_metadata(disk_file) {
        Ok(m) => {
            if m.file_type().is_symlink() || !m.is_file() {
                return Err(ApiError::bad_request("Đường dẫn file theme chứa symlink không hợp lệ."));
            }
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(ApiError::internal(format!("Lỗi đọc file theme: {e}"))),
    };
    let if_match = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok());
    let if_none_match = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok());

    if exists {
        let current_hex = hash_file(disk_file)?;
        if if_none_match.is_some() && if_match.is_none() {
            return Err(ApiError::precondition_failed("Tệp theme đã tồn tại trên đĩa."));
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
            return Err(ApiError::precondition_failed("If-None-Match phải là * khi tạo tệp mới."));
        }
        Ok(None)
    }
}

fn list_dir_entries(
    theme_dir: &Path,
    cur_dir: &Path,
    slug: Option<&str>,
    depth: usize,
    out: &mut Vec<ListedThemeFile>,
) -> ApiResult<()> {
    if depth > crate::theme::MAX_THEME_DIR_DEPTH {
        return Err(ApiError::bad_request("Thư mục theme vượt quá độ sâu cho phép."));
    }
    let rd = fs::read_dir(cur_dir).map_err(|_| ApiError::conflict("Không đọc được thư mục theme."))?;
    for entry in rd {
        let entry = entry.map_err(|_| ApiError::conflict("Lỗi đọc mục trong thư mục theme."))?;
        let path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path)
            .map_err(|_| ApiError::bad_request("Thư mục theme chứa symlink không hợp lệ."))?;
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| ApiError::conflict("Không đọc được metadata mục trong thư mục theme."))?;
        if meta.file_type().is_symlink() {
            return Err(ApiError::bad_request("Thư mục theme chứa symlink không hợp lệ."));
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

fn ensure_safe_parent_dirs(theme_dir: &Path, target: &Path) -> ApiResult<()> {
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
                return Err(ApiError::conflict("Đường dẫn cha xung đột với tệp hiện có."));
            }
        } else {
            fs::create_dir(&cur).map_err(crate::package_fs::io_error)?;
        }
    }
    Ok(())
}

fn write_file_atomic(target: &Path, bytes: &[u8]) -> ApiResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| ApiError::bad_request("Đường dẫn file không hợp lệ."))?;
    let tmp_name = format!(".opendash-edit-{}.tmp", crate::auth::generate_random_token());
    let tmp = parent.join(tmp_name);
    let mut file = fs::File::create(&tmp).map_err(crate::package_fs::io_error)?;
    file.write_all(bytes).map_err(crate::package_fs::io_error)?;
    file.sync_all().map_err(crate::package_fs::io_error)?;
    drop(file);
    rename(&tmp, target).map_err(crate::package_fs::io_error)?;
    Ok(())
}

pub(crate) fn load_syncable_disk_pkg(
    theme_dir: &Path,
) -> ApiResult<Option<(crate::theme::ThemePackage, BTreeMap<String, String>, String)>> {
    let Ok(mut files) = crate::theme::load_theme_files_from_dir(theme_dir) else {
        return Ok(None);
    };
    let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
    // Strip half-created blocks so saving block.json before render.html does not fail sync.
    let mut has_json = std::collections::BTreeSet::new();
    let mut has_html = std::collections::BTreeSet::new();
    for path in files.keys() {
        if let Some(rest) = path.strip_prefix("blocks/")
            && let Some((bslug, leaf)) = rest.split_once('/')
        {
            if leaf == "block.json" {
                has_json.insert(bslug.to_owned());
            } else if leaf == "render.html" {
                has_html.insert(bslug.to_owned());
            }
        }
    }
    let incomplete: std::collections::BTreeSet<String> =
        has_json.symmetric_difference(&has_html).cloned().collect();
    if !incomplete.is_empty() {
        files.retain(|path, _| {
            path.strip_prefix("blocks/")
                .and_then(|r| r.split_once('/'))
                .is_none_or(|(bslug, _)| !incomplete.contains(bslug))
        });
    }
    let Ok(pkg) = crate::theme::validate_theme_files(files) else {
        return Ok(None);
    };
    Ok(Some((pkg, file_digests, content_digest)))
}

pub async fn list_files(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(theme_id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let safe_mode = state.recovery.is_safe_mode();
    let resolved = resolve_editable_theme(&state.db, &root.0, &theme_id, safe_mode).await?;
    let mut files = Vec::new();
    if let Some(ref dir) = resolved.theme_dir {
        let _guard = crate::package_fs::gate().read().await;
        list_dir_entries(dir, dir, resolved.folder_slug.as_deref(), 0, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
    }
    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "theme_id": resolved.theme_id,
            "folder_slug": resolved.folder_slug,
            "is_active": resolved.is_active,
            "editable": resolved.editable,
            "readonly_reason": resolved.readonly_reason,
            "files": files,
        })),
    )
        .into_response())
}

pub async fn read_file(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode()).await?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let class = classify_file(&rel_path);
    if class.binary {
        return Err(ApiError::unsupported_media_type(
            "Không hỗ trợ mở tệp nhị phân trong trình soạn mã.",
        ));
    }
    let dir = resolved
        .theme_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Theme revision bất biến không hỗ trợ đọc tệp trực tiếp."))?;
    let _guard = crate::package_fs::gate().read().await;
    let target = dir.join(&rel_path);
    match fs::symlink_metadata(&target) {
        Ok(m) if m.file_type().is_symlink() || !m.is_file() => {
            return Err(ApiError::bad_request("Đường dẫn file theme chứa symlink không hợp lệ."));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ApiError::not_found("Không tìm thấy tệp theme."));
        }
        Err(e) => return Err(ApiError::internal(format!("Lỗi đọc file theme: {e}"))),
    }
    let cap = crate::theme::theme_entry_cap_and_allowlist(&rel_path)
        .map_err(ApiError::bad_request)?
        .min(V2_MAX_THEME_ASSET_TEXT_BYTES);
    let bytes = read_bounded_owned_file(dir, &target, cap)
        .ok_or_else(|| ApiError::bad_request("Tệp vượt quá giới hạn đọc text hoặc không an toàn."))?;
    let content = String::from_utf8(bytes.clone())
        .map_err(|_| ApiError::unsupported_media_type("Tệp không phải UTF-8 hợp lệ."))?;
    let etag = format!("\"{}\"", sha256_hex(&bytes));
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp_headers.insert(
        header::ETAG,
        HeaderValue::from_str(&etag).map_err(|_| ApiError::internal("ETag không hợp lệ."))?,
    );
    Ok((
        resp_headers,
        Json(serde_json::json!({
            "path": rel_path,
            "content": content,
            "size": bytes.len(),
            "etag": etag,
            "kind": class.kind,
            "editable": class.editable && resolved.editable,
        })),
    )
        .into_response())
}

async fn refresh_active_theme_runtime(state: &AppState, is_active: bool) {
    if !is_active {
        return;
    }
    state.plugin_manager.invalidate_active_theme_cache().await;
    if let Ok(catalog) = crate::storage::content::load_content_type_catalog(&state.db).await {
        *state.content_registry.write().await = catalog;
    }
    let _ = state
        .catalog_registry
        .reload_site_with_active_packages(&state.db, state.coordinator.paths())
        .await;
}

pub async fn put_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode()).await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    let input: PutFileBody = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("Payload JSON phải có dạng {\"content\": string}."))?;

    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        let _ = check_preconditions(&headers, &target)?;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let outcome = match validate_put_candidate(
        sim_files,
        &rel_path,
        input.content.as_bytes(),
        &resolved.theme_id,
    ) {
        Ok(ok) => ok,
        Err(err) => return Ok(validation_error_response(err)),
    };

    let created;
    let new_etag;
    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        created = check_preconditions(&headers, &target)?.is_none();
        ensure_safe_parent_dirs(dir, &target)?;
        write_file_atomic(&target, input.content.as_bytes())?;
        new_etag = format!("\"{}\"", sha256_hex(input.content.as_bytes()));
        let sync_pkg = load_syncable_disk_pkg(dir)?;
        let actor = actor_from_session(&session);
        let action = if created { "theme_file_create" } else { "theme_file_save" };
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            slug,
            pkg_ref,
            &actor,
            action,
            Some(&rel_path),
        )
        .await?;
    }

    refresh_active_theme_runtime(&state, is_active).await;

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp_headers.insert(
        header::ETAG,
        HeaderValue::from_str(&new_etag).map_err(|_| ApiError::internal("ETag không hợp lệ."))?,
    );
    Ok((
        if created { StatusCode::CREATED } else { StatusCode::OK },
        resp_headers,
        Json(serde_json::json!({
            "path": rel_path,
            "etag": new_etag,
            "size": input.content.len(),
            "created": created,
            "synced_block": outcome.synced_block,
            "is_active": is_active,
            "warnings": outcome.warnings,
        })),
    )
        .into_response())
}

pub async fn delete_file(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    OriginalUri(uri): OriginalUri,
    RoutePath((theme_id, raw_path)): RoutePath<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode()).await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let rel_path = sanitize_rel_path(uri.path(), &raw_path)?;
    if rel_path == "theme.json" {
        return Err(ApiError::conflict("Không thể xóa theme.json."));
    }
    let target = dir.join(&rel_path);
    let sim_files = {
        let _guard = crate::package_fs::gate().read().await;
        if !target.exists() {
            return Err(ApiError::not_found("Không tìm thấy tệp theme."));
        }
        let _ = check_preconditions(&headers, &target)?;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    if let Err(err) = validate_delete_candidate(&sim_files, &rel_path, &resolved.theme_id) {
        return Ok(validation_error_response(err));
    }

    let is_active;
    {
        let _guard = crate::package_fs::gate().write().await;
        if !target.exists() {
            return Err(ApiError::not_found("Không tìm thấy tệp theme."));
        }
        let _ = check_preconditions(&headers, &target)?;
        remove_file(&target).map_err(crate::package_fs::io_error)?;
        if rel_path.starts_with("blocks/")
            && let Some(parent) = target.parent()
            && fs::read_dir(parent).is_ok_and(|mut rd| rd.next().is_none())
        {
            let _ = fs::remove_dir(parent);
        }
        let sync_pkg = load_syncable_disk_pkg(dir)?;
        let actor = actor_from_session(&session);
        let pkg_ref = sync_pkg.as_ref().map(|(p, d, c)| (p, d, c.as_str()));
        is_active = sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            slug,
            pkg_ref,
            &actor,
            "theme_file_delete",
            Some(&rel_path),
        )
        .await?;
    }

    refresh_active_theme_runtime(&state, is_active).await;

    Ok((
        super::headers(None),
        Json(serde_json::json!({ "deleted": true, "path": rel_path, "is_active": is_active })),
    )
        .into_response())
}

pub async fn reload_theme(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(theme_id): RoutePath<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let resolved =
        resolve_editable_theme(&state.db, &root.0, &theme_id, state.recovery.is_safe_mode()).await?;
    let (slug, dir) = ensure_writable(&resolved, state.recovery.is_safe_mode())?;
    let files = {
        let _guard = crate::package_fs::gate().read().await;
        crate::theme::load_theme_files_from_dir(dir).map_err(ApiError::bad_request)?
    };
    let (content_digest, file_digests) =
        crate::storage::theme::compute_canonical_file_map_digest(&files);
    let pkg = match crate::theme::validate_theme_files_detailed(files) {
        Ok(p) => p,
        Err(err) => return Ok(validation_error_response(err)),
    };
    if pkg.manifest.theme_id != resolved.theme_id {
        return Err(ApiError::conflict(
            "Theme ID trong theme.json không khớp gói đang cài.",
        ));
    }
    let actor = actor_from_session(&session);
    let is_active = {
        let _guard = crate::package_fs::gate().write().await;
        sync_theme_metadata_after_disk_change(
            &state.db,
            &root.0,
            &resolved.theme_id,
            slug,
            Some((&pkg, &file_digests, &content_digest)),
            &actor,
            "theme_reload",
            None,
        )
        .await?
    };

    refresh_active_theme_runtime(&state, is_active).await;

    Ok((
        super::headers(None),
        Json(serde_json::json!({
            "reloaded": true,
            "theme_id": resolved.theme_id,
            "folder_slug": slug,
            "version": pkg.manifest.version,
            "is_active": is_active,
            "content_digest": content_digest,
            "warnings": pkg.warnings,
        })),
    )
        .into_response())
}
