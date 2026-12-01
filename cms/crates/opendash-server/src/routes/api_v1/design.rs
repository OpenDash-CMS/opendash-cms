use axum::{Extension, Json, Router, extract::State, http::HeaderMap, routing::get};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::require_api_scope,
    routes::themes::ThemeStoreRoot,
    storage::{
        media::list_filtered as list_media_filtered,
        menu::list_menus,
        settings::{get_active_public_theme_options, get_reading},
    },
};

use super::ApiV1Error;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/theme-options", get(theme_options_get))
        .route("/api/v1/menus", get(menus_get))
        .route("/api/v1/settings/reading", get(reading_get))
        .route("/api/v1/media", get(media_get))
}

async fn theme_options_get(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let options = get_active_public_theme_options(&db).await?;
    Ok(Json(
        serde_json::to_value(options).unwrap_or_else(|_| json!({})),
    ))
}

async fn menus_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let items = list_menus(&db, 50, 0).await?;
    Ok(Json(json!({ "items": items })))
}

async fn reading_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let reading = get_reading(&db).await?;
    Ok(Json(
        serde_json::to_value(reading).unwrap_or_else(|_| json!({})),
    ))
}

async fn media_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    let items = list_media_filtered(&db, None, 50, 0).await?;
    Ok(Json(json!({ "items": items })))
}
