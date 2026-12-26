//! SEO authoring endpoints; all SQLite access remains in storage.
use crate::l10n::host_extractors::{HostJson, HostPath, HostQuery};
use crate::{
    app::AppState,
    auth::{
        require_admin, require_admin_api_scope, require_admin_with_csrf, require_api_scope,
        require_session, require_session_with_csrf,
    },
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    routes::settings::{no_store_headers, parse_if_match},
    storage::seo,
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use opendash_core::{api_auth::ApiScope, seo::SeoProfile};
use serde::Deserialize;
use serde_json::json;
use sqlx::SqlitePool;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(crate::routes::seo_proposals::router())
        .route(
            "/sitemaps/html",
            get(crate::routes::public_content::html_sitemap_default),
        )
        .route(
            "/sitemaps/html/{locale}",
            get(crate::routes::public_content::html_sitemap_locale),
        )
        .route(
            "/api/admin/seo/home/preview",
            post(home_preview).layer(DefaultBodyLimit::max(16384)),
        )
        .route("/api/admin/seo/sitemap-diagnostics", get(diagnostics_get))
        .route("/api/admin/seo/sitemap/status", get(sitemap_status))
        .route("/api/admin/seo/sitemap/rebuild", post(sitemap_rebuild))
        .route("/api/admin/seo/profiles", get(profiles_get))
        .route(
            "/api/admin/seo/profiles/{scope_kind}/{scope_key}",
            axum::routing::put(profile_put).delete(profile_delete),
        )
        .route("/api/admin/seo/profile-preview", post(profile_preview))
        .route(
            "/api/admin/content-types/{type_key}/entries/{id}/seo/context",
            get(context_get),
        )
        .route(
            "/api/admin/content-types/{type_key}/entries/{id}/seo/analyze",
            post(analyze_snapshot),
        )
        .route("/api/admin/seo/analyze-new/{type_key}", post(analyze_new))
        .layer(DefaultBodyLimit::max(512 * 1024))
}
pub fn api_router() -> Router<AppState> {
    Router::new()
        .merge(crate::routes::seo_proposals::api_router())
        .route("/api/v1/seo/sitemap-diagnostics", get(api_diagnostics))
        .route("/api/v1/seo/explain-url", post(api_explain))
        .route(
            "/api/v1/seo/entries/{type_key}/{id}/context",
            get(api_context),
        )
        .route(
            "/api/v1/seo/entries/{type_key}/{id}/analyze",
            post(api_analyze),
        )
        .layer(DefaultBodyLimit::max(8192))
}
fn json_response(value: impl serde::Serialize) -> Response {
    (no_store_headers(None), Json(value)).into_response()
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct LocaleQuery {
    locale: Option<String>,
}
async fn profiles_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(q): HostQuery<LocaleQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &db).await?;
    Ok(json_response(
        seo::get_profiles(&db, q.locale.as_deref()).await?,
    ))
}
fn addressed_profile(
    kind: String,
    key: String,
    locale: Option<String>,
    mut input: SeoProfile,
) -> ApiResult<SeoProfile> {
    let locale = locale.ok_or_else(|| ApiError::bad_request("An explicit locale is required."))?;
    let key = if matches!(kind.as_str(), "site" | "home") && key == "site" {
        String::new()
    } else {
        key
    };
    if input.scope_kind != kind || input.scope_key != key || input.locale != locale {
        return Err(ApiError::bad_request(
            "Profile identity differs from the URL.",
        ));
    }
    input.scope_kind = kind;
    input.scope_key = key;
    input.locale = locale;
    Ok(input)
}
async fn profile_put(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((kind, key)): HostPath<(String, String)>,
    HostQuery(q): HostQuery<LocaleQuery>,
    HostJson(input): HostJson<SeoProfile>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let profile = addressed_profile(kind, key, q.locale, input)?;
    Ok(json_response(
        seo::save_profile(&db, &profile, parse_if_match(&headers)?, false).await?,
    ))
}
async fn profile_delete(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((kind, key)): HostPath<(String, String)>,
    HostQuery(q): HostQuery<LocaleQuery>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let profile = SeoProfile {
        scope_kind: kind.clone(),
        scope_key: if matches!(kind.as_str(), "site" | "home") && key == "site" {
            String::new()
        } else {
            key
        },
        locale: q
            .locale
            .ok_or_else(|| ApiError::bad_request("An explicit locale is required."))?,
        ..Default::default()
    };
    Ok(json_response(
        seo::save_profile(&db, &profile, parse_if_match(&headers)?, true).await?,
    ))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewInput {
    profile: SeoProfile,
    title: String,
    #[serde(default)]
    excerpt: String,
}
async fn profile_preview(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostJson(input): HostJson<PreviewInput>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let mut conn = db.acquire().await?;
    seo::validate_profile_in_conn(&mut conn, &input.profile).await?;
    drop(conn);
    let mut profiles = seo::get_profiles(&db, Some(&input.profile.locale))
        .await?
        .profiles;
    profiles.retain(|p| {
        p.scope_kind != input.profile.scope_kind || p.scope_key != input.profile.scope_key
    });
    profiles.push(input.profile.clone());
    let general =
        crate::storage::settings::get_general_for_locale(&db, Some(&input.profile.locale)).await?;
    let resolved = seo::resolve_profiles(
        &profiles,
        &input.profile.scope_kind,
        &input.profile.scope_key,
        &input.title,
        &general.site_title,
        &input.excerpt,
        &input.profile.scope_key,
        1,
        Default::default(),
    );
    Ok(json_response(
        json!({"title":resolved.title,"description":resolved.description,"robots":resolved.robots,"title_truncated":resolved.title_truncated,"description_truncated":resolved.description_truncated}),
    ))
}
async fn context_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((key, id)): HostPath<(String, i64)>,
) -> ApiResult<Response> {
    let actor = require_session(&headers, &db).await?;
    Ok(json_response(
        seo::saved_seo_context(&db, &actor, &key, id).await?,
    ))
}
async fn analyze_snapshot(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath((key, id)): HostPath<(String, i64)>,
    HostJson(input): HostJson<seo::SeoAnalyzeRequest>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    super::seo_analysis_limits::check_analysis_limit(&db, &actor)?;
    Ok(json_response(
        seo::analyze_snapshot(&db, &actor, &key, Some(id), input).await?,
    ))
}
async fn analyze_new(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(key): HostPath<String>,
    HostJson(input): HostJson<seo::SeoAnalyzeRequest>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    super::seo_analysis_limits::check_analysis_limit(&db, &actor)?;
    Ok(json_response(
        seo::analyze_snapshot(&db, &actor, &key, None, input).await?,
    ))
}
async fn api_context(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path((key, id)): Path<(String, i64)>,
) -> Result<Response, crate::routes::api_v1::ApiV1Error> {
    let actor = require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    Ok(json_response(
        seo::saved_seo_context(&db, &actor, &key, id).await?,
    ))
}
async fn api_analyze(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path((key, id)): Path<(String, i64)>,
    Json(input): Json<serde_json::Value>,
) -> Result<Response, crate::routes::api_v1::ApiV1Error> {
    let actor = require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    crate::auth::require_csrf(&headers, &actor)?;
    super::seo_analysis_limits::check_analysis_limit(&db, &actor)?;
    if input != json!({}) {
        return Err(ApiError::bad_request("Saved analysis accepts an empty object only.").into());
    }
    Ok(json_response(seo::analyze_context(
        &seo::saved_seo_context(&db, &actor, &key, id).await?,
    )))
}

async fn diagnostics_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(q): HostQuery<seo::SitemapDiagnosticQuery>,
) -> ApiResult<Response> {
    let actor = require_admin(&headers, &db).await?;
    Ok(json_response(
        seo::sitemap_diagnostics(&db, &actor, q).await?,
    ))
}
async fn api_diagnostics(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Query(q): Query<seo::SitemapDiagnosticQuery>,
) -> Result<Response, crate::routes::api_v1::ApiV1Error> {
    let actor = require_admin_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    Ok(json_response(
        seo::sitemap_diagnostics(&db, &actor, q).await?,
    ))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExplainInput {
    url: String,
}
async fn api_explain(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Json(input): Json<ExplainInput>,
) -> Result<Response, crate::routes::api_v1::ApiV1Error> {
    let actor = require_admin_api_scope(&headers, &db, ApiScope::SiteRead).await?;
    crate::auth::require_csrf(&headers, &actor)?;
    Ok(json_response(
        seo::explain_sitemap_url(&db, &actor, &input.url).await?,
    ))
}

async fn home_preview(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(q): HostQuery<LocaleQuery>,
    HostJson(input): HostJson<crate::seo::HomeSeoAuthoringInput>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    Ok(json_response(
        seo::preview_home_seo(&db, q.locale.as_deref(), &input).await?,
    ))
}

pub async fn get_home_seo(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<crate::storage::settings::LocaleQuery>,
) -> ApiResult<impl IntoResponse> {
    require_admin(&headers, &db).await?;
    let snapshot = seo::get_home_seo_for_locale(&db, query.locale.as_deref()).await?;
    Ok((no_store_headers(Some(snapshot.version)), Json(snapshot)))
}

pub async fn put_home_seo(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<crate::storage::settings::LocaleQuery>,
    HostJson(input): HostJson<crate::seo::HomeSeoAuthoringInput>,
) -> ApiResult<impl IntoResponse> {
    require_admin_with_csrf(&headers, &db).await?;
    let expected_version = parse_if_match(&headers)?;
    let snapshot = seo::put_home_seo_for_locale_with_robots(
        &db,
        query.locale.as_deref(),
        expected_version,
        input.metadata(),
        &input.robots,
    )
    .await?;
    Ok((no_store_headers(Some(snapshot.version)), Json(snapshot)))
}

async fn sitemap_status(State(db): State<SqlitePool>, headers: HeaderMap) -> ApiResult<Response> {
    require_admin(&headers, &db).await?;
    Ok((
        no_store_headers(None),
        Json(seo::sitemap_index_status(&db).await?),
    )
        .into_response())
}
async fn sitemap_rebuild(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    seo::request_sitemap_rebuild(&db).await?;
    Ok((
        axum::http::StatusCode::ACCEPTED,
        no_store_headers(None),
        Json(seo::sitemap_index_status(&db).await?),
    )
        .into_response())
}
