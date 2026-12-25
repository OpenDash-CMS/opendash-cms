use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    handler::Handler,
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
    media::upload_image_bytes_with_hooks,
    storage::media::{self as media_storage},
};

use super::{ApiV1Error, record_bearer_audit};

pub const MAX_API_V1_MEDIA_JSON_BYTES: usize = 12 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/media",
        get(media_list)
            .post(media_upload.layer(DefaultBodyLimit::max(MAX_API_V1_MEDIA_JSON_BYTES))),
    )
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
    let raw_bytes =
        crate::media::decode_base64_bounded(&input.data_base64, crate::media::MAX_MEDIA_BYTES)
            .map_err(ApiV1Error::bad_request)?;
    let declared = input.content_type.as_deref().unwrap_or("");
    let filename_hint = input.filename.as_deref().unwrap_or("upload");
    let principal = if actor.user.role == crate::auth::Role::Admin {
        opendash_core::hooks::ExecutionPrincipal::Admin
    } else {
        opendash_core::hooks::ExecutionPrincipal::Editor
    };
    let asset = upload_image_bytes_with_hooks(
        &state.db,
        &state.media_store,
        &state.coordinator,
        &state.hooks,
        principal,
        Some(actor.user.id),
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

#[cfg(test)]
mod tests {
    use crate::media::decode_base64;

    #[test]
    fn decode_base64_handles_padding() {
        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
        assert_eq!(decode_base64("SGk=").unwrap(), b"Hi");
        assert_eq!(decode_base64("YQ==").unwrap(), b"a");
        assert!(decode_base64("abc").is_err());
        assert!(decode_base64("@@@@").is_err());
    }
}
