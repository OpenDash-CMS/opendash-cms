mod api_handlers;
mod handlers;
mod multipart;
mod response_fmt;
mod root_fallback;
mod theme_layout;
mod types;

pub use api_handlers::*;
pub use handlers::*;
pub use multipart::*;
pub use response_fmt::*;
pub use root_fallback::*;
pub use types::*;

#[allow(clippy::too_many_arguments)]
async fn execute_public_post(
    coordinator: Arc<SiteCoordinator>,
    hooks: Arc<HookDispatcher>,
    db: SqlitePool,
    rate_limiter: ExtensionRouteRateLimiter,
    listener_origin: String,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    method: RouteMethod,
    pkg: String,
    subpath: Option<String>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Body,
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

    if matches!(
        resolved.route.access,
        RouteAccess::Session | RouteAccess::Admin
    ) {
        return Ok((
            StatusCode::FORBIDDEN,
            no_store_nosniff_headers(),
            Json(json!({
                "ok": false,
                "code": "forbidden",
                "error": "Routes requiring a login session cannot be called on /api/public/p/."
            })),
        )
            .into_response());
    }

    let peer_ip = connect_info
        .map(|Extension(ConnectInfo(addr))| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let rate_key = format!(
        "{}:{}:{}",
        pkg,
        resolved.route.id,
        normalize_peer_ip(peer_ip)
    );
    if let Err(retry_after) = rate_limiter.check_and_record(&rate_key) {
        let mut h = no_store_nosniff_headers();
        if let Ok(v) = HeaderValue::from_str(&retry_after.to_string()) {
            h.insert(header::RETRY_AFTER, v);
        }
        return Ok((
            StatusCode::TOO_MANY_REQUESTS,
            h,
            Json(json!({
                "ok": false,
                "code": "rate_limited",
                "error": "Too many requests; please try again later."
            })),
        )
            .into_response());
    }

    if resolved.route.access == RouteAccess::Public {
        let trusted_origin_match = runtime_cfg
            .as_ref()
            .and_then(|Extension(cfg)| cfg.trusted_origin_normalized())
            .is_some_and(|trusted| {
                headers
                    .get(header::ORIGIN)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|o| o == trusted)
            });
        if !trusted_origin_match
            && !check_strict_contact_origin(&headers, &db, &listener_origin).await?
        {
            return Ok((
                StatusCode::FORBIDDEN,
                no_store_nosniff_headers(),
                "Origin không hợp lệ.",
            )
                .into_response());
        }
    }
    let lease = match coordinator.admit_mutation() {
        Ok(lease) => lease,
        Err(err) => return Ok(err.into_response()),
    };
    let (parsed, _upload_guard) =
        match read_and_parse_extension_body(hooks.temp_uploads(), &mut resolved, &headers, body)
            .await
        {
            Ok(p) => p,
            Err(resp) => return Ok(resp),
        };
    resolved.has_active_mutation_lease = true;
    resolved.active_mutation_lease = Some(lease);
    let customer = if resolved.route.access == RouteAccess::Public {
        crate::storage::customers::resolve_customer_session_from_headers(&db, &headers)
            .await
            .map(|s| s.customer)
    } else {
        None
    };
    let mut payload = build_route_request_payload(
        &resolved,
        method.as_str(),
        uri.path(),
        &norm_sub,
        &uri,
        &headers,
        Some((parsed.body_val, parsed.form, parsed.raw_utf8)),
        customer.as_ref(),
    );
    attach_route_files(&mut payload, parsed.files);

    match hooks
        .execute_resolved_route(
            resolved,
            payload,
            HookExecutionMode::RoutePost,
            ExecutionPrincipal::Public,
            ROUTE_POST_TIMEOUT,
            None,
        )
        .await
    {
        Ok(exec) => {
            let csp_policy = runtime_cfg
                .as_ref()
                .map(|Extension(cfg)| {
                    crate::routes::public::PublicCspPolicy::from_portable(&cfg.portable)
                })
                .unwrap_or_default();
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
                    customer: customer.as_ref(),
                    admin_frame: None,
                },
            )
            .await)
        }
        Err((st, err_resp)) => Ok((st, no_store_nosniff_headers(), Json(err_resp)).into_response()),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_post_root(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Post,
        pkg,
        None,
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_post(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Post,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_put_root(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Put,
        pkg,
        None,
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_put(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Put,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_patch_root(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Patch,
        pkg,
        None,
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_patch(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Patch,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_delete_root(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Delete,
        pkg,
        None,
        uri,
        headers,
        body,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn extension_public_delete(
    State(coordinator): State<Arc<SiteCoordinator>>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(db): State<SqlitePool>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult<Response> {
    execute_public_post(
        coordinator,
        hooks,
        db,
        rate_limiter,
        listener_origin,
        runtime_cfg,
        connect_info,
        RouteMethod::Delete,
        pkg,
        Some(subpath),
        uri,
        headers,
        body,
    )
    .await
}
