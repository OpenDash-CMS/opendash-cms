use axum::http::{HeaderMap, StatusCode};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation},
    routes::api_v1::record_bearer_audit,
};

use super::dispatch::{err_text, ok_json};

pub(super) fn hub_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "hub_get_status",
            "description": "Get Official Hub feed health, vault stats, auto-sign status, and GitHub sync summary per Hub CPT.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        json!({
            "name": "hub_sync_feeds",
            "description": "Run the 3-phase Hub sync (GitHub CPT fetch -> Cloud Library feed -> UpdatesV1 auto-sign/renewal).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "force": { "type": "boolean" }
                },
                "required": []
            }
        }),
    ]
}

pub(super) async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    name: &str,
    args: &Value,
) -> Option<Value> {
    if !matches!(name, "hub_get_status" | "hub_sync_feeds") {
        return None;
    }
    if !opendash_engine::hub::is_hub_mode_enabled(state)
        .await
        .unwrap_or(false)
    {
        return Some(err_text(
            "Hub Publisher is not enabled on this site.".into(),
        ));
    }

    Some(match name {
        "hub_get_status" => {
            if let Err(err) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await
            {
                return Some(err_text(err.1.into_owned()));
            }
            match opendash_engine::hub::get_hub_status(state).await {
                Ok(status) => {
                    record_bearer_audit(&state.db, actor, "MCP", name, StatusCode::OK).await;
                    ok_json(serde_json::to_value(status).unwrap_or_default())
                }
                Err(err) => err_text(err.1.into_owned()),
            }
        }
        "hub_sync_feeds" => {
            if let Err(err) = require_admin_api_scope_for_mutation(
                headers,
                &state.db,
                &state.recovery,
                ApiScope::ContentPublish,
            )
            .await
            {
                return Some(err_text(err.1.into_owned()));
            }
            let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
            match opendash_engine::hub::run_full_hub_sync(state, force).await {
                Ok(report) => {
                    record_bearer_audit(&state.db, actor, "MCP", name, StatusCode::OK).await;
                    ok_json(serde_json::to_value(report).unwrap_or_default())
                }
                Err(err) => err_text(err.1.into_owned()),
            }
        }
        _ => return None,
    })
}
