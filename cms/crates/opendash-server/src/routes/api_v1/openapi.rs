use axum::{Json, Router, extract::State, http::HeaderMap, routing::get};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{app::AppState, auth::require_api_scope};

use super::ApiV1Error;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/openapi.json", get(openapi_spec))
}

async fn openapi_spec(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    Ok(Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "OpenDash Agent REST API v1",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Scoped Bearer API for AI agents and automation."
        },
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "od_pat_<64hex>"
                }
            }
        },
        "security": [{ "bearerAuth": [] }],
        "paths": {
            "/api/v1/site/overview": { "get": { "summary": "Site overview", "x-scope": "site:read" } },
            "/api/v1/blocks": { "get": { "summary": "Active block catalog", "x-scope": "site:read" } },
            "/api/v1/patterns": { "get": { "summary": "Theme & site patterns", "x-scope": "site:read" } },
            "/api/v1/content-types/{type_key}/entries": {
                "get": { "summary": "List entries", "x-scope": "content:read" },
                "post": { "summary": "Create draft entry", "x-scope": "content:write" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}": {
                "get": { "summary": "Get entry", "x-scope": "content:read" },
                "put": { "summary": "Update entry", "x-scope": "content:write" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}/publish": {
                "post": { "summary": "Publish entry", "x-scope": "content:publish" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}/unpublish": {
                "post": { "summary": "Unpublish entry", "x-scope": "content:publish" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}/trash": {
                "post": { "summary": "Trash entry", "x-scope": "content:write" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}/restore": {
                "post": { "summary": "Restore trashed entry", "x-scope": "content:write" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}/revisions": {
                "get": { "summary": "List entry revisions", "x-scope": "content:read" }
            },
            "/api/v1/content-types/{type_key}/entries/{id}/revisions/{rev_id}/restore": {
                "post": { "summary": "Restore entry revision", "x-scope": "content:write" }
            },
            "/api/v1/entries/{type_key}/{id}/builder/outline": {
                "get": { "summary": "Get compact Recursive AST outline", "x-scope": "content:read" }
            },
            "/api/v1/entries/{type_key}/{id}/builder/compose": {
                "post": { "summary": "Compose page from theme patterns", "x-scope": "builder:write" }
            },
            "/api/v1/entries/{type_key}/{id}/builder/nodes": {
                "patch": { "summary": "Patch builder block nodes", "x-scope": "builder:write" }
            },
            "/api/v1/entries/{type_key}/{id}/builder/preview": {
                "post": { "summary": "Render builder preview HTML", "x-scope": "content:read" }
            },
            "/api/v1/theme-options": { "get": { "summary": "Get theme options", "x-scope": "site:read" } },
            "/api/v1/menus": { "get": { "summary": "List menus", "x-scope": "site:read" } },
            "/api/v1/settings/reading": { "get": { "summary": "Get reading settings", "x-scope": "site:read" } },
            "/api/v1/media": { "get": { "summary": "List media assets", "x-scope": "content:read" } }
        }
    })))
}
