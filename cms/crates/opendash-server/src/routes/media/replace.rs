//! Admin-only atomic in-place media replace handler (`PUT /api/admin/media/{id}/file`).

use crate::l10n::host_extractors::HostPath;
use std::{pin::Pin, sync::Arc};

use axum::{
    Json,
    body::{Body, HttpBody},
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::io::AsyncWriteExt;

use super::upload_and_read::display_filename;
use crate::{
    auth::require_admin_with_csrf,
    error::{ApiError, ApiResult},
    media::{
        DECODE_SLOTS, MAX_MEDIA_BYTES, MediaStore, ReplaceStagingGuard, StagedReplaceContent,
        StagedReplacePayload, VIDEO_INGEST_SLOTS, decode_image,
        execute_replace_swap_and_commit_with_lease,
    },
    media_video::{MAX_VIDEO_BYTES, inspect_mp4},
    operations::SiteCoordinator,
    storage::media as media_storage,
};

pub async fn media_replace(
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    mut body: Body,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    let (expected_gen, expected_ver) = crate::media_lifecycle::parse_media_if_match(&headers)?;
    if !media_storage::valid_media_id(&id) {
        return Err(ApiError::bad_request("Mã media không hợp lệ."));
    }

    let current = media_storage::find(&db, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy media."))?;
    if current.generation != expected_gen || current.version != expected_ver {
        return Err(ApiError::precondition_failed(
            "Phiên bản hoặc generation của media đã thay đổi.",
        ));
    }

    let declared_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .map(str::trim)
        .unwrap_or("")
        .to_ascii_lowercase();
    if current.kind == "image" && !declared_type.starts_with("image/") {
        return Err(ApiError::unprocessable(
            "Cannot replace an image with a non-image file.",
        ));
    }
    if current.kind == "video" && declared_type != "video/mp4" {
        return Err(ApiError::unprocessable(
            "The replacement file for a video must be video/mp4.",
        ));
    }

    let max_bytes = if current.kind == "image" {
        MAX_MEDIA_BYTES
    } else {
        MAX_VIDEO_BYTES
    };
    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok())
    {
        if len == 0 {
            return Err(ApiError::bad_request(
                "The replacement file is empty (0 bytes).",
            ));
        }
        if len > max_bytes {
            return Err(ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Replacement file exceeds the maximum permitted size.".into(),
            ));
        }
    }

    let job_id = crate::auth::generate_random_token();
    let stage_dir = store.create_replace_staging_dir(&job_id).await?;
    let stage_guard = ReplaceStagingGuard::new(stage_dir.clone());

    let mut content = if current.kind == "image" {
        let mut buf = Vec::new();
        while let Some(frame_res) =
            std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await
        {
            let frame = frame_res.map_err(|_| {
                ApiError::bad_request("The replacement file upload stream was interrupted.")
            })?;
            if let Some(chunk) = frame.data_ref() {
                if buf.len().saturating_add(chunk.len()) > max_bytes {
                    return Err(ApiError(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "Replacement image exceeds the limit of 8 MiB.".into(),
                    ));
                }
                buf.extend_from_slice(chunk);
            }
        }
        if buf.is_empty() {
            return Err(ApiError::bad_request(
                "The replacement image is empty (0 bytes).",
            ));
        }
        let _slot = DECODE_SLOTS
            .acquire()
            .await
            .map_err(|_| ApiError::internal("Bộ xử lý ảnh không khả dụng."))?;
        let mime_owned = declared_type.clone();
        let decoded = tokio::task::spawn_blocking(move || decode_image(buf, &mime_owned))
            .await
            .map_err(|_| ApiError::internal("Could not decode the replacement image."))??;
        let variants = store
            .stage_replace_image_bundle(&stage_dir, &id, expected_ver + 1, &decoded)
            .await?;
        let filename = display_filename(&headers, decoded.extension);
        StagedReplaceContent::Image {
            decoded,
            filename,
            variants,
        }
    } else {
        let _slot = VIDEO_INGEST_SLOTS.try_acquire().map_err(|_| {
            ApiError::too_many_requests("Too many videos are being processed concurrently.")
        })?;
        let video_stage_path = stage_dir.join("canonical.mp4");
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&video_stage_path)
            .await
            .map_err(|_| {
                ApiError::internal("Could not open the temporary file for video replacement.")
            })?;
        let mut hasher = Sha256::new();
        let mut total_bytes: u64 = 0;
        while let Some(frame_res) =
            std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await
        {
            let frame = frame_res.map_err(|_| {
                ApiError::bad_request("The replacement video upload stream was interrupted.")
            })?;
            if let Some(chunk) = frame.data_ref() {
                let next_total = total_bytes
                    .checked_add(chunk.len() as u64)
                    .ok_or_else(|| ApiError::bad_request("Kích thước video vượt giới hạn."))?;
                if next_total > MAX_VIDEO_BYTES as u64 {
                    return Err(ApiError(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "Replacement video exceeds the limit of 100 MiB.".into(),
                    ));
                }
                hasher.update(chunk);
                file.write_all(chunk)
                    .await
                    .map_err(|_| ApiError::internal("Không ghi được dữ liệu video tạm."))?;
                total_bytes = next_total;
            }
        }
        if total_bytes == 0 {
            return Err(ApiError::bad_request(
                "The replacement video is empty (0 bytes).",
            ));
        }
        file.sync_all()
            .await
            .map_err(|_| ApiError::internal("Could not sync the temporary video file."))?;
        drop(file);

        let sha256 = format!("{:x}", hasher.finalize());
        let inspect_path = video_stage_path.clone();
        let validated =
            tokio::task::spawn_blocking(move || inspect_mp4(&inspect_path, total_bytes, sha256))
                .await
                .map_err(|_| ApiError::internal("Could not inspect the replacement video."))??;
        let filename = display_filename(&headers, "mp4");
        let meta = validated.metadata(filename);
        StagedReplaceContent::Video {
            content_sha256: meta.content_sha256,
            filename: meta.filename,
            mime_type: meta.mime_type,
            extension: meta.extension,
            byte_size: meta.byte_size,
            width: meta.width,
            height: meta.height,
            duration_ms: meta.duration_ms.unwrap_or(1),
            video_codec: meta.video_codec.unwrap_or_else(|| "h264".to_string()),
            audio_codec: meta.audio_codec,
            staged_file_rel: "canonical.mp4".to_string(),
        }
    };

    let outcome = match &content {
        StagedReplaceContent::Image {
            decoded, filename, ..
        } => {
            hooks
                .dispatch_media_before_upload(
                    opendash_core::hooks::ExecutionPrincipal::Admin,
                    crate::hooks::MediaBeforeUploadRequest {
                        operation: "replace",
                        media_id: Some(&current.id),
                        kind: "image",
                        filename,
                        title: (!current.title.is_empty()).then_some(current.title.as_str()),
                        alt_text: (!current.alt_text.is_empty())
                            .then_some(current.alt_text.as_str()),
                        mime_type: decoded.mime_type,
                        extension: decoded.extension,
                        byte_size: i64::try_from(decoded.original.len()).unwrap_or(0),
                        width: Some(i64::from(decoded.width)),
                        height: Some(i64::from(decoded.height)),
                        duration_ms: None,
                        content_sha256: &decoded.id,
                        actor_user_id: Some(actor.user.id),
                    },
                )
                .await?
        }
        StagedReplaceContent::Video {
            content_sha256,
            filename,
            mime_type,
            extension,
            byte_size,
            width,
            height,
            duration_ms,
            ..
        } => {
            hooks
                .dispatch_media_before_upload(
                    opendash_core::hooks::ExecutionPrincipal::Admin,
                    crate::hooks::MediaBeforeUploadRequest {
                        operation: "replace",
                        media_id: Some(&current.id),
                        kind: "video",
                        filename,
                        title: (!current.title.is_empty()).then_some(current.title.as_str()),
                        alt_text: (!current.alt_text.is_empty())
                            .then_some(current.alt_text.as_str()),
                        mime_type,
                        extension,
                        byte_size: *byte_size,
                        width: Some(*width),
                        height: Some(*height),
                        duration_ms: Some(*duration_ms),
                        content_sha256,
                        actor_user_id: Some(actor.user.id),
                    },
                )
                .await?
        }
        StagedReplaceContent::WithMetadata { .. } => unreachable!(),
    };
    match &mut content {
        StagedReplaceContent::Image { filename, .. }
        | StagedReplaceContent::Video { filename, .. } => *filename = outcome.filename,
        StagedReplaceContent::WithMetadata { .. } => {}
    }
    let payload_content = if outcome.title_modified || outcome.alt_text_modified {
        StagedReplaceContent::WithMetadata {
            inner: Box::new(content),
            title_override: outcome.title_modified.then_some(outcome.title),
            alt_text_override: outcome.alt_text_modified.then_some(outcome.alt_text),
        }
    } else {
        content
    };

    let (details, lease) = execute_replace_swap_and_commit_with_lease(
        &db,
        &store,
        &coordinator,
        &current,
        StagedReplacePayload {
            job_id,
            stage_guard,
            content: payload_content,
        },
    )
    .await?;
    hooks.enqueue_media_after_upload(
        opendash_core::hooks::ExecutionPrincipal::Admin,
        "replace",
        &details.asset,
        false,
        Some(actor.user.id),
        lease,
    );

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
