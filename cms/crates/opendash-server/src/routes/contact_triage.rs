//! Admin inbox triage and bounded CSV export.
use crate::{
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    routes::settings::no_store_headers,
    storage::contact_triage as store,
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sqlx::SqlitePool;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchBody {
    triage_status: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkBody {
    ids: Vec<i64>,
    action: String,
}

pub async fn patch(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<PatchBody>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    store::validate_status(&body.triage_status)?;
    store::bulk(&db, &[id], &body.triage_status).await?;
    Ok((
        no_store_headers(None),
        Json(serde_json::json!({"id":id,"triage_status":body.triage_status})),
    )
        .into_response())
}
pub async fn bulk(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Json(body): Json<BulkBody>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    Ok((
        no_store_headers(None),
        Json(store::bulk(&db, &body.ids, &body.action).await?),
    )
        .into_response())
}
pub(crate) fn csv_response(name: &'static str, csv: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, name),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        csv,
    )
        .into_response()
}
pub(crate) fn count_header(count: i64) -> ApiResult<axum::http::HeaderValue> {
    count
        .to_string()
        .parse()
        .map_err(|_| ApiError::internal("Invalid count."))
}
