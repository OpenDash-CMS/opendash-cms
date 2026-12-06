//! Authenticated Admin catalog endpoint & router for Cloud Template Library.

mod import;
mod public_feed;
pub mod service;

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
};
use serde::{Deserialize, Serialize};

use crate::{
    app::AppState, auth::require_session, cloud_library::CloudLibraryService, error::ApiResult,
    l10n::host_extractors::HostQuery,
};

pub use import::{CloudImportOutcome, CloudImportRequest, CloudImportTargetInput};
pub use service::{
    execute_cloud_import_for_actor, list_catalog_for_actor, resolve_compose_pattern_documents,
};

pub const MAX_CLOUD_IMPORT_BODY_BYTES: usize = 16 * 1024;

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

pub(crate) fn no_store_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers
}

pub fn resolve_cloud_service(
    cloud_lib: Option<Extension<Arc<CloudLibraryService>>>,
    state: &AppState,
) -> Arc<CloudLibraryService> {
    cloud_lib
        .map(|Extension(svc)| svc)
        .unwrap_or_else(|| Arc::new(CloudLibraryService::from_env(state.recovery.clone())))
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
    cloud_lib: Option<Extension<Arc<CloudLibraryService>>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<CloudLibraryListQuery>,
) -> ApiResult<Response> {
    let actor = require_session(&headers, &state.db).await?;
    let service = resolve_cloud_service(cloud_lib, &state);
    let resp = list_catalog_for_actor(&state, &service, &actor, &query).await?;
    Ok((no_store_headers(), Json(resp)).into_response())
}
