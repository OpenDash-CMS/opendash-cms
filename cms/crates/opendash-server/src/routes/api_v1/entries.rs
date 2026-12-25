use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use opendash_core::{api_auth::ApiScope, content::ContentEntryInput};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{require_api_scope, require_api_scope_for_mutation},
    config::RecoveryState,
    storage::{
        content::load_content_type_definition,
        entries as entry_storage,
        entry_lifecycle::{
            LifecycleAuthority, LifecycleCommand, LifecycleConfirmationEvidence,
            LifecycleOperation, LifecycleScope, execute_lifecycle_transition,
        },
        revisions as revision_storage,
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/content-types/{type_key}/entries",
            get(list_entries)
                .post(create_entry)
                .layer(DefaultBodyLimit::max(
                    crate::routes::entries::MAX_CONTENT_ENTRY_JSON_BYTES,
                )),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}",
            get(get_entry)
                .put(update_entry)
                .layer(DefaultBodyLimit::max(
                    crate::routes::entries::MAX_CONTENT_ENTRY_JSON_BYTES,
                )),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/publish",
            post(publish_entry),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/unpublish",
            post(unpublish_entry),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/trash",
            post(trash_entry),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/restore",
            post(restore_entry),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/revisions",
            get(list_revisions),
        )
        .route(
            "/api/v1/content-types/{type_key}/entries/{id}/revisions/{rev_id}/restore",
            post(restore_revision),
        )
}

#[derive(Deserialize, Default)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_entries(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(type_key): Path<String>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    if crate::storage::content::load_content_type_definition(&state.db, &type_key)
        .await?
        .is_none()
    {
        return Err(ApiV1Error::not_found(format!(
            "Content type '{type_key}' does not exist."
        )));
    }
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);
    let items = entry_storage::list_entries(
        &state.db,
        &type_key,
        limit,
        offset,
        entry_storage::EntryFilters::default(),
    )
    .await?;
    Ok(Json(json!({ "items": items })))
}

async fn get_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let entry = entry_storage::get_entry(&state.db, &type_key, id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Entry not found."))?;
    let etag = format!("\"v{}\"", entry.version);
    Ok((
        [(header::ETAG, etag)],
        Json(serde_json::to_value(entry).unwrap_or_else(|_| json!({}))),
    ))
}

async fn create_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(type_key): Path<String>,
    Json(mut input): Json<ContentEntryInput>,
) -> Result<(StatusCode, [(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let schema = load_content_type_definition(&state.db, &type_key)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Content type not found."))?;
    if let Some(eff) =
        crate::storage::content::load_effective_content_schema(&state.db, &type_key).await?
    {
        let actor_role = match actor.user.role {
            crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
            crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
        };
        entry_storage::check_entry_role_gate_before_lookup(
            &eff,
            &type_key,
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
        entry_storage::sanitize_disallowed_entry_values(&eff, &mut input.values, None, allow, None);
        let loc_ctx = opendash_core::content::LocationEvalContext {
            content_type: Some(type_key.clone()),
            user_role: actor_role,
            ..Default::default()
        };
        input
            .validate_against_effective_with_html_policy(&eff, &loc_ctx, None, allow)
            .map_err(crate::error::ApiError::bad_request)?;
    }
    let entry = entry_storage::create_entry(&state.db, &actor, &type_key, &schema, &input).await?;
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    crate::routes::public_content::warm::published(&entry);
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/content-types/{type_key}/entries"),
        StatusCode::CREATED,
    )
    .await;
    let etag = format!("\"v{}\"", entry.version);
    Ok((
        StatusCode::CREATED,
        [(header::ETAG, etag)],
        Json(serde_json::to_value(entry).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Json(mut input): Json<ContentEntryInput>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let version = parse_if_match_version(&headers)?;
    let schema = load_content_type_definition(&state.db, &type_key)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Content type not found."))?;
    if let Some(eff) =
        crate::storage::content::load_effective_content_schema(&state.db, &type_key).await?
    {
        let actor_role = match actor.user.role {
            crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
            crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
        };
        entry_storage::check_entry_role_gate_before_lookup(
            &eff,
            &type_key,
            actor_role,
            &input.values,
        )?;
        let existing = entry_storage::get_entry(&state.db, &type_key, id).await?;
        let prev_vals = existing.as_ref().map(|r| &r.values);
        let allow = entry_storage::resolve_caller_unfiltered_html(
            &state.db,
            &state.runtime_config.portable,
            state.recovery.is_safe_mode(),
            actor.user.role,
        )
        .await;
        entry_storage::sanitize_disallowed_entry_values(
            &eff,
            &mut input.values,
            prev_vals,
            allow,
            None,
        );
        let loc_ctx = opendash_core::content::LocationEvalContext {
            content_type: Some(type_key.clone()),
            entry_id: Some(id),
            user_role: actor_role,
            ..Default::default()
        };
        input
            .validate_against_effective_with_html_policy(&eff, &loc_ctx, prev_vals, allow)
            .map_err(crate::error::ApiError::bad_request)?;
    }
    let entry =
        entry_storage::update_entry(&state.db, &actor, &type_key, &schema, id, version, &input)
            .await?;
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    crate::routes::public_content::warm::published(&entry);
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/content-types/{type_key}/entries/{id}"),
        StatusCode::OK,
    )
    .await;
    let etag = format!("\"v{}\"", entry.version);
    Ok((
        [(header::ETAG, etag)],
        Json(serde_json::to_value(entry).unwrap_or_else(|_| json!({}))),
    ))
}

async fn publish_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let resp = set_pub_status(
        &state.db,
        &state.recovery,
        &headers,
        &type_key,
        id,
        "published",
    )
    .await?;
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    Ok(resp)
}

async fn unpublish_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let resp = set_pub_status(&state.db, &state.recovery, &headers, &type_key, id, "draft").await?;
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    Ok(resp)
}

async fn set_pub_status(
    db: &SqlitePool,
    recovery: &RecoveryState,
    headers: &HeaderMap,
    type_key: &str,
    id: i64,
    status: &str,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(headers, db, recovery, ApiScope::ContentPublish).await?;
    let version = parse_if_match_version(headers)?;
    let entry = entry_storage::set_publication_status(db, type_key, id, version, status).await?;
    if entry.version != version {
        if status == "published" {
            crate::routes::public_content::warm::entry(id)
        } else {
            crate::routes::public_content::warm::home()
        }
    }
    record_bearer_audit(
        &db,
        &actor,
        "POST",
        &format!("/api/v1/content-types/{type_key}/entries/{id}/{status}"),
        StatusCode::OK,
    )
    .await;
    let etag = format!("\"v{}\"", entry.version);
    Ok((
        [(header::ETAG, etag)],
        Json(serde_json::to_value(entry).unwrap_or_else(|_| json!({}))),
    ))
}

async fn trash_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let resp = run_lifecycle(
        &state,
        &headers,
        type_key.clone(),
        id,
        LifecycleOperation::Trash,
    )
    .await?;
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    Ok(resp)
}

async fn restore_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let resp = run_lifecycle(
        &state,
        &headers,
        type_key.clone(),
        id,
        LifecycleOperation::Restore,
    )
    .await?;
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    Ok(resp)
}

async fn run_lifecycle(
    state: &AppState,
    headers: &HeaderMap,
    type_key: String,
    entry_id: i64,
    operation: LifecycleOperation,
) -> Result<([(header::HeaderName, String); 1], Json<Value>), ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::ContentWrite)
            .await?;
    let expected_version = parse_if_match_version(headers)?;
    let lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "maintenance_active",
            "Site is currently draining for maintenance.",
        )
    })?;
    let cmd = LifecycleCommand {
        operation,
        type_key: type_key.clone(),
        entry_id,
        expected_version,
    };
    let authority = LifecycleAuthority {
        session: &actor,
        plugin_fence: None,
        confirmation: LifecycleConfirmationEvidence::None,
        scope: LifecycleScope::Ordinary,
    };
    let receipt = execute_lifecycle_transition(&state.db, &cmd, &authority).await?;
    if operation == LifecycleOperation::Restore {
        let _ = crate::storage::entry_lifecycle::recompute_projections_nonfatal(
            &state.db,
            &state.hooks,
            receipt.id,
            receipt.publication_after.as_deref() == Some("published"),
        )
        .await;
    }
    state.hooks.enqueue_entry_lifecycle_hooks(
        if actor.user.role == crate::auth::Role::Admin {
            opendash_core::hooks::ExecutionPrincipal::Admin
        } else {
            opendash_core::hooks::ExecutionPrincipal::Editor
        },
        &receipt,
        lease,
    );
    if receipt.publication_before.as_deref() == Some("published")
        || receipt.publication_after.as_deref() == Some("published")
    {
        crate::routes::public_content::warm::home()
    }
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/content-types/{type_key}/entries/{entry_id}/lifecycle"),
        StatusCode::OK,
    )
    .await;
    let ver = receipt.version_after.unwrap_or(expected_version);
    Ok((
        [(header::ETAG, format!("\"v{ver}\""))],
        Json(json!({ "id": entry_id, "version": ver })),
    ))
}

async fn list_revisions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);
    let resp =
        revision_storage::list_entry_revisions(&state.db, &actor, &type_key, id, limit, offset)
            .await?;
    Ok(Json(
        serde_json::to_value(resp).unwrap_or_else(|_| json!({})),
    ))
}

async fn restore_revision(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((type_key, id, rev_id)): Path<(String, i64, i64)>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let lease = state.coordinator.admit_mutation().map_err(|_| {
        ApiV1Error::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "service_unavailable",
            "Site is draining.",
        )
    })?;
    let version = parse_if_match_version(&headers)?;
    let outcome = revision_storage::restore_entry_revision(
        &state.db,
        &state.hooks,
        &actor,
        &type_key,
        id,
        rev_id,
        version,
        false,
        lease,
    )
    .await
    .map_err(|e| ApiV1Error::bad_request(format!("{e:?}")))?;
    crate::routes::public_content::warm::entry(id);
    state.hooks.notify_hub_cpt_if_applicable(&type_key);
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/content-types/{type_key}/entries/{id}/revisions/{rev_id}/restore"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(outcome).unwrap_or_else(|_| json!({ "restored": true })),
    ))
}
