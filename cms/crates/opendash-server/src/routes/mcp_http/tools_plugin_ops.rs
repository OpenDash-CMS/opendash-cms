//! MCP HTTP tools for installed plugin runtime operations
//! (settings, logs, jobs, and non-lifecycle actions).

use axum::http::{HeaderMap, StatusCode};
use opendash_core::{api_auth::ApiScope, hooks::ExecutionPrincipal};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{Role, SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation},
    operations::MutationLease,
    plugin::cron::{current_utc_secs, format_utc_rfc3339},
    routes::{
        api_v1::{plugin_ops::is_restricted_lifecycle_capability, record_bearer_audit},
        plugin::maybe_spawn_projection_recompute,
    },
    storage::{
        plugin::{list_owner_logs, list_plugin_jobs, resolve_editable_plugin, retry_plugin_job},
        settings::{
            get_plugin_manifest_for_settings, get_plugin_settings_redacted, put_plugin_settings,
        },
    },
};

use super::dispatch::{err_text, ok_json};

async fn require_plugin_ops_write(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(SessionContext, MutationLease), Value> {
    let actor = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::PluginCodeWrite,
    )
    .await
    .map_err(|e| err_text(e.1.to_string()))?;
    if state.recovery.is_safe_mode() {
        return Err(err_text(
            "Service Unavailable (503): Site is in Safe Mode; plugin runtime mutations are disabled."
                .to_string(),
        ));
    }
    let lease = state
        .coordinator
        .admit_mutation()
        .map_err(|e| err_text(crate::error::ApiError::from(e).1.to_string()))?;
    Ok((actor, lease))
}

async fn resolve_installed_plugin(state: &AppState, slug: &str) -> Result<(String, bool), Value> {
    let root = state.coordinator.paths().plugins_dir();
    let resolved = resolve_editable_plugin(&state.db, &root, slug, false)
        .await
        .map_err(|e| err_text(e.1.to_string()))?;
    if !resolved.is_installed {
        return Err(err_text(
            "Plugin is not installed or registered in the database yet.".to_string(),
        ));
    }
    Ok((resolved.plugin_id, resolved.enabled))
}

fn principal_for_role(role: Role) -> ExecutionPrincipal {
    match role {
        Role::Admin => ExecutionPrincipal::Admin,
        Role::Editor => ExecutionPrincipal::Editor,
    }
}

pub async fn handle(name: &str, args: &Value, state: &AppState, headers: &HeaderMap) -> Value {
    match name {
        "get_plugin_settings" => get_plugin_settings_tool(state, headers, args).await,
        "update_plugin_settings" => update_plugin_settings_tool(state, headers, args).await,
        "list_plugin_logs" => list_plugin_logs_tool(state, headers, args).await,
        "list_plugin_jobs" => list_plugin_jobs_tool(state, headers, args).await,
        "retry_plugin_job" => retry_plugin_job_tool(state, headers, args).await,
        "run_plugin_action" => run_plugin_action_tool(state, headers, args).await,
        _ => err_text(format!("Unknown plugin ops tool: {name}")),
    }
}

async fn get_plugin_settings_tool(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let (plugin_id, _) = match resolve_installed_plugin(state, slug).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let manifest = match get_plugin_manifest_for_settings(&state.db, &plugin_id).await {
        Ok(Some(m)) => m,
        Ok(None) => return err_text("Plugin not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    match get_plugin_settings_redacted(&state.db, &plugin_id, &manifest.settings_schema).await {
        Ok(snap) => ok_json(json!(snap)),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_plugin_settings_tool(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (actor, lease) = match require_plugin_ops_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let Some(expected_version) = args
        .get("version")
        .and_then(Value::as_i64)
        .filter(|v| *v >= 1)
    else {
        return err_text("Explicit `version` >= 1 is required.".into());
    };
    let Some(values_obj) = args.get("values").and_then(Value::as_object) else {
        return err_text("`values` object is required.".into());
    };
    let (plugin_id, _) = match resolve_installed_plugin(state, slug).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let manifest = match get_plugin_manifest_for_settings(&state.db, &plugin_id).await {
        Ok(Some(m)) => m,
        Ok(None) => return err_text("Plugin not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    let outcome = match put_plugin_settings(
        &state.db,
        state.plugin_manager.secrets_root(),
        &plugin_id,
        expected_version,
        &manifest.settings_schema,
        values_obj,
    )
    .await
    {
        Ok(o) => o,
        Err(e) => return err_text(e.1.to_string()),
    };
    if outcome.changed {
        let _ = crate::storage::seo::request_sitemap_rebuild(&state.db).await;
        maybe_spawn_projection_recompute(
            &state.db,
            &state.plugin_manager,
            &state.hooks,
            &state.coordinator,
            &plugin_id,
        )
        .await;
    }
    state.hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event: opendash_core::hooks::HookEvent::SettingsAfterSave,
        principal: principal_for_role(actor.user.role),
        locale: None,
        type_key: None,
        payload: json!({
            "scope": "plugin",
            "plugin_id": &plugin_id,
            "version": outcome.snapshot.version,
        }),
        dispatch_depth: 0,
        lease,
    });
    record_bearer_audit(
        &state.db,
        &actor,
        "MCP",
        "update_plugin_settings",
        StatusCode::OK,
    )
    .await;
    ok_json(json!(outcome.snapshot))
}

async fn list_plugin_logs_tool(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return err_text("`limit` must be between 1 and 100.".into());
    }
    let (plugin_id, _) = match resolve_installed_plugin(state, slug).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    match list_owner_logs(
        &state.db,
        opendash_core::hooks::ExtensionOwnerKind::Plugin,
        &plugin_id,
        limit,
    )
    .await
    {
        Ok(items) => ok_json(json!({ "plugin_id": plugin_id, "items": items })),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn list_plugin_jobs_tool(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Some(slug) = args.get("slug").and_then(Value::as_str) else {
        return err_text("`slug` is required.".into());
    };
    let status_filter = match args
        .get("status")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(s @ ("pending" | "running" | "succeeded" | "failed")) => Some(s),
        Some(_) => return err_text("Invalid job `status` filter.".into()),
    };
    let (plugin_id, _) = match resolve_installed_plugin(state, slug).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    match list_plugin_jobs(&state.db, &plugin_id, status_filter, 50).await {
        Ok(Some(items)) => ok_json(json!({ "plugin_id": plugin_id, "items": items })),
        Ok(None) => err_text("Plugin not found.".into()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn retry_plugin_job_tool(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (actor, _lease) = match require_plugin_ops_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(job_id)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("job_id").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `job_id` are required.".into());
    };
    let (plugin_id, _) = match resolve_installed_plugin(state, slug).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let now_iso = format_utc_rfc3339(current_utc_secs());
    match retry_plugin_job(&state.db, &plugin_id, job_id, &now_iso).await {
        Ok(job) => {
            state.plugin_manager.job_wakeup().notify_one();
            record_bearer_audit(&state.db, &actor, "MCP", "retry_plugin_job", StatusCode::OK).await;
            ok_json(json!({ "ok": true, "job": job }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn run_plugin_action_tool(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    let (actor, lease) = match require_plugin_ops_write(state, headers).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (Some(slug), Some(action)) = (
        args.get("slug").and_then(Value::as_str),
        args.get("action").and_then(Value::as_str),
    ) else {
        return err_text("`slug` and `action` are required.".into());
    };
    let input_val = args.get("input").cloned().unwrap_or_else(|| json!({}));
    let (plugin_id, enabled) = match resolve_installed_plugin(state, slug).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    if !enabled {
        return err_text("Plugin must be enabled before executing actions.".into());
    }
    let manifest = match get_plugin_manifest_for_settings(&state.db, &plugin_id).await {
        Ok(Some(m)) => m,
        Ok(None) => return err_text("Plugin not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    let Some(action_decl) = manifest.action(action) else {
        return err_text(format!("Plugin action '{action}' not found."));
    };
    if action_decl
        .capabilities
        .iter()
        .any(|c| is_restricted_lifecycle_capability(c))
    {
        return err_text(
            "Forbidden (403): Destructive lifecycle actions (content_restore / content_purge) require interactive confirmation in Admin UI."
                .into(),
        );
    }

    let correlation_id = format!(
        "mcpact-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let maint_epoch = lease.maintenance_epoch();
    match state
        .plugin_manager
        .execute_plugin_action(
            &plugin_id,
            action,
            &actor,
            input_val,
            &state.content_registry,
            &state.hooks,
            correlation_id,
            crate::plugin::lifecycle_confirmation::LifecycleActionOrigin::Generic,
            maint_epoch,
        )
        .await
    {
        Ok(outcome) => {
            if outcome.response.confirmation.is_some() {
                return err_text(
                    "Forbidden (403): Lifecycle confirmation actions cannot be invoked via MCP."
                        .into(),
                );
            }
            let had_committed = outcome.committed.is_some();
            state.hooks.enqueue_plugin_action_hooks(
                principal_for_role(actor.user.role),
                outcome.committed.as_ref(),
                lease,
            );
            if had_committed {
                maybe_spawn_projection_recompute(
                    &state.db,
                    &state.plugin_manager,
                    &state.hooks,
                    &state.coordinator,
                    &plugin_id,
                )
                .await;
            }
            record_bearer_audit(
                &state.db,
                &actor,
                "MCP",
                "run_plugin_action",
                StatusCode::OK,
            )
            .await;
            ok_json(json!(outcome.response))
        }
        Err((status, resp)) => err_text(format!(
            "Plugin action failed ({status}): {}",
            resp.error.unwrap_or_default()
        )),
    }
}
