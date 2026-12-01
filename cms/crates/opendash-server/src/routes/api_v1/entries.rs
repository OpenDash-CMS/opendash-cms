use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::get,
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{app::AppState, auth::require_api_scope, storage::entries as entry_storage};

use super::ApiV1Error;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/content-types/{type_key}/entries",
            get(list_entries),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}",
            get(get_entry),
        )
}

#[derive(Deserialize, Default)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_entries(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(type_key): Path<String>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);
    let items = entry_storage::list_entries(
        &db,
        &type_key,
        limit,
        offset,
        entry_storage::EntryFilters::default(),
    )
    .await?;
    Ok(Json(json!({ "items": items })))
}

async fn get_entry(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    let entry = entry_storage::get_entry(&db, &type_key, id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Entry not found."))?;
    Ok(Json(
        serde_json::to_value(entry).unwrap_or_else(|_| json!({})),
    ))
}
