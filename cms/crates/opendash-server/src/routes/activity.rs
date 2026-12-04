use crate::l10n::host_extractors::HostQuery;
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{Role, require_session},
    error::ApiResult,
    storage::activity_logs::{ActivityListQuery, list_activity_logs},
};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/admin/activity", get(activity_list))
}

#[derive(Debug, Deserialize)]
pub struct ActivityQueryParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    pub actor_type: Option<String>,
    pub category: Option<String>,
    pub q: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

pub async fn activity_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(params): HostQuery<ActivityQueryParams>,
) -> ApiResult<Response> {
    let session = require_session(&headers, &db).await?;
    let is_admin = session.user.role == Role::Admin;
    let query = ActivityListQuery {
        limit: params.limit.unwrap_or(20),
        offset: params.offset.unwrap_or(0),
        actor_type: params.actor_type,
        category: params.category,
        q: params.q,
        from: params.from,
        to: params.to,
    };
    let result = list_activity_logs(&db, &query, is_admin).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(result)).into_response())
}
