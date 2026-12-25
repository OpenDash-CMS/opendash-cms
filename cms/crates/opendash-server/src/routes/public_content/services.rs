use std::sync::Arc;

use axum::{
    extract::Extension,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use super::{PublicRenderServices, extract_origin_host};
use crate::{
    cache::ExtensionRenderCache,
    error::ApiResult,
    hooks::HookDispatcher,
    routes::{public::PublicCspPolicy, themes::ThemeStoreRoot},
};

pub(crate) async fn build_public_render_services(
    db: &SqlitePool,
    themes_root: Option<&std::path::Path>,
    hooks: Arc<HookDispatcher>,
    render_cache: Arc<ExtensionRenderCache>,
    csp_policy: PublicCspPolicy,
    headers: &HeaderMap,
    raw_query: Option<&str>,
) -> Result<PublicRenderServices, Response> {
    let preview_theme = crate::routes::public::resolve_preview_theme_for_request(
        db,
        themes_root,
        headers,
        raw_query,
    )
    .await?;
    let current_customer =
        crate::storage::customers::resolve_customer_session_from_headers(db, headers)
            .await
            .map(|s| s.customer);
    let cart_token_hash = crate::storage::commerce::extract_cookie_value(
        headers,
        crate::storage::commerce::CART_COOKIE_NAME,
    )
    .map(|raw| crate::auth::hash_token(&raw));
    let commerce = crate::storage::settings::is_commerce_enabled(db).await;
    let commerce_read_failed = commerce.is_err();
    let commerce_enabled = commerce.unwrap_or(false);
    let default_locale = if commerce_enabled {
        crate::storage::settings::get_default_locale_code(db)
            .await
            .unwrap_or_else(|_| "vi".to_owned())
    } else {
        String::new()
    };
    let storefront_slugs = if commerce_enabled {
        crate::storage::settings::get_commerce_settings(db)
            .await
            .map(|(s, _)| s.slugs)
            .unwrap_or_default()
    } else {
        opendash_core::commerce::StorefrontSlugsV1::default()
    };
    Ok(PublicRenderServices {
        visit: None,
        commerce_read_failed,
        hooks,
        render_cache,
        origin_host: extract_origin_host(headers),
        csp_policy,
        preview_theme,
        current_customer,
        cart_token_hash,
        cart_used: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        commerce_enabled,
        default_locale,
        storefront_slugs,
    })
}

pub(crate) fn manual_public_redirect(status_code: u16, location: String) -> Response {
    let status = match status_code {
        301 => StatusCode::MOVED_PERMANENTLY,
        302 => StatusCode::FOUND,
        307 => StatusCode::TEMPORARY_REDIRECT,
        308 => StatusCode::PERMANENT_REDIRECT,
        _ => StatusCode::MOVED_PERMANENTLY,
    };
    (
        status,
        [
            (header::LOCATION, location),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        "",
    )
        .into_response()
}

pub(crate) fn permanent_public_redirect(location: String, raw_query: Option<&str>) -> Response {
    let location = crate::routes::public::append_preview_theme_query(location, raw_query);
    (
        StatusCode::MOVED_PERMANENTLY,
        [(header::LOCATION, location)],
        "",
    )
        .into_response()
}

pub(crate) async fn missing_public_page(
    db: &SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    locale: Option<&str>,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Response> {
    crate::routes::public_content::render_not_found_response_for_locale(
        db,
        themes_root,
        locale,
        services,
    )
    .await
}
