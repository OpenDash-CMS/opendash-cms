use super::ApiV1Error;
use crate::{app::AppState, auth::require_api_scope};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::get,
};
use opendash_core::{api_auth::ApiScope, field_discovery as fields, schemas::schema_json_for_kind};
use serde_json::{Value, json};
use sqlx::SqlitePool;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/field-types", get(list_types))
        .route("/api/v1/field-types/{type}", get(field_type))
        .route("/api/v1/field-sets", get(list_sets))
        .route("/api/v1/field-sets/core/{key}", get(field_set))
        .route("/api/v1/schemas/{kind}", get(schema))
}

type ResultJson = Result<Json<Value>, ApiV1Error>;

async fn list_types(State(db): State<SqlitePool>, headers: HeaderMap) -> ResultJson {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    Ok(Json(fields::types()))
}
async fn list_sets(State(db): State<SqlitePool>, headers: HeaderMap) -> ResultJson {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    Ok(Json(fields::sets()))
}

fn lookup(key: &str, read: impl FnOnce(&str) -> Option<Value>) -> ResultJson {
    if key.is_empty()
        || key.len() > 64
        || !key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
    {
        return Err(ApiV1Error::bad_request("Invalid discovery key."));
    }
    read(key)
        .map(Json)
        .ok_or_else(|| ApiV1Error::not_found("Unknown discovery key."))
}
async fn field_type(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ResultJson {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    lookup(&id, fields::type_detail)
}
async fn field_set(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(key): Path<String>,
) -> ResultJson {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    lookup(&key, |k| fields::set_detail(&format!("core/{k}")))
}
async fn schema(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path(kind): Path<String>,
) -> ResultJson {
    require_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    lookup(&kind, schema_json_for_kind)
}

pub fn add_paths(paths: &mut serde_json::Map<String, Value>) {
    for (path, param, desc) in [
        ("field-types", "", "Field types and contexts in items"),
        (
            "field-types/{type}",
            "type",
            "Type contexts and variants with input and storage schemas",
        ),
        (
            "field-sets",
            "",
            "Reusable core groups with ordered field_keys in items",
        ),
        (
            "field-sets/core/{key}",
            "key",
            "Group title and ordered FieldSpec fields",
        ),
        (
            "schemas/{kind}",
            "kind",
            "Draft 2020-12 JSON Schema for theme, block, builder, field, field-set, plugin or blueprint",
        ),
    ] {
        let mut op = json!({"summary":desc,"x-scope":"site:read","responses":{"200":{"description":desc},"401":{"description":"Authentication required"},"403":{"description":"Missing site:read"}}});
        if !param.is_empty() {
            op["parameters"] =
                json!([{"in":"path","name":param,"required":true,"schema":{"type":"string"}}]);
            op["responses"]["400"] = json!({"description":"Invalid key"});
            op["responses"]["404"] = json!({"description":"Unknown key"});
        }
        paths.insert(format!("/api/v1/{path}"), json!({"get":op}));
    }
}
