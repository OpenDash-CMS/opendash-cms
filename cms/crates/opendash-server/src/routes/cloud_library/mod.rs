//! Authenticated Admin catalog endpoint & router for Cloud Template Library.

mod import;
mod public_feed;

use std::sync::Arc;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use opendash_core::cloud_library::{
    CloudCatalogCategoryV1, CloudCatalogCollectionV1, CloudItemCompatibility, CloudTemplateKind,
    evaluate_item_compatibility, resolve_optional_preview_url,
};
use serde::{Deserialize, Serialize};

use crate::{
    app::AppState,
    auth::require_session,
    cloud_library::CloudLibraryService,
    error::ApiResult,
    l10n::host_extractors::HostQuery,
    storage::{
        cloud_library::list_existing_pattern_slugs, page::load_unified_block_catalog_in_conn,
    },
};

const MAX_CLOUD_IMPORT_BODY_BYTES: usize = 16 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/cloud-library/v1/{*rel_path}",
            get(public_feed::serve_cloud_library_file),
        )
        .route("/api/admin/cloud-library", get(cloud_library_list))
        .route(
            "/api/admin/cloud-library/import",
            post(import::cloud_library_import)
                .layer(DefaultBodyLimit::max(MAX_CLOUD_IMPORT_BODY_BYTES)),
        )
}

pub(super) fn no_store_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers
}

#[derive(Debug, Default, Deserialize)]
pub struct CloudLibraryListQuery {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub refresh: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct CloudCatalogItemDto {
    pub slug: String,
    pub title: String,
    pub kind: CloudTemplateKind,
    pub category: String,
    pub collection: Option<String>,
    pub tags: Vec<String>,
    pub description: Option<String>,
    pub preview_url: Option<String>,
    pub mobile_preview_url: Option<String>,
    pub block_count: u16,
    pub required_blocks: Vec<String>,
    pub min_cms_version: Option<String>,
    pub updated_at: Option<String>,
    pub compatibility: CloudItemCompatibility,
    pub saved_pattern_id: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct CloudCatalogResponse {
    pub schema_version: u8,
    pub generated_at: String,
    pub cached_at_age_secs: u64,
    pub stale: bool,
    pub categories: Vec<CloudCatalogCategoryV1>,
    pub collections: Vec<CloudCatalogCollectionV1>,
    pub items: Vec<CloudCatalogItemDto>,
}

pub async fn cloud_library_list(
    State(state): State<AppState>,
    Extension(cloud_lib): Extension<Arc<CloudLibraryService>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<CloudLibraryListQuery>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let base_url = cloud_lib.ensure_available()?.clone();
    let force_refresh = query.refresh.unwrap_or(false);
    let snap = cloud_lib.get_catalog(force_refresh).await?;
    let mut conn = state.db.acquire().await?;
    let block_catalog = load_unified_block_catalog_in_conn(&mut conn).await?;
    drop(conn);
    let saved_patterns = list_existing_pattern_slugs(&state.db).await?;
    let cms_version = env!("CARGO_PKG_VERSION");

    let kind_filter = match query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None | Some("all") => None,
        Some("section") => Some(CloudTemplateKind::Section),
        Some("page") => Some(CloudTemplateKind::Page),
        Some(_) => None,
    };
    let cat_filter = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let col_filter = query
        .collection
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");
    let q_filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut items = Vec::with_capacity(snap.index.items.len());
    for item in &snap.index.items {
        if let Some(k) = kind_filter
            && item.kind != k
        {
            continue;
        }
        if let Some(cat) = cat_filter
            && item.category != cat
        {
            continue;
        }
        if let Some(col) = col_filter
            && item.collection.as_deref() != Some(col)
        {
            continue;
        }
        if let Some(needle) = q_filter.as_deref() {
            let haystack_match = item.title.to_ascii_lowercase().contains(needle)
                || item.slug.to_ascii_lowercase().contains(needle)
                || item
                    .description
                    .as_deref()
                    .is_some_and(|d| d.to_ascii_lowercase().contains(needle))
                || item
                    .tags
                    .iter()
                    .any(|t| t.to_ascii_lowercase().contains(needle));
            if !haystack_match {
                continue;
            }
        }

        let compatibility = evaluate_item_compatibility(
            item.kind,
            &item.required_blocks,
            item.min_cms_version.as_deref(),
            cms_version,
            &block_catalog,
        );
        let saved_pattern_id = saved_patterns.get(&item.slug).copied();
        items.push(CloudCatalogItemDto {
            slug: item.slug.clone(),
            title: item.title.clone(),
            kind: item.kind,
            category: item.category.clone(),
            collection: item.collection.clone(),
            tags: item.tags.clone(),
            description: item.description.clone(),
            preview_url: resolve_optional_preview_url(&base_url, item.preview_url.as_deref()),
            mobile_preview_url: resolve_optional_preview_url(
                &base_url,
                item.mobile_preview_url.as_deref(),
            ),
            block_count: item.block_count,
            required_blocks: item.required_blocks.clone(),
            min_cms_version: item.min_cms_version.clone(),
            updated_at: item.updated_at.clone(),
            compatibility,
            saved_pattern_id,
        });
    }

    Ok((
        no_store_headers(),
        Json(CloudCatalogResponse {
            schema_version: snap.index.schema_version,
            generated_at: snap.index.generated_at,
            cached_at_age_secs: snap.cached_at_age_secs,
            stale: snap.stale,
            categories: snap.index.categories,
            collections: snap.index.collections,
            items,
        }),
    )
        .into_response())
}
