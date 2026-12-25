use std::sync::Arc;

use image::ImageFormat;
use opendash_core::hooks::sanitize_plain_text;
use sqlx::SqlitePool;

use crate::{
    error::{ApiError, ApiResult},
    media::{DECODE_SLOTS, DecodedMedia, MAX_MEDIA_BYTES, MediaStore, decode_image},
    operations::{MutationLease, SiteCoordinator},
    storage::media::{self as media_storage, MediaAsset},
};

pub fn normalize_media_content_type(raw_bytes: &[u8], declared_content_type: &str) -> String {
    let base = declared_content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let canonical = if base == "image/jpg" {
        "image/jpeg"
    } else {
        base.as_str()
    };
    if canonical.is_empty() || canonical == "application/octet-stream" {
        match image::guess_format(raw_bytes) {
            Ok(ImageFormat::Jpeg) => return "image/jpeg".to_owned(),
            Ok(ImageFormat::Png) => return "image/png".to_owned(),
            Ok(ImageFormat::WebP) => return "image/webp".to_owned(),
            _ => {}
        }
    }
    canonical.to_owned()
}

pub(crate) async fn acquire_decode_slot() -> ApiResult<tokio::sync::SemaphorePermit<'static>> {
    DECODE_SLOTS
        .acquire()
        .await
        .map_err(|_| ApiError::internal("Bộ xử lý ảnh không khả dụng."))
}

pub async fn upload_image_bytes(
    db: &SqlitePool,
    store: &Arc<MediaStore>,
    coordinator: &Arc<SiteCoordinator>,
    raw_bytes: Vec<u8>,
    declared_content_type: &str,
    filename_hint: &str,
) -> ApiResult<MediaAsset> {
    upload_image_bytes_with_options(
        db,
        store,
        coordinator,
        raw_bytes,
        declared_content_type,
        filename_hint,
        None,
        None,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn upload_image_bytes_with_options(
    db: &SqlitePool,
    store: &Arc<MediaStore>,
    coordinator: &Arc<SiteCoordinator>,
    raw_bytes: Vec<u8>,
    declared_content_type: &str,
    filename_hint: &str,
    title: Option<&str>,
    alt_text: Option<&str>,
    existing_lease: Option<&MutationLease>,
) -> ApiResult<MediaAsset> {
    upload_image_bytes_for_host(
        db,
        store,
        coordinator,
        raw_bytes,
        declared_content_type,
        filename_hint,
        title,
        alt_text,
        existing_lease.is_some(),
    )
    .await
}

pub struct StagedImageUpload {
    pub decoded: DecodedMedia,
    pub template: MediaAsset,
    pub stage_dir: std::path::PathBuf,
}

#[allow(clippy::too_many_arguments)]
pub async fn decode_and_stage_image_for_upload(
    store: &MediaStore,
    raw_bytes: Vec<u8>,
    declared_content_type: &str,
    filename_hint: &str,
    title: Option<&str>,
    alt_text: Option<&str>,
) -> ApiResult<StagedImageUpload> {
    if raw_bytes.is_empty() || raw_bytes.len() > MAX_MEDIA_BYTES {
        return Err(ApiError::bad_request("Ảnh trống hoặc vượt quá 8 MiB."));
    }
    let declared = normalize_media_content_type(&raw_bytes, declared_content_type);
    let _slot = DECODE_SLOTS
        .acquire()
        .await
        .map_err(|_| ApiError::internal("Bộ xử lý ảnh không khả dụng."))?;
    let decoded = tokio::task::spawn_blocking(move || decode_image(raw_bytes, &declared))
        .await
        .map_err(|_| ApiError::internal("Không thể xử lý ảnh."))??;
    let clean_name = sanitize_filename(filename_hint, decoded.extension);
    let stage_dir = store.create_upload_staging_dir().await?;
    if let Err(err) = store.stage_image_bundle(&stage_dir, &decoded).await {
        let _ = tokio::fs::remove_dir_all(&stage_dir).await;
        return Err(err);
    }
    let mut template = decoded.metadata(clean_name);
    if let Some(t) = title {
        template.title = sanitize_plain_text(t, 200);
    }
    if let Some(a) = alt_text {
        template.alt_text = sanitize_plain_text(a, 500);
    }
    Ok(StagedImageUpload {
        decoded,
        template,
        stage_dir,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn upload_image_bytes_for_host(
    db: &SqlitePool,
    store: &Arc<MediaStore>,
    coordinator: &Arc<SiteCoordinator>,
    raw_bytes: Vec<u8>,
    declared_content_type: &str,
    filename_hint: &str,
    title: Option<&str>,
    alt_text: Option<&str>,
    caller_holds_lease: bool,
) -> ApiResult<MediaAsset> {
    let staged = decode_and_stage_image_for_upload(
        store,
        raw_bytes,
        declared_content_type,
        filename_hint,
        title,
        alt_text,
    )
    .await?;
    let _owned_lease = if caller_holds_lease {
        None
    } else {
        match coordinator.admit_mutation() {
            Ok(lease) => Some(lease),
            Err(_) => {
                let _ = tokio::fs::remove_dir_all(&staged.stage_dir).await;
                return Err(ApiError::service_unavailable(
                    "The system is under maintenance; media uploads are paused.",
                ));
            }
        }
    };
    let res = media_storage::allocate_or_save_with_variants(
        db,
        store,
        &staged.template,
        &staged.stage_dir,
        Some(&staged.decoded),
        &staged.decoded.variants,
    )
    .await;
    if res.is_err() {
        let _ = tokio::fs::remove_dir_all(&staged.stage_dir).await;
    }
    res
}

/// Shared image upload helper with pre-lease `filter:media/before_upload` and post-commit
/// `media/after_upload` dispatch across API v1 and MCP media endpoints.
#[allow(clippy::too_many_arguments)]
pub async fn upload_image_bytes_with_hooks(
    db: &SqlitePool,
    store: &Arc<MediaStore>,
    coordinator: &Arc<SiteCoordinator>,
    hooks: &Arc<crate::hooks::HookDispatcher>,
    principal: opendash_core::hooks::ExecutionPrincipal,
    actor_user_id: Option<i64>,
    raw_bytes: Vec<u8>,
    declared_content_type: &str,
    filename_hint: &str,
) -> ApiResult<MediaAsset> {
    let mut staged = decode_and_stage_image_for_upload(
        store,
        raw_bytes,
        declared_content_type,
        filename_hint,
        None,
        None,
    )
    .await?;
    let outcome = match hooks
        .dispatch_media_before_upload(
            principal,
            crate::hooks::MediaBeforeUploadRequest {
                operation: "upload",
                media_id: None,
                kind: "image",
                filename: &staged.template.filename,
                title: None,
                alt_text: None,
                mime_type: &staged.template.mime_type,
                extension: &staged.template.extension,
                byte_size: staged.template.byte_size,
                width: Some(staged.template.width),
                height: Some(staged.template.height),
                duration_ms: None,
                content_sha256: &staged.template.content_sha256,
                actor_user_id,
            },
        )
        .await
    {
        Ok(o) => o,
        Err(err) => {
            let _ = tokio::fs::remove_dir_all(&staged.stage_dir).await;
            return Err(err);
        }
    };
    staged.template.filename = outcome.filename;
    if outcome.title_modified {
        staged.template.title = outcome.title.unwrap_or_default();
    }
    if outcome.alt_text_modified {
        staged.template.alt_text = outcome.alt_text.unwrap_or_default();
    }
    let lease = match coordinator.admit_mutation() {
        Ok(lease) => lease,
        Err(_) => {
            let _ = tokio::fs::remove_dir_all(&staged.stage_dir).await;
            return Err(ApiError::service_unavailable(
                "The system is under maintenance; media uploads are paused.",
            ));
        }
    };
    let (asset, newly_owned) = match media_storage::allocate_with_ownership(
        db,
        store,
        &staged.template,
        &staged.stage_dir,
        Some(&staged.decoded),
        &staged.decoded.variants,
    )
    .await
    {
        Ok(pair) => pair,
        Err(err) => {
            let _ = tokio::fs::remove_dir_all(&staged.stage_dir).await;
            return Err(err);
        }
    };
    hooks.enqueue_media_after_upload(
        principal,
        "upload",
        &asset,
        !newly_owned,
        actor_user_id,
        lease,
    );
    Ok(asset)
}

pub fn sanitize_filename(hint: &str, ext: &str) -> String {
    let base = hint.rsplit(['/', '\\']).next().unwrap_or("upload").trim();
    let stem = base
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(base)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(48)
        .collect::<String>();
    let stem = if stem.is_empty() {
        "upload".to_string()
    } else {
        stem
    };
    format!("{stem}.{ext}")
}

pub fn decode_base64_bounded(
    input: &str,
    max_decoded_bytes: usize,
) -> Result<Vec<u8>, &'static str> {
    let mut non_ws_len = 0usize;
    let mut tail = [0u8; 2];
    for b in input.bytes() {
        if !b.is_ascii_whitespace() {
            non_ws_len += 1;
            tail[0] = tail[1];
            tail[1] = b;
        }
    }
    if non_ws_len == 0 || !non_ws_len.is_multiple_of(4) {
        return Err("Invalid base64 payload.");
    }
    let pad = match tail {
        [b'=', b'='] => 2,
        [_, b'='] => 1,
        _ => 0,
    };
    let expected_len = (non_ws_len / 4)
        .checked_mul(3)
        .map(|n| n.saturating_sub(pad))
        .ok_or("Base64 payload exceeds the maximum decoded size limit.")?;
    if expected_len > max_decoded_bytes {
        return Err("Base64 payload exceeds the maximum decoded size limit.");
    }
    let out = decode_base64(input)?;
    if out.len() > max_decoded_bytes {
        return Err("Base64 payload exceeds the maximum decoded size limit.");
    }
    Ok(out)
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() || !clean.len().is_multiple_of(4) {
        return Err("Invalid base64 payload.");
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for (idx, chunk) in clean.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == clean.len() / 4;
        let a = b64_val(chunk[0])?;
        let b = b64_val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        match (chunk[2], chunk[3]) {
            (b'=', b'=') if is_last => {}
            (c2, b'=') if is_last => {
                let c = b64_val(c2)?;
                out.push((b << 4) | (c >> 2));
            }
            (c2, c3) => {
                let c = b64_val(c2)?;
                let d = b64_val(c3)?;
                out.push((b << 4) | (c >> 2));
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

fn b64_val(b: u8) -> Result<u8, &'static str> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err("Invalid base64 character."),
    }
}
