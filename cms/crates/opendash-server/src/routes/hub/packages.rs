use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use opendash_core::updates::OfficialPackageKind;
use serde::Deserialize;

use super::extract_zip_and_optional_kind;
use crate::{
    app::AppState,
    auth::require_admin_with_csrf,
    error::{ApiError, ApiResult},
    routes::settings::no_store_headers,
};

#[derive(Debug, Default, Deserialize)]
pub struct PackageUploadQuery {
    #[serde(default)]
    pub kind: Option<String>,
}

fn parse_kind_hint(raw: Option<&str>) -> ApiResult<Option<OfficialPackageKind>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("auto") => Ok(None),
        Some("theme") => Ok(Some(OfficialPackageKind::Theme)),
        Some("plugin") => Ok(Some(OfficialPackageKind::Plugin)),
        Some(_) => Err(ApiError::bad_request(
            "Invalid package kind; expected 'theme', 'plugin', or 'auto'.",
        )),
    }
}

pub async fn hub_packages_upload(
    State(state): State<AppState>,
    Query(query): Query<PackageUploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Hub Publisher mutations are disabled in Safe Mode.",
        ));
    }
    let (zip_bytes, form_kind) = extract_zip_and_optional_kind(&headers, &body)?;
    let kind_override = parse_kind_hint(form_kind.as_deref().or(query.kind.as_deref()))?;
    let res = opendash_engine::hub::upload_package_zip(&state, &actor, kind_override, zip_bytes)
        .await?;
    Ok((no_store_headers(None), Json(res)).into_response())
}

pub async fn hub_vault_gc(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "Hub Publisher mutations are disabled in Safe Mode.",
        ));
    }
    let report = opendash_engine::hub::gc_unreferenced_vault_zips(&state, &actor).await?;
    Ok((no_store_headers(None), Json(report)).into_response())
}
