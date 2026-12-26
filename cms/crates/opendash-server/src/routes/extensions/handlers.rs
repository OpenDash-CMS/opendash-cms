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
            if guard.len() >= RATE_LIMIT_MAX_BUCKETS
                && let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, q)| q.back().copied().unwrap_or(now))
                    .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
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
#[allow(clippy::too_many_arguments)]
pub(super) async fn render_trusted_layout_doc(
    db: &SqlitePool,
    themes_root: Option<&std::path::Path>,
    obj: &serde_json::Map<String, Value>,
    status: StatusCode,
    base_headers: HeaderMap,
    opts: &RouteOutputOptions<'_>,
) -> Response {
    let tpl_opt = obj.get("template").and_then(Value::as_str);
    let use_theme_layout = match obj.get("layout").and_then(Value::as_str) {
        None if tpl_opt.is_some() => opts.theme_layout.is_some(),
        None | Some("standalone") => false,
        Some("theme") if opts.theme_layout.is_some() => true,
        Some("theme") => {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_layout",
                "Admin plugin routes (/api/p/*) only support layout \"standalone\".",
            );
        }
        Some(_) => {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "invalid_layout",
                "Giá trị layout cho route HTML chỉ hỗ trợ \"standalone\" hoặc \"theme\".",
            );
        }
    };
    let raw_body_owned = if let Some(tpl_name) = tpl_opt {
        let Some(plugin_id) = opts.plugin_template_owner else {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "template_unsupported",
                "Only plugin routes may render named plugin templates.",
            );
        };
        let data_val = obj.get("data").cloned().unwrap_or_else(|| json!({}));
        let mut tpl_budget = crate::storage::overrides::PublicCompositionBudget::default();
        let rendered = match crate::storage::plugin_templates::render_plugin_template_for_route(
            db,
            themes_root,
            opts.plugins_root,
            plugin_id,
            tpl_name,
            data_val,
            opts.customer,
            &mut tpl_budget,
        )
        .await
        {
            Ok(r) => r,
            Err(err) => {
                return json_error_response(err.0, "template_render_failed", err.1.as_ref());
            }
        };
        rendered.html
    } else {
        let raw_body = obj.get("body").and_then(Value::as_str).unwrap_or_default();
        if raw_body.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "response_too_large",
                "HTML response from the extension route exceeds the 4 MiB limit.",
            );
        }
        raw_body.to_owned()
    };
    if raw_body_owned.len() > MAX_EXTENSION_ROUTE_RESPONSE_BYTES {
        return json_error_response(
            StatusCode::BAD_GATEWAY,
            "response_too_large",
            "HTML response from the extension route exceeds the 4 MiB limit.",
        );
    }
    let normalized_body =
        match document::normalize_public_document_with_options(&raw_body_owned, true) {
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
    let composed = match theme_layout::render_extension_html_document(
        db,
        themes_root,
        &normalized_body.body_fragment,
        &safe_title,
        use_theme_layout,
        opts.theme_layout.clone(),
        opts.admin_frame.is_none(),
        opts.customer,
    )
    .await
    {
        Ok(doc) if doc.len() <= MAX_EXTENSION_ROUTE_RESPONSE_BYTES => doc,
        Ok(_) => {
            return json_error_response(
                StatusCode::BAD_GATEWAY,
                "response_too_large",
                "HTML document from extension route exceeds the limit of 4 MiB.",
            );
        }
        Err(err_resp) => return err_resp,
    };
    let mut resp = if let Some(frame) = opts.admin_frame {
        let injected =
            inject_admin_frame_bootstrap(&composed, frame, &normalized_body.authorized_styles);
        crate::routes::public::rendered_admin_plugin_frame_response(injected)
    } else {
        crate::routes::public::rendered_layout_with_effective_csp(
            db,
            composed,
            false,
            opts.csp_policy,
        )
        .await
    };
    *resp.status_mut() = status;
    for (name, val) in &base_headers {
        if *name == header::SET_COOKIE {
            resp.headers_mut().append(header::SET_COOKIE, val.clone());
        } else if *name != header::CONTENT_SECURITY_POLICY
            && *name != header::CONTENT_TYPE
            && *name != header::X_FRAME_OPTIONS
        {
            resp.headers_mut().insert(name.clone(), val.clone());
        }
    }
    resp
}

fn escape_html_attr(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn inject_admin_frame_bootstrap(
    doc: &str,
    frame: AdminFrameContext<'_>,
    authorized_styles: &[String],
) -> String {
    let payload = json!({
        "pluginId": frame.plugin_id,
        "csrfToken": frame.csrf_token,
        "role": frame.role,
        "apiBase": format!("/api/p/{}", frame.plugin_id),
        "adminApiBase": "/api/admin",
    });
    let safe_json = payload
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let head_inject = format!(
        "{styles}<meta name=\"od-csrf-token\" content=\"{csrf}\"><script>window.__OD_ADMIN__ = {safe_json};</script>",
        styles = authorized_styles.join("\n"),
        csrf = escape_html_attr(frame.csrf_token),
    );
    let lower = doc.to_ascii_lowercase();
    if let Some(pos) = lower.find("</head>") {
        let mut out = String::with_capacity(doc.len() + head_inject.len());
        out.push_str(&doc[..pos]);
        out.push_str(&head_inject);
        out.push_str(&doc[pos..]);
        out
    } else {
        format!(
            "<!DOCTYPE html><html><head><meta charset=\"utf-8\">{head_inject}</head><body>{doc}</body></html>"
        )
    }
}
pub(super) fn normalized_subpath(subpath: Option<&str>) -> String {
    match subpath {
        Some(s) if !s.trim_matches('/').is_empty() => format!("/{}", s.trim_matches('/')),
        _ => "/".to_owned(),
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn handle_public_get_inner(
    db: SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    hooks: Arc<HookDispatcher>,
    render_cache: Arc<crate::cache::ExtensionRenderCache>,
    csp_policy: crate::routes::public::PublicCspPolicy,
    headers: HeaderMap,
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
    let customer = crate::storage::customers::resolve_customer_session_from_headers(&db, &headers)
        .await
        .map(|s| s.customer);
    let payload = build_route_request_payload(
        &resolved,
        "GET",
        uri.path(),
        &norm_sub,
        &uri,
        &headers,
        None,
        customer.as_ref(),
    );
    let is_plugin = resolved.owner.kind == opendash_core::hooks::ExtensionOwnerKind::Plugin;
    let owner_id = resolved.owner.id.clone();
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
                    allow_html_document: true,
                    theme_layout: Some(ThemeLayoutMenuCtx::from_parts(
                        &hooks,
                        &render_cache,
                        &headers,
                        uri.path(),
                    )),
                    plugin_template_owner: is_plugin.then_some(owner_id.as_str()),
                    plugins_root: plugins_dir.as_deref(),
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
pub async fn extension_public_get_root(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<crate::cache::ExtensionRenderCache>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    Path(pkg): Path<String>,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Response> {
    handle_public_get_inner(
        db,
        themes_root,
        hooks,
        render_cache,
        csp_policy,
        headers,
        pkg,
        None,
        uri,
    )
    .await
}
pub async fn extension_public_get(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<crate::cache::ExtensionRenderCache>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    headers: HeaderMap,
    Path((pkg, subpath)): Path<(String, String)>,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Response> {
    handle_public_get_inner(
        db,
        themes_root,
        hooks,
        render_cache,
        csp_policy,
        headers,
        pkg,
        Some(subpath),
        uri,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_evicts_oldest_bucket_when_full() {
        let limiter = ExtensionRouteRateLimiter::new();
        for i in 0..RATE_LIMIT_MAX_BUCKETS {
            assert!(
                limiter
                    .check_and_record(&format!("10.0.{}.{}", i / 256, i % 256))
                    .is_ok()
            );
        }
        assert!(
            limiter.check_and_record("198.51.100.42").is_ok(),
            "new caller must evict oldest bucket instead of failing with 429"
        );
        let guard = limiter.buckets.lock().unwrap();
        assert_eq!(guard.len(), RATE_LIMIT_MAX_BUCKETS);
        assert!(guard.contains_key("198.51.100.42"));
    }
}
