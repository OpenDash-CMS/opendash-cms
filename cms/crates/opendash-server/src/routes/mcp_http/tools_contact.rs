use axum::http::{HeaderMap, StatusCode};
use opendash_core::{api_auth::ApiScope, contact::FormSchema};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{AuthMethod, SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation},
    routes::api_v1::record_bearer_audit,
    secrets::SecretStore,
    storage::{contact, contact_sheets},
};

use super::dispatch::{err_text, ok_json};

pub async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    secrets: &SecretStore,
    name: &str,
    args: &Value,
) -> Option<Value> {
    Some(match name {
        "list_contact_forms" => list_contact_forms_tool(state, headers).await,
        "create_contact_form" => create_contact_form_tool(state, headers, actor, args).await,
        "update_contact_form" => update_contact_form_tool(state, headers, actor, args).await,
        "delete_contact_form" => {
            delete_contact_form_tool(state, headers, actor, secrets, args).await
        }
        _ => return None,
    })
}

async fn list_contact_forms_tool(state: &AppState, headers: &HeaderMap) -> Value {
    if let Err(err) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(err.1.to_string());
    }
    let forms = match contact::list_forms(&state.db).await {
        Ok(f) => f,
        Err(e) => return err_text(e.1.to_string()),
    };
    let sheet_ids = match contact_sheets::list_form_ids_with_sheet_config(&state.db).await {
        Ok(s) => s,
        Err(e) => return err_text(e.1.to_string()),
    };
    let items: Vec<Value> = forms
        .into_iter()
        .map(|form| {
            let has_sheet_config = sheet_ids.contains(&form.id);
            let mut val = serde_json::to_value(&form).unwrap_or_default();
            if let Some(obj) = val.as_object_mut() {
                obj.insert("has_sheet_config".to_string(), json!(has_sheet_config));
            }
            val
        })
        .collect();
    ok_json(json!({ "items": items }))
}

fn parse_schema_arg(args: &Value) -> Result<FormSchema, String> {
    let Some(schema_val) = args.get("schema") else {
        return Err("schema is required.".to_string());
    };
    serde_json::from_value(schema_val.clone()).map_err(|e| format!("Invalid schema: {e}"))
}

async fn create_contact_form_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(err) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(err.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is draining or in maintenance mode.".to_string());
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("slug is required.".to_string());
    };
    let Some(title) = args.get("title").and_then(Value::as_str) else {
        return err_text("title is required.".to_string());
    };
    let status = args
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("active");
    let schema = match parse_schema_arg(args) {
        Ok(s) => s,
        Err(msg) => return err_text(msg),
    };
    match contact::create_form(&state.db, slug, title, status, &schema).await {
        Ok(created) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "create_contact_form",
                StatusCode::CREATED,
            )
            .await;
            let mut val = serde_json::to_value(&created).unwrap_or_default();
            if let Some(obj) = val.as_object_mut() {
                obj.insert("has_sheet_config".to_string(), json!(false));
            }
            ok_json(val)
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_contact_form_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(err) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(err.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is draining or in maintenance mode.".to_string());
    };
    let Some(id) = args.get("id").and_then(Value::as_i64).filter(|v| *v > 0) else {
        return err_text("Explicit positive integer id is required.".to_string());
    };
    let Some(version) = args
        .get("version")
        .and_then(Value::as_i64)
        .filter(|v| *v >= 1)
    else {
        return err_text("Explicit version >= 1 is required.".to_string());
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("slug is required.".to_string());
    };
    let Some(title) = args.get("title").and_then(Value::as_str) else {
        return err_text("title is required.".to_string());
    };
    let status = args
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("active");
    let schema = match parse_schema_arg(args) {
        Ok(s) => s,
        Err(msg) => return err_text(msg),
    };
    match contact::update_form(&state.db, id, version, slug, title, status, &schema).await {
        Ok(updated) => {
            let has_sheet_config = contact_sheets::has_sheet_config_for_form(&state.db, id)
                .await
                .unwrap_or(false);
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_contact_form",
                StatusCode::OK,
            )
            .await;
            let mut val = serde_json::to_value(&updated).unwrap_or_default();
            if let Some(obj) = val.as_object_mut() {
                obj.insert("has_sheet_config".to_string(), json!(has_sheet_config));
            }
            ok_json(val)
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn delete_contact_form_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    secrets: &SecretStore,
    args: &Value,
) -> Value {
    if let Err(err) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(err.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is draining or in maintenance mode.".to_string());
    };
    let Some(id) = args.get("id").and_then(Value::as_i64).filter(|v| *v > 0) else {
        return err_text("Explicit positive integer id is required.".to_string());
    };
    let Some(version) = args
        .get("version")
        .and_then(Value::as_i64)
        .filter(|v| *v >= 1)
    else {
        return err_text("Explicit version >= 1 is required.".to_string());
    };
    if let Err(e) = contact::get_form(&state.db, id).await {
        return err_text(e.1.to_string());
    }
    if actor.auth_method == AuthMethod::BearerToken
        && contact_sheets::has_sheet_config_for_form(&state.db, id)
            .await
            .unwrap_or(false)
    {
        return err_text(
            "Forbidden (403): Bearer tokens cannot delete a contact form with an attached Google Sheets configuration."
                .to_string(),
        );
    }
    match contact::delete_form(&state.db, id, version).await {
        Ok(old_ref) => {
            if let Some(secret_ref) = old_ref {
                let _ =
                    contact_sheets::cleanup_unused_secret_blob(&state.db, secrets, &secret_ref)
                        .await;
            }
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "delete_contact_form",
                StatusCode::NO_CONTENT,
            )
            .await;
            ok_json(json!({ "deleted": true, "id": id }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}
