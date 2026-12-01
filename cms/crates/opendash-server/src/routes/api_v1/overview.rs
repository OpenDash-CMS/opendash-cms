use axum::{Extension, Json, Router, extract::State, http::HeaderMap, routing::get};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::require_api_scope,
    routes::themes::ThemeStoreRoot,
    storage::{
        content::list_content_types,
        menu::list_menus,
        page::load_unified_block_catalog_in_conn,
        patterns::{list as list_site_patterns, list_theme_patterns},
        settings::{get_general, get_reading, list_locales},
        taxonomy::list_definitions,
    },
};

use super::ApiV1Error;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/site/overview", get(site_overview))
        .route("/api/v1/blocks", get(blocks_catalog))
        .route("/api/v1/patterns", get(patterns_catalog))
}

async fn site_overview(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let general = get_general(&db).await?;
    let locales = list_locales(&db).await?;
    let content_types = list_content_types(&db).await?;
    let taxonomies = list_definitions(&db).await?;
    let menus = list_menus(&db, 50, 0).await?;
    let reading = get_reading(&db).await?;
    let theme_patterns = list_theme_patterns(&db, &themes_root.0, None, None).await?;
    let site_patterns = list_site_patterns(&db).await?;
    let mut conn = db.acquire().await?;
    let blocks = load_unified_block_catalog_in_conn(&mut conn).await?;

    Ok(Json(json!({
        "general": general,
        "locales": locales,
        "content_types": content_types,
        "taxonomies": taxonomies,
        "menus": menus,
        "reading": reading,
        "blocks_count": blocks.len(),
        "patterns": {
            "theme_patterns": theme_patterns,
            "site_patterns": site_patterns,
        }
    })))
}

async fn blocks_catalog(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let mut conn = db.acquire().await?;
    let catalog = load_unified_block_catalog_in_conn(&mut conn).await?;
    let items: Vec<Value> = catalog
        .iter()
        .map(|(block_id, entry)| {
            json!({
                "block_id": block_id,
                "schema": entry.descriptor.schema,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

async fn patterns_catalog(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    let theme_patterns = list_theme_patterns(&db, &themes_root.0, None, None).await?;
    let site_patterns = list_site_patterns(&db).await?;
    Ok(Json(json!({
        "theme_patterns": theme_patterns,
        "site_patterns": site_patterns,
    })))
}
