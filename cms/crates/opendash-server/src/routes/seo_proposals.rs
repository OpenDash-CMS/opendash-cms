use crate::l10n::host_extractors::{HostJson, HostPath, HostQuery};
use crate::{
    app::AppState,
    auth::{
        require_admin_api_scope_for_mutation, require_api_scope, require_api_scope_for_mutation,
        require_session, require_session_with_csrf,
    },
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    routes::{
        api_v1::{ApiV1Error, record_bearer_audit},
        settings::{no_store_headers, parse_if_match},
    },
    storage::seo,
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use opendash_core::{
    api_auth::ApiScope,
    seo::{SeoMetadataPatch, SeoProposalInput},
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::SqlitePool;
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/content-types/{type_key}/entries/{id}/seo",
            get(crate::routes::seo::get_entry_seo)
                .put(crate::routes::seo::put_entry_seo)
                .patch(admin_patch)
                .layer(DefaultBodyLimit::max(
                    crate::routes::seo::MAX_SEO_JSON_BYTES,
                )),
        )
        .route(
            "/api/admin/content-types/{type_key}/entries/{id}/seo/proposals",
            get(list),
        )
        .route("/api/admin/seo/proposals/{id}/dismiss", post(dismiss))
        .layer(DefaultBodyLimit::max(16384))
}
pub fn api_router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/seo/entries/{type_key}/{id}/proposals",
            post(create),
        )
        .route("/api/v1/seo/home", patch(api_home_patch))
        .route("/api/v1/entries/{type_key}/{id}/seo", patch(api_patch))
        .layer(DefaultBodyLimit::max(16384))
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Page {
    limit: Option<i64>,
    offset: Option<i64>,
}
async fn list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((key, id)): HostPath<(String, i64)>,
    HostQuery(q): HostQuery<Page>,
) -> ApiResult<Response> {
    let actor = require_session(&headers, &db).await?;
    Ok((
        no_store_headers(None),
        Json(
            seo::list_seo_proposals(
                &db,
                &actor,
                &key,
                id,
                q.limit.unwrap_or(20),
                q.offset.unwrap_or(0),
            )
            .await?,
        ),
    )
        .into_response())
}
async fn dismiss(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    Ok((
        no_store_headers(None),
        Json(seo::dismiss_seo_proposal(&db, &actor, &id, parse_if_match(&headers)?).await?),
    )
        .into_response())
}
async fn create(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((key, id)): Path<(String, i64)>,
    Json(input): Json<SeoProposalInput>,
) -> Result<Response, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let proposal = seo::create_seo_proposal(&state.db, &actor, &key, id, &input).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "seo_proposal",
        StatusCode::CREATED,
    )
    .await;
    Ok((StatusCode::CREATED, no_store_headers(None), Json(proposal)).into_response())
}
pub fn decode_sparse_body(mut value: Value) -> ApiResult<(SeoMetadataPatch, bool)> {
    let map = value
        .as_object_mut()
        .ok_or_else(|| ApiError::bad_request("Expected a sparse SEO object."))?;
    let allow = match map.remove("allow_public_update") {
        None => false,
        Some(Value::Bool(v)) => v,
        _ => {
            return Err(ApiError::bad_request(
                "allow_public_update must be boolean.",
            ));
        }
    };
    let patch = serde_json::from_value(value)
        .map_err(|_| ApiError::bad_request("Invalid sparse SEO patch."))?;
    Ok((patch, allow))
}
async fn api_patch(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((key, id)): Path<(String, i64)>,
    Json(input): Json<Value>,
) -> Result<Response, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let (patch, allow) = decode_sparse_body(input)?;
    let result = seo::put_sparse_entry_seo(
        &state.db,
        &actor,
        &key,
        id,
        parse_if_match(&headers)?,
        &patch,
        allow,
    )
    .await?;
    record_bearer_audit(&state.db, &actor, "PATCH", "entry_seo", StatusCode::OK).await;
    Ok((
        no_store_headers(Some(result.seo.entry_version)),
        Json(result),
    )
        .into_response())
}
pub async fn admin_patch(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((key, id)): HostPath<(String, i64)>,
    HostJson(input): HostJson<Value>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    let (patch, allow) = decode_sparse_body(input)?;
    let result = seo::put_sparse_entry_seo(
        &db,
        &actor,
        &key,
        id,
        parse_if_match(&headers)?,
        &patch,
        allow,
    )
    .await?;
    Ok((
        no_store_headers(Some(result.seo.entry_version)),
        Json(result),
    )
        .into_response())
}

async fn api_home_patch(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<Value>,
) -> Result<Response, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let locale = match input.as_object_mut().and_then(|o| o.remove("locale")) {
        None => None,
        Some(Value::String(v)) => Some(v),
        _ => return Err(ApiError::bad_request("locale must be a string.").into()),
    };
    let (patch, allow) = decode_sparse_body(input)?;
    let result = seo::put_sparse_home_seo(
        &state.db,
        &actor,
        locale.as_deref(),
        parse_if_match(&headers)?,
        &patch,
        allow,
    )
    .await?;
    record_bearer_audit(&state.db, &actor, "PATCH", "home_seo", StatusCode::OK).await;
    Ok((no_store_headers(Some(result.version)), Json(result)).into_response())
}
