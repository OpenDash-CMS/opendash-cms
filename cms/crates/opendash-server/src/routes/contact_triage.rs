//! Admin inbox triage and bounded CSV export.
use crate::{
    auth::{require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    routes::{contact::SubmissionListQuery, settings::no_store_headers},
    storage::contact_triage as store,
};
use axum::{
    Json,
    extract::{Path, Query, State},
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
pub async fn export(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Query(q): Query<SubmissionListQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &db).await?;
    let (rows, _) = store::list(
        &db,
        q.form_id,
        q.q.as_deref(),
        q.triage_status.as_deref(),
        10_000,
        0,
    )
    .await?;
    let mut csv = String::from("\u{FEFF}id,form,reply_to,message,status,created_at\r\n");
    for r in rows {
        let cols = [
            r.id.to_string(),
            r.form_name,
            r.reply_to_email.unwrap_or_default(),
            r.values_json,
            r.triage_status,
            r.created_at,
        ];
        csv.push_str(
            &cols
                .iter()
                .map(|s| opendash_core::redirects::escape_csv_formula_cell(s))
                .collect::<Vec<_>>()
                .join(","),
        );
        csv.push_str("\r\n");
    }
    Ok(csv_response(
        "attachment; filename=\"contact-submissions.csv\"",
        csv,
    ))
}
pub(crate) fn count_header(count: i64) -> ApiResult<axum::http::HeaderValue> {
    count
        .to_string()
        .parse()
        .map_err(|_| ApiError::internal("Invalid count."))
}
