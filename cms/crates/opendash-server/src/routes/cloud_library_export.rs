//! Authenticated Admin ZIP export endpoint for Cloud Template Library packages.

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    auth::require_admin,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostPath, HostQuery},
    storage::cloud_library_export::{
        CloudExportMetaOverrides, CloudExportSourceKind, export_cloud_package_bundle,
    },
};

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/admin/cloud-library/export/{source_kind}/{id}",
        get(export_cloud_package_zip),
    )
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudExportQuery {
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

pub async fn export_cloud_package_zip(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath((source_kind_raw, id_raw)): HostPath<(String, String)>,
    HostQuery(query): HostQuery<CloudExportQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let source_kind = CloudExportSourceKind::parse(&source_kind_raw)
        .ok_or_else(|| ApiError::bad_request("Loại nội dung không hợp lệ."))?;
    let overrides = CloudExportMetaOverrides {
        slug: query.slug,
        title: query.title,
        category: query.category,
        collection: query.collection,
        tags: None,
        description: query.description,
        min_cms_version: None,
    };
    let bundle = export_cloud_package_bundle(
        &state.db,
        &state.media_store,
        source_kind,
        &id_raw,
        overrides,
    )
    .await?;
    let zip_bytes = bundle.to_zip_bytes()?;
    let disposition = format!("attachment; filename=\"{}-cloud-package.zip\"", bundle.slug);
    let disposition_header = HeaderValue::from_str(&disposition)
        .map_err(|_| ApiError::bad_request("Cloud template slug is invalid."))?;

    Ok((
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/zip"),
            ),
            (header::CONTENT_DISPOSITION, disposition_header),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        Body::from(zip_bytes),
    )
        .into_response())
}
