use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::ExternalDigitalFileInput;
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    auth::{require_session, require_session_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostBytes, HostJson, HostPath, HostQuery},
    routes::settings::no_store_headers,
    storage::commerce::{self as commerce_storage, UploadDigitalBlobInput},
};

#[derive(Debug, Deserialize)]
pub struct UploadDigitalQuery {
    pub title: Option<String>,
    pub variant_id: Option<i64>,
    pub max_downloads: Option<i64>,
    pub expires_days: Option<i64>,
}

fn ensure_not_safe_mode(state: &AppState) -> ApiResult<()> {
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    Ok(())
}

fn decode_x_file_name(headers: &HeaderMap) -> String {
    let Some(raw) = headers.get("x-file-name").and_then(|v| v.to_str().ok()) else {
        return "download.bin".to_owned();
    };
    let encoded = format!("filename={raw}");
    url::form_urlencoded::parse(encoded.as_bytes())
        .find(|(k, _)| k == "filename")
        .map(|(_, v)| v.into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "download.bin".to_owned())
}

pub async fn list_digital_files_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let res = commerce_storage::list_product_digital_files(&state.db, entry_id).await?;
    Ok((no_store_headers(None), Json(res)).into_response())
}

pub async fn upload_digital_file_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
    HostQuery(query): HostQuery<UploadDigitalQuery>,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let filename = decode_x_file_name(&headers);
    let title = query
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&filename)
        .to_owned();
    let mime_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let created = commerce_storage::upload_digital_blob(
        &state.db,
        &actor,
        entry_id,
        UploadDigitalBlobInput {
            variant_id: query.variant_id,
            title,
            filename,
            mime_type,
            max_downloads: query.max_downloads,
            expires_days: query.expires_days,
            payload: bytes.to_vec(),
        },
    )
    .await?;
    Ok((StatusCode::CREATED, no_store_headers(None), Json(created)).into_response())
}

pub async fn create_external_digital_file_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
    HostJson(input): HostJson<ExternalDigitalFileInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let created =
        commerce_storage::create_external_digital_file(&state.db, &actor, entry_id, input).await?;
    Ok((StatusCode::CREATED, no_store_headers(None), Json(created)).into_response())
}

pub async fn delete_digital_file_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(file_id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    commerce_storage::delete_digital_file(&state.db, &actor, file_id).await?;
    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({ "ok": true })),
    )
        .into_response())
}
