use std::collections::BTreeMap;

use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, patch, post},
};
use opendash_core::{api_auth::ApiScope, content::ContentEntryInput, theme::TemplateCandidate};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{require_api_scope, require_api_scope_for_mutation},
    routes::themes::ThemeStoreRoot,
    seo::SeoMetadataInput,
    storage::{
        contact_triage,
        content::load_content_type_definition,
        entries as entry_storage,
        media::update_metadata as update_media_metadata,
        options_pages::{get_options_page_values, list_options_pages, put_options_page_values},
        overrides::get_template_document,
        redirects::{
            RedirectListFilter, create_manual_redirect, list_manual_redirects, list_not_found_logs,
        },
        seo::{get_home_seo, put_home_seo},
        settings::{GeneralSettingsInput, list_locales, save_general},
        taxonomy::{create_term, delete_term, list_terms},
        theme::{activate_folder_theme, list_with_folders},
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/settings/general", axum::routing::put(general_put))
        .route("/api/v1/locales", get(locales_get))
        .route(
            "/api/v1/taxonomies/{kind}/terms",
            get(terms_list).post(terms_create),
        )
        .route("/api/v1/taxonomies/terms/{id}", delete(terms_delete))
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/translations",
            post(translation_create),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/duplicate",
            post(entry_duplicate),
        )
        .route("/api/v1/media/{id}", patch(media_meta_patch))
        .route("/api/v1/template-document", post(template_doc_get))
        .route("/api/v1/seo/home", get(home_seo_get).put(home_seo_put))
        .route(
            "/api/v1/redirects",
            get(redirects_list).post(redirects_create),
        )
        .route("/api/v1/redirects/404-logs", get(not_found_logs_list))
}

#[derive(Deserialize)]
struct TermCreateInput {
    name: String,
    slug: String,
    #[serde(default)]
    parent_id: Option<i64>,
}

#[derive(Deserialize)]
struct MediaMetaPatch {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    alt_text: Option<String>,
}

#[derive(Deserialize)]
struct RedirectCreateInput {
    source_path: String,
    target_url: String,
    #[serde(default = "default_301")]
    status_code: u16,
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    note: Option<String>,
}
fn default_301() -> u16 {
    301
}
fn default_true() -> bool {
    true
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

async fn general_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<GeneralSettingsInput>,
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
    let saved = save_general(&state.db, input, version).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        "/api/v1/settings/general",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        json!({ "saved": matches!(saved, crate::storage::settings::SaveOutcome::Saved(_)) }),
    ))
}

async fn locales_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let items = list_locales(&state.db).await?;
    Ok(Json(json!({ "items": items })))
}

async fn terms_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(kind): Path<String>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let items = list_terms(&state.db, Some(&kind), 100, 0).await?;
    Ok(Json(json!({ "items": items })))
}

async fn terms_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(kind): Path<String>,
    Json(input): Json<TermCreateInput>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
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
    let term = create_term(
        &state.db,
        &actor,
        &kind,
        &input.name,
        &input.slug,
        input.parent_id,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/taxonomies/{kind}/terms"),
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(term).unwrap_or_default()),
    ))
}

async fn terms_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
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
    let version = parse_if_match_version(&headers)?;
    delete_term(&state.db, &actor, id, version).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "DELETE",
        &format!("/api/v1/taxonomies/terms/{id}"),
        StatusCode::NO_CONTENT,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn translation_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Json(input): Json<entry_storage::CreateEntryTranslationInput>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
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
    let version = parse_if_match_version(&headers)?;
    let plan =
        entry_storage::prepare_entry_translation(&state.db, &actor, &type_key, id, version, &input)
            .await?;
    let created = entry_storage::commit_entry_translation(
        &state.db, &actor, &type_key, id, version, &input, &plan,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/content-types/{type_key}/entries/{id}/translations"),
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(created).unwrap_or_default()),
    ))
}

async fn entry_duplicate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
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
    let src = entry_storage::get_entry(&state.db, &type_key, id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Entry not found."))?;
    let schema = load_content_type_definition(&state.db, &type_key)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Content type not found."))?;
    let ts = crate::auth::current_time_secs();
    let input = ContentEntryInput {
        title: format!("{} (Copy)", src.title),
        slug: format!("{}-copy-{}", src.slug, ts % 100_000),
        locale: Some(src.locale),
        values: src.values,
        term_ids: None,
    };
    let created =
        entry_storage::create_entry(&state.db, &actor, &type_key, &schema, &input).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/content-types/{type_key}/entries/{id}/duplicate"),
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(created).unwrap_or_default()),
    ))
}

async fn media_meta_patch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<MediaMetaPatch>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(&headers, &state.db, &state.recovery, ApiScope::MediaWrite)
            .await?;
    let _lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "service_unavailable",
            "Site is draining.",
        )
    })?;
    let version = parse_if_match_version(&headers)?;
    let updated = update_media_metadata(
        &state.db,
        &id,
        version,
        input.title.as_deref(),
        input.alt_text.as_deref(),
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PATCH",
        &format!("/api/v1/media/{id}"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(serde_json::to_value(updated).unwrap_or_default()))
}

async fn template_doc_get(
    State(state): State<AppState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    Json(target): Json<TemplateCandidate>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let doc = get_template_document(&state.db, &themes_root.0, &target, None).await?;
    Ok(Json(serde_json::to_value(doc).unwrap_or_default()))
}

async fn home_seo_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let snap = get_home_seo(&state.db).await?;
    Ok(Json(serde_json::to_value(snap).unwrap_or_default()))
}

async fn home_seo_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<SeoMetadataInput>,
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
    let saved = put_home_seo(&state.db, version, input).await?;
    record_bearer_audit(&state.db, &actor, "PUT", "/api/v1/seo/home", StatusCode::OK).await;
    Ok(Json(serde_json::to_value(saved).unwrap_or_default()))
}

async fn redirects_list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let page = list_manual_redirects(
        &state.db,
        &RedirectListFilter {
            page: 1,
            per_page: 50,
            q: None,
            status: None,
            enabled: None,
            shadowed: None,
        },
    )
    .await
    .map_err(|e| ApiV1Error::bad_request(format!("{e:?}")))?;
    Ok(Json(serde_json::to_value(page).unwrap_or_default()))
}

async fn redirects_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RedirectCreateInput>,
) -> Result<(StatusCode, Json<Value>), ApiV1Error> {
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
    let item = create_manual_redirect(
        &state.db,
        &input.source_path,
        &input.target_url,
        input.status_code,
        input.enabled,
        input.note.as_deref(),
        false,
        None,
    )
    .await
    .map_err(|e| ApiV1Error::bad_request(format!("{e:?}")))?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/redirects",
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(item).unwrap_or_default()),
    ))
}

async fn not_found_logs_list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let logs = list_not_found_logs(
        &state.db,
        1,
        50,
        None,
        crate::storage::redirects::NotFoundSort::parse(None)
            .map_err(|e| ApiV1Error::bad_request(format!("{e:?}")))?,
    )
    .await
    .map_err(|e| ApiV1Error::bad_request(format!("{e:?}")))?;
    Ok(Json(serde_json::to_value(logs).unwrap_or_default()))
}
