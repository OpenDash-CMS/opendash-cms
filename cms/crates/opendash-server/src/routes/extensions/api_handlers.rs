use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) async fn handle_api_get_inner(
    db: SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    hooks: Arc<HookDispatcher>,
    csp_policy: crate::routes::public::PublicCspPolicy,
    headers: HeaderMap,
    pkg: String,
    subpath: Option<String>,
    uri: axum::http::Uri,
) -> ApiResult<Response> {
    let actor = require_session(&headers, &db).await?;
    let norm_sub = normalized_subpath(subpath.as_deref());
    let resolved = match hooks
        .resolve_extension_route(&pkg, RouteMethod::Get, &norm_sub)
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => {
            return Ok(json_error_response(
                StatusCode::NOT_FOUND,
                "not_found",
                "Extension route not found.",
            ));
        }
        Err((st, msg)) => return Ok(json_error_response(st, "route_unavailable", &msg)),
    };
    match resolved.route.access {
        RouteAccess::Admin if actor.user.role != Role::Admin => {
            return Ok(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "This route is for administrators only.",
            ));
        }
        RouteAccess::Session | RouteAccess::Admin => {}
        _ => {
            return Ok(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Public routes do not run on /api/p/.",
            ));
        }
    }
    let payload = build_route_request_payload(
        &resolved,
        "GET",
        uri.path(),
        &norm_sub,
        &uri,
        &headers,
        None,
        None,
    );
    let is_plugin = resolved.owner.kind == opendash_core::hooks::ExtensionOwnerKind::Plugin;
    let owner_id = resolved.owner.id.clone();
    match hooks
        .execute_resolved_route(
            resolved,
            payload,
            HookExecutionMode::RouteGet,
            principal_for_role(actor.user.role),
            ROUTE_GET_TIMEOUT,
            None,
        )
        .await
    {
        Ok(exec) => {
            let themes_dir = themes_root.as_ref().map(|Extension(r)| r.0.as_path());
            let plugins_dir = themes_dir
                .and_then(|p| p.parent())
                .map(|p| p.join("plugins"));
            Ok(format_route_output(
                &db,
                themes_dir,
                exec.output,
                RouteOutputOptions {
                    render_trusted_html: exec.render_trusted_html,
                    allow_html_document: true,
                    allow_theme_layout: false,
                    plugin_template_owner: is_plugin.then_some(owner_id.as_str()),
                    plugins_root: plugins_dir.as_deref(),
                    csp_policy: &csp_policy,
                    customer: None,
                    admin_frame: is_plugin.then_some(AdminFrameContext {
                        plugin_id: owner_id.as_str(),
                        csrf_token: actor.csrf_token.as_str(),
                        role: actor.user.role.as_str(),
                    }),
                },
            )
            .await)
        }
        Err((st, err_resp)) => Ok((st, no_store_nosniff_headers(), Json(err_resp)).into_response()),
    }
}

pub async fn extension_api_get_root(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Response> {
    handle_api_get_inner(db, themes_root, hooks, csp_policy, headers, pkg, None, uri).await
}

pub async fn extension_api_get(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Response> {
    handle_api_get_inner(
        db,
        themes_root,
        hooks,
        csp_policy,
        headers,
        pkg,
        Some(subpath),
        uri,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn execute_api_post_after_auth(
    db: SqlitePool,
    hooks: Arc<HookDispatcher>,
    csp_policy: crate::routes::public::PublicCspPolicy,
    actor: crate::auth::SessionContext,
    method: RouteMethod,
    pkg: String,
    subpath: Option<String>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Body,
    lease: crate::operations::MutationLease,
) -> ApiResult<Response> {
    let norm_sub = normalized_subpath(subpath.as_deref());
    let mut resolved = match hooks.resolve_extension_route(&pkg, method, &norm_sub).await {
        Ok(Some(r)) => r,
        Ok(None) => {
            return Ok(json_error_response(
                StatusCode::NOT_FOUND,
                "not_found",
                "Extension route not found.",
            ));
        }
        Err((st, msg)) => return Ok(json_error_response(st, "route_unavailable", &msg)),
    };
    match resolved.route.access {
        RouteAccess::Admin if actor.user.role != Role::Admin => {
            return Ok(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "This route is for administrators only.",
            ));
        }
        RouteAccess::Session | RouteAccess::Admin => {}
        RouteAccess::Public | RouteAccess::Webhook => {
            return Ok(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Public/webhook routes must be called through /api/public/p/.",
            ));
        }
    }
    let (parsed, _upload_guard) =
        match read_and_parse_extension_body(hooks.temp_uploads(), &mut resolved, &headers, body)
            .await
        {
            Ok(p) => p,
            Err(r) => return Ok(r),
        };
    resolved.has_active_mutation_lease = true;
    resolved.active_mutation_lease = Some(lease.clone());
    let mut payload = build_route_request_payload(
        &resolved,
        method.as_str(),
        uri.path(),
        &norm_sub,
        &uri,
        &headers,
        Some((parsed.body_val, parsed.form, parsed.raw_utf8)),
        None,
    );
    attach_route_files(&mut payload, parsed.files);
    let principal = principal_for_role(actor.user.role);
    match hooks
        .execute_resolved_route(
            resolved,
            payload,
            HookExecutionMode::RoutePost,
            principal,
            ROUTE_POST_TIMEOUT,
            Some(&actor),
        )
        .await
    {
        Ok(exec) => {
            if exec.committed.is_some() {
                hooks.enqueue_plugin_action_hooks(principal, exec.committed.as_ref(), lease);
            }
            Ok(format_route_output(
                &db,
                None,
                exec.output,
                RouteOutputOptions {
                    render_trusted_html: exec.render_trusted_html,
                    allow_html_document: false,
                    allow_theme_layout: false,
                    plugin_template_owner: None,
                    plugins_root: None,
                    csp_policy: &csp_policy,
                    customer: None,
                    admin_frame: None,
                },
            )
            .await)
        }
        Err((st, err_resp)) => Ok((st, no_store_nosniff_headers(), Json(err_resp)).into_response()),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_post_root(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Post,
        pkg,
        None,
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_post(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Post,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_put_root(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Put,
        pkg,
        None,
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_put(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Put,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_patch_root(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Patch,
        pkg,
        None,
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_patch(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Patch,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_delete_root(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Delete,
        pkg,
        None,
        uri,
        headers,
        body,
        lease,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_api_delete(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        RouteMethod::Delete,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
        lease,
    )
    .await
}
