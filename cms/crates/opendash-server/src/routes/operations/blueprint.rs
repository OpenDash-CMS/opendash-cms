use crate::l10n::host_extractors::{HostJson, HostQuery};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use opendash_core::blueprint::{BlueprintApplyMode, SiteBlueprintV1};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    auth::{AuthMethod, require_admin_with_csrf},
    cache::SiteCacheEpoch,
    routes::themes::ThemeStoreRoot,
    storage::blueprint::{
        BlueprintApplyError, BlueprintApplyOptions, apply_blueprint_with_coordinator,
    },
};

#[derive(Debug, Deserialize)]
pub struct BlueprintApplyQuery {
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub mode: BlueprintApplyMode,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/blueprint/apply",
            post(crate::routes::operations::blueprint::blueprint_apply_handler)
                .layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
        .route(
            "/api/admin/blueprint/apply-zip",
            post(crate::routes::operations::blueprint_zip::blueprint_zip_apply_handler).layer(
                DefaultBodyLimit::max(
                    crate::routes::operations::blueprint_zip::MAX_BLUEPRINT_ZIP_BYTES,
                ),
            ),
        )
}

pub(crate) async fn finalize_blueprint_http_apply(state: &AppState, blueprint: &SiteBlueprintV1) {
    SiteCacheEpoch::global().bump();
    let should_refresh_runtime = blueprint.theme.as_ref().is_some_and(|t| {
        t.activate.is_some() || t.options.is_some() || t.design_tokens_override.is_some()
    }) || !blueprint.content_types.is_empty()
        || !blueprint.field_groups.is_empty()
        || !blueprint.taxonomies.is_empty()
        || blueprint.permalinks.is_some()
        || blueprint
            .site
            .as_ref()
            .is_some_and(|s| s.content_language.is_some());
    if should_refresh_runtime {
        crate::routes::themes::file_editor::refresh_active_theme_runtime(state, true).await;
    }
    if (!blueprint.content_types.is_empty()
        || blueprint
            .reading
            .as_ref()
            .is_some_and(|r| r.posts_per_page.is_some()))
        && let Ok(catalog) = crate::storage::content::load_content_type_catalog(&state.db).await
    {
        *state.content_registry.write().await = catalog;
    }
    if let Ok(cms_locale) = crate::storage::settings::get_cms_locale(&state.db).await
        && let Ok(mut guard) = state.ui_locale.write()
    {
        *guard = crate::i18n::encode_ui_locale_str(&cms_locale);
    }
}

pub async fn blueprint_apply_handler(
    State(state): State<AppState>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<BlueprintApplyQuery>,
    HostJson(blueprint): HostJson<SiteBlueprintV1>,
) -> Response {
    let actor = match require_admin_with_csrf(&headers, &state.db).await {
        Ok(a) => a,
        Err(err) => return err.into_response(),
    };
    let root = themes_root
        .map(|Extension(r)| r.0)
        .unwrap_or_else(|| state.coordinator.paths().themes_dir());
    let opts = BlueprintApplyOptions {
        assets_root: None,
        uploads_root: Some(state.media_store.uploads_root()),
        forbid_commerce_admin: actor.auth_method == AuthMethod::BearerToken,
    };

    let response = match apply_blueprint_with_coordinator(
        &state.db,
        &root,
        &blueprint,
        query.mode,
        query.dry_run,
        &opts,
        Some(&actor),
        Some(&state.coordinator),
    )
    .await
    {
        Ok(report) => {
            if !query.dry_run {
                finalize_blueprint_http_apply(&state, &blueprint).await;
            }
            (StatusCode::OK, Json(report)).into_response()
        }
        Err(err) => return blueprint_apply_error_response(err),
    };
    crate::l10n::error_policy::core_json_error(response, vec!["/error".to_owned()])
}

pub(super) fn blueprint_apply_error_response(err: BlueprintApplyError) -> Response {
    let mut pointers = vec!["/error".to_owned()];
    let response = match err {
        BlueprintApplyError::Forbidden(msg) => (
            StatusCode::FORBIDDEN,
            Json(json!({
                "code": "blueprint_forbidden",
                "error": msg,
            })),
        )
            .into_response(),
        BlueprintApplyError::Builder(field_errors,truncated)=>(StatusCode::UNPROCESSABLE_ENTITY,Json(json!({"code":"blueprint_validation_error","error":"Invalid blueprint.","field_errors":field_errors,"truncated":truncated}))).into_response(),
        BlueprintApplyError::Validation(field_errors) => {
            pointers.extend((0..field_errors.len()).map(|i| format!("/field_errors/{i}/message")));
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "code": "blueprint_validation_error",
                    "error": "Invalid blueprint.",
                    "field_errors": field_errors,
                })),
            )
                .into_response()
        }
        BlueprintApplyError::Conflict(msg) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "blueprint_conflict",
                "error": msg,
            })),
        )
            .into_response(),
        BlueprintApplyError::ServiceUnavailable(msg) => (
            StatusCode::SERVICE_UNAVAILABLE,
            [(
                header::RETRY_AFTER,
                crate::operations::MAINTENANCE_RETRY_AFTER_SECS,
            )],
            Json(json!({
                "code": "service_unavailable",
                "error": msg,
            })),
        )
            .into_response(),
        BlueprintApplyError::Internal(msg) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "code": "blueprint_internal_error",
                "error": msg,
            })),
        )
            .into_response(),
    };
    crate::l10n::error_policy::core_json_error(response, pointers)
}
