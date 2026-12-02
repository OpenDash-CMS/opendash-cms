//! M7-S04-T01 dynamic `/robots.txt`, `/sitemap.xml`, and `/sitemaps/{part}` routes.
use crate::storage::sitemap::SITEMAP_MAX_PARTS;
use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use crate::{
    error::{ApiError, ApiResult},
    seo::{render_robots_txt, render_sitemap_index},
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

pub async fn robots_txt(State(db): State<SqlitePool>) -> ApiResult<Response> {
    let pub_settings = settings::get_public(&db).await?;
    let body = render_robots_txt(&pub_settings);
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
    let settings = settings::get_public(&db).await?;
    if crate::cache::SiteCacheEpoch::global().current() != plan.epoch {
        return Err(ApiError::service_unavailable("sitemap_generation_changed"));
    }
    Ok(xml_response(render_sitemap_index(
        &settings,
        plan.parts.len(),
    )))
}
pub async fn sitemap_part(
    State(db): State<SqlitePool>,
    Path(part): Path<String>,
) -> ApiResult<Response> {
    let page =
        parse_sitemap_part(&part).ok_or_else(|| ApiError::not_found("Sitemap part not found."))?;
    let plan = crate::storage::seo::sitemap_plan(&db).await?;
    Ok(xml_response(
        crate::storage::seo::serialize_sitemap_part(&db, &plan, page).await?,
    ))
}
