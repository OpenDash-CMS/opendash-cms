use super::ApiV1Error;
use crate::{
    app::AppState,
    auth::require_admin_api_scope_for_mutation,
    storage::blueprint::{BlueprintApplyError, run_starter},
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

pub(super) async fn starter(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, ApiV1Error> {
    execute(&state, &headers, &slug, &input).await.map(Json)
}

pub(crate) async fn execute(
    state: &AppState,
    headers: &HeaderMap,
    slug: &str,
    input: &Value,
) -> Result<Value, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let _lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "site_busy",
            "Site is draining",
        )
    })?;
    let root = state.coordinator.paths().themes_dir();
    let result = run_starter(
        &state.db,
        &root,
        state.media_store.uploads_root(),
        slug,
        &actor,
        input,
    )
    .await
    .map_err(map_error)?;
    if result["applied"] == true {
        super::record_bearer_audit(
            &state.db,
            &actor,
            "POST",
            "/api/v1/themes/{slug}/starter",
            StatusCode::OK,
        )
        .await;
    }
    Ok(result)
}

fn map_error(err: BlueprintApplyError) -> ApiV1Error {
    let validation = || {
        ApiV1Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "blueprint_validation_error",
            "Invalid starter content",
        )
    };
    match err {
        BlueprintApplyError::Builder(fields, truncated) => {
            validation().with_details(json!({"field_errors":fields,"truncated":truncated}))
        }
        BlueprintApplyError::Validation(fields) => {
            validation().with_details(json!({"field_errors":fields}))
        }
        BlueprintApplyError::Conflict(msg) => {
            let code = if msg == "starter_preview_stale" {
                "starter_preview_stale"
            } else {
                "starter_conflict"
            };
            ApiV1Error::new(
                StatusCode::CONFLICT,
                code,
                "Preview again before importing starter content",
            )
            .with_details(json!({"conflicts":[code]}))
        }
        BlueprintApplyError::Forbidden(_) => {
            ApiV1Error::new(StatusCode::FORBIDDEN, "forbidden", "Missing starter scope")
        }
        BlueprintApplyError::Internal(_) => ApiV1Error::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "starter_failed",
            "Starter import failed",
        ),
    }
}
pub(crate) fn starter_tool() -> Value {
    json!({"name":"theme_starter","description":"Preview optional starter content for the active theme. Apply only with a fresh preview token and explicit approval. Requires design:write, content:read and payload scopes.",
    "inputSchema":{"type":"object","additionalProperties":false,"required":["slug","blueprint"],"properties":{
        "slug":{"type":"string"},"blueprint":{"type":"object"},"apply":{"type":"boolean","default":false},"preview_token":{"type":"string"}
    }}})
}
