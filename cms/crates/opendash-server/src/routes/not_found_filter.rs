//! Shared 404 edge tail invoking `filter:public/not_found` before theme 404 rendering
//! and `RedirectTelemetryBuffer::record_404`.

use std::sync::Arc;

use axum::{
    extract::Extension,
    http::{HeaderMap, Method, header},
    response::Response,
};
use opendash_core::{hooks::HookEvent, redirects::MAX_NOT_FOUND_PATH_BYTES};
use sqlx::SqlitePool;

use crate::{
    error::ApiResult,
    hooks::PublicNotFoundRequest,
    redirects::RedirectTelemetryBuffer,
    routes::{
        public_content::{PublicRenderServices, manual_public_redirect, missing_public_page},
        themes::ThemeStoreRoot,
    },
    storage::settings,
};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn finish_not_found(
    db: &SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    telemetry: Option<Extension<Arc<RedirectTelemetryBuffer>>>,
    headers: &HeaderMap,
    method: &Method,
    services: &PublicRenderServices,
    locale: Option<&str>,
    filter_path: Option<&str>,
    raw_query: Option<&str>,
    log_path: Option<&str>,
) -> ApiResult<Response> {
    if let Some(lookup_path) = filter_path {
        let public_origin = if services
            .hooks
            .has_core_filter_subscribers(HookEvent::FilterPublicNotFound)
            .await
        {
            settings::get_public(db)
                .await
                .ok()
                .and_then(|s| s.public_origin)
        } else {
            None
        };
        if let Some((status, location)) = services
            .hooks
            .filter_public_not_found(
                PublicNotFoundRequest {
                    method: method.as_str(),
                    lookup_path,
                    raw_query: raw_query.unwrap_or(""),
                    locale,
                    origin_host: &services.origin_host,
                    public_origin: public_origin.as_deref(),
                    bypass_cache: services.preview_theme.is_some(),
                },
                &services.render_cache,
            )
            .await
        {
            return Ok(manual_public_redirect(status, location));
        }
    }

    let response = missing_public_page(db, themes_root, locale, Some(services)).await?;
    if *method == Method::GET
        && let Some(path) = log_path
        && path != "/"
        && path.len() <= MAX_NOT_FOUND_PATH_BYTES
        && let Some(Extension(buf)) = telemetry
    {
        let referer = headers.get(header::REFERER).and_then(|v| v.to_str().ok());
        let user_agent = headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok());
        buf.record_404(path, referer, user_agent);
    }
    Ok(response)
}
