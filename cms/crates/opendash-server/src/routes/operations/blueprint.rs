use crate::l10n::host_extractors::{HostJson, HostQuery};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use opendash_core::blueprint::{BlueprintApplyMode, SiteBlueprintV1};
use serde::Deserialize;
use serde_json::json;
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{AuthMethod, require_admin_with_csrf},
    cache::SiteCacheEpoch,
    operations::AdmittedMutation,
    routes::themes::ThemeStoreRoot,
    storage::blueprint::{
        BlueprintApplyError, BlueprintApplyOptions, apply_blueprint_with_options,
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
    Router::new().route(
        "/api/admin/blueprint/apply",
        post(blueprint_apply_handler).layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
    )
}

async fn blueprint_apply_handler(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<BlueprintApplyQuery>,
    HostJson(blueprint): HostJson<SiteBlueprintV1>,
) -> Response {
    let actor = match require_admin_with_csrf(&headers, &db).await {
        Ok(a) => a,
        Err(err) => return err.into_response(),
    };
    let root = themes_root
        .map(|Extension(r)| r.0)
        .unwrap_or_else(|| std::path::PathBuf::from("themes"));
    let opts = BlueprintApplyOptions {
        forbid_commerce_admin: actor.auth_method == AuthMethod::BearerToken,
        ..Default::default()
    };

    let mut pointers = vec!["/error".to_owned()];
    let response = match apply_blueprint_with_options(
        &db,
        &root,
        &blueprint,
        query.mode,
        query.dry_run,
        &opts,
    )
    .await
    {
        Ok(report) => {
            if !query.dry_run {
                SiteCacheEpoch::global().bump();
            }
            (StatusCode::OK, Json(report)).into_response()
        }
        Err(BlueprintApplyError::Forbidden(msg)) => (
            StatusCode::FORBIDDEN,
            Json(json!({
                "code": "blueprint_forbidden",
                "error": msg,
            })),
        )
            .into_response(),
        Err(BlueprintApplyError::Validation(field_errors)) => {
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
        Err(BlueprintApplyError::Conflict(msg)) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "blueprint_conflict",
                "error": msg,
            })),
        )
            .into_response(),
        Err(BlueprintApplyError::Internal(msg)) => (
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
