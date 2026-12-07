//! Read-only static file server for `<site_root>/cloud-library/v1/{*rel_path}`.
//!
//! Serves public catalog JSON and preview/media assets directly from the single
//! `opendash` binary when `cloud-library/v1/` is populated on disk (for example
//! on `opendashcms.com`), and returns `404` everywhere else without directory
//! listing, symlink traversal, or arbitrary file exposure.

use std::path::{Path, PathBuf};

use axum::{
    extract::{Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};

use crate::app::AppState;

const MAX_PUBLIC_CLOUD_ASSET_BYTES: usize = 8 * 1024 * 1024;
const MAX_REL_SEGMENTS: usize = 4;
const PUBLIC_CACHE_CONTROL: &str = "public, max-age=300";

fn mime_for_cloud_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "json" => Some("application/json; charset=utf-8"),
        "webp" => Some("image/webp"),
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

fn sanitize_segments(raw: &str) -> Option<Vec<&str>> {
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.ends_with('/')
        || raw.contains('\\')
        || raw.contains('\0')
        || raw.chars().any(char::is_control)
    {
        return None;
    }
    let segments: Vec<&str> = raw.split('/').collect();
    if segments.len() > MAX_REL_SEGMENTS {
        return None;
    }
    for &seg in &segments {
        if seg.is_empty() || seg == "." || seg == ".." || seg.starts_with('.') {
            return None;
        }
    }
    Some(segments)
}

async fn resolve_regular_cloud_file(feed_root: &Path, segments: &[&str]) -> Option<PathBuf> {
    let root_meta = tokio::fs::symlink_metadata(feed_root).await.ok()?;
    if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
        return None;
    }

    let mut cur = feed_root.to_path_buf();
    for (idx, seg) in segments.iter().enumerate() {
        cur.push(seg);
        let meta = tokio::fs::symlink_metadata(&cur).await.ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
        let is_last = idx + 1 == segments.len();
        if is_last {
            if !meta.file_type().is_file() || meta.len() > MAX_PUBLIC_CLOUD_ASSET_BYTES as u64 {
                return None;
            }
        } else if !meta.file_type().is_dir() {
            return None;
        }
    }
    Some(cur)
}

pub async fn serve_cloud_library_file(
    State(state): State<AppState>,
    AxumPath(rel_path): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let Some(segments) = sanitize_segments(&rel_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let base_dir = state
        .coordinator
        .paths()
        .site_root()
        .join("cloud-library")
        .join("v1");
    let Some(feed_root) = opendash_engine::hub::resolve_public_feed_root(&base_dir) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(file_path) = resolve_regular_cloud_file(&feed_root, &segments).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(mime) = mime_for_cloud_extension(&file_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(bytes) = tokio::fs::read(&file_path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if bytes.len() > MAX_PUBLIC_CLOUD_ASSET_BYTES {
        return StatusCode::NOT_FOUND.into_response();
    }

    let etag = format!("\"{:x}\"", Sha256::digest(&bytes));
    let matched = headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| crate::media::etag_matches_if_none_match(v, &etag));
    if matched {
        let mut resp = StatusCode::NOT_MODIFIED.into_response();
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(PUBLIC_CACHE_CONTROL),
        );
        resp.headers_mut().insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        if let Ok(etag_val) = HeaderValue::from_str(&etag) {
            resp.headers_mut().insert(header::ETAG, etag_val);
        }
        return resp;
    }

    let mut resp = (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, PUBLIC_CACHE_CONTROL),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response();
    if let Ok(etag_val) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, etag_val);
    }
    resp
}
