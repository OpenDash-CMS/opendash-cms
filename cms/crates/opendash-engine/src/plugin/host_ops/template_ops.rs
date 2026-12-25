use std::path::Path;

use super::*;

const MAX_TEMPLATE_DATA_BYTES: usize = 512 * 1024;

pub(super) fn check_template_render_policy(
    execution_mode: HookExecutionMode,
) -> Result<(), &'static str> {
    if wave1_policy::is_wave1_readonly_mode(execution_mode)
        || !matches!(
            execution_mode,
            HookExecutionMode::Standard
                | HookExecutionMode::AsyncPostCommit
                | HookExecutionMode::FilterRender
                | HookExecutionMode::RouteGet
                | HookExecutionMode::RoutePost
        )
    {
        return Err("od.renderTemplate is forbidden in the current execution mode.");
    }
    Ok(())
}

pub async fn execute_plugin_template_render(
    db: &SqlitePool,
    themes_root: Option<&Path>,
    plugins_root: Option<&Path>,
    plugin_id: &str,
    template: String,
    data: Value,
) -> HostOperationResponse {
    if let Err(msg) = crate::storage::plugin_templates::normalize_plugin_template_name(&template) {
        return HostOperationResponse::err(msg);
    }
    let data_bytes = serde_json::to_vec(&data)
        .map(|b| b.len())
        .unwrap_or(usize::MAX);
    if data_bytes > MAX_TEMPLATE_DATA_BYTES {
        return HostOperationResponse::err("Template data payload exceeds the 512 KB limit.");
    }
    let effective_data = if data.is_null() { json!({}) } else { data };
    let mut budget = crate::storage::overrides::PublicCompositionBudget::default();
    match crate::storage::plugin_templates::render_plugin_template_for_route(
        db,
        themes_root,
        plugins_root,
        plugin_id,
        &template,
        effective_data,
        None,
        &mut budget,
    )
    .await
    {
        Ok(rendered) => HostOperationResponse::ok_data(json!({
            "html": rendered.html,
            "tier": rendered.tier,
            "template": rendered.rel_path,
        })),
        Err(err) => HostOperationResponse::err(err.1),
    }
}
