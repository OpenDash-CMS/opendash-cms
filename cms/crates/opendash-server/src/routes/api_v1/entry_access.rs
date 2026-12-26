use axum::http::StatusCode;
use opendash_core::content::{ContentEntryInput, FieldRole, LocationEvalContext};
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

use crate::{
    app::AppState,
    auth::{Role, SessionContext},
    error::ApiError,
    routes::api_v1::ApiV1Error,
    storage::{content::load_effective_content_schema, entries as entry_storage},
};

pub(crate) fn field_role(actor: &SessionContext) -> FieldRole {
    match actor.user.role {
        Role::Admin => FieldRole::Admin,
        Role::Editor => FieldRole::Editor,
    }
}

pub(crate) async fn redact_entry_for_actor(
    db: &SqlitePool,
    type_key: &str,
    actor: &SessionContext,
    entry: &mut entry_storage::ContentEntryRecord,
) -> Result<(), ApiV1Error> {
    if let Some(eff) = load_effective_content_schema(db, type_key).await? {
        entry_storage::filter_entry_values_for_role(entry, &eff, field_role(actor));
    }
    Ok(())
}

pub(crate) async fn redact_entries_for_actor(
    db: &SqlitePool,
    type_key: &str,
    actor: &SessionContext,
    items: &mut [entry_storage::ContentEntryRecord],
) -> Result<(), ApiV1Error> {
    if let Some(eff) = load_effective_content_schema(db, type_key).await? {
        let role = field_role(actor);
        for item in items {
            entry_storage::filter_entry_values_for_role(item, &eff, role);
        }
    }
    Ok(())
}

pub(crate) async fn prepare_duplicate_values_for_actor(
    db: &SqlitePool,
    type_key: &str,
    actor: &SessionContext,
    src: &mut entry_storage::ContentEntryRecord,
) -> Result<(), ApiV1Error> {
    if matches!(type_key, "pattern" | "section") {
        return Err(ApiV1Error::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Entry duplication is unavailable for this type.",
        ));
    }
    if let Some(eff) = load_effective_content_schema(db, type_key).await? {
        let role = field_role(actor);
        entry_storage::filter_entry_values_for_role(src, &eff, role);
        src.values.retain(|key, _| {
            eff.effective_fields
                .get(key)
                .is_some_and(|field| role >= field.definition.effective_acl().1)
        });
    }
    Ok(())
}

pub(crate) async fn validate_and_sanitize_entry_input(
    state: &AppState,
    actor: &SessionContext,
    type_key: &str,
    entry_id: Option<i64>,
    prev_vals: Option<&BTreeMap<String, Value>>,
    input: &mut ContentEntryInput,
) -> Result<(), ApiV1Error> {
    if let Some(eff) = load_effective_content_schema(&state.db, type_key).await? {
        let actor_role = field_role(actor);
        entry_storage::check_entry_role_gate_before_lookup(
            &eff,
            type_key,
            actor_role,
            &input.values,
        )?;
        let allow = entry_storage::resolve_caller_unfiltered_html(
            &state.db,
            &state.runtime_config.portable,
            state.recovery.is_safe_mode(),
            actor.user.role,
        )
        .await;
        let catalog = if allow {
            None
        } else {
            let mut conn = state.db.acquire().await.map_err(ApiError::from)?;
            Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut conn).await?)
        };
        entry_storage::sanitize_disallowed_entry_values(
            &eff,
            &mut input.values,
            prev_vals,
            allow,
            catalog.as_ref(),
        )?;
        let loc_ctx = LocationEvalContext {
            content_type: Some(type_key.to_owned()),
            entry_id,
            user_role: actor_role,
            ..Default::default()
        };
        input
            .validate_against_effective_with_html_policy(&eff, &loc_ctx, prev_vals, allow)
            .map_err(ApiError::bad_request)?;
    }
    Ok(())
}
