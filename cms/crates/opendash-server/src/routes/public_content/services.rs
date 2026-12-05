use std::sync::Arc;

use axum::{http::HeaderMap, response::Response};
use sqlx::SqlitePool;

use super::{PublicRenderServices, extract_origin_host};
use crate::{cache::ExtensionRenderCache, hooks::HookDispatcher, routes::public::PublicCspPolicy};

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
    Ok(PublicRenderServices {
        hooks,
        render_cache,
        origin_host: extract_origin_host(headers),
        csp_policy,
        preview_theme,
        current_customer,
        cart_token_hash,
        cart_used: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}
