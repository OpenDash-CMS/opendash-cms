use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use opendash_core::{
    api_auth::{ApiScope, scopes_grant},
    blueprint::{BlueprintApplyMode, SiteBlueprintV1},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{AuthMethod, require_admin_api_scope_for_mutation},
    routes::themes::ThemeStoreRoot,
    storage::blueprint::{
        BlueprintApplyError, BlueprintApplyOptions, apply_blueprint_with_coordinator,
        required_blueprint_scopes,
    },
};

use super::{ApiV1Error, record_bearer_audit};

#[derive(Debug, Deserialize)]
pub struct BlueprintApplyQuery {
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub mode: BlueprintApplyMode,
}

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/blueprint/apply",
        post(blueprint_apply_handler).layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
    )
}

async fn blueprint_apply_handler(
    State(state): State<AppState>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    Query(query): Query<BlueprintApplyQuery>,
    Json(blueprint): Json<SiteBlueprintV1>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;

    if actor.auth_method == AuthMethod::BearerToken {
        let scopes = actor.bearer_scopes.as_deref().unwrap_or(&[]);
        for req_scope in required_blueprint_scopes(&blueprint) {
            if !scopes_grant(scopes, req_scope) {
                return Err(ApiV1Error::new(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    format!(
                        "The API token lacks the '{}' scope required for this blueprint.",
                        req_scope.as_str()
                    ),
                ));
            }
        }
    }

    let root = themes_root
        .map(|Extension(r)| r.0)
        .unwrap_or_else(|| state.coordinator.paths().themes_dir());
    let opts = BlueprintApplyOptions {
        assets_root: None,
        uploads_root: Some(state.media_store.uploads_root()),
        forbid_commerce_admin: actor.auth_method == AuthMethod::BearerToken,
    };

    let report = apply_blueprint_with_coordinator(
        &state.db,
        &root,
        &blueprint,
        query.mode,
        query.dry_run,
        &opts,
        None,
        Some(&state.coordinator),
    )
    .await
    .map_err(|err| match err {
        BlueprintApplyError::Builder(field_errors, truncated) => ApiV1Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "blueprint_validation_error",
            "Invalid blueprint.",
        )
        .with_details(json!({"field_errors":field_errors,"truncated":truncated})),
        BlueprintApplyError::Validation(field_errors) => ApiV1Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "blueprint_validation_error",
            "Invalid blueprint.",
        )
        .with_details(json!({ "field_errors": field_errors })),
        BlueprintApplyError::Conflict(msg) => {
            ApiV1Error::new(StatusCode::CONFLICT, "blueprint_conflict", msg)
        }
        BlueprintApplyError::Forbidden(msg) => {
            ApiV1Error::new(StatusCode::FORBIDDEN, "forbid_bearer_token", msg)
        }
        BlueprintApplyError::ServiceUnavailable(msg) => {
            ApiV1Error::new(StatusCode::SERVICE_UNAVAILABLE, "service_unavailable", msg)
        }
        BlueprintApplyError::Internal(msg) => ApiV1Error::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "blueprint_internal_error",
            msg,
        ),
    })?;

    if !query.dry_run {
        crate::routes::operations::blueprint::finalize_blueprint_http_apply(&state, &blueprint)
            .await;
        record_bearer_audit(
            &state.db,
            &actor,
            "POST",
            "/api/v1/blueprint/apply",
            StatusCode::OK,
        )
        .await;
    }

    Ok(Json(
        serde_json::to_value(report).unwrap_or_else(|_| json!({})),
    ))
}
