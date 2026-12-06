//! Authenticated response adaptation happens after route ACL filtering.
use crate::l10n::{
    metadata_projection::{
        AdminLocaleView, MetadataBinding, TrustedMetadataLeaves, project_admin_metadata,
    },
    metadata_sources::{PackageSources, load_package_sources, metadata_sources},
};
use crate::state::AppState;
use axum::{
    body::Body,
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};
use serde_json::Value;

fn eligible(path: &str) -> bool {
    path == "/api/admin/themes"
        || path == "/api/admin/plugins"
        || path == "/api/admin/builder/blocks"
        || path == "/api/admin/fields/options-source"
        || path == "/api/admin/content-types"
        || path.starts_with("/api/admin/content-types/") && path.split('/').count() == 5
        || path.starts_with("/api/admin/content-field-groups")
        || path.starts_with("/api/admin/taxonomy/definitions")
        || path.ends_with("/effective-editor-config") && path.starts_with("/api/admin/")
        || path.starts_with("/api/admin/options-pages")
        || path == "/api/admin/themes/active/functions/settings"
        || path.starts_with("/api/admin/plugins/")
            && (path.ends_with("/settings") || path.ends_with("/ui-schema"))
        || path.starts_with("/api/themes/") && path.ends_with("/options")
        || path == "/api/admin/dashboard/widgets"
        || path.ends_with("/effective-list-config") && path.starts_with("/api/admin/")
}

pub async fn metadata_response(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_owned();
    let safe = request.method().is_safe();
    // Retry the authorized read once; mutations are never replayed.
    let mut retry = if safe && eligible(&path) {
        let mut replay = Request::new(Body::empty());
        *replay.method_mut() = request.method().clone();
        *replay.uri_mut() = request.uri().clone();
        *replay.version_mut() = request.version();
        *replay.headers_mut() = request.headers().clone();
        *replay.extensions_mut() = request.extensions().clone();
        Some(replay)
    } else {
        None
    };
    let mut request = request;
    loop {
        let before = state.site_cache_epoch.current();
        let response = next.clone().run(request).await;
        let epoch = if safe {
            before
        } else {
            state.site_cache_epoch.current()
        };
        match project_response(&state, &path, response, epoch).await {
            Ok(response) => return response,
            Err(response) => match retry.take() {
                Some(replay) => request = replay,
                None => return response,
            },
        }
    }
}

async fn project_response(
    state: &AppState,
    path: &str,
    response: Response,
    response_epoch: u64,
) -> Result<Response, Response> {
    if !eligible(&path)
        || !response.status().is_success()
        || !response
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v.as_bytes().starts_with(b"application/json"))
    {
        return Ok(response);
    }
    // Retain a replayable original body on every decoding/adaptation failure.
    let trusted = response
        .extensions()
        .get::<TrustedMetadataLeaves>()
        .cloned()
        .map(|v| v.0)
        .unwrap_or_default();
    let (mut parts, body) = response.into_parts();
    let bytes = match crate::i18n::read_bounded_body(body, 8 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(body) => return Ok(Response::from_parts(parts, body)),
    };
    let Ok(mut raw) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(Response::from_parts(parts, Body::from(bytes)));
    };
    let packages = match load_package_sources(&state).await {
        Ok(packages) => packages,
        Err(_) => return Ok(Response::from_parts(parts, Body::from(bytes))),
    };
    if state.site_cache_epoch.current() != response_epoch {
        return Err(Response::from_parts(parts, Body::from(bytes)));
    }
    let inherited = if path.starts_with("/api/admin/plugins/") {
        path.split('/')
            .nth(4)
            .map(|id| ("plugin".to_owned(), id.to_owned()))
    } else if path.starts_with("/api/themes/") {
        path.split('/')
            .nth(3)
            .map(|id| ("theme".to_owned(), id.to_owned()))
    } else {
        raw.get("theme_id")
            .and_then(Value::as_str)
            .map(|id| ("theme".to_owned(), id.to_owned()))
    };
    let locale = crate::i18n::effective_locale_for_error(&state.db, &state.ui_locale).await;
    let view = AdminLocaleView::new(locale, state.catalog_registry.snapshot());
    fn attach(
        raw: &mut Value,
        prefix: &str,
        trusted: &[MetadataBinding],
        packages: &PackageSources,
        inherited: Option<(String, String)>,
        view: &AdminLocaleView,
        package_list_kind: Option<&str>,
    ) {
        if let Some(items) = raw.as_array_mut() {
            for (index, item) in items.iter_mut().enumerate() {
                attach(
                    item,
                    &format!("{prefix}/{index}"),
                    trusted,
                    packages,
                    inherited.clone(),
                    view,
                    package_list_kind,
                );
            }
        } else if raw.is_object() {
            if raw.get("items").is_some_and(Value::is_array) {
                if let Some(items) = raw.get_mut("items").and_then(Value::as_array_mut) {
                    for (index, item) in items.iter_mut().enumerate() {
                        attach(
                            item,
                            &format!("{prefix}/items/{index}"),
                            trusted,
                            packages,
                            inherited.clone(),
                            view,
                            package_list_kind,
                        );
                    }
                }
            } else {
                // Only these stock authenticated list DTOs establish a package owner
                // from package_id; arbitrary dynamic/plugin JSON never takes this path.
                let inherited = if let Some(kind) = package_list_kind {
                    raw.get("package_id")
                        .and_then(Value::as_str)
                        .filter(|_| {
                            raw.get("kind").and_then(Value::as_str) == Some(kind)
                                && raw.get("registered").and_then(Value::as_bool) == Some(true)
                        })
                        .map(|id| (kind.to_owned(), id.to_owned()))
                } else {
                    inherited
                };
                let mut sources = metadata_sources(raw, packages, inherited);
                for binding in trusted {
                    if let Some(pointer) = binding.pointer.strip_prefix(prefix) {
                        sources.retain(|existing| existing.pointer != pointer);
                        let mut binding = binding.clone();
                        binding.pointer = pointer.to_owned();
                        sources.push(binding);
                    }
                }
                if !sources.is_empty() {
                    let display = project_admin_metadata(raw, &sources, view);
                    raw["display_i18n"] = serde_json::to_value(display).unwrap_or(Value::Null);
                }
            }
        }
    }
    let package_list_kind = match path {
        "/api/admin/themes" => Some("theme"),
        "/api/admin/plugins" => Some("plugin"),
        _ => None,
    };
    attach(
        &mut raw,
        "",
        &trusted,
        &packages,
        inherited,
        &view,
        package_list_kind,
    );
    if state.site_cache_epoch.current() != response_epoch {
        return Err(Response::from_parts(parts, Body::from(bytes)));
    }
    let Ok(bytes) = serde_json::to_vec(&raw) else {
        return Ok(Response::from_parts(parts, Body::from(bytes)));
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    Ok(Response::from_parts(parts, Body::from(bytes)))
}

#[cfg(test)]
#[path = "metadata_middleware_benchmark_tests.rs"]
mod benchmark_tests;
