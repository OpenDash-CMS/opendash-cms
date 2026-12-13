use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime},
};

use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::blueprint::SiteBlueprintV1;
use serde_json::json;
use tokio::sync::Semaphore;

use crate::{
    app::AppState,
    auth::require_admin_with_csrf,
    l10n::{error_policy::core_json_error, host_extractors::HostQuery},
    media::MAX_MEDIA_BYTES,
    package::{
        V2_MAX_EXPANSION_RATIO, is_valid_zip_content_type, open_bounded_zip, read_bounded_entry,
        validate_theme_relative_path,
    },
    routes::themes::ThemeStoreRoot,
    secrets::{create_private_file, ensure_no_reparse_or_symlink, ensure_private_directory_tree},
    storage::blueprint::{BlueprintApplyOptions, apply_blueprint_for_session},
};

use super::blueprint::{
    BlueprintApplyQuery, blueprint_apply_error_response, finalize_blueprint_http_apply,
};

pub(crate) const MAX_BLUEPRINT_ZIP_BYTES: usize = 32 * 1024 * 1024;
const MAX_BLUEPRINT_DECODED_BYTES: usize = 48 * 1024 * 1024;
const MAX_BLUEPRINT_JSON_BYTES: usize = 4 * 1024 * 1024;
const MAX_BLUEPRINT_ZIP_FILES: usize = 256;
const MAX_BLUEPRINT_ARCHIVE_ENTRIES: usize = 2048;
const MAX_CONCURRENT_BLUEPRINT_ZIPS: usize = 2;
const STALE_STAGING_AGE: Duration = Duration::from_secs(3600);

static BLUEPRINT_ZIP_SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();

fn blueprint_zip_semaphore() -> &'static Arc<Semaphore> {
    BLUEPRINT_ZIP_SLOTS.get_or_init(|| Arc::new(Semaphore::new(MAX_CONCURRENT_BLUEPRINT_ZIPS)))
}

struct ZipFail {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
}

impl ZipFail {
    fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self {
            status,
            code,
            message,
        }
    }

    fn into_response(self) -> Response {
        let resp = (
            self.status,
            Json(json!({
                "code": self.code,
                "error": self.message,
            })),
        )
            .into_response();
        core_json_error(resp, vec!["/error".to_owned()])
    }
}

struct StagingDirGuard {
    path: Option<PathBuf>,
}

impl StagingDirGuard {
    fn take(&mut self) -> Option<PathBuf> {
        self.path.take()
    }
}

impl Drop for StagingDirGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn is_ignored_os_entry(raw_name: &str) -> bool {
    let normalized = raw_name.trim_matches('/');
    if normalized.is_empty() {
        return true;
    }
    let parts: Vec<&str> = normalized.split('/').collect();
    if parts.first().is_some_and(|first| *first == "__MACOSX") {
        return true;
    }
    let Some(base) = parts.last() else {
        return false;
    };
    let lower = base.to_ascii_lowercase();
    base.starts_with("._") || matches!(lower.as_str(), ".ds_store" | "thumbs.db" | "desktop.ini")
}

fn has_hidden_dot_segment(rel: &str) -> bool {
    rel.split('/').any(|seg| seg.starts_with('.'))
}

fn is_allowed_blueprint_asset(rel: &str) -> bool {
    if rel == "blueprint.json" {
        return true;
    }
    let Some((_, ext)) = rel.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
}

fn strip_optional_single_root(
    entries: BTreeMap<String, Vec<u8>>,
) -> Result<BTreeMap<String, Vec<u8>>, ZipFail> {
    if entries.is_empty() {
        return Err(ZipFail::new(
            StatusCode::BAD_REQUEST,
            "blueprint_zip_missing_manifest",
            "Blueprint ZIP must contain a single blueprint.json at the archive root or inside one top-level folder.",
        ));
    }
    if entries.contains_key("blueprint.json") {
        let mut seen_lower = HashSet::new();
        for key in entries.keys() {
            if !seen_lower.insert(key.to_ascii_lowercase()) {
                return Err(ZipFail::new(
                    StatusCode::BAD_REQUEST,
                    "blueprint_zip_duplicate_path",
                    "Blueprint ZIP contains duplicate or case-conflicting paths.",
                ));
            }
        }
        return Ok(entries);
    }

    let mut top_roots = HashSet::new();
    for key in entries.keys() {
        let Some((first, _)) = key.split_once('/') else {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_missing_manifest",
                "Blueprint ZIP must contain a single blueprint.json at the archive root or inside one top-level folder.",
            ));
        };
        top_roots.insert(first);
        if top_roots.len() > 1 {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_missing_manifest",
                "Blueprint ZIP must contain a single blueprint.json at the archive root or inside one top-level folder.",
            ));
        }
    }

    let mut stripped = BTreeMap::new();
    let mut seen_lower = HashSet::new();
    for (key, data) in entries {
        let Some((_, rest)) = key.split_once('/') else {
            continue;
        };
        if !seen_lower.insert(rest.to_ascii_lowercase()) {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_duplicate_path",
                "Blueprint ZIP contains duplicate or case-conflicting paths.",
            ));
        }
        stripped.insert(rest.to_owned(), data);
    }
    if !stripped.contains_key("blueprint.json") {
        return Err(ZipFail::new(
            StatusCode::BAD_REQUEST,
            "blueprint_zip_missing_manifest",
            "Blueprint ZIP must contain a single blueprint.json at the archive root or inside one top-level folder.",
        ));
    }
    Ok(stripped)
}

fn sweep_stale_staging_dirs(staging_parent: &Path) {
    let Ok(rd) = fs::read_dir(staging_parent) else {
        return;
    };
    let now = SystemTime::now();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("blueprint-zip-") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if let Ok(modified) = meta.modified()
            && let Ok(age) = now.duration_since(modified)
            && age > STALE_STAGING_AGE
        {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn extract_blueprint_zip_to_staging(
    bytes: &[u8],
    staging_parent: &Path,
) -> Result<(StagingDirGuard, SiteBlueprintV1), ZipFail> {
    let mut archive = open_bounded_zip(
        bytes,
        MAX_BLUEPRINT_ZIP_BYTES,
        "Blueprint ZIP exceeds the 32 MiB limit.",
        "Blueprint ZIP archive is invalid or corrupted.",
    )
    .map_err(|msg| {
        if bytes.len() > MAX_BLUEPRINT_ZIP_BYTES {
            ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_too_large",
                msg,
            )
        } else if msg.contains("trùng") {
            ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_duplicate_path",
                "Blueprint ZIP archive contains duplicate entry paths.",
            )
        } else {
            ZipFail::new(StatusCode::BAD_REQUEST, "blueprint_zip_invalid", msg)
        }
    })?;

    if archive.len() > MAX_BLUEPRINT_ARCHIVE_ENTRIES {
        return Err(ZipFail::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "blueprint_zip_too_many_entries",
            "Blueprint ZIP archive exceeds the maximum entry count.",
        ));
    }

    let mut raw_entries = BTreeMap::new();
    let mut total_decoded = 0usize;
    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|_| {
            ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_invalid",
                "Blueprint ZIP archive is invalid or corrupted.",
            )
        })?;

        if let Some(mode) = entry.unix_mode()
            && (mode & 0o170000) == 0o120000
        {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_symlink_forbidden",
                "Blueprint ZIP archive must not contain symlinks.",
            ));
        }

        let is_dir = entry.is_dir();
        if is_dir && entry.size() > 0 {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_dir_data_forbidden",
                "Blueprint ZIP directory entries must not contain data.",
            ));
        }

        let name = entry
            .name()
            .map_err(|_| {
                ZipFail::new(
                    StatusCode::BAD_REQUEST,
                    "blueprint_zip_invalid_path",
                    "Blueprint ZIP contains an invalid or unsafe relative path.",
                )
            })?
            .to_owned();

        if is_ignored_os_entry(&name) || is_dir {
            continue;
        }

        let rel = validate_theme_relative_path(&name).map_err(|_| {
            ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_invalid_path",
                "Blueprint ZIP contains an invalid or unsafe relative path.",
            )
        })?;
        if has_hidden_dot_segment(&rel) {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_invalid_path",
                "Blueprint ZIP contains an invalid or unsafe relative path.",
            ));
        }

        if raw_entries.len() >= MAX_BLUEPRINT_ZIP_FILES {
            return Err(ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_too_many_files",
                "Blueprint ZIP exceeds the maximum of 256 files.",
            ));
        }

        let remaining = MAX_BLUEPRINT_DECODED_BYTES.saturating_sub(total_decoded);
        let compressed_size = entry.compressed_size();
        let declared_size = entry.size();
        let max_hint = MAX_MEDIA_BYTES.max(MAX_BLUEPRINT_JSON_BYTES) as u64;
        if declared_size > max_hint || declared_size > remaining as u64 {
            return Err(ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_decoded_too_large",
                "Total uncompressed size of blueprint ZIP exceeds the 48 MiB limit.",
            ));
        }

        let data = read_bounded_entry(
            &mut entry,
            remaining.min(MAX_MEDIA_BYTES.max(MAX_BLUEPRINT_JSON_BYTES)),
            "Blueprint ZIP archive is invalid or corrupted.",
        )
        .map_err(|msg| ZipFail::new(StatusCode::BAD_REQUEST, "blueprint_zip_invalid", msg))?;

        if data.len() > remaining {
            return Err(ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_decoded_too_large",
                "Total uncompressed size of blueprint ZIP exceeds the 48 MiB limit.",
            ));
        }

        let actual_len = data.len() as u64;
        if (compressed_size == 0 && actual_len > 0)
            || (compressed_size > 0
                && actual_len > compressed_size.saturating_mul(V2_MAX_EXPANSION_RATIO))
        {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_ratio_rejected",
                "Blueprint ZIP was rejected due to an abnormal compression ratio.",
            ));
        }

        total_decoded = total_decoded.checked_add(data.len()).ok_or_else(|| {
            ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_decoded_too_large",
                "Total uncompressed size of blueprint ZIP exceeds the 48 MiB limit.",
            )
        })?;
        raw_entries.insert(rel, data);
    }

    let normalized = strip_optional_single_root(raw_entries)?;
    for (rel, data) in &normalized {
        if !is_allowed_blueprint_asset(rel) {
            return Err(ZipFail::new(
                StatusCode::BAD_REQUEST,
                "blueprint_zip_disallowed_file",
                "Blueprint ZIP only permits blueprint.json and PNG, JPEG, or WebP images.",
            ));
        }
        if rel == "blueprint.json" && data.len() > MAX_BLUEPRINT_JSON_BYTES {
            return Err(ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_manifest_too_large",
                "blueprint.json inside ZIP exceeds the 4 MiB limit.",
            ));
        }
        if rel != "blueprint.json" && data.len() > MAX_MEDIA_BYTES {
            return Err(ZipFail::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "blueprint_zip_image_too_large",
                "Image file in blueprint ZIP exceeds the 8 MiB limit.",
            ));
        }
    }

    let manifest_bytes = normalized.get("blueprint.json").ok_or_else(|| {
        ZipFail::new(
            StatusCode::BAD_REQUEST,
            "blueprint_zip_missing_manifest",
            "Blueprint ZIP must contain a single blueprint.json at the archive root or inside one top-level folder.",
        )
    })?;
    let blueprint: SiteBlueprintV1 = serde_json::from_slice(manifest_bytes).map_err(|_| {
        ZipFail::new(
            StatusCode::BAD_REQUEST,
            "blueprint_zip_invalid_json",
            "blueprint.json inside ZIP is not valid JSON.",
        )
    })?;

    ensure_private_directory_tree(staging_parent).map_err(|_| {
        ZipFail::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "blueprint_zip_staging_error",
            "Failed to prepare blueprint ZIP staging directory.",
        )
    })?;
    ensure_no_reparse_or_symlink(staging_parent).map_err(|_| {
        ZipFail::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "blueprint_zip_staging_error",
            "Failed to prepare blueprint ZIP staging directory.",
        )
    })?;
    sweep_stale_staging_dirs(staging_parent);

    let stage_root = staging_parent.join(format!(
        "blueprint-zip-{}",
        crate::auth::generate_random_token()
    ));
    ensure_private_directory_tree(&stage_root).map_err(|_| {
        ZipFail::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "blueprint_zip_staging_error",
            "Failed to prepare blueprint ZIP staging directory.",
        )
    })?;
    let guard = StagingDirGuard {
        path: Some(stage_root.clone()),
    };

    for (rel, data) in normalized {
        if rel == "blueprint.json" {
            continue;
        }
        let dst = stage_root.join(&rel);
        if let Some(parent) = dst.parent() {
            ensure_private_directory_tree(parent).map_err(|_| {
                ZipFail::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "blueprint_zip_staging_error",
                    "Failed to prepare blueprint ZIP staging directory.",
                )
            })?;
        }
        let mut f = create_private_file(&dst).map_err(|_| {
            ZipFail::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "blueprint_zip_staging_error",
                "Failed to prepare blueprint ZIP staging directory.",
            )
        })?;
        f.write_all(&data).map_err(|_| {
            ZipFail::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "blueprint_zip_staging_error",
                "Failed to prepare blueprint ZIP staging directory.",
            )
        })?;
    }

    Ok((guard, blueprint))
}

async fn cleanup_staging_dir(guard: &mut StagingDirGuard) {
    if let Some(dir) = guard.take() {
        let _ = tokio::task::spawn_blocking(move || fs::remove_dir_all(dir)).await;
    }
}

pub async fn blueprint_zip_apply_handler(
    State(state): State<AppState>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<BlueprintApplyQuery>,
    body: axum::body::Body,
) -> Response {
    let actor = match require_admin_with_csrf(&headers, &state.db).await {
        Ok(actor) => actor,
        Err(err) => return err.into_response(),
    };
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    if !is_valid_zip_content_type(content_type, false) {
        return ZipFail::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "blueprint_zip_unsupported_media_type",
            "Blueprint upload requires a ZIP archive (application/zip).",
        )
        .into_response();
    }

    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<usize>().ok())
        && len > MAX_BLUEPRINT_ZIP_BYTES
    {
        return ZipFail::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "blueprint_zip_too_large",
            "Blueprint ZIP exceeds the 32 MiB limit.",
        )
        .into_response();
    }

    let Ok(bytes) = axum::body::to_bytes(body, MAX_BLUEPRINT_ZIP_BYTES).await else {
        return ZipFail::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "blueprint_zip_too_large",
            "Blueprint ZIP exceeds the 32 MiB limit.",
        )
        .into_response();
    };

    let Ok(_permit) = blueprint_zip_semaphore().acquire().await else {
        return ZipFail::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "blueprint_zip_staging_error",
            "Failed to prepare blueprint ZIP staging directory.",
        )
        .into_response();
    };

    let staging_parent = state.coordinator.paths().staging_dir();
    let extracted = tokio::task::spawn_blocking(move || {
        extract_blueprint_zip_to_staging(&bytes, &staging_parent)
    })
    .await;

    let (mut staging_guard, blueprint) = match extracted {
        Ok(Ok(ok)) => ok,
        Ok(Err(fail)) => return fail.into_response(),
        Err(_) => {
            return ZipFail::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "blueprint_zip_staging_error",
                "Failed to prepare blueprint ZIP staging directory.",
            )
            .into_response();
        }
    };

    let _lease = if !query.dry_run {
        match state.coordinator.admit_mutation() {
            Ok(lease) => Some(lease),
            Err(err) => {
                cleanup_staging_dir(&mut staging_guard).await;
                return err.into_response();
            }
        }
    } else {
        None
    };

    let root = themes_root
        .map(|Extension(r)| r.0)
        .unwrap_or_else(|| state.coordinator.paths().themes_dir());
    let opts = BlueprintApplyOptions {
        assets_root: staging_guard.path.clone(),
        uploads_root: Some(state.media_store.uploads_root()),
        forbid_commerce_admin: actor.auth_method == crate::auth::AuthMethod::BearerToken,
    };
    let result = apply_blueprint_for_session(
        &state.db,
        &root,
        &blueprint,
        query.mode,
        query.dry_run,
        &opts,
        Some(&actor),
    )
    .await;
    cleanup_staging_dir(&mut staging_guard).await;

    match result {
        Ok(report) => {
            if !query.dry_run {
                finalize_blueprint_http_apply(&state, &blueprint).await;
            }
            (StatusCode::OK, Json(report)).into_response()
        }
        Err(err) => blueprint_apply_error_response(err),
    }
}
