use std::{net::SocketAddr, sync::Arc};

use axum::{
    Extension,
    extract::{ConnectInfo, RawQuery, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use crate::{
    cache::ExtensionRenderCache,
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    public_context::{
        PublicFilters, QueryScope, has_search_param, parse_query, validate_percent_encoding,
        validate_single_query,
    },
    routes::{
        public_content::{PublicRenderServices, build_public_render_services},
        search::{SearchRateLimiter, peer_rate_limit_key},
        themes::ThemeStoreRoot,
    },
    storage::{
        public_content,
        seo::{self, ReadingPageState},
        settings,
    },
};

pub(crate) async fn render_home_for_locale(
    db: &SqlitePool,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    locale: &str,
    canonical_path: String,
    raw_query: Option<&str>,
    services: Option<&PublicRenderServices>,
    search_limiter: Option<&SearchRateLimiter>,
    peer_key: &str,
) -> ApiResult<Response> {
    validate_percent_encoding(raw_query).map_err(ApiError::bad_request)?;
    if has_search_param(raw_query) {
        return Box::pin(super::public_content::render_search_response_for_locale(
            db,
            themes_root,
            locale,
            raw_query,
            services,
            search_limiter,
            peer_key,
        ))
        .await;
    }
    match seo::reading_page_state_for_locale(db, Some(locale), true).await? {
        ReadingPageState::Published(page_id) => {
            validate_single_query(raw_query).map_err(ApiError::bad_request)?;
            // Re-check publication in the content snapshot. A stale Reading
            // assignment must never expose a draft/private Page.
            let Some(page) = public_content::get_published_by_id(db, page_id).await? else {
                return Box::pin(super::public_content::render_not_found_response_for_locale(
                    db,
                    themes_root,
                    Some(locale),
                    services,
                ))
                .await;
            };
            if page.content_type_key != "page" {
                return Box::pin(super::public_content::render_not_found_response_for_locale(
                    db,
                    themes_root,
                    Some(locale),
                    services,
                ))
                .await;
            }
            Box::pin(
                super::public_content::render_homepage_entry_response_for_locale(
                    db,
                    themes_root,
                    page,
                    canonical_path,
                    raw_query,
                    services,
                ),
            )
            .await
        }
        ReadingPageState::Missing => {
            validate_single_query(raw_query).map_err(ApiError::bad_request)?;
            Box::pin(super::public_content::render_not_found_response_for_locale(
                db,
                themes_root,
                Some(locale),
                services,
            ))
            .await
        }
        ReadingPageState::Unconfigured => {
            let query = parse_query(raw_query, QueryScope::ContentArchive)
                .map_err(ApiError::bad_request)?;
            if query.filters != PublicFilters::default() {
                return Err(ApiError::bad_request(
                    "Trang chủ không hỗ trợ bộ lọc taxonomy.",
                ));
            }
            Box::pin(
                super::public_content::render_index_home_response_for_locale(
                    db,
                    themes_root,
                    locale,
                    canonical_path,
                    query,
                    raw_query,
                    services,
                ),
            )
            .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn public_fallback_with_admin_bar(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<ExtensionRenderCache>>,
    State(csp_policy): State<PublicCspPolicy>,
    State(state): State<crate::state::AppState>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    telemetry: Option<Extension<Arc<crate::redirects::RedirectTelemetryBuffer>>>,
    search_limiter: Option<Extension<SearchRateLimiter>>,
    rate_limiter: Option<Extension<crate::routes::extensions::ExtensionRouteRateLimiter>>,
    listener_origin: Option<Extension<crate::routes::contact::ExpectedListenerOrigin>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    method: axum::http::Method,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
    body: axum::body::Body,
) -> ApiResult<Response> {
    let monitor = state.full_page_cache.clone();
    let visit = if monitor.status() == Err(opendash_engine::page_cache::Reason::Disabled) {
        None
    } else {
        Some(
            Box::pin(super::public_content::page_cache::Visit::begin(
                &state,
                &method,
                &uri,
                &headers,
                listener_origin.as_ref().map(|e| &e.0),
            ))
            .await,
        )
    };
    // Pin the large renderer once, outside the optional task-local audit.
    let handler = Box::pin(async {
        if matches!(
            method,
            axum::http::Method::POST
                | axum::http::Method::PUT
                | axum::http::Method::PATCH
                | axum::http::Method::DELETE
        ) {
            let peer_ref = peer.as_ref().map(|Extension(p)| p);
            let limiter_ref = rate_limiter.as_ref().map(|Extension(l)| l);
            let origin_ref = listener_origin.as_ref().map(|Extension(o)| o);
            let theme_dir = themes_root.as_ref().map(|Extension(r)| r.0.as_path());
            if let Some(resp) = crate::routes::extensions::try_dispatch_root_mutation(
                &state,
                theme_dir,
                limiter_ref,
                origin_ref,
                peer_ref,
                &method,
                &headers,
                &uri,
                body,
                &csp_policy,
            )
            .await?
            {
                return Ok(resp);
            }
        }
        let db_ref = db.clone();
        let headers_ref = headers.clone();
        let resp = Box::pin(crate::routes::seo::public_fallback(
            visit.clone(),
            State(db),
            State(hooks),
            State(render_cache),
            State(csp_policy),
            State(state),
            themes_root,
            telemetry,
            search_limiter,
            peer,
            headers,
            method,
            axum::extract::OriginalUri(uri),
        ))
        .await?;
        if resp
            .extensions()
            .get::<crate::routes::extensions::PluginRouteResponseMarker>()
            .is_some()
        {
            return Ok(resp);
        }
        Ok(
            crate::routes::public_content::admin_bar::maybe_inject_admin_bar(
                resp,
                &headers_ref,
                &db_ref,
                crate::routes::public_content::admin_bar::PublicAdminBarContext::default(),
            )
            .await,
        )
    });
    super::public_content::page_cache::complete(
        visit.as_ref(),
        &monitor,
        opendash_engine::media_policy::POLICY.scope(Default::default(), handler),
    )
    .await
}

pub async fn public_page(
    State(state): State<crate::state::AppState>,
    method: axum::http::Method,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
    listener_origin: Option<Extension<crate::routes::contact::ExpectedListenerOrigin>>,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<ExtensionRenderCache>>,
    State(csp_policy): State<PublicCspPolicy>,
    themes_root: Option<Extension<ThemeStoreRoot>>,
    search_limiter: Option<Extension<SearchRateLimiter>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> ApiResult<Response> {
    let monitor = state.full_page_cache.clone();
    let visit = if monitor.status() == Err(opendash_engine::page_cache::Reason::Disabled) {
        None
    } else {
        Some(
            Box::pin(super::public_content::page_cache::Visit::begin(
                &state,
                &method,
                &uri,
                &headers,
                listener_origin.as_ref().map(|e| &e.0),
            ))
            .await,
        )
    };
    // Pin the large renderer once, outside the optional task-local audit.
    let handler = Box::pin(async {
        let default_locale = settings::get_default_locale_code(&db).await?;
        let mut services = match build_public_render_services(
            &db,
            themes_root.as_ref().map(|Extension(r)| r.0.as_path()),
            hooks,
            render_cache,
            csp_policy,
            &headers,
            raw.as_deref(),
        )
        .await
        {
            Ok(s) => s,
            Err(resp) => return Ok(resp),
        };
        services.visit = visit.clone();
        let peer_key = peer_rate_limit_key(peer.as_ref());
        match render_home_for_locale(
            &db,
            themes_root,
            &default_locale,
            "/".to_owned(),
            raw.as_deref(),
            Some(&services),
            search_limiter.as_ref().map(|Extension(l)| l),
            &peer_key,
        )
        .await
        {
            Ok(resp) => Ok(
                crate::routes::public_content::admin_bar::maybe_inject_admin_bar(
                    resp,
                    &headers,
                    &db,
                    crate::routes::public_content::admin_bar::PublicAdminBarContext {
                        template_key: "index".to_owned(),
                        template_label: "Home / Index".to_owned(),
                        used_parts: vec![
                            ("part:header".to_owned(), "Header".to_owned()),
                            ("part:footer".to_owned(), "Footer".to_owned()),
                        ],
                        entry_edit: None,
                    },
                )
                .await,
            ),
            Err(err) => maybe_dev_error_overlay(err, &default_locale),
        }
    });
    super::public_content::page_cache::complete(
        visit.as_ref(),
        &monitor,
        opendash_engine::media_policy::POLICY.scope(Default::default(), handler),
    )
    .await
}

pub(crate) async fn resolve_preview_theme_for_request(
    db: &SqlitePool,
    themes_root: Option<&std::path::Path>,
    headers: &HeaderMap,
    raw_query: Option<&str>,
) -> Result<Option<crate::storage::theme::ActiveTheme>, Response> {
    let preview_id = raw_query.and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == "preview_theme")
            .map(|(_, v)| v.into_owned())
    });
    let Some(rev_id) = preview_id else {
        return Ok(None);
    };
    if let Err(ApiError(status, msg)) = crate::auth::require_admin(headers, db).await {
        let mut resp = (status, msg).into_response();
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        );
        return Err(resp);
    }
    let Some(root) = themes_root else {
        let mut resp = axum::http::StatusCode::NOT_FOUND.into_response();
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        );
        return Err(resp);
    };
    match crate::storage::overrides::load_preview_theme_by_revision(db, root, &rev_id).await {
        Ok(Some(theme)) => Ok(Some(theme)),
        _ => {
            let mut resp = axum::http::StatusCode::NOT_FOUND.into_response();
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static("no-store"),
            );
            Err(resp)
        }
    }
}

pub(crate) fn apply_preview_theme_response_headers(
    mut response: Response,
    services: Option<&crate::routes::public_content::PublicRenderServices>,
) -> Response {
    if services.is_some_and(|s| s.preview_theme.is_some()) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store, private"),
        );
        response.headers_mut().insert(
            header::HeaderName::from_static("x-robots-tag"),
            axum::http::HeaderValue::from_static("noindex, nofollow"),
        );
    } else if services.is_some_and(|s| s.cart_used.load(std::sync::atomic::Ordering::Relaxed)) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("private, no-store"),
        );
    }
    if services.is_some_and(|s| s.cart_used.load(std::sync::atomic::Ordering::Relaxed)) {
        response.headers_mut().remove(header::ETAG);
        response
            .headers_mut()
            .insert(header::VARY, axum::http::HeaderValue::from_static("Cookie"));
    }
    response
}

pub(crate) fn append_preview_theme_query(location: String, raw_query: Option<&str>) -> String {
    let Some(preview_val) = raw_query.and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == "preview_theme")
            .map(|(_, v)| v.into_owned())
    }) else {
        return location;
    };
    let sep = if location.contains('?') { '&' } else { '?' };
    let encoded: String = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("preview_theme", &preview_val)
        .finish();
    format!("{location}{sep}{encoded}")
}

pub(crate) fn maybe_dev_error_overlay(err: ApiError, locale: &str) -> ApiResult<Response> {
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
        && dev.is_dev_enabled()
    {
        let diag = dev.last_error().unwrap_or_else(|| {
            opendash_core::theme::TemplateDiagnostic::new(
                "theme",
                "dev_render_error",
                err.1.to_string(),
            )
        });
        return Ok(crate::dev_mode::render_dev_error_overlay_html(
            &diag, locale,
        ));
    }
    Err(err)
}

pub(crate) use super::public_csp::resolve_services_csp_policy;
pub use super::public_csp::{
    PublicCspPolicy, effective_public_csp_policy, rendered_admin_plugin_frame_response,
    rendered_layout, rendered_layout_with_csp_policy, rendered_layout_with_effective_csp,
    rendered_layout_with_form_csp,
};

#[cfg(test)]
mod seo_future_tests {
    #[tokio::test]
    async fn locale_home_dispatch_future_stays_bounded() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let future =
            super::render_home_for_locale(&db, None, "en", "/en".into(), None, None, None, "test");
        let bytes = std::mem::size_of_val(&future);
        eprintln!("LOCALE_HOME_DISPATCH_FUTURE_BYTES={bytes}");
        assert!(
            bytes <= 32 * 1024,
            "Home dispatch must not inline heavy render futures: {bytes}"
        );
    }
}
