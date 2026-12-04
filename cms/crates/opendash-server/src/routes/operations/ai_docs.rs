use crate::l10n::host_extractors::HostPath;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use opendash_core::schemas::{ai_docs_markdown, schema_json_for_kind};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::require_admin,
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/schemas/{kind}", get(get_schema_by_kind))
        .route("/api/admin/docs/ai", get(get_ai_docs))
}

async fn get_schema_by_kind(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(kind): HostPath<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let _admin = require_admin(&headers, &db).await?;
    let schema = schema_json_for_kind(&kind)
        .ok_or_else(|| ApiError::not_found("No JSON Schema was found for the requested type."))?;
    Ok(Json(schema))
}

async fn get_ai_docs(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let _admin = require_admin(&headers, &db).await?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/markdown; charset=utf-8")],
        ai_docs_markdown(),
    ))
}
