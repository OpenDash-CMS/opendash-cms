//! Authenticated response adaptation happens after route ACL filtering.
use axum::{body::Body, extract::{Request, State}, http::header, middleware::Next, response::Response};
use serde_json::Value;
use crate::app::AppState;
use super::{metadata_projection::{AdminLocaleView, project_admin_metadata}, metadata_sources::{PackageSource, PackageSources, metadata_sources}, registry::L10nScope};

fn eligible(path: &str) -> bool {
    path == "/api/admin/builder/blocks"
        || path == "/api/admin/content-types"
        || path.starts_with("/api/admin/content-field-groups")
        || path.starts_with("/api/admin/taxonomy/definitions")
        || path.ends_with("/effective-editor-config") && path.starts_with("/api/admin/")
        || path.starts_with("/api/admin/options-pages")
        || path == "/api/admin/themes/active/functions/settings"
        || path.starts_with("/api/admin/plugins/") && (path.ends_with("/settings") || path.ends_with("/ui-schema"))
        || path.starts_with("/api/themes/") && path.ends_with("/options")
        || path == "/api/admin/dashboard/widgets"
        || path.ends_with("/effective-list-config") && path.starts_with("/api/admin/")
}

pub async fn metadata_response(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let response = next.run(request).await;
    if !eligible(&path) || !response.status().is_success()
        || !response.headers().get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json")) {
        return response;
    }
    // Retain a replayable original body on every decoding/adaptation failure.
    let (mut parts, body) = response.into_parts();
    let bytes = match crate::i18n::read_bounded_body(body, 8 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(body) => return Response::from_parts(parts, body),
    };
    let Ok(mut raw) = serde_json::from_slice::<Value>(&bytes) else { return Response::from_parts(parts, Body::from(bytes)); };
    let mut packages = PackageSources::new();
    for (kind, scope) in [("theme", L10nScope::Theme), ("plugin", L10nScope::Plugin)] {
        let Ok(installed) = crate::storage::package_installations::list(&state.db, kind).await else { continue };
        for package in installed {
            if package.availability != "ready" { continue; }
            let Ok(manifest) = serde_json::from_str::<Value>(&package.manifest_json) else { continue };
            let domain = manifest.get("text_domain").and_then(Value::as_str).unwrap_or(&package.package_id).to_owned();
            if opendash_core::l10n::validate_extension_text_domain(&domain).is_err() { continue; }
            packages.insert((kind.to_owned(), package.package_id), PackageSource { scope, domain, version: package.display_version });
        }
    }
    let inherited = if path.starts_with("/api/admin/plugins/") {
        path.split('/').nth(4).map(|id| ("plugin".to_owned(), id.to_owned()))
    } else { raw.get("theme_id").and_then(Value::as_str).map(|id| ("theme".to_owned(), id.to_owned())) };
    let locale = crate::i18n::effective_locale_for_error(&state.db, &state.ui_locale).await;
    let view = AdminLocaleView { locale, snapshot: state.catalog_registry.snapshot() };
    fn attach(raw: &mut Value, packages: &PackageSources, inherited: Option<(String, String)>, view: &AdminLocaleView) {
        if let Some(items) = raw.as_array_mut() {
            for item in items { attach(item, packages, inherited.clone(), view); }
        } else if raw.is_object() {
            if raw.get("items").is_some_and(Value::is_array) {
                if let Some(items) = raw.get_mut("items").and_then(Value::as_array_mut) {
                    for item in items { attach(item, packages, inherited.clone(), view); }
                }
            } else {
                let sources = metadata_sources(raw, packages, inherited);
                if !sources.is_empty() {
                    let display = project_admin_metadata(raw, &sources, view);
                    raw["display_i18n"] = serde_json::to_value(display).unwrap_or(Value::Null);
                }
            }
        }
    }
    attach(&mut raw, &packages, inherited, &view);
    let Ok(bytes) = serde_json::to_vec(&raw) else { return Response::from_parts(parts, Body::from(bytes)); };
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    Response::from_parts(parts, Body::from(bytes))
}
