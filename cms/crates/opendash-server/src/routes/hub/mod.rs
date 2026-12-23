//! Official OpenDash Hub Publisher Admin API routes (`/api/admin/hub/*`).
//! Strictly fail-closed with `404 Not Found` unless `hub_mode` is enabled.

pub mod packages;
pub mod status;
pub mod templates;
pub mod updates;
pub mod updates_v2;
pub mod webhook;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderMap, header},
    routing::{get, post},
};

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
};

pub const MAX_HUB_ACTION_JSON_BYTES: usize = 64 * 1024;
pub const MAX_HUB_WEBHOOK_BYTES: usize = 256 * 1024;
pub const MAX_HUB_UPDATES_PUBLISH_BYTES: usize = 3 * 1024 * 1024;
pub const MAX_HUB_TEMPLATE_IMPORT_BYTES: usize = 52 * 1024 * 1024;
pub const MAX_HUB_PACKAGE_UPLOAD_BYTES: usize = 68 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/hub/updates/v2/prepare",
            post(crate::routes::hub::updates_v2::prepare)
                .layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route(
            "/api/admin/hub/updates/v2/publish",
            post(crate::routes::hub::updates_v2::publish)
                .layer(DefaultBodyLimit::max(20 * 1024 * 1024)),
        )
        .route("/api/admin/hub/updates/v2/status", get(updates_v2::status))
        .route(
            "/api/admin/hub/status",
            get(crate::routes::hub::status::hub_status),
        )
        .route(
            "/api/admin/hub/templates/sync",
            post(crate::routes::hub::templates::hub_templates_sync)
                .layer(DefaultBodyLimit::max(MAX_HUB_ACTION_JSON_BYTES)),
        )
        .route(
            "/api/admin/hub/templates/import-zip",
            post(crate::routes::hub::templates::hub_templates_import_zip)
                .layer(DefaultBodyLimit::max(MAX_HUB_TEMPLATE_IMPORT_BYTES)),
        )
        .route(
            "/api/admin/hub/packages/upload",
            post(crate::routes::hub::packages::hub_packages_upload)
                .layer(DefaultBodyLimit::max(MAX_HUB_PACKAGE_UPLOAD_BYTES)),
        )
        .route(
            "/api/admin/hub/updates/prepare",
            post(crate::routes::hub::updates::hub_updates_prepare)
                .layer(DefaultBodyLimit::max(MAX_HUB_ACTION_JSON_BYTES)),
        )
        .route(
            "/api/admin/hub/updates/publish",
            post(crate::routes::hub::updates::hub_updates_publish)
                .layer(DefaultBodyLimit::max(MAX_HUB_UPDATES_PUBLISH_BYTES)),
        )
        .route(
            "/api/admin/hub/updates/rollback",
            post(crate::routes::hub::updates::hub_updates_rollback)
                .layer(DefaultBodyLimit::max(MAX_HUB_ACTION_JSON_BYTES)),
        )
        .route(
            "/api/admin/hub/vault/gc",
            post(crate::routes::hub::packages::hub_vault_gc)
                .layer(DefaultBodyLimit::max(MAX_HUB_ACTION_JSON_BYTES)),
        )
        .route(
            "/api/public/hub/github-webhook",
            post(crate::routes::hub::webhook::hub_github_webhook)
                .layer(DefaultBodyLimit::max(MAX_HUB_WEBHOOK_BYTES)),
        )
}

pub(super) fn extract_zip_and_optional_kind(
    headers: &HeaderMap,
    raw_body: &[u8],
) -> ApiResult<(Vec<u8>, Option<String>)> {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim();
    let media_type = ct
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if media_type != "multipart/form-data" {
        if raw_body.is_empty() {
            return Err(ApiError::bad_request("Missing ZIP payload."));
        }
        return Ok((raw_body.to_vec(), None));
    }

    let boundary = ct
        .split(';')
        .skip(1)
        .find_map(|part| {
            let trimmed = part.trim();
            let rest = trimmed.strip_prefix("boundary=")?;
            Some(rest.trim_matches('"').to_owned())
        })
        .filter(|b| !b.is_empty())
        .ok_or_else(|| ApiError::bad_request("Missing multipart boundary."))?;

    let marker = format!("--{boundary}").into_bytes();
    let mut parts = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = raw_body[pos..]
        .windows(marker.len())
        .position(|w| w == marker.as_slice())
    {
        let next = pos + rel + marker.len();
        if !parts.is_empty() {
            let mut slice = &raw_body[pos..pos + rel];
            if slice.ends_with(b"\r\n") {
                slice = &slice[..slice.len() - 2];
            }
            if !slice.is_empty() {
                parts.push(slice);
            }
        } else {
            parts.push(&raw_body[0..0]);
        }
        if raw_body.get(next..next + 2) == Some(b"--") {
            break;
        }
        pos = if raw_body.get(next..next + 2) == Some(b"\r\n") {
            next + 2
        } else {
            next
        };
    }

    let mut file_bytes: Option<Vec<u8>> = None;
    let mut kind_field: Option<String> = None;
    for raw_part in parts.into_iter().skip(1) {
        let Some(sep) = raw_part.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let hdr_str = std::str::from_utf8(&raw_part[..sep])
            .map_err(|_| ApiError::bad_request("Invalid multipart headers."))?;
        let data = &raw_part[sep + 4..];
        let name = hdr_str
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("content-disposition:"))
            .and_then(|line| {
                line.split(';').find_map(|seg| {
                    seg.trim()
                        .strip_prefix("name=")
                        .map(|v| v.trim_matches('"').to_owned())
                })
            });
        match name.as_deref() {
            Some("file") => {
                file_bytes = Some(data.to_vec());
            }
            Some("kind") => {
                if let Ok(s) = std::str::from_utf8(data) {
                    let clean = s.trim().to_ascii_lowercase();
                    if !clean.is_empty() {
                        kind_field = Some(clean);
                    }
                }
            }
            _ => {}
        }
    }

    let zip = file_bytes.ok_or_else(|| ApiError::bad_request("Missing multipart 'file' field."))?;
    if zip.is_empty() {
        return Err(ApiError::bad_request("Uploaded ZIP file is empty."));
    }
    Ok((zip, kind_field))
}
