use axum::{
    Extension, Json,
    extract::{Path as RoutePath, State},
    http::{HeaderMap, StatusCode},
};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::require_admin_api_scope_for_mutation,
    error::ApiError,
    operations::AdmittedMutation,
    routes::themes::{ThemeStoreRoot, file_editor::refresh_active_theme_runtime},
    storage::{
        overrides::{ResetThemeOverridesInput, reset_theme_studio_overrides},
        theme::resolve_editable_theme,
    },
};

use super::{ApiV1Error, record_bearer_audit};

pub(super) async fn reset_overrides(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(input): Json<ResetThemeOverridesInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
            .await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError(
            StatusCode::LOCKED,
            "Safe Mode is enabled; Studio overrides cannot be reset.".into(),
        )
        .into());
    }
    let resolved = resolve_editable_theme(&state.db, &root.0, &slug, false).await?;
    let out = reset_theme_studio_overrides(&state.db, &resolved.theme_id, &input).await?;
    refresh_active_theme_runtime(&state, resolved.is_active).await;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/themes/{slug}/overrides/reset"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!(out)))
}
