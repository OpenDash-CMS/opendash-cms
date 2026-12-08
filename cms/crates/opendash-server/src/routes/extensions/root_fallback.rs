use axum::http::Method;
use opendash_core::plugin::RouteMount;

use super::*;
use crate::plugin::manager::ResolvedExtensionRoute;

fn is_cms_auth_cookie(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    super::response_fmt::is_reserved_auth_cookie(&lower)
}

pub(super) fn parse_request_cookies(headers: &HeaderMap) -> BTreeMap<String, String> {
    let mut cookies = BTreeMap::new();
    for raw in headers.get_all(header::COOKIE) {
        let Ok(text) = raw.to_str() else {
            continue;
        };
        for pair in text.split(';') {
            if cookies.len() >= 64 {
                break;
            }
            let Some((k, v)) = pair.split_once('=') else {
                continue;
            };
            let key = k.trim();
            if key.is_empty() || key.len() > 256 || v.len() > 4096 || is_cms_auth_cookie(key) {
                continue;
            }
            cookies.insert(key.to_owned(), v.trim().to_owned());
        }
    }
    cookies
}

fn sanitize_cookie_header_for_public(raw: &str) -> Option<String> {
    let kept: Vec<&str> = raw
        .split(';')
        .filter_map(|pair| {
            let trimmed = pair.trim();
            let (k, _) = trimmed.split_once('=')?;
            (!is_cms_auth_cookie(k)).then_some(trimmed)
        })
        .collect();
    (!kept.is_empty()).then(|| kept.join("; "))
}

pub(super) fn extract_safe_request_headers(headers: &HeaderMap) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (name, val) in headers {
        if out.len() >= 64 {
            break;
        }
        let lower = name.as_str().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "authorization" | "proxy-authorization" | "x-forwarded-authorization"
        ) {
            continue;
        }
        let Ok(raw_v) = val.to_str() else {
            continue;
        };
        if raw_v.len() > 4096 {
            continue;
        }
        if lower == "cookie" {
            if let Some(filtered) = sanitize_cookie_header_for_public(raw_v) {
                out.insert(lower, filtered);
            }
            continue;
        }
        out.insert(lower, raw_v.to_owned());
    }
    out
}

pub(super) fn parse_request_body_payload(
    headers: &HeaderMap,
    body: &Bytes,
    access: RouteAccess,
) -> Result<(Value, Option<BTreeMap<String, String>>, Option<String>), Response> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_form = content_type.contains("application/x-www-form-urlencoded");
    let raw_utf8 = std::str::from_utf8(body).ok().map(ToOwned::to_owned);

    if access == RouteAccess::Webhook {
        let Some(raw) = raw_utf8 else {
            return Err(json_error_response(
                StatusCode::BAD_REQUEST,
                "invalid_utf8",
                "Webhook payload must be valid UTF-8.",
            ));
        };
        let parsed = serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null);
        let form = is_form.then(|| parse_query_map(Some(&raw)));
        return Ok((parsed, form, Some(raw)));
    }

    if body.is_empty() {
        return Ok((Value::Null, None, raw_utf8));
    }

    if is_form {
        let Some(raw) = raw_utf8 else {
            return Err(json_error_response(
                StatusCode::BAD_REQUEST,
                "invalid_utf8",
                "Form payload must be valid UTF-8.",
            ));
        };
        let form = parse_query_map(Some(&raw));
        let body_json = serde_json::to_value(&form).unwrap_or(Value::Null);
        return Ok((body_json, Some(form), Some(raw)));
    }

    let parsed = match serde_json::from_slice::<Value>(body) {
        Ok(v) => v,
        Err(_) => {
            return Err(json_error_response(
                StatusCode::BAD_REQUEST,
                "invalid_json",
                "Dữ liệu JSON không hợp lệ.",
            ));
        }
    };
    Ok((parsed, None, raw_utf8))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_route_request_payload(
    resolved: &ResolvedExtensionRoute,
    method_str: &str,
    path: &str,
    subpath: &str,
    uri: &axum::http::Uri,
    headers: &HeaderMap,
    body_parts: Option<(Value, Option<BTreeMap<String, String>>, Option<String>)>,
    customer: Option<&crate::storage::customers::CustomerView>,
) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("route_id".into(), Value::String(resolved.route.id.clone()));
    map.insert("method".into(), Value::String(method_str.to_owned()));
    map.insert("path".into(), Value::String(path.to_owned()));
    map.insert("subpath".into(), Value::String(subpath.to_owned()));
    map.insert(
        "mount".into(),
        Value::String(if resolved.route.mount == RouteMount::Root {
            "root".into()
        } else {
            "scoped".into()
        }),
    );
    map.insert(
        "params".into(),
        serde_json::to_value(&resolved.params).unwrap_or(Value::Null),
    );
    map.insert(
        "query".into(),
        serde_json::to_value(parse_query_map(uri.query())).unwrap_or(Value::Null),
    );
    map.insert(
        "headers".into(),
        serde_json::to_value(extract_safe_request_headers(headers)).unwrap_or(Value::Null),
    );
    map.insert(
        "cookies".into(),
        serde_json::to_value(parse_request_cookies(headers)).unwrap_or(Value::Null),
    );
    map.insert(
        "customer".into(),
        customer.map_or(Value::Null, |c| {
            serde_json::to_value(c).unwrap_or(Value::Null)
        }),
    );
    if resolved.route.access == RouteAccess::Webhook {
        map.insert(
            "signature_headers".into(),
            serde_json::to_value(extract_signature_headers(headers)).unwrap_or(Value::Null),
        );
    }
    if let Some((body_val, form_opt, raw_opt)) = body_parts {
        map.insert("body".into(), body_val);
        if let Some(form) = form_opt {
            map.insert(
                "form".into(),
                serde_json::to_value(form).unwrap_or(Value::Null),
            );
        }
        if let Some(raw) = raw_opt {
            map.insert("raw_body".into(), Value::String(raw));
        }
    }
    Value::Object(map)
}

pub(super) fn attach_route_files(payload: &mut Value, files: Option<Vec<Value>>) {
    if let (Some(list), Some(obj)) = (files, payload.as_object_mut()) {
        obj.insert("files".into(), Value::Array(list));
    }
}

fn mark_plugin_response(mut resp: Response) -> Response {
    resp.extensions_mut().insert(PluginRouteResponseMarker);
    resp
}

pub(crate) async fn try_serve_static_or_root_get(
    state: &crate::state::AppState,
    themes_root: Option<&std::path::Path>,
    headers: &HeaderMap,
    method: &Method,
    uri: &axum::http::Uri,
    csp_policy: &crate::routes::public::PublicCspPolicy,
) -> ApiResult<Option<Response>> {
    if let Some(resp) = crate::routes::plugin::public_assets::serve(
        &state.db,
        &state.coordinator.paths().plugins_dir(),
        &state.plugin_manager,
        uri.path(),
        method,
        headers,
    )
    .await?
    {
        return Ok(Some(resp));
    }
    if *method == Method::GET {
        return try_dispatch_root_get(state, themes_root, headers, uri, csp_policy).await;
    }
    Ok(None)
}

pub(crate) async fn try_dispatch_root_get(
    state: &crate::state::AppState,
    themes_root: Option<&std::path::Path>,
    headers: &HeaderMap,
    uri: &axum::http::Uri,
    csp_policy: &crate::routes::public::PublicCspPolicy,
) -> ApiResult<Option<Response>> {
    let resolved = match state
        .hooks
        .resolve_root_extension_route(RouteMethod::Get, uri.path())
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(None),
        Err((st, msg)) => {
            return Ok(Some(mark_plugin_response(json_error_response(
                st,
                "route_unavailable",
                &msg,
            ))));
        }
    };

    let principal = match resolved.route.access {
        RouteAccess::Public => ExecutionPrincipal::Public,
        RouteAccess::Session => {
            let actor = require_session(headers, &state.db).await?;
            principal_for_role(actor.user.role)
        }
        RouteAccess::Admin => {
            let actor = require_session(headers, &state.db).await?;
            if actor.user.role != Role::Admin {
                return Ok(Some(mark_plugin_response(json_error_response(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "This route is for administrators only.",
                ))));
            }
            ExecutionPrincipal::Admin
        }
        RouteAccess::Webhook => {
            return Ok(Some(mark_plugin_response(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Webhook routes do not support GET.",
            ))));
        }
    };

    let customer = if resolved.route.access == RouteAccess::Public {
        crate::storage::customers::resolve_customer_session_from_headers(&state.db, headers)
            .await
            .map(|s| s.customer)
    } else {
        None
    };
    let payload = build_route_request_payload(
        &resolved,
        "GET",
        uri.path(),
        uri.path(),
        uri,
        headers,
        None,
        customer.as_ref(),
    );
    let is_plugin = resolved.owner.kind == opendash_core::hooks::ExtensionOwnerKind::Plugin;
    let owner_id = resolved.owner.id.clone();
    let resp = match state
        .hooks
        .execute_resolved_route(
            resolved,
            payload,
            HookExecutionMode::RouteGet,
            principal,
            ROUTE_GET_TIMEOUT,
            None,
        )
        .await
    {
        Ok(exec) => {
            format_route_output(
                &state.db,
                themes_root,
                exec.output,
                RouteOutputOptions {
                    render_trusted_html: exec.render_trusted_html,
                    allow_html_document: true,
                    allow_theme_layout: true,
                    plugin_template_owner: is_plugin.then_some(owner_id.as_str()),
                    plugins_root: Some(state.plugin_manager.plugins_root()),
                    csp_policy,
                    customer: customer.as_ref(),
                    admin_frame: None,
                },
            )
            .await
        }
        Err((st, err_resp)) => (st, no_store_nosniff_headers(), Json(err_resp)).into_response(),
    };
    Ok(Some(mark_plugin_response(resp)))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn try_dispatch_root_mutation(
    state: &crate::state::AppState,
    themes_root: Option<&std::path::Path>,
    rate_limiter: Option<&ExtensionRouteRateLimiter>,
    listener_origin: Option<&ExpectedListenerOrigin>,
    connect_info: Option<&ConnectInfo<SocketAddr>>,
    method: &Method,
    headers: &HeaderMap,
    uri: &axum::http::Uri,
    body: axum::body::Body,
    csp_policy: &crate::routes::public::PublicCspPolicy,
) -> ApiResult<Option<Response>> {
    let route_method = match *method {
        Method::POST => RouteMethod::Post,
        Method::PUT => RouteMethod::Put,
        Method::PATCH => RouteMethod::Patch,
        Method::DELETE => RouteMethod::Delete,
        _ => return Ok(None),
    };
    let path = uri.path();
    let first_seg = path.trim_start_matches('/').split('/').next().unwrap_or("");
    if !first_seg.is_empty() && crate::seo::is_reserved_system_root(&first_seg.to_ascii_lowercase())
    {
        return Ok(None);
    }
    if crate::routes::commerce::public_storefront::is_active_commerce_storefront_path(
        &state.db, path,
    )
    .await?
    {
        return Ok(None);
    }

    let mut resolved = match state
        .hooks
        .resolve_root_extension_route(route_method, path)
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(None),
        Err((st, msg)) => {
            return Ok(Some(mark_plugin_response(json_error_response(
                st,
                "route_unavailable",
                &msg,
            ))));
        }
    };

    if matches!(
        resolved.route.access,
        RouteAccess::Session | RouteAccess::Admin
    ) {
        let actor = require_session_with_csrf(headers, &state.db).await?;
        if resolved.route.access == RouteAccess::Admin && actor.user.role != Role::Admin {
            return Ok(Some(mark_plugin_response(json_error_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "This route is for administrators only.",
            ))));
        }
        let Ok(lease) = state.coordinator.admit_mutation() else {
            return Ok(Some(mark_plugin_response(json_error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "maintenance_active",
                "Hệ thống đang tạm khóa thao tác ghi.",
            ))));
        };
        let (parsed, _upload_guard) = match read_and_parse_extension_body(
            state.hooks.temp_uploads(),
            &mut resolved,
            headers,
            body,
        )
        .await
        {
            Ok(p) => p,
            Err(r) => return Ok(Some(mark_plugin_response(r))),
        };
        resolved.has_active_mutation_lease = true;
        resolved.active_mutation_lease = Some(lease);
        let mut payload = build_route_request_payload(
            &resolved,
            route_method.as_str(),
            path,
            path,
            uri,
            headers,
            Some((parsed.body_val, parsed.form, parsed.raw_utf8)),
            None,
        );
        attach_route_files(&mut payload, parsed.files);
        let is_plugin = resolved.owner.kind == opendash_core::hooks::ExtensionOwnerKind::Plugin;
        let owner_id = resolved.owner.id.clone();
        let principal = principal_for_role(actor.user.role);
        let resp = match state
            .hooks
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
                format_route_output(
                    &state.db,
                    themes_root,
                    exec.output,
                    RouteOutputOptions {
                        render_trusted_html: exec.render_trusted_html,
                        allow_html_document: true,
                        allow_theme_layout: true,
                        plugin_template_owner: is_plugin.then_some(owner_id.as_str()),
                        plugins_root: Some(state.plugin_manager.plugins_root()),
                        csp_policy,
                        customer: None,
                        admin_frame: None,
                    },
                )
                .await
            }
            Err((st, err_resp)) => (st, no_store_nosniff_headers(), Json(err_resp)).into_response(),
        };
        return Ok(Some(mark_plugin_response(resp)));
    }

    let peer_ip = connect_info
        .map(|ConnectInfo(addr)| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let rate_key = format!(
        "{}:{}:{}",
        resolved.owner.id,
        resolved.route.id,
        normalize_peer_ip(peer_ip)
    );
    if let Some(limiter) = rate_limiter
        && let Err(retry_after) = limiter.check_and_record(&rate_key)
    {
        let mut h = no_store_nosniff_headers();
        if let Ok(v) = axum::http::HeaderValue::from_str(&retry_after.to_string()) {
            h.insert(header::RETRY_AFTER, v);
        }
        return Ok(Some(mark_plugin_response(
            (
                StatusCode::TOO_MANY_REQUESTS,
                h,
                Json(json!({
                    "ok": false,
                    "code": "rate_limited",
                    "error": "Too many requests; please try again later."
                })),
            )
                .into_response(),
        )));
    }

    if resolved.route.access == RouteAccess::Public {
        let trusted_origin_match = state
            .runtime_config
            .trusted_origin_normalized()
            .is_some_and(|trusted| {
                headers
                    .get(header::ORIGIN)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|o| o == trusted)
            });
        let expected = listener_origin
            .map(|o| o.0.as_str())
            .unwrap_or("http://127.0.0.1");
        if !trusted_origin_match
            && !check_strict_contact_origin(headers, &state.db, expected).await?
        {
            return Ok(Some(mark_plugin_response(
                (
                    StatusCode::FORBIDDEN,
                    no_store_nosniff_headers(),
                    "Origin không hợp lệ.",
                )
                    .into_response(),
            )));
        }
    }

    let lease = match state.coordinator.admit_mutation() {
        Ok(lease) => lease,
        Err(err) => return Ok(Some(mark_plugin_response(err.into_response()))),
    };
    let (parsed, _upload_guard) = match read_and_parse_extension_body(
        state.hooks.temp_uploads(),
        &mut resolved,
        headers,
        body,
    )
    .await
    {
        Ok(p) => p,
        Err(r) => return Ok(Some(mark_plugin_response(r))),
    };
    resolved.has_active_mutation_lease = true;
    resolved.active_mutation_lease = Some(lease);
    let customer = if resolved.route.access == RouteAccess::Public {
        crate::storage::customers::resolve_customer_session_from_headers(&state.db, headers)
            .await
            .map(|s| s.customer)
    } else {
        None
    };
    let mut payload = build_route_request_payload(
        &resolved,
        route_method.as_str(),
        path,
        path,
        uri,
        headers,
        Some((parsed.body_val, parsed.form, parsed.raw_utf8)),
        customer.as_ref(),
    );
    attach_route_files(&mut payload, parsed.files);
    let is_plugin = resolved.owner.kind == opendash_core::hooks::ExtensionOwnerKind::Plugin;
    let owner_id = resolved.owner.id.clone();
    let resp = match state
        .hooks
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
            format_route_output(
                &state.db,
                themes_root,
                exec.output,
                RouteOutputOptions {
                    render_trusted_html: exec.render_trusted_html,
                    allow_html_document: true,
                    allow_theme_layout: true,
                    plugin_template_owner: is_plugin.then_some(owner_id.as_str()),
                    plugins_root: Some(state.plugin_manager.plugins_root()),
                    csp_policy,
                    customer: customer.as_ref(),
                    admin_frame: None,
                },
            )
            .await
        }
        Err((st, err_resp)) => (st, no_store_nosniff_headers(), Json(err_resp)).into_response(),
    };
    Ok(Some(mark_plugin_response(resp)))
}
