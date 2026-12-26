use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::CommerceSettingsV1;
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    auth::{forbid_bearer_token, require_admin_with_csrf, require_session},
    error::{ApiError, ApiResult},
    l10n::host_extractors::HostJson,
    routes::settings::{no_store_headers, parse_if_match},
    storage::{
        commerce as commerce_storage, content as content_storage, settings as settings_storage,
    },
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToggleCommerceRequest {
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurgeCommerceRequest {
    pub confirm: String,
}

pub async fn get_commerce_settings_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_session(&headers, &state.db).await?;
    let enabled = settings_storage::is_commerce_enabled(&state.db).await?;
    let (settings, version) = settings_storage::get_commerce_settings(&state.db).await?;
    let body = if session.user.role == crate::auth::Role::Admin {
        json!({
            "enabled": enabled,
            "settings": settings,
            "version": version,
        })
    } else {
        json!({
            "enabled": enabled,
            "settings": {
                "currency": settings.currency,
                "tax": settings.tax,
            },
            "version": version,
        })
    };
    Ok((no_store_headers(Some(version)), Json(body)).into_response())
}

pub async fn put_commerce_settings_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<CommerceSettingsV1>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; không thể lưu cài đặt Commerce.",
        ));
    }
    let expected_version = parse_if_match(&headers)?;
    let (saved, next_version) =
        settings_storage::save_commerce_settings(&state.db, &actor, expected_version, &input)
            .await?;
    Ok((
        no_store_headers(Some(next_version)),
        Json(json!({
            "settings": saved,
            "version": next_version,
        })),
    )
        .into_response())
}

pub async fn toggle_commerce_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<ToggleCommerceRequest>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; không thể bật/tắt Commerce.",
        ));
    }
    let outcome = commerce_storage::toggle_commerce(&state.db, &actor, input.enabled).await?;
    *state.content_registry.write().await =
        content_storage::load_content_type_catalog(&state.db).await?;
    Ok((StatusCode::OK, no_store_headers(None), Json(outcome)).into_response())
}

pub async fn purge_commerce_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<PurgeCommerceRequest>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    forbid_bearer_token(&actor)?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; không thể xóa dữ liệu Commerce.",
        ));
    }
    if input.confirm.trim() != "PURGE COMMERCE DATA" {
        return Err(ApiError::bad_request(
            "Chuỗi xác nhận phải chính xác là 'PURGE COMMERCE DATA'.",
        ));
    }
    commerce_storage::purge_commerce_data(&state.db, &actor).await?;
    *state.content_registry.write().await =
        content_storage::load_content_type_catalog(&state.db).await?;
    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({ "purged": true })),
    )
        .into_response())
}

pub async fn list_attributes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    Ok((
        no_store_headers(None),
        Json(commerce_storage::attributes::list(&state.db).await?),
    )
        .into_response())
}
pub async fn save_attribute(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(data): HostJson<commerce_storage::attributes::Attribute>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở trong chế độ an toàn.",
        ));
    }
    Ok((
        no_store_headers(None),
        Json(commerce_storage::attributes::save(&state.db, &actor, data).await?),
    )
        .into_response())
}
