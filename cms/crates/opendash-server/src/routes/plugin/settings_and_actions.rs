use super::*;
use crate::l10n::host_extractors::{HostBytes, HostJson, HostPath, HostQuery};

pub async fn plugin_action(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(content_registry): State<
        Arc<
            tokio::sync::RwLock<
                opendash_core::registry::RegistryCatalog<
                    opendash_core::content::ContentTypeDefinition,
                >,
            >,
        >,
    >,
    State(hooks): State<Arc<HookDispatcher>>,
    headers: HeaderMap,
    HostPath((id, action)): HostPath<(String, String)>,
    HostBytes(bytes): HostBytes,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    let input_val: Value = if bytes.is_empty() {
        serde_json::json!({})
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => {
                return Ok(crate::l10n::error_policy::core_json_error(
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({
                            "success": false,
                            "data": null,
                            "error": format!("Dữ liệu đầu vào không phải JSON hợp lệ: {e}"),
                            "code": "invalid_input",
                            "correlation_id": ""
                        })),
                    )
                        .into_response(),
                    vec!["/error".to_owned()],
                ));
            }
        }
    };
    let correlation_id = format!(
        "act-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let maint_epoch = lease.maintenance_epoch();
    match plugins
        .execute_plugin_action(
            &id,
            &action,
            &actor,
            input_val,
            &content_registry,
            &hooks,
            correlation_id,
            crate::plugin::lifecycle_confirmation::LifecycleActionOrigin::Generic,
            maint_epoch,
        )
        .await
    {
        Ok(outcome) => {
            let principal = match actor.user.role {
                crate::auth::Role::Admin => opendash_core::hooks::ExecutionPrincipal::Admin,
                crate::auth::Role::Editor => opendash_core::hooks::ExecutionPrincipal::Editor,
            };
            hooks.enqueue_plugin_action_hooks(principal, outcome.committed.as_ref(), lease);
            Ok((
                StatusCode::OK,
                [(header::CACHE_CONTROL, "no-store")],
                Json(outcome.response),
            )
                .into_response())
        }
        Err((status, resp)) => Ok(crate::l10n::error_policy::plugin_error_response(
            (status, [(header::CACHE_CONTROL, "no-store")], Json(&resp)).into_response(),
            resp.code.as_deref(),
            resp.core_origin,
        )),
    }
}

pub async fn plugin_action_confirm_lifecycle(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(hooks): State<Arc<HookDispatcher>>,
    headers: HeaderMap,
    HostPath((id, action)): HostPath<(String, String)>,
    HostJson(input): HostJson<ConfirmPluginLifecycleInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    let correlation_id = format!(
        "plc-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let maint_epoch = lease.maintenance_epoch();
    match plugins
        .resolve_plugin_lifecycle_confirmation(
            &id,
            &action,
            &actor,
            &input.confirmation_id,
            &input.decision,
            &hooks,
            correlation_id,
            maint_epoch,
        )
        .await
    {
        Ok(outcome) => {
            let principal = match actor.user.role {
                crate::auth::Role::Admin => opendash_core::hooks::ExecutionPrincipal::Admin,
                crate::auth::Role::Editor => opendash_core::hooks::ExecutionPrincipal::Editor,
            };
            hooks.enqueue_plugin_action_hooks(principal, outcome.committed.as_ref(), lease);
            Ok((
                StatusCode::OK,
                [(header::CACHE_CONTROL, "no-store")],
                Json(outcome.response),
            )
                .into_response())
        }
        Err((status, resp)) => Ok(crate::l10n::error_policy::plugin_error_response(
            (status, [(header::CACHE_CONTROL, "no-store")], Json(&resp)).into_response(),
            resp.code.as_deref(),
            resp.core_origin,
        )),
    }
}

pub async fn plugin_get_settings(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
) -> ApiResult<Response> {
    require_admin(&headers, &db).await?;
    if !opendash_core::plugin::valid_plugin_id(&id) {
        return Err(ApiError::not_found("Không tìm thấy plugin."));
    }
    let Some(manifest) =
        crate::storage::settings::get_plugin_manifest_for_settings(&db, &id).await?
    else {
        return Err(ApiError::not_found("Không tìm thấy plugin."));
    };
    let snapshot =
        crate::storage::settings::get_plugin_settings_redacted(&db, &id, &manifest.settings_schema)
            .await?;
    Ok((
        crate::routes::settings::no_store_headers(Some(snapshot.version)),
        Json(snapshot),
    )
        .into_response())
}

pub async fn plugin_put_settings(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(plugins): State<Arc<PluginManager>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(coordinator): State<Arc<crate::operations::SiteCoordinator>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    input: Result<Json<PluginSettingsPutInput>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &db).await?;
    let expected_version = crate::routes::settings::parse_if_match(&headers)?;
    let Json(input) = input.map_err(|err| {
        if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Dữ liệu cài đặt plugin vượt quá 64 KiB.".into(),
            )
        } else {
            ApiError::bad_request("Dữ liệu cài đặt plugin không hợp lệ.")
        }
    })?;
    if !opendash_core::plugin::valid_plugin_id(&id) {
        return Err(ApiError::not_found("Không tìm thấy plugin."));
    }
    let Some(manifest) =
        crate::storage::settings::get_plugin_manifest_for_settings(&db, &id).await?
    else {
        return Err(ApiError::not_found("Không tìm thấy plugin."));
    };
    let outcome = crate::storage::settings::put_plugin_settings(
        &db,
        plugins.secrets_root(),
        &id,
        expected_version,
        &manifest.settings_schema,
        &input.values,
    )
    .await?;
    if outcome.changed {
        let _ = crate::storage::seo::request_sitemap_rebuild(&db).await;
        maybe_spawn_projection_recompute(&db, &plugins, &hooks, &coordinator, &id).await;
    }
    hooks.enqueue_async(crate::hooks::AsyncHookJob {
        event: opendash_core::hooks::HookEvent::SettingsAfterSave,
        principal: opendash_core::hooks::ExecutionPrincipal::Admin,
        locale: None,
        type_key: None,
        payload: serde_json::json!({
            "scope": "plugin",
            "plugin_id": &id,
            "version": outcome.snapshot.version,
        }),
        dispatch_depth: 0,
        lease,
    });
    Ok((
        crate::routes::settings::no_store_headers(Some(outcome.snapshot.version)),
        Json(outcome.snapshot),
    )
        .into_response())
}

pub(super) fn validate_ui_node(
    node: &UiNode,
    depth: usize,
    node_count: &mut usize,
    allowed_actions: &[String],
) -> Result<(), &'static str> {
    if depth > MAX_UI_DEPTH {
        return Err("Declarative UI schema vượt quá độ sâu tối đa (8).");
    }
    *node_count += 1;
    if *node_count > MAX_UI_NODES {
        return Err("Declarative UI schema vượt quá số lượng node tối đa (200).");
    }
    if node.id.trim().is_empty() || contains_disallowed_markup(&node.id) {
        return Err("Node id không hợp lệ.");
    }
    if let Some(ref lbl) = node.label {
        if contains_disallowed_markup(lbl) {
            return Err("Label không được chứa HTML/JS.");
        }
    }
    if !node.rows.is_empty() || node.data_action.is_some() {
        if !matches!(node.kind.as_str(), "table" | "list") {
            return Err("Data belongs only to table/list nodes.");
        }
        if node.rows.len() > 100
            || node
                .rows
                .iter()
                .any(|r| r.len() > 100 || r.values().any(|v| v.is_object() || v.is_array()))
        {
            return Err("Data rows must contain at most 100 flat scalar records.");
        }
        if node
            .data_action
            .as_ref()
            .is_some_and(|action| !allowed_actions.contains(action))
        {
            return Err("Unknown data action.");
        }
    }
    match node.kind.as_str() {
        "form" | "tabs" => {}
        "table" | "list" => {
            if let Some(ps) = node.page_size {
                if ps == 0 || ps > MAX_UI_PAGE_SIZE {
                    return Err("page_size vượt quá giới hạn 100.");
                }
            }
        }
        "button" => {
            let Some(ref act) = node.action_id else {
                return Err("Button bắt buộc phải gắn action_id.");
            };
            if !allowed_actions.iter().any(|a| a == act) {
                return Err("Button tham chiếu action_id không tồn tại trong manifest.");
            }
        }
        "field" => {
            let ft = node.field_type.as_deref().unwrap_or("text");
            if !matches!(ft, "text" | "textarea" | "number" | "checkbox" | "select") {
                return Err(
                    "Field type không được hỗ trợ hoặc bị cấm (không hỗ trợ secret/html/js/css).",
                );
            }
        }
        _ => return Err("Node kind không thuộc schema v1."),
    }
    if let Some(ref act) = node.action_id {
        if !allowed_actions.iter().any(|a| a == act) {
            return Err("action_id không tồn tại trong manifest.");
        }
    }
    for child in &node.children {
        validate_ui_node(child, depth + 1, node_count, allowed_actions)?;
    }
    Ok(())
}

pub fn validate_declarative_ui_schema_v1(
    schema: &DeclarativeUiSchemaV1,
    allowed_actions: &[String],
) -> Result<(), &'static str> {
    if schema.schema_version != UI_SCHEMA_VERSION {
        return Err("Chỉ hỗ trợ declarative UI schema_version 1.");
    }
    if schema.screens.len() > MAX_UI_SCREENS {
        return Err("Số lượng screen vượt quá giới hạn 20.");
    }
    let mut node_count = 0usize;
    for screen in &schema.screens {
        if screen.id.trim().is_empty() || contains_disallowed_markup(&screen.title) {
            return Err("Screen không hợp lệ.");
        }
        for node in &screen.nodes {
            validate_ui_node(node, 1, &mut node_count, allowed_actions)?;
        }
    }
    Ok(())
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct UiSchemaQuery {
    pub route_id: Option<String>,
}

pub async fn plugin_ui_schema(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostQuery(query): HostQuery<UiSchemaQuery>,
) -> ApiResult<Response> {
    let actor = crate::auth::require_session(&headers, &db).await?;
    let Some((_, manifest_json, enabled)) =
        crate::storage::plugin::load_plugin_executable(&db, &id).await?
    else {
        return Err(ApiError::not_found("Không tìm thấy plugin đang hoạt động."));
    };
    if !enabled {
        return Err(ApiError::not_found("Không tìm thấy plugin đang hoạt động."));
    }
    let manifest = opendash_core::plugin::PluginManifest::from_json_str(&manifest_json)
        .map_err(ApiError::internal)?;

    let allowed_actions: Vec<String> = manifest
        .actions
        .iter()
        .filter(|a| {
            matches!(actor.user.role, crate::auth::Role::Admin) || a.required_role == "editor"
        })
        .map(|a| a.id.clone())
        .collect();

    if let Some(route_id) = query
        .route_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        use opendash_core::hooks::{ExecutionPrincipal, HookExecutionMode};
        use opendash_core::plugin::{RouteAccess, RouteMethod, RouteMount};
        let Some(route) = manifest.routes.iter().find(|r| {
            r.id == route_id
                && r.mount == RouteMount::Scoped
                && r.method == RouteMethod::Get
                && matches!(r.access, RouteAccess::Admin | RouteAccess::Session)
                && !r.path.contains(':')
        }) else {
            return Err(ApiError::not_found(
                "Không tìm thấy route GET declarative UI hợp lệ.",
            ));
        };
        if route.access == RouteAccess::Admin && actor.user.role != crate::auth::Role::Admin {
            return Err(ApiError::forbidden(
                "Route UI này chỉ dành cho quản trị viên.",
            ));
        }
        let all_pages = crate::storage::admin_extensions::active_plugin_pages(&db, true).await?;
        if actor.user.role != crate::auth::Role::Admin
            && all_pages.iter().any(|p| {
                p.plugin_id == id
                    && p.route_id.as_deref() == Some(route_id)
                    && p.required_role == "admin"
            })
        {
            return Err(ApiError::forbidden(
                "Trang UI này chỉ dành cho quản trị viên.",
            ));
        }
        let resolved = hooks
            .resolve_extension_route(&id, RouteMethod::Get, &route.path)
            .await
            .map_err(|(st, msg)| ApiError(st, msg.into()))?
            .ok_or_else(|| ApiError::not_found("Không tìm thấy route UI đang hoạt động."))?;
        let principal = match actor.user.role {
            crate::auth::Role::Admin => ExecutionPrincipal::Admin,
            crate::auth::Role::Editor => ExecutionPrincipal::Editor,
        };
        let payload = serde_json::json!({
            "method": "GET",
            "path": route.path,
            "subpath": route.path,
            "query": {},
            "params": {},
            "headers": {},
            "cookies": {},
            "customer": null,
            "body": null,
            "json": null,
            "raw_body": ""
        });
        let exec = hooks
            .execute_resolved_route(
                resolved,
                payload,
                HookExecutionMode::RouteGet,
                principal,
                std::time::Duration::from_secs(2),
                None,
            )
            .await
            .map_err(|(st, val)| {
                let msg = val
                    .error
                    .unwrap_or_else(|| "Không thể thực thi route UI plugin.".to_owned());
                ApiError(st, msg.into())
            })?;
        let candidate = if let Some(v) = exec.output.get("json") {
            v.clone()
        } else if let Some(b) = exec.output.get("body") {
            match b {
                Value::String(s) => serde_json::from_str::<Value>(s).map_err(|_| {
                    ApiError(
                        StatusCode::BAD_GATEWAY,
                        "Body route UI phải là JSON schema v1 hợp lệ.".into(),
                    )
                })?,
                other => other.clone(),
            }
        } else {
            exec.output
        };
        let schema: DeclarativeUiSchemaV1 = serde_json::from_value(candidate).map_err(|_| {
            ApiError(
                StatusCode::BAD_GATEWAY,
                "Route UI trả về DeclarativeUiSchemaV1 không đúng định dạng.".into(),
            )
        })?;
        if schema.plugin_id != id {
            return Err(ApiError::bad_request(
                "plugin_id trong UI schema không khớp plugin nguồn.",
            ));
        }
        validate_declarative_ui_schema_v1(&schema, &allowed_actions)
            .map_err(ApiError::bad_request)?;
        return Ok((
            crate::routes::settings::no_store_headers(None),
            Json(&schema),
        )
            .into_response());
    }

    let mut nodes = Vec::new();
    for action in &manifest.actions {
        if !allowed_actions.iter().any(|id| id == &action.id) {
            continue;
        }
        nodes.push(UiNode {
            rows: vec![],
            data_action: None,
            kind: "form".into(),
            id: format!("form-{}", action.id),
            label: Some(if action.title.is_empty() {
                action.id.clone()
            } else {
                action.title.clone()
            }),
            field_type: None,
            action_id: Some(action.id.clone()),
            page_size: None,
            columns: vec![],
            options: vec![],
            children: vec![
                UiNode {
                    rows: vec![],
                    data_action: None,
                    kind: "field".into(),
                    id: "payload".into(),
                    label: Some("Data".into()),
                    field_type: Some("text".into()),
                    action_id: None,
                    page_size: None,
                    columns: vec![],
                    options: vec![],
                    children: vec![],
                },
                UiNode {
                    rows: vec![],
                    data_action: None,
                    kind: "button".into(),
                    id: format!("submit-{}", action.id),
                    label: Some("Run".into()),
                    field_type: None,
                    action_id: Some(action.id.clone()),
                    page_size: None,
                    columns: vec![],
                    options: vec![],
                    children: vec![],
                },
            ],
        });
    }

    let schema = DeclarativeUiSchemaV1 {
        plugin_id: manifest.id.clone(),
        schema_version: UI_SCHEMA_VERSION,
        screens: vec![UiScreen {
            id: "main".into(),
            title: manifest.name.clone(),
            nodes,
        }],
    };
    validate_declarative_ui_schema_v1(&schema, &allowed_actions).map_err(ApiError::bad_request)?;
    let mut response = Json(&schema).into_response();
    let mut labels = Vec::new();
    for index in 0..schema.screens[0].nodes.len() {
        for (child, msgid) in [(0, "Data"), (1, "Run")] {
            labels.push(crate::l10n::metadata_projection::MetadataBinding {
                pointer: format!("/screens/0/nodes/{index}/children/{child}/label"),
                scope: crate::l10n::L10nScope::Core,
                domain: "opendash".into(),
                msgid: msgid.into(),
                allow_core_fallback: false,
            });
        }
    }
    response
        .extensions_mut()
        .insert(crate::l10n::metadata_projection::TrustedMetadataLeaves(
            labels,
        ));
    Ok(response)
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct PluginLogsQuery {
    pub limit: Option<i64>,
}

pub async fn plugin_logs(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostQuery(query): HostQuery<PluginLogsQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &db).await?;
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(ApiError::bad_request("Tham số limit phải từ 1 đến 100."));
    }
    let exists_in_db = crate::storage::plugin::plugin_exists(&db, &id).await?;
    let is_dev = crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.has_dev_plugin(&id));
    if !exists_in_db && !is_dev {
        return Err(ApiError::not_found("Plugin không tồn tại."));
    }
    let items = crate::storage::plugin::list_owner_logs(
        &db,
        opendash_core::hooks::ExtensionOwnerKind::Plugin,
        &id,
        limit,
    )
    .await?;
    Ok((
        crate::routes::settings::no_store_headers(None),
        Json(serde_json::json!({
            "plugin_id": id,
            "items": items,
        })),
    )
        .into_response())
}
