use std::collections::BTreeMap;

use axum::{
    Extension, Json, Router,
    body::to_bytes,
    extract::{Path as RoutePath, State},
    http::{HeaderMap, Method, header},
    routing::post,
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::require_admin_api_scope,
    error::ApiError,
    routes::themes::ThemeStoreRoot,
    storage::theme::{PreviewLoadError, load_preview_active_theme_with_diagnostics},
};

use super::{ApiV1Error, themes::validation_err_v1};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/themes/{slug}/preview", post(preview_theme_route))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewRouteBody {
    route: String,
    #[serde(default)]
    locale: Option<String>,
}

async fn preview_theme_route(
    State(state): State<AppState>,
    Extension(root): Extension<ThemeStoreRoot>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(input): Json<PreviewRouteBody>,
) -> Result<Json<Value>, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let route = input.route.trim();
    if !route.starts_with('/') {
        return Err(ApiV1Error::bad_request("`route` phải bắt đầu bằng `/`."));
    }
    let lower = route.to_ascii_lowercase();
    if lower.starts_with("/api/")
        || lower == "/api"
        || lower.starts_with("/admin/")
        || lower == "/admin"
        || lower.starts_with("/mcp")
        || lower.starts_with("/oauth/")
        || lower.starts_with("/.well-known/")
    {
        return Err(ApiV1Error::bad_request(
            "Không được preview các đường dẫn hệ thống.",
        ));
    }

    let mut preview_theme = load_preview_active_theme_with_diagnostics(&root.0, &slug)
        .await
        .map_err(|e| match e {
            PreviewLoadError::Api(err) => ApiV1Error::from(err),
            PreviewLoadError::Validation(val) => validation_err_v1(val),
        })?;

    preview_theme
        .attach_icons_from_pool(&state.db)
        .await
        .map_err(ApiV1Error::from)?;
    let commerce_enabled = crate::storage::settings::is_commerce_enabled(&state.db)
        .await
        .unwrap_or(false);
    let default_locale = if commerce_enabled {
        crate::storage::settings::get_default_locale_code(&state.db)
            .await
            .unwrap_or_else(|_| "vi".to_owned())
    } else {
        String::new()
    };
    let storefront_slugs = if commerce_enabled {
        crate::storage::settings::get_commerce_permalinks(&state.db)
            .await
            .map(|p| p.slugs)
            .unwrap_or_default()
    } else {
        opendash_core::commerce::StorefrontSlugsV1::default()
    };
    let services = crate::routes::public_content::PublicRenderServices {
        visit: None,
        commerce_read_failed: false,
        hooks: state.hooks.clone(),
        render_cache: state.render_cache.clone(),
        origin_host: crate::routes::public_content::extract_origin_host(&headers),
        csp_policy: crate::routes::public::PublicCspPolicy::from_runtime(
            &state.runtime_config.portable,
            state.recovery.is_safe_mode(),
        ),
        preview_theme: Some(preview_theme),
        current_customer: None,
        cart_token_hash: None,
        cart_used: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        commerce_enabled,
        default_locale,
        storefront_slugs,
    };
    let uri: axum::http::Uri = route
        .parse()
        .map_err(|_| ApiError::bad_request("Invalid preview route."))?;
    let path_only = uri.path().to_owned();
    let raw_query = uri.query().map(str::to_owned);
    let resp = if path_only == "/" {
        let target_locale = match input.locale.as_deref() {
            Some(l) if !l.trim().is_empty() => l.trim().to_owned(),
            _ => crate::storage::settings::get_default_locale_code(&state.db).await?,
        };
        Box::pin(crate::routes::public::render_home_for_locale(
            &state.db,
            Some(Extension(root)),
            &target_locale,
            "/".to_owned(),
            raw_query.as_deref(),
            Some(&services),
            None,
            "preview",
        ))
        .await?
    } else {
        Box::pin(crate::routes::seo::public_fallback_with_services(
            state.clone(),
            (Some(Extension(root)), None, None, None),
            headers.clone(),
            Method::GET,
            uri,
            services,
        ))
        .await?
    };

    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html; charset=utf-8")
        .to_owned();
    let mut resp_headers = BTreeMap::new();
    for (k, v) in resp.headers() {
        if let Ok(val) = v.to_str() {
            resp_headers.insert(k.as_str().to_owned(), val.to_owned());
        }
    }
    let body_bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .map_err(|e| ApiError::internal(format!("Preview body read error: {e}")))?;
    let html = String::from_utf8_lossy(&body_bytes).into_owned();

    Ok(Json(json!({
        "status": status,
        "content_type": content_type,
        "html": html,
        "headers": resp_headers,
        "warnings": [],
    })))
}
