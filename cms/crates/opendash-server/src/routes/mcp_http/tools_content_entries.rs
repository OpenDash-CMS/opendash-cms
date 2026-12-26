use axum::http::{HeaderMap, StatusCode};
use opendash_core::{api_auth::ApiScope, content::ContentEntryInput};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope, require_api_scope_for_mutation},
    routes::api_v1::{entry_access, record_bearer_audit},
    storage::{content::load_content_type_definition, entries as entry_storage},
};

use super::dispatch::{err_text, ok_json};

pub(super) async fn list_entries(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let actor = match require_api_scope(headers, &state.db, ApiScope::ContentRead).await {
        Ok(a) => a,
        Err(e) => return err_text(e.1.to_string()),
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("post");
    let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(20);
    match entry_storage::list_entries(
        &state.db,
        ct,
        limit.clamp(1, 100),
        0,
        entry_storage::EntryFilters::default(),
    )
    .await
    {
        Ok(mut items) => {
            if let Err(e) =
                entry_access::redact_entries_for_actor(&state.db, ct, &actor, &mut items).await
            {
                return err_text(e.message);
            }
            ok_json(json!({ "items": items }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

pub(super) async fn get_entry(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let actor = match require_api_scope(headers, &state.db, ApiScope::ContentRead).await {
        Ok(a) => a,
        Err(e) => return err_text(e.1.to_string()),
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("post");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    match entry_storage::get_entry(&state.db, ct, id).await {
        Ok(Some(mut e)) => {
            if let Err(err) =
                entry_access::redact_entry_for_actor(&state.db, ct, &actor, &mut e).await
            {
                return err_text(err.message);
            }
            ok_json(serde_json::to_value(e).unwrap_or_default())
        }
        Ok(None) => err_text("Entry not found.".into()),
        Err(e) => err_text(e.1.to_string()),
    }
}

pub(super) async fn create_entry(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::ContentWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let mut input: ContentEntryInput = match serde_json::from_value(json!({
        "title": args.get("title").and_then(Value::as_str).unwrap_or("Untitled"),
        "slug": args.get("slug").and_then(Value::as_str).unwrap_or("untitled"),
        "locale": args.get("locale"),
        "values": args.get("values").cloned().unwrap_or_else(|| json!({})),
        "term_ids": args.get("term_ids"),
    })) {
        Ok(i) => i,
        Err(e) => return err_text(format!("Invalid entry input: {e}")),
    };
    let schema = match load_content_type_definition(&state.db, ct).await {
        Ok(Some(s)) => s,
        Ok(None) => return err_text("Content type not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    if let Err(e) =
        entry_access::validate_and_sanitize_entry_input(state, actor, ct, None, None, &mut input)
            .await
    {
        return err_text(e.message);
    }
    match entry_storage::create_entry(&state.db, actor, ct, &schema, &input).await {
        Ok(mut entry) => {
            if entry.publication_status == "published" {
                crate::routes::public_content::warm::entry(entry.id)
            }
            state.hooks.notify_hub_cpt_if_applicable(ct);
            let _ = entry_access::redact_entry_for_actor(&state.db, ct, actor, &mut entry).await;
            record_bearer_audit(&state.db, actor, "MCP", "create_entry", StatusCode::OK).await;
            ok_json(serde_json::to_value(entry).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

pub(super) async fn update_entry(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::ContentWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let mut input: ContentEntryInput = match serde_json::from_value(json!({
        "title": args.get("title").and_then(Value::as_str).unwrap_or("Untitled"),
        "slug": args.get("slug").and_then(Value::as_str).unwrap_or("untitled"),
        "locale": args.get("locale"),
        "values": args.get("values").cloned().unwrap_or_else(|| json!({})),
        "term_ids": args.get("term_ids"),
    })) {
        Ok(i) => i,
        Err(e) => return err_text(format!("Invalid entry input: {e}")),
    };
    let schema = match load_content_type_definition(&state.db, ct).await {
        Ok(Some(s)) => s,
        Ok(None) => return err_text("Content type not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    let existing = entry_storage::get_entry(&state.db, ct, id)
        .await
        .ok()
        .flatten();
    let prev_vals = existing.as_ref().map(|r| &r.values);
    if let Err(e) = entry_access::validate_and_sanitize_entry_input(
        state,
        actor,
        ct,
        Some(id),
        prev_vals,
        &mut input,
    )
    .await
    {
        return err_text(e.message);
    }
    match entry_storage::update_entry(&state.db, actor, ct, &schema, id, version, &input).await {
        Ok(mut entry) => {
            if entry.publication_status == "published" {
                crate::routes::public_content::warm::entry(entry.id)
            }
            state.hooks.notify_hub_cpt_if_applicable(ct);
            let _ = entry_access::redact_entry_for_actor(&state.db, ct, actor, &mut entry).await;
            record_bearer_audit(&state.db, actor, "MCP", "update_entry", StatusCode::OK).await;
            ok_json(serde_json::to_value(entry).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}
