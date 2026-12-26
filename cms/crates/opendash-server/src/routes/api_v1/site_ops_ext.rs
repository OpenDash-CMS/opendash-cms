use std::collections::BTreeMap;

use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, patch, post},
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        require_admin_api_scope, require_admin_api_scope_for_mutation, require_api_scope,
        require_api_scope_for_mutation,
    },
    routes::themes::ThemeStoreRoot,
    storage::{
        contact_triage,
        options_pages::{get_options_page_values, list_options_pages, put_options_page_values},
        theme::{activate_folder_theme, list_with_folders},
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/themes", get(themes_list))
        .route("/api/v1/themes/{slug}/activate", post(theme_activate))
        .route("/api/v1/options-pages", get(options_pages_list))
        .route(
            "/api/v1/options-pages/{page_ref}/values",
            get(options_values_get).put(options_values_put),
        )
        .route("/api/v1/contact/submissions", get(contact_list))
        .route(
            "/api/v1/contact/submissions/{id}",
            patch(contact_triage_patch),
        )
}

#[derive(Deserialize, Default)]
struct LimitQuery {
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct OptionsValuesPut {
    #[serde(default)]
    locale: Option<String>,
    #[serde(default)]
    schema_token: Option<String>,
    values: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct ContactTriagePatch {
    triage_status: String,
}

async fn themes_list(
    State(state): State<AppState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let list = list_with_folders(&state.db, Some(&themes_root.0)).await?;
    Ok(Json(serde_json::to_value(list).unwrap_or_default()))
}

async fn theme_activate(
    State(state): State<AppState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let _lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "service_unavailable",
            "Site is draining.",
        )
    })?;
    let version = parse_if_match_version(&headers)?;
    let _out = activate_folder_theme(&state.db, &themes_root.0, &slug, Some(version)).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/themes/{slug}/activate"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({ "activated": true, "slug": slug })))
}

async fn options_pages_list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let items = list_options_pages(&state.db).await?;
    Ok(Json(json!({ "items": items })))
}

async fn options_values_get(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page_ref): Path<String>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let role = match actor.user.role {
        crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
        crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
    };
    let snap = get_options_page_values(&state.db, &page_ref, None, role).await?;
    Ok(Json(serde_json::to_value(snap).unwrap_or_default()))
}

async fn options_values_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page_ref): Path<String>,
    Json(input): Json<OptionsValuesPut>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(&headers, &state.db, &state.recovery, ApiScope::DesignWrite)
            .await?;
    let _lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "service_unavailable",
            "Site is draining.",
        )
    })?;
    let version = parse_if_match_version(&headers)?;
    let role = match actor.user.role {
        crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
        crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
    };
    let saved = put_options_page_values(
        &state.db,
        &page_ref,
        input.locale.as_deref(),
        version,
        input.schema_token.as_deref(),
        input.values,
        role,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/options-pages/{page_ref}/values"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(serde_json::to_value(saved).unwrap_or_default()))
}

async fn contact_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LimitQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let (items, total) = contact_triage::list(&state.db, None, None, None, limit, 0).await?;
    Ok(Json(json!({ "items": items, "total": total })))
}

async fn contact_triage_patch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(input): Json<ContactTriagePatch>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let _lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "service_unavailable",
            "Site is draining.",
        )
    })?;
    contact_triage::validate_status(&input.triage_status)?;
    contact_triage::bulk(&state.db, &[id], &input.triage_status).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PATCH",
        &format!("/api/v1/contact/submissions/{id}"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        json!({ "id": id, "triage_status": input.triage_status }),
    ))
}
