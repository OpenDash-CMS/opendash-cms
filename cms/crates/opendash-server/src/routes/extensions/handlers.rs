use super::*;
impl ExtensionRouteRateLimiter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn check_and_record(&self, key: &str) -> Result<(), u64> {
        let now = Instant::now();
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= RATE_LIMIT_MAX_BUCKETS && !guard.contains_key(key) {
            guard.retain(|_, q| {
                while let Some(&front) = q.front() {
                    if now.duration_since(front) >= RATE_LIMIT_WINDOW {
                        q.pop_front();
                    } else {
                        break;
                    }
                }
                !q.is_empty()
            });
            if guard.len() >= RATE_LIMIT_MAX_BUCKETS {
                return Err(RATE_LIMIT_WINDOW.as_secs());
            }
        }
        let queue = guard.entry(key.to_owned()).or_default();
        while let Some(&front) = queue.front() {
            if now.duration_since(front) >= RATE_LIMIT_WINDOW {
                queue.pop_front();
            } else {
                break;
            }
        }
        if queue.len() >= RATE_LIMIT_MAX_REQUESTS {
            let retry_after = queue
                .front()
                .map(|&oldest| {
                    RATE_LIMIT_WINDOW
                        .saturating_sub(now.duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return Err(retry_after);
        }
        queue.push_back(now);
        Ok(())
    }
}
pub(super) fn parse_query_map(raw_query: Option<&str>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(q) = raw_query else {
        return map;
    };
    for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
        if map.len() >= 64 {
            break;
        }
        map.insert(k.into_owned(), v.into_owned());
    }
    map
}
pub(super) fn extract_signature_headers(headers: &HeaderMap) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (name, val) in headers {
        let lower = name.as_str().to_ascii_lowercase();
        let allowed = lower.starts_with("x-signature")
            || lower.starts_with("x-hub-signature")
            || lower == "stripe-signature"
            || lower.starts_with("x-webhook-");
        if allowed && let Ok(v) = val.to_str() {
            if out.len() >= 16 || v.len() > 2048 {
                continue;
            }
            out.insert(lower, v.to_owned());
        }
    }
    out
}
pub(super) fn no_store_nosniff_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h
}
pub(super) fn json_error_response(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        no_store_nosniff_headers(),
        Json(json!({ "ok": false, "code": code, "error": message })),
    )
        .into_response()
}
pub(super) fn principal_for_role(role: Role) -> ExecutionPrincipal {
    match role {
        Role::Admin => ExecutionPrincipal::Admin,
        Role::Editor => ExecutionPrincipal::Editor,
    }
}
pub(super) async fn format_route_output(
    db: &SqlitePool,
    themes_root: Option<&std::path::Path>,
    output: Value,
    render_trusted_html: bool,
    allow_html_document: bool,
    csp_policy: &crate::routes::public::PublicCspPolicy,
) -> Response {
    let Some(obj) = output.as_object() else {
        let bytes = serde_json::to_vec(&output).unwrap_or_else(|_| b"null".to_vec());
        if bytes.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "response_too_large",
                "Response from the extension route exceeds the 1 MiB limit.",
            );
        }
        let mut headers = no_store_nosniff_headers();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json; charset=utf-8"),
        );
        return (StatusCode::OK, headers, bytes).into_response();
    };
    let status_u16 = obj
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .filter(|&code| (200..=599).contains(&code))
        .unwrap_or(200);
    let status = StatusCode::from_u16(status_u16).unwrap_or(StatusCode::OK);
    let has_json = obj.contains_key("json");
    let content_type = obj
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or(if has_json {
            "application/json"
        } else if obj.get("body").is_some() {
            "text/html"
        } else {
            "application/json"
        });
    match content_type {
        "application/json" => {
            let body_val = obj.get("json").cloned().unwrap_or(output);
            let bytes = match serde_json::to_vec(&body_val) {
                Ok(b) if b.len() <= MAX_EXTENSION_ROUTE_RESPONSE_BYTES => b,
                _ => {
                    return json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "response_too_large",
                        "JSON response from the extension route exceeds the 1 MiB limit.",
                    );
                }
            };
            let mut headers = no_store_nosniff_headers();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json; charset=utf-8"),
            );
            (status, headers, bytes).into_response()
        }
        "text/plain" => {
            let body = obj
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if body.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
                return json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "response_too_large",
                    "Text response from the extension route exceeds the 1 MiB limit.",
                );
            }
            let mut headers = no_store_nosniff_headers();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            );
            (status, headers, body).into_response()
        }
        "text/html" if allow_html_document => {
            let raw_body = obj.get("body").and_then(Value::as_str).unwrap_or_default();
            if raw_body.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
                return json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "response_too_large",
                    "HTML response from the extension route exceeds the 1 MiB limit.",
                );
            }
            if !render_trusted_html
                && crate::template_sec::validate_untrusted_extension_html_fragment(raw_body)
                    .is_err()
            {
                return json_error_response(
                    StatusCode::BAD_GATEWAY,
                    "unsafe_html_output",
                    "HTML returned by an untrusted route was rejected by the security filter.",
                );
            }
            let normalized_body = match document::normalize_public_document_with_options(
                raw_body,
                render_trusted_html,
            ) {
                Ok(h) => h,
                Err(_) => {
                    return json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "invalid_html_output",
                        "Could not normalize HTML returned by the extension route.",
                    );
                }
            };
            let raw_title = obj
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("OpenDash");
            let safe_title = opendash_core::hooks::sanitize_plain_text(raw_title, 160);
            let use_theme_layout = match obj.get("layout").and_then(Value::as_str) {
                None | Some("standalone") => false,
                Some("theme") => true,
                Some(_) => {
                    return json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "invalid_layout",
                        "Giá trị layout cho route HTML chỉ hỗ trợ \"standalone\" hoặc \"theme\".",
                    );
                }
            };
            let composed = match theme_layout::render_extension_html_document(
                db,
                themes_root,
                &normalized_body.body_fragment,
                &safe_title,
                render_trusted_html,
                use_theme_layout,
            )
            .await
            {
                Ok(doc) if doc.len() <= MAX_EXTENSION_ROUTE_RESPONSE_BYTES => doc,
                Ok(_) => {
                    return json_error_response(
                        StatusCode::BAD_GATEWAY,
                        "response_too_large",
                        "HTML document from extension route exceeds the limit of 1 MiB.",
                    );
                }
                Err(err_resp) => return err_resp,
            };
            let mut resp =
                crate::routes::public::rendered_layout_with_csp_policy(composed, false, csp_policy);
            *resp.status_mut() = status;
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            resp
        }
        _ => json_error_response(
            StatusCode::BAD_GATEWAY,
            "unsupported_content_type",
            "Unsupported content_type for extension route.",
        ),
    }
}
pub(super) fn normalized_subpath(subpath: Option<&str>) -> String {
    match subpath {
        Some(s) if !s.trim_matches('/').is_empty() => format!("/{}", s.trim_matches('/')),
        _ => "/".to_owned(),
    }
}
pub(super) async fn handle_public_get_inner(
    db: SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    hooks: Arc<HookDispatcher>,
    csp_policy: crate::routes::public::PublicCspPolicy,
    pkg: String,
    subpath: Option<String>,
    uri: axum::http::Uri,
) -> ApiResult<Response> {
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
    if resolved.route.access != RouteAccess::Public {
        return Ok(json_error_response(
            StatusCode::FORBIDDEN,
            "forbidden",
            "This route requires a login session; call it through /api/p/.",
        ));
    }
    let payload = json!({
        "route_id": &resolved.route.id,
        "method": "GET",
        "path": uri.path(),
        "subpath": &norm_sub,
        "params": &resolved.params,
        "query": parse_query_map(uri.query()),
    });
    match hooks
        .execute_resolved_route(
            resolved,
            payload,
            HookExecutionMode::RouteGet,
            ExecutionPrincipal::Public,
            ROUTE_GET_TIMEOUT,
            None,
        )
        .await
    {
        Ok(exec) => Ok(format_route_output(
            &db,
            themes_root.as_ref().map(|Extension(r)| r.0.as_path()),
            exec.output,
            exec.render_trusted_html,
            true,
            &csp_policy,
        )
        .await),
        Err((st, err_resp)) => Ok((st, no_store_nosniff_headers(), Json(err_resp)).into_response()),
    }
}
pub async fn extension_public_get_root(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Response> {
    handle_public_get_inner(db, themes_root, hooks, csp_policy, pkg, None, uri).await
}
pub async fn extension_public_get(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Response> {
    handle_public_get_inner(db, themes_root, hooks, csp_policy, pkg, Some(subpath), uri).await
}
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
    let payload = json!({
        "route_id": &resolved.route.id,
        "method": "GET",
        "path": uri.path(),
        "subpath": &norm_sub,
        "params": &resolved.params,
        "query": parse_query_map(uri.query()),
    });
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
        Ok(exec) => Ok(format_route_output(
            &db,
            themes_root.as_ref().map(|Extension(r)| r.0.as_path()),
            exec.output,
            exec.render_trusted_html,
            true,
            &csp_policy,
        )
        .await),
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
    pkg: String,
    subpath: Option<String>,
    uri: axum::http::Uri,
    body: Bytes,
    lease: crate::operations::MutationLease,
) -> ApiResult<Response> {
    let norm_sub = normalized_subpath(subpath.as_deref());
    let resolved = match hooks
        .resolve_extension_route(&pkg, RouteMethod::Post, &norm_sub)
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
        RouteAccess::Public | RouteAccess::Webhook => {
            return Ok(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Public/webhook routes must be called through /api/public/p/.",
            ));
        }
    }
    let parsed_body: Value = if body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(_) => {
                return Ok(json_error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_json",
                    "Dữ liệu JSON không hợp lệ.",
                ));
            }
        }
    };
    let payload = json!({
        "route_id": &resolved.route.id,
        "method": "POST",
        "path": uri.path(),
        "subpath": &norm_sub,
        "params": &resolved.params,
        "query": parse_query_map(uri.query()),
        "body": parsed_body,
    });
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
                exec.render_trusted_html,
                false,
                &csp_policy,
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
    body: Bytes,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(db, hooks, csp_policy, actor, pkg, None, uri, body, lease).await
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
    body: Bytes,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    execute_api_post_after_auth(
        db,
        hooks,
        csp_policy,
        actor,
        pkg,
        Some(subpath),
        uri,
        body,
        lease,
    )
    .await
}
