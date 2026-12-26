use std::collections::BTreeMap;

use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
};
use opendash_core::{api_auth::ApiScope, builder::BuilderDocument, theme::TemplateCandidate};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        require_admin_api_scope, require_admin_api_scope_for_mutation,
        require_api_scope_for_mutation,
    },
    routes::themes::ThemeStoreRoot,
    seo::SeoMetadataInput,
    storage::{
        menu::{
            MenuItemInput, create_menu_admin, list_menus, put_menu_slots_for_locale,
            update_menu_with_title,
        },
        overrides::save_typed_override_fenced,
        seo::put_entry_seo_for_actor,
        settings::{
            DesignTokensOverrideOutcome, ReadingSettingsInput, ThemeOptionsOutcome,
            get_active_public_theme_options, get_design_tokens_override, get_reading,
            put_design_tokens_override, put_theme_options_for_locale, save_reading_for_locale,
        },
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/theme-options",
            get(theme_options_get).put(theme_options_put),
        )
        .route(
            "/api/v1/design-tokens",
            get(design_tokens_get).put(design_tokens_put),
        )
        .route("/api/v1/template-overrides", put(template_overrides_put))
        .route("/api/v1/menus", get(menus_get).post(menus_create))
        .route("/api/v1/menus/{id}", put(menus_update))
        .route("/api/v1/menus/slots", put(menus_slots_put))
        .route(
            "/api/v1/settings/reading",
            get(reading_get).put(reading_put),
        )
        .route("/api/v1/entries/{type_key}/{id}/seo", put(entry_seo_put))
}

#[derive(Deserialize)]
struct ThemeOptionsPut {
    theme_id: String,
    values: BTreeMap<String, Value>,
    #[serde(default)]
    locale: Option<String>,
}

#[derive(Deserialize)]
struct DesignTokensPut {
    tokens: Value,
}

#[derive(Deserialize)]
struct TemplateOverridePut {
    target: TemplateCandidate,
    document: BuilderDocument,
    source_token: String,
    #[serde(default)]
    region_key: Option<String>,
}

#[derive(Deserialize)]
struct MenuCreateInput {
    menu_key: String,
    title: String,
}

#[derive(Deserialize)]
struct MenuUpdateInput {
    title: String,
    items: Vec<MenuItemInput>,
}

#[derive(Deserialize)]
struct MenuSlotsPut {
    theme_id: String,
    #[serde(default)]
    locale: Option<String>,
    assignments: BTreeMap<String, Option<i64>>,
}

async fn theme_options_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let options = get_active_public_theme_options(&state.db).await?;
    Ok(Json(
        serde_json::to_value(options).unwrap_or_else(|_| json!({})),
    ))
}

async fn theme_options_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ThemeOptionsPut>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    match put_theme_options_for_locale(
        &state.db,
        &input.theme_id,
        version,
        input.values,
        input.locale.as_deref(),
    )
    .await?
    {
        ThemeOptionsOutcome::Saved(saved) => {
            record_bearer_audit(
                &state.db,
                &actor,
                "PUT",
                "/api/v1/theme-options",
                StatusCode::OK,
            )
            .await;
            Ok(Json(
                serde_json::to_value(saved).unwrap_or_else(|_| json!({})),
            ))
        }
        ThemeOptionsOutcome::Stale => Err(ApiV1Error::new(
            StatusCode::PRECONDITION_FAILED,
            "precondition_failed",
            "Theme options version changed.",
        )),
        ThemeOptionsOutcome::NotFound => Err(ApiV1Error::not_found("Theme not found.")),
    }
}

async fn design_tokens_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let (version, tokens) = get_design_tokens_override(&state.db).await?;
    Ok(Json(json!({ "version": version, "tokens": tokens })))
}

async fn design_tokens_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<DesignTokensPut>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    match put_design_tokens_override(&state.db, version, input.tokens).await? {
        DesignTokensOverrideOutcome::Saved { version, tokens } => {
            record_bearer_audit(
                &state.db,
                &actor,
                "PUT",
                "/api/v1/design-tokens",
                StatusCode::OK,
            )
            .await;
            Ok(Json(json!({
                "version": version,
                "tokens": tokens,
            })))
        }
        DesignTokensOverrideOutcome::Stale => Err(ApiV1Error::new(
            StatusCode::PRECONDITION_FAILED,
            "precondition_failed",
            "Design tokens version changed.",
        )),
    }
}

async fn template_overrides_put(
    State(state): State<AppState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    Json(input): Json<TemplateOverridePut>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let expected = if headers.contains_key(axum::http::header::IF_MATCH) {
        Some(parse_if_match_version(&headers)?)
    } else {
        None
    };
    let saved = save_typed_override_fenced(
        &state.db,
        &themes_root.0,
        &input.target,
        &input.document,
        expected,
        &input.source_token,
        input.region_key.as_deref(),
    )
    .await?;
    crate::routes::public_content::warm::home();
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        "/api/v1/template-overrides",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(saved).unwrap_or_else(|_| json!({})),
    ))
}

async fn menus_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let items = list_menus(&state.db, 50, 0).await?;
    Ok(Json(json!({ "items": items })))
}

async fn menus_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<MenuCreateInput>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let menu = create_menu_admin(&state.db, &input.menu_key, &input.title).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/menus",
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(menu).unwrap_or_else(|_| json!({}))),
    ))
}

async fn menus_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(input): Json<MenuUpdateInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    let menu = update_menu_with_title(&state.db, id, version, &input.title, &input.items).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/menus/{id}"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(menu).unwrap_or_else(|_| json!({})),
    ))
}

async fn menus_slots_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<MenuSlotsPut>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    let snap = put_menu_slots_for_locale(
        &state.db,
        &input.theme_id,
        input.locale.as_deref(),
        version,
        &input.assignments,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        "/api/v1/menus/slots",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(snap).unwrap_or_else(|_| json!({})),
    ))
}

async fn reading_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let reading = get_reading(&state.db).await?;
    Ok(Json(
        serde_json::to_value(reading).unwrap_or_else(|_| json!({})),
    ))
}

async fn reading_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ReadingSettingsInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    let refresh_registry = input.posts_per_page.is_some();
    let saved = save_reading_for_locale(&state.db, None, input, version).await?;
    if refresh_registry {
        *state.content_registry.write().await =
            crate::storage::content::load_content_type_catalog(&state.db).await?;
    }
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        "/api/v1/settings/reading",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(saved).unwrap_or_else(|_| json!({})),
    ))
}

async fn entry_seo_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Json(input): Json<SeoMetadataInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    let saved =
        put_entry_seo_for_actor(&state.db, &type_key, id, version, input, Some(&actor)).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/entries/{type_key}/{id}/seo"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(saved).unwrap_or_else(|_| json!({})),
    ))
}
