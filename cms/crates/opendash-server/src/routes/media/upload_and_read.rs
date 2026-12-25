//! Authenticated media upload, metadata listing, responsive variant serving, and delete routing.

use crate::l10n::host_extractors::{HostBytes, HostPath, HostQuery};
use std::{path::PathBuf, pin::Pin, sync::Arc};

use axum::{
    Json,
    body::{Body, HttpBody},
    extract::State,
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::media::parse_variant_spec_ext;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::io::AsyncWriteExt;

use crate::{
    auth::{require_admin_with_csrf, require_session, require_session_with_csrf},
    error::{ApiError, ApiResult},
    media::{
        DECODE_SLOTS, LeasedImageTarget, MAX_MEDIA_BYTES, MediaStore, VIDEO_INGEST_SLOTS,
        decode_image, serve_leased_image,
    },
    media_video::{MAX_VIDEO_BYTES, inspect_mp4},
    operations::SiteCoordinator,
    storage::media::{self as media_storage},
};

#[derive(Debug, Deserialize, Default)]
pub struct MediaPagination {
    limit: Option<i64>,
    offset: Option<i64>,
    kind: Option<String>,
    q: Option<String>,
    sort: Option<String>,
}

pub async fn media_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(pagination): HostQuery<MediaPagination>,
) -> ApiResult<Response> {
    require_session(&headers, &db).await?;
    let limit = pagination.limit.unwrap_or(50);
    let offset = pagination.offset.unwrap_or(0);
    if !(1..=100).contains(&limit) || !(0..=1_000_000).contains(&offset) {
        return Err(ApiError::bad_request(
            "Phân trang thư viện media không hợp lệ.",
        ));
    }
    let kind = match pagination.kind.as_deref() {
        None | Some("") | Some("all") => None,
        Some("image") => Some("image"),
        Some("video") => Some("video"),
        Some(_) => return Err(ApiError::bad_request("Bộ lọc loại media không hợp lệ.")),
    };
    let q = pagination.q.as_deref().unwrap_or("").trim();
    let sort = pagination.sort.as_deref().unwrap_or("newest");
    if q.chars().count() > 200 || !matches!(sort, "newest" | "oldest" | "largest" | "name") {
        return Err(ApiError::bad_request("Invalid media search."));
    }
    let (items, total) = media_storage::search(&db, kind, q, sort, limit, offset).await?;
    Ok((
        [
            ("x-total-count", total.to_string()),
            ("cache-control", "private, no-store".into()),
        ],
        Json(items),
    )
        .into_response())
}

pub(super) fn display_filename(headers: &HeaderMap, extension: &str) -> String {
    let fallback = format!("upload.{extension}");
    let Some(raw) = headers
        .get("x-file-name")
        .and_then(|header| header.to_str().ok())
    else {
        return fallback;
    };
    let encoded = format!("filename={raw}");
    let decoded = url::form_urlencoded::parse(encoded.as_bytes())
        .find(|(key, _)| key == "filename")
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();
    let clean: String = decoded
        .chars()
        .filter(|ch| !ch.is_control() && *ch != '/' && *ch != '\\')
        .take(120)
        .collect();
    if clean.trim().is_empty() {
        fallback
    } else {
        clean
    }
}

struct StagingCleanupGuard(Option<PathBuf>);

impl Drop for StagingCleanupGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(path);
            } else {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

pub async fn media_upload(
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    let principal = if actor.user.role == crate::auth::Role::Admin {
        opendash_core::hooks::ExecutionPrincipal::Admin
    } else {
        opendash_core::hooks::ExecutionPrincipal::Editor
    };
    if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
        return Err(ApiError::bad_request("Ảnh trống hoặc vượt quá 8 MiB."));
    }
    let declared_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let _slot = DECODE_SLOTS
        .acquire()
        .await
        .map_err(|_| ApiError::internal("Bộ xử lý ảnh không khả dụng."))?;
    let decoded = tokio::task::spawn_blocking(move || decode_image(bytes.to_vec(), &declared_type))
        .await
        .map_err(|_| ApiError::internal("Không thể xử lý ảnh."))??;
    let filename = display_filename(&headers, decoded.extension);
    let stage_dir = store.create_upload_staging_dir().await?;
    let mut guard = StagingCleanupGuard(Some(stage_dir.clone()));
    store.stage_image_bundle(&stage_dir, &decoded).await?;
    let mut template = decoded.metadata(filename);
    let outcome = hooks
        .dispatch_media_before_upload(
            principal,
            crate::hooks::MediaBeforeUploadRequest {
                operation: "upload",
                media_id: None,
                kind: "image",
                filename: &template.filename,
                title: None,
                alt_text: None,
                mime_type: &template.mime_type,
                extension: &template.extension,
                byte_size: template.byte_size,
                width: Some(template.width),
                height: Some(template.height),
                duration_ms: None,
                content_sha256: &template.content_sha256,
                actor_user_id: Some(actor.user.id),
            },
        )
        .await?;
    template.filename = outcome.filename;
    if outcome.title_modified {
        template.title = outcome.title.unwrap_or_default();
    }
    if outcome.alt_text_modified {
        template.alt_text = outcome.alt_text.unwrap_or_default();
    }
    let lease = coordinator.admit_mutation().map_err(|_| {
        ApiError::service_unavailable("The system is under maintenance; media uploads are paused.")
    })?;
    let (metadata, newly_owned) = media_storage::allocate_with_ownership(
        &db,
        &store,
        &template,
        &stage_dir,
        Some(&decoded),
        &decoded.variants,
    )
    .await?;
    guard.0 = None;
    hooks.enqueue_media_after_upload(
        principal,
        "upload",
        &metadata,
        !newly_owned,
        Some(actor.user.id),
        lease,
    );
    Ok((StatusCode::CREATED, Json(metadata)).into_response())
}

pub async fn media_video_upload(
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    mut body: Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    let principal = if actor.user.role == crate::auth::Role::Admin {
        opendash_core::hooks::ExecutionPrincipal::Admin
    } else {
        opendash_core::hooks::ExecutionPrincipal::Editor
    };
    let _slot = VIDEO_INGEST_SLOTS.try_acquire().map_err(|_| {
        ApiError::too_many_requests("Đang có quá nhiều lượt upload video đồng thời.")
    })?;

    let declared_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|s| s.split(';').next())
        .map(str::trim)
        .unwrap_or("");
    if !declared_type.eq_ignore_ascii_case("video/mp4") {
        return Err(ApiError::unsupported_media_type(
            "Chỉ hỗ trợ upload video định dạng video/mp4.",
        ));
    }

    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok())
        && (len == 0 || len > MAX_VIDEO_BYTES)
    {
        return Err(ApiError::bad_request(
            "Video trống hoặc vượt quá giới hạn 100 MiB.",
        ));
    }

    let staging_path = store.create_video_staging_path().await?;
    let mut guard = StagingCleanupGuard(Some(staging_path.clone()));
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging_path)
        .await
        .map_err(|_| ApiError::internal("Không tạo được file tạm cho video."))?;

    let mut hasher = Sha256::new();
    let mut total_bytes: u64 = 0;

    while let Some(frame_res) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await
    {
        let frame = frame_res.map_err(|_| {
            ApiError::bad_request("Luồng upload video bị gián đoạn hoặc vượt giới hạn.")
        })?;
        if let Some(chunk) = frame.data_ref() {
            let next_total = total_bytes
                .checked_add(chunk.len() as u64)
                .ok_or_else(|| ApiError::bad_request("Kích thước video vượt giới hạn."))?;
            if next_total > MAX_VIDEO_BYTES as u64 {
                return Err(ApiError::bad_request("Video vượt quá giới hạn 100 MiB."));
            }
            hasher.update(chunk);
            file.write_all(chunk)
                .await
                .map_err(|_| ApiError::internal("Không ghi được dữ liệu video tạm."))?;
            total_bytes = next_total;
        }
    }

    if total_bytes == 0 {
        return Err(ApiError::bad_request("Video trống (0 byte)."));
    }
    file.sync_all()
        .await
        .map_err(|_| ApiError::internal("Không đồng bộ được file video tạm."))?;
    drop(file);

    let sha256 = format!("{:x}", hasher.finalize());
    let inspect_path = staging_path.clone();
    let validated =
        tokio::task::spawn_blocking(move || inspect_mp4(&inspect_path, total_bytes, sha256))
            .await
            .map_err(|_| ApiError::internal("Không thể kiểm tra metadata video."))??;

    let filename = display_filename(&headers, "mp4");
    let mut template = validated.metadata(filename);
    let outcome = hooks
        .dispatch_media_before_upload(
            principal,
            crate::hooks::MediaBeforeUploadRequest {
                operation: "upload",
                media_id: None,
                kind: "video",
                filename: &template.filename,
                title: None,
                alt_text: None,
                mime_type: &template.mime_type,
                extension: &template.extension,
                byte_size: template.byte_size,
                width: Some(template.width),
                height: Some(template.height),
                duration_ms: template.duration_ms,
                content_sha256: &template.content_sha256,
                actor_user_id: Some(actor.user.id),
            },
        )
        .await?;
    template.filename = outcome.filename;
    if outcome.title_modified {
        template.title = outcome.title.unwrap_or_default();
    }
    if outcome.alt_text_modified {
        template.alt_text = outcome.alt_text.unwrap_or_default();
    }
    let lease = coordinator.admit_mutation().map_err(|_| {
        ApiError::service_unavailable("The system is under maintenance; video uploads are paused.")
    })?;
    let (metadata, newly_owned) =
        media_storage::allocate_with_ownership(&db, &store, &template, &staging_path, None, &[])
            .await?;
    guard.0 = None;
    hooks.enqueue_media_after_upload(
        principal,
        "upload",
        &metadata,
        !newly_owned,
        Some(actor.user.id),
        lease,
    );
    Ok((StatusCode::CREATED, Json(metadata)).into_response())
}

async fn image_response(
    db: &SqlitePool,
    store: &MediaStore,
    method: &Method,
    headers: &HeaderMap,
    id: &str,
    thumb: bool,
) -> ApiResult<Response> {
    require_session(headers, db).await?;
    if !media_storage::valid_media_id(id) {
        return Err(ApiError::bad_request("Mã media không hợp lệ."));
    }
    // Acquire read lease BEFORE reading DB metadata to eliminate metadata/disk TOCTOU.
    let read_lease = store.acquire_read_lease(id).await?;
    let asset = media_storage::find(db, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Media không tồn tại."))?;
    if thumb && asset.kind == "video" {
        return Err(ApiError::not_found("Video không có thumbnail."));
    }
    if !thumb && asset.kind == "video" {
        let path = store
            .for_asset(&asset)?
            .canonical_path(id, &asset.extension)?;
        return crate::media::stream_authorized_video(
            method, headers, &asset, &path, read_lease, true,
        )
        .await;
    }
    let target = if thumb {
        LeasedImageTarget::Thumbnail(&asset)
    } else {
        LeasedImageTarget::Original(&asset)
    };
    serve_leased_image(store, &read_lease, method, headers, target, false).await
}

pub async fn media_variant(
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    method: Method,
    headers: HeaderMap,
    HostPath((id, spec_ext)): HostPath<(String, String)>,
) -> ApiResult<Response> {
    require_session(&headers, &db).await?;
    if !media_storage::valid_media_id(&id) {
        return Err(ApiError::bad_request("Mã media không hợp lệ."));
    }
    let (spec, format) = parse_variant_spec_ext(&spec_ext)
        .ok_or_else(|| ApiError::bad_request("Invalid media variant format."))?;
    let read_lease = store.acquire_read_lease(&id).await?;
    let asset = media_storage::find(&db, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("Media không tồn tại."))?;
    if asset.kind != "image" {
        return Err(ApiError::not_found(
            "The media does not support image variants.",
        ));
    }
    media_storage::find_variant(&db, &id, asset.version, spec, format)
        .await?
        .ok_or_else(|| ApiError::not_found("The media variant does not exist."))?;
    serve_leased_image(
        &store,
        &read_lease,
        &method,
        &headers,
        LeasedImageTarget::Variant {
            asset: &asset,
            spec,
            format,
        },
        false,
    )
    .await
}

pub async fn media_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    require_session(&headers, &db).await?;
    let details = media_storage::find_details(&db, &id, true)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy media."))?;
    let etag = details.etag.clone();
    Ok((
        StatusCode::OK,
        [
            (header::ETAG, etag.as_str()),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        Json(details),
    )
        .into_response())
}

pub async fn media_delete(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    State(hooks): State<Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    let (expected_gen, expected_ver) = crate::media_lifecycle::parse_media_if_match(&headers)?;
    let pre_delete = media_storage::find(&db, &id).await?;

    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let job = match crate::media_lifecycle::tombstone_media_in_tx(
        &mut tx,
        &id,
        expected_gen,
        expected_ver,
    )
    .await
    {
        Ok(job) => job,
        Err(crate::media_lifecycle::TombstoneError::Referenced(pins)) => {
            return Ok(crate::l10n::error_policy::core_json_error(
                (
                    StatusCode::CONFLICT,
                    [(header::CACHE_CONTROL, "no-store")],
                    Json(serde_json::json!({
                        "error": "Media is in use; cannot delete.",
                        "pins": pins
                    })),
                )
                    .into_response(),
                vec!["/error".to_owned()],
            ));
        }
        Err(crate::media_lifecycle::TombstoneError::Api(err)) => return Err(err),
    };
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();

    let final_job = crate::media_lifecycle::execute_delete_job(&db, &store, job, &lease).await?;
    let status = if final_job.phase == crate::media_lifecycle::MediaDeletePhase::Finalized {
        if let Some(ref asset) = pre_delete {
            hooks.enqueue_media_after_delete(
                opendash_core::hooks::ExecutionPrincipal::Admin,
                asset,
                Some(actor.user.id),
                lease,
            );
        }
        StatusCode::OK
    } else {
        StatusCode::ACCEPTED
    };
    Ok((
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(final_job),
    )
        .into_response())
}

pub async fn media_original(
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    method: Method,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    image_response(&db, &store, &method, &headers, &id, false).await
}

pub async fn media_thumbnail(
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    method: Method,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    image_response(&db, &store, &method, &headers, &id, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_path_segments_from_filename() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-file-name",
            "a%2F..%5Csecret%3Cimg%3E.png".parse().unwrap(),
        );
        assert_eq!(display_filename(&headers, "png"), "a..secret<img>.png");
    }
}
