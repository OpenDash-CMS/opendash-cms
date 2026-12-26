use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};

use crate::{
    app::AppState,
    auth::{require_admin_api_scope, require_admin_api_scope_for_mutation},
    l10n::host_extractors::{HostJson, HostPath, HostQuery},
    operations::AdmittedMutation,
    routes::api_v1::{ApiV1Error, parse_if_match_version, record_bearer_audit},
    storage::commerce::{
        self as commerce_storage, AdminReviewQuery, ModerateReviewInput, SafeProductReviewDto,
        SafeReviewsListResponse,
    },
};
use opendash_core::api_auth::ApiScope;

type ReviewEtagHeaders = [(header::HeaderName, String); 1];

pub(super) async fn list_reviews(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(q): HostQuery<AdminReviewQuery>,
) -> Result<Json<SafeReviewsListResponse>, ApiV1Error> {
    let actor = require_admin_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let res = commerce_storage::list_admin_reviews(&state.db, &q).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/commerce/reviews",
        StatusCode::OK,
    )
    .await;
    Ok(Json(res.into()))
}

pub(super) async fn moderate_review(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<ModerateReviewInput>,
) -> Result<(ReviewEtagHeaders, Json<SafeProductReviewDto>), ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentPublish,
    )
    .await?;
    let hdr_ver = if headers.contains_key(header::IF_MATCH) {
        Some(parse_if_match_version(&headers)?)
    } else {
        None
    };
    let expected_ver = match (hdr_ver, input.expected_version) {
        (Some(h), Some(b)) if h != b => {
            return Err(ApiV1Error::new(
                StatusCode::PRECONDITION_FAILED,
                "version_conflict",
                "Phiên bản đánh giá không khớp giữa If-Match và body.",
            ));
        }
        (Some(h), _) => h,
        (None, Some(b)) => b,
        (None, None) => {
            return Err(ApiV1Error::new(
                StatusCode::PRECONDITION_REQUIRED,
                "precondition_required",
                "If-Match header or expected_version field is required.",
            ));
        }
    };
    let (dto, hook_payload) = commerce_storage::moderate_product_review_with_hooks(
        &state.db,
        &actor,
        id,
        expected_ver,
        input,
    )
    .await?;
    if let Some(payload) = hook_payload {
        state
            .hooks
            .spawn_commerce_custom_hook("commerce/review_approved", payload, lease);
    }
    let version = dto.version;
    record_bearer_audit(
        &state.db,
        &actor,
        "PATCH",
        "/api/v1/commerce/reviews/{id}",
        StatusCode::OK,
    )
    .await;
    Ok((
        [(header::ETAG, format!("\"v{version}\""))],
        Json(dto.into()),
    ))
}
