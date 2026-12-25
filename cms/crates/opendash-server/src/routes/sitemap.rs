//! M7-S04-T01 dynamic `/robots.txt`, `/sitemap.xml`, and `/sitemaps/{part}` routes.
use crate::l10n::host_extractors::HostPath;
use crate::storage::sitemap::SITEMAP_MAX_PARTS;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;
use std::sync::Arc;

use crate::{
    cache::ExtensionRenderCache,
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    routes::public_content::extract_origin_host,
    seo::render_sitemap_index,
    storage::settings,
};

fn parse_sitemap_part(raw: &str) -> Option<usize> {
    let num_str = raw.strip_suffix(".xml")?;
    if num_str.is_empty()
        || num_str.starts_with('0')
        || !num_str.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let page = num_str.parse::<usize>().ok()?;
    if (1..=SITEMAP_MAX_PARTS).contains(&page) {
        Some(page)
    } else {
        None
    }
}

pub async fn robots_txt(
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    State(render_cache): State<Arc<ExtensionRenderCache>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let pub_settings = settings::get_public(&db).await?;
    let origin_host = extract_origin_host(&headers);
    let body = hooks
        .filter_robots_txt(&pub_settings, &origin_host, &render_cache)
        .await;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response())
}

fn xml_response(xml: String) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        xml,
    )
        .into_response()
}
pub async fn sitemap_index(State(db): State<SqlitePool>) -> ApiResult<Response> {
    let plan = crate::storage::seo::sitemap_plan(&db).await?;
    let ids = plan
        .parts
        .iter()
        .map(|p| crate::seo::SitemapIndexPart { id: p.id })
        .collect::<Vec<_>>();
    Ok(xml_response(render_sitemap_index(&plan.settings, &ids)))
}
pub async fn sitemap_part(
    State(db): State<SqlitePool>,
    HostPath(part): HostPath<String>,
) -> ApiResult<Response> {
    let page =
        parse_sitemap_part(&part).ok_or_else(|| ApiError::not_found("Sitemap part not found."))?;
    Ok(xml_response(
        crate::storage::seo::prepared_sitemap_part(&db, page).await?,
    ))
}
