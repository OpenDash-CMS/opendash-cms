use crate::routes::themes::ThemeStoreRoot;
use crate::{
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    routes::public_content::PublicRenderServices,
    storage::{seo, settings},
};
use axum::Extension;
use axum::{
    extract::{Path, RawQuery, State},
    http::{HeaderMap, header},
    response::Response,
};
use sqlx::SqlitePool;
use std::sync::Arc;
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub async fn html_sitemap_default(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<crate::cache::ExtensionRenderCache>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    root: Option<Extension<ThemeStoreRoot>>,
    RawQuery(query): RawQuery,
) -> ApiResult<Response> {
    let services = match super::build_public_render_services(
        &db,
        root.as_ref().map(|Extension(r)| r.0.as_path()),
        hooks,
        render_cache,
        csp_policy,
        &headers,
        query.as_deref(),
    )
    .await
    {
        Ok(s) => s,
        Err(resp) => return Ok(resp),
    };
    render(&db, root, None, query.as_deref(), Some(&services)).await
}
pub async fn html_sitemap_locale(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<crate::cache::ExtensionRenderCache>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    headers: HeaderMap,
    Path(locale): Path<String>,
    root: Option<Extension<ThemeStoreRoot>>,
    RawQuery(query): RawQuery,
) -> ApiResult<Response> {
    let services = match super::build_public_render_services(
        &db,
        root.as_ref().map(|Extension(r)| r.0.as_path()),
        hooks,
        render_cache,
        csp_policy,
        &headers,
        query.as_deref(),
    )
    .await
    {
        Ok(s) => s,
        Err(resp) => return Ok(resp),
    };
    render(&db, root, Some(&locale), query.as_deref(), Some(&services)).await
}
async fn render(
    db: &SqlitePool,
    root: Option<Extension<ThemeStoreRoot>>,
    requested: Option<&str>,
    query: Option<&str>,
    services: Option<&PublicRenderServices>,
) -> ApiResult<Response> {
    let page = match query {
        None | Some("") => 1,
        Some(raw) => {
            let value = raw
                .strip_prefix("page=")
                .ok_or_else(|| ApiError::bad_request("Invalid sitemap page."))?;
            if value.starts_with('0')
                || value.is_empty()
                || !value.bytes().all(|c| c.is_ascii_digit())
            {
                return Err(ApiError::bad_request("Invalid sitemap page."));
            }
            value
                .parse::<i64>()
                .ok()
                .filter(|p| *p <= 10000)
                .ok_or_else(|| ApiError::bad_request("Invalid sitemap page."))?
        }
    };
    let generation = crate::cache::SiteCacheEpoch::global().current();
    let mut conn = db.acquire().await?;
    let enabled = settings::list_enabled_locales_in_conn(&mut conn).await?;
    drop(conn);
    // Unknown locales must be a public404, before the settings lookup that
    // assumes a registry row exists and otherwise produces a storage error.
    if requested.is_some_and(|r| !enabled.iter().any(|l| l.code == r)) {
        return Err(ApiError::not_found("Locale not found."));
    }
    let (locale, _, _) = settings::get_locale_bcp47_and_dir(db, requested).await?;
    if !enabled.iter().any(|l| l.code == locale) {
        return Err(ApiError::not_found("Locale not found."));
    }
    let items = seo::html_sitemap_page(db, &locale, page).await?;
    let public = settings::get_public(db).await?;
    let base = requested
        .map(|_| format!("/sitemaps/html/{locale}"))
        .unwrap_or_else(|| "/sitemaps/html".into());
    if items.is_empty() && page > 1 {
        return Err(ApiError::not_found("Sitemap page not found."));
    }
    let mut body = String::from("<main><h1>Sitemap</h1>");
    if !public.indexing_enabled {
        body.push_str("<p>Search indexing is disabled.</p>");
    }
    let mut group = String::new();
    for item in items.iter().take(100) {
        if group != item.group {
            if !group.is_empty() {
                body.push_str("</ul>");
            }
            group = item.group.clone();
            body.push_str(&format!("<h2>{}</h2><ul>", escape(&group)));
        }
        body.push_str(&format!(
            "<li><a href=\"{}\">{}</a></li>",
            escape(&item.path),
            escape(&item.label)
        ));
    }
    if !group.is_empty() {
        body.push_str("</ul>");
    }
    body.push_str("<nav aria-label=\"Sitemap pages\">");
    if page > 1 {
        let prev = if page == 2 {
            base.clone()
        } else {
            format!("{base}?page={}", page - 1)
        };
        body.push_str(&format!("<a href=\"{}\">Previous</a>", escape(&prev)));
    }
    if items.len() > 100 {
        body.push_str(&format!(
            "<a href=\"{}?page={}\">Next</a>",
            escape(&base),
            page + 1
        ));
    }
    body.push_str("</nav></main>");
    let mut view =
        seo::build_simple_seo_view_for_locale(db, Some(&locale), "Sitemap", Some(&base), false)
            .await?;
    view.robots = if public.indexing_enabled {
        "noindex,follow"
    } else {
        "noindex,nofollow"
    }
    .into();
    let canonical_query = if page > 1 {
        format!("page={page}")
    } else {
        String::new()
    };
    if page > 1 {
        view.canonical_url = view.canonical_url.map(|url| format!("{url}?page={page}"));
    }
    let (html, has_form) = super::html_sitemap_chrome::sitemap_document(
        db,
        root,
        &locale,
        &base,
        &canonical_query,
        &body,
        &view,
        services,
    )
    .await?;
    if crate::cache::SiteCacheEpoch::global().current() != generation {
        return Err(ApiError::service_unavailable("sitemap_generation_changed"));
    }
    let csp_policy = crate::routes::public::resolve_services_csp_policy(db, services).await;
    let mut response =
        crate::routes::public::rendered_layout_with_csp_policy(html, has_form, &csp_policy);
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}
