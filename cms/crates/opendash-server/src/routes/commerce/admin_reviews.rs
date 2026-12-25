use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath, HostQuery},
    routes::settings::{no_store_headers, parse_if_match},
    storage::commerce::{self as commerce_storage, AdminReviewQuery, ModerateReviewInput},
};

fn resolve_review_cas_version(headers: &HeaderMap, body_expected: Option<i64>) -> ApiResult<i64> {
    if headers.contains_key(axum::http::header::IF_MATCH) {
        let hdr_ver = parse_if_match(headers)?;
        if let Some(body_ver) = body_expected
            && body_ver != hdr_ver
        {
            return Err(ApiError::precondition_failed(
                "Phiên bản đánh giá không khớp giữa If-Match và body.",
            ));
        }
        return Ok(hdr_ver);
    }
    body_expected.ok_or_else(|| {
        ApiError::precondition_required("Thiếu header If-Match hoặc trường expected_version.")
    })
}

fn ensure_not_safe_mode(state: &AppState) -> ApiResult<()> {
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    Ok(())
}

pub async fn list_reviews_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(q): HostQuery<AdminReviewQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let res = commerce_storage::list_admin_reviews(&state.db, &q).await?;
    Ok((no_store_headers(None), Json(res)).into_response())
}

pub async fn moderate_review_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<ModerateReviewInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = resolve_review_cas_version(&headers, input.expected_version)?;
    let (dto, hook_payload) = commerce_storage::moderate_product_review_with_hooks(
        &state.db,
        &actor,
        id,
        expected_version,
        input,
    )
    .await?;
    if let Some(payload) = hook_payload {
        state
            .hooks
            .spawn_commerce_custom_hook("commerce/review_approved", payload, lease);
    }
    Ok((
        StatusCode::OK,
        no_store_headers(Some(dto.version)),
        Json(dto),
    )
        .into_response())
}

pub async fn delete_review_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = parse_if_match(&headers)?;
    commerce_storage::delete_product_review(&state.db, &actor, id, expected_version).await?;
    Ok((StatusCode::NO_CONTENT, no_store_headers(None)).into_response())
}
