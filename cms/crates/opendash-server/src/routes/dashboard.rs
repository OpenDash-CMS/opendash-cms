//! M3-S26: a session-scoped snapshot of built-in Post/Page publication counts.
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use crate::{auth::require_session, error::ApiResult, storage::dashboard};

pub async fn dashboard_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    // Editors intentionally see the same built-in entries as Admins per ADR-0004.
    let actor = require_session(&headers, &db).await?;
    let counts = dashboard::get_dashboard(&db, actor.user.role == crate::auth::Role::Admin).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(counts)).into_response())
}

pub async fn dashboard_widgets_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_session(&headers, &db).await?;
    let is_admin = session.user.role == crate::auth::Role::Admin;
    let items = crate::storage::admin_extensions::active_dashboard_widgets(&db, is_admin).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(serde_json::json!({ "items": items })),
    )
        .into_response())
}

pub async fn plugin_pages_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_session(&headers, &db).await?;
    let is_admin = session.user.role == crate::auth::Role::Admin;
    let items = crate::storage::admin_extensions::active_plugin_pages(&db, is_admin).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(serde_json::json!({ "items": items })),
    )
        .into_response())
}

/// Session-readable site presentation context; general settings remain Admin-only.
pub async fn site_context_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_session(&headers, &db).await?;
    let settings = crate::storage::settings::get_general(&db).await?;
    Ok((
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(serde_json::json!({
            "site_title": settings.site_title,
            "timezone": settings.timezone,
            "date_format": settings.date_format,
            "time_format": settings.time_format,
            "cms_version": env!("CARGO_PKG_VERSION"),
        })),
    )
        .into_response())
}
