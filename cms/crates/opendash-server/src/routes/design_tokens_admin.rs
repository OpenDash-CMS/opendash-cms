//! Admin-only endpoint for theme-scoped Design Tokens (`_design_tokens_override`).
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    routes::{
        settings::{no_store_headers, parse_if_match},
        themes::ThemeStoreRoot,
    },
    storage::settings::{
        DesignTokensOverrideOutcome, get_admin_design_tokens_snapshot, put_design_tokens_override,
    },
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignTokensAdminPutInput {
    pub tokens: serde_json::Value,
}

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/admin/settings/design-tokens",
        get(design_tokens_admin_get)
            .put(design_tokens_admin_put)
            .layer(DefaultBodyLimit::max(64 * 1024)),
    )
}

pub async fn design_tokens_admin_get(
    State(state): State<AppState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let snapshot =
        get_admin_design_tokens_snapshot(&state.db, &themes_root.0, state.recovery.is_safe_mode())
            .await?;
    Ok((no_store_headers(Some(snapshot.version)), Json(snapshot)).into_response())
}

pub async fn design_tokens_admin_put(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    input: Result<Json<DesignTokensAdminPutInput>, JsonRejection>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &state.db).await?;
    let version = parse_if_match(&headers)?;
    let Json(input) = input.map_err(|err| {
        if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Dữ liệu tùy chọn toàn trang vượt quá 64 KiB.".into(),
            )
        } else {
            ApiError::bad_request("Dữ liệu tùy chọn toàn trang không hợp lệ.")
        }
    })?;
    match put_design_tokens_override(&state.db, version, input.tokens).await? {
        DesignTokensOverrideOutcome::Saved { .. } => {
            let snapshot = get_admin_design_tokens_snapshot(
                &state.db,
                &themes_root.0,
                state.recovery.is_safe_mode(),
            )
            .await?;
            Ok((no_store_headers(Some(snapshot.version)), Json(snapshot)).into_response())
        }
        DesignTokensOverrideOutcome::Stale => Err(ApiError::precondition_failed(
            "Tùy chọn toàn trang đã thay đổi ở phiên khác. Tải lại trước khi lưu.",
        )),
    }
}
