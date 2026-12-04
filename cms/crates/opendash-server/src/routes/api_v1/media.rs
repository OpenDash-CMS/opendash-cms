use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{require_api_scope, require_api_scope_for_mutation},
    config::RecoveryState,
    error::{ApiError, ApiResult},
    media::{DECODE_SLOTS, MAX_MEDIA_BYTES, MediaStore, decode_image},
    operations::SiteCoordinator,
    storage::media::{self as media_storage, MediaAsset},
};

use super::{ApiV1Error, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/media", get(media_list).post(media_upload))
}

#[derive(Deserialize, Default)]
struct MediaListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Deserialize)]
struct MediaUploadInput {
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    content_type: Option<String>,
    data_base64: String,
}

async fn media_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Query(q): Query<MediaListQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);
    let items = media_storage::list_filtered(&db, None, limit, offset).await?;
    Ok(Json(json!({ "items": items })))
}

async fn media_upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<MediaUploadInput>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(&headers, &state.db, &state.recovery, ApiScope::MediaWrite)
            .await?;
    let raw_bytes = decode_base64(&input.data_base64).map_err(ApiV1Error::bad_request)?;
    let declared = input.content_type.as_deref().unwrap_or("");
    let filename_hint = input.filename.as_deref().unwrap_or("upload");
    let asset = upload_image_bytes(
        &state.db,
        &state.media_store,
        &state.coordinator,
        raw_bytes,
        declared,
        filename_hint,
    )
    .await?;
    let raw_bytes = decode_base64(&input.data_base64).map_err(ApiV1Error::bad_request)?;
    let declared = input.content_type.as_deref().unwrap_or("");
    let filename_hint = input.filename.as_deref().unwrap_or("upload");
    let asset = upload_image_bytes(
        &state.db,
        &state.media_store,
        &state.coordinator,
        raw_bytes,
        declared,
        filename_hint,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/media",
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(asset).unwrap_or_else(|_| json!({}))),
    ))
}

pub async fn upload_image_bytes(
    db: &SqlitePool,
    store: &Arc<MediaStore>,
    coordinator: &Arc<SiteCoordinator>,
    raw_bytes: Vec<u8>,
    declared_content_type: &str,
    filename_hint: &str,
) -> ApiResult<MediaAsset> {
    if raw_bytes.is_empty() || raw_bytes.len() > MAX_MEDIA_BYTES {
        return Err(ApiError::bad_request("Ảnh trống hoặc vượt quá 8 MiB."));
    }
    let declared = declared_content_type.to_owned();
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
    let _lease = match coordinator.admit_mutation() {
        Ok(lease) => lease,
        Err(_) => {
            let _ = tokio::fs::remove_dir_all(&stage_dir).await;
            return Err(ApiError::service_unavailable(
                "The system is under maintenance; media uploads are paused.",
            ));
        }
    };
    let res = media_storage::allocate_or_save_with_variants(
        db,
        store,
        &decoded.metadata(clean_name),
        &stage_dir,
        Some(&decoded),
        &decoded.variants,
    )
    .await;
    if res.is_err() {
        let _ = tokio::fs::remove_dir_all(&stage_dir).await;
    }
    res
}

fn sanitize_filename(hint: &str, ext: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::decode_base64;

    #[test]
    fn decode_base64_handles_padding() {
        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
        assert_eq!(decode_base64("SGk=").unwrap(), b"Hi");
        assert_eq!(decode_base64("YQ==").unwrap(), b"a");
        assert!(decode_base64("abc").is_err());
        assert!(decode_base64("@@@@").is_err());
    }
}
