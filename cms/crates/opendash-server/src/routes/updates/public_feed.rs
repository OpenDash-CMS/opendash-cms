//! Read-only static file server for `<site_root>/updates/v1/{*rel_path}`.
//!
//! Serves `index.json`, `index.json.sig`, and `packages/{themes,plugins}/*.zip`
//! directly from the single `opendash` binary when `updates/v1/` exists on disk,
//! streaming `.zip` archives in 64 KiB chunks without loading 64 MiB into RAM.

use std::{
    path::{Path, PathBuf},
    pin::Pin,
    task::{Context, Poll},
    time::UNIX_EPOCH,
};

use axum::{
    body::{Body, Bytes},
    extract::{Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::updates::{
    MAX_PLUGIN_UPDATE_ZIP_BYTES, MAX_THEME_UPDATE_ZIP_BYTES, MAX_UPDATE_INDEX_BYTES,
    MAX_UPDATE_SIG_BYTES,
};
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt as _;

use crate::app::AppState;

const PUBLIC_CACHE_CONTROL: &str = "public, max-age=300";
const STREAM_CHUNK_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy)]
enum FeedAssetKind {
    SmallJson { max_bytes: u64 },
    ZipStream { max_bytes: u64 },
}

fn valid_zip_filename(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".zip") else {
        return false;
    };
    !stem.is_empty()
        && stem.len() <= 128
        && !stem.starts_with('.')
        && !stem.contains("..")
        && stem.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')
        })
}

fn classify_rel_path(raw: &str) -> Option<(Vec<&str>, FeedAssetKind, &'static str)> {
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
    if segments
        .iter()
        .any(|s| s.is_empty() || *s == "." || *s == ".." || s.starts_with('.'))
    {
        return None;
    }
    match segments.as_slice() {
        ["index.json"] => Some((
            segments,
            FeedAssetKind::SmallJson {
                max_bytes: MAX_UPDATE_INDEX_BYTES as u64,
            },
            "application/json; charset=utf-8",
        )),
        ["index.json.sig"] => Some((
            segments,
            FeedAssetKind::SmallJson {
                max_bytes: MAX_UPDATE_SIG_BYTES as u64,
            },
            "application/json; charset=utf-8",
        )),
        ["packages", "themes", file] if valid_zip_filename(file) => Some((
            segments,
            FeedAssetKind::ZipStream {
                max_bytes: MAX_THEME_UPDATE_ZIP_BYTES,
            },
            "application/zip",
        )),
        ["packages", "plugins", file] if valid_zip_filename(file) => Some((
            segments,
            FeedAssetKind::ZipStream {
                max_bytes: MAX_PLUGIN_UPDATE_ZIP_BYTES,
            },
            "application/zip",
        )),
        _ => None,
    }
}

fn resolve_regular_feed_file_sync(
    v2: bool,
    site_root: &Path,
    segments: &[&str],
    max_bytes: u64,
) -> Option<(PathBuf, u64, u128)> {
    if opendash_engine::hub::is_public_feed_disabled_by_env() {
        return None;
    }
    let updates_dir = site_root.join("updates");
    let base_feed_dir = updates_dir.join(if v2 { "v2" } else { "v1" });
    if v2 && !base_feed_dir.join("CURRENT").is_file() {
        return None;
    }
    crate::secrets::ensure_no_reparse_or_symlink(&updates_dir).ok()?;
    let meta = std::fs::symlink_metadata(&updates_dir).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return None;
    }
    let feed_root = opendash_engine::hub::resolve_public_feed_root(&base_feed_dir)?;

    let mut cur = feed_root;
    for (idx, seg) in segments.iter().enumerate() {
        cur.push(seg);
        crate::secrets::ensure_no_reparse_or_symlink(&cur).ok()?;
        let meta = std::fs::symlink_metadata(&cur).ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
        let is_last = idx + 1 == segments.len();
        if is_last {
            if !meta.file_type().is_file() || meta.len() == 0 || meta.len() > max_bytes {
                return None;
            }
            let mtime_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            return Some((cur, meta.len(), mtime_nanos));
        } else if !meta.file_type().is_dir() {
            return None;
        }
    }
    None
}

fn if_none_match_matches(headers: &HeaderMap, etag: &str) -> bool {
    let Some(raw) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let normalized = etag.trim();
    raw.split(',').any(|candidate| {
        let token = candidate.trim();
        token == "*"
            || token == normalized
            || token
                .strip_prefix("W/")
                .is_some_and(|w| w.trim() == normalized)
    })
}

fn base_headers(mime: &'static str, etag: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(PUBLIC_CACHE_CONTROL),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Ok(val) = HeaderValue::from_str(etag) {
        headers.insert(header::ETAG, val);
    }
    headers
}

struct ZipStreamBody {
    rx: tokio::sync::mpsc::Receiver<Result<Bytes, std::io::Error>>,
}

impl http_body::Body for ZipStreamBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        match self.rx.poll_recv(cx) {
            Poll::Ready(Some(Ok(bytes))) => Poll::Ready(Some(Ok(http_body::Frame::data(bytes)))),
            Poll::Ready(Some(Err(err))) => Poll::Ready(Some(Err(err))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

pub async fn serve_updates_feed_file(
    State(state): State<AppState>,
    AxumPath(rel_path): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    serve(state, rel_path, headers, false).await
}
pub async fn serve_v2(
    State(state): State<AppState>,
    AxumPath(rel_path): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    serve(state, rel_path, headers, true).await
}
async fn serve(state: AppState, rel_path: String, headers: HeaderMap, v2: bool) -> Response {
    let Some((segments, kind, mime)) = classify_rel_path(&rel_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let expected = if v2 {
        match opendash_engine::hub::reconcile_v2::public_asset(&state, rel_path.clone()).await {
            Ok(Some(asset)) => Some(asset),
            Ok(None) => return StatusCode::NOT_FOUND.into_response(),
            Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    } else {
        None
    };
    let owned_segments: Vec<String> = segments.into_iter().map(str::to_owned).collect();
    let max_bytes = match kind {
        FeedAssetKind::SmallJson { max_bytes } | FeedAssetKind::ZipStream { max_bytes } => {
            max_bytes
        }
    };

    let resolved = tokio::task::spawn_blocking(move || {
        let refs: Vec<&str> = owned_segments.iter().map(String::as_str).collect();
        resolve_regular_feed_file_sync(v2, &site_root, &refs, max_bytes)
    })
    .await
    .ok()
    .flatten();

    let Some((file_path, len, mtime_nanos)) = resolved else {
        return StatusCode::NOT_FOUND.into_response();
    };

    if expected
        .as_ref()
        .is_some_and(|(path, _)| path != &file_path)
    {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    match kind {
        FeedAssetKind::SmallJson { .. } => {
            let Ok(bytes) = tokio::fs::read(&file_path).await else {
                return StatusCode::NOT_FOUND.into_response();
            };
            if bytes.is_empty() || bytes.len() as u64 > max_bytes {
                return StatusCode::NOT_FOUND.into_response();
            }
            let hash = format!("{:x}", Sha256::digest(&bytes));
            if expected.is_some_and(|(_, h)| h != hash) {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            let etag = format!("\"{hash}\"");
            let mut resp_headers = base_headers(mime, &etag);
            if v2 {
                resp_headers.insert(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, no-cache"),
                );
            }
            if if_none_match_matches(&headers, &etag) {
                return (StatusCode::NOT_MODIFIED, resp_headers).into_response();
            }
            if let Ok(cl) = HeaderValue::from_str(&bytes.len().to_string()) {
                resp_headers.insert(header::CONTENT_LENGTH, cl);
            }
            (StatusCode::OK, resp_headers, Body::from(bytes)).into_response()
        }
        FeedAssetKind::ZipStream { .. } => {
            let etag = if v2 {
                let p = file_path.clone();
                let Ok(Ok(hash)) =
                    tokio::task::spawn_blocking(move || opendash_engine::package_fs::hash_file(&p))
                        .await
                else {
                    return StatusCode::NOT_FOUND.into_response();
                };
                if expected.is_some_and(|(_, h)| h != hash) {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                }
                format!("\"{hash}\"")
            } else {
                format!("\"{len:x}-{mtime_nanos:x}\"")
            };
            let mut resp_headers = base_headers(mime, &etag);
            if v2 {
                resp_headers.insert(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, no-cache"),
                );
            }
            if if_none_match_matches(&headers, &etag) {
                return (StatusCode::NOT_MODIFIED, resp_headers).into_response();
            }
            let Ok(file) = tokio::fs::File::open(&file_path).await else {
                return StatusCode::NOT_FOUND.into_response();
            };
            if let Ok(cl) = HeaderValue::from_str(&len.to_string()) {
                resp_headers.insert(header::CONTENT_LENGTH, cl);
            }
            let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(4);
            tokio::spawn(async move {
                let mut file = file;
                let mut remaining = len;
                let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
                while remaining > 0 {
                    let cap = (remaining as usize).min(buf.len());
                    match file.read(&mut buf[..cap]).await {
                        Ok(0) => break,
                        Ok(n) => {
                            remaining = remaining.saturating_sub(n as u64);
                            if tx
                                .send(Ok(Bytes::copy_from_slice(&buf[..n])))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(err) => {
                            let _ = tx.send(Err(err)).await;
                            break;
                        }
                    }
                }
            });
            (
                StatusCode::OK,
                resp_headers,
                Body::new(ZipStreamBody { rx }),
            )
                .into_response()
        }
    }
}
