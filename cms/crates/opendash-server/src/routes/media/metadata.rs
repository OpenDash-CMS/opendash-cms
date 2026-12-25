//! Validated metadata CAS and per-item bulk deletion.
use crate::l10n::host_extractors::{HostJson, HostPath};
use crate::{
    auth::{require_admin_with_csrf, require_session_with_csrf},
    error::{ApiError, ApiResult},
    media::MediaStore,
    operations::AdmittedMutation,
    storage::media,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::sync::Arc;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetadataPatch {
    title: Option<String>,
    alt_text: Option<String>,
}

pub async fn media_metadata_patch(
    _admission: AdmittedMutation,
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<String>,
    HostJson(input): HostJson<MetadataPatch>,
) -> ApiResult<Response> {
    require_session_with_csrf(&headers, &db).await?;
    if !media::valid_media_id(&id) || (input.title.is_none() && input.alt_text.is_none()) {
        return Err(ApiError::bad_request("Invalid metadata edit."));
    }
    for (value, max) in [
        (input.title.as_deref(), 200),
        (input.alt_text.as_deref(), 300),
    ] {
        if value.is_some_and(|s| s.chars().count() > max || s.chars().any(char::is_control)) {
            return Err(ApiError::bad_request("Invalid metadata text."));
        }
    }
    let expected = headers
        .get(header::IF_MATCH)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("\"mv"))
        .and_then(|s| s.strip_suffix('"'))
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| ApiError::precondition_required("If-Match metadata version required."))?;
    let asset = media::update_metadata(
        &db,
        &id,
        expected,
        input.title.as_deref(),
        input.alt_text.as_deref(),
    )
    .await?;
    Ok((
        [
            (header::ETAG, format!("\"mv{}\"", asset.metadata_version)),
            (header::CACHE_CONTROL, "private, no-store".into()),
        ],
        Json(asset),
    )
        .into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkDelete {
    items: Vec<BulkDeleteItem>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkDeleteItem {
    id: String,
    expected_generation: i64,
    expected_version: i64,
}

pub async fn media_bulk_delete(
    AdmittedMutation(lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    State(store): State<Arc<MediaStore>>,
    State(hooks): State<Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    HostJson(input): HostJson<BulkDelete>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    if input.items.is_empty()
        || input.items.len() > 50
        || input.items.iter().any(|item| {
            !media::valid_media_id(&item.id)
                || item.expected_generation < 1
                || item.expected_version < 1
        })
    {
        return Err(ApiError::bad_request("Select 1–50 valid media items."));
    }
    let mut deleted = Vec::new();
    let mut pinned = Vec::new();
    let mut conflicts = Vec::new();
    let mut errors = Vec::new();
    for item in input.items {
        let pre_delete = media::find(&db, &item.id).await?;
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        match crate::media_lifecycle::tombstone_media_in_tx(
            &mut tx,
            &item.id,
            item.expected_generation,
            item.expected_version,
        )
        .await
        {
            Ok(job) => {
                tx.commit().await?;
                match crate::media_lifecycle::execute_delete_job(&db, &store, job, &lease).await {
                    Ok(job) if job.phase == crate::media_lifecycle::MediaDeletePhase::Finalized => {
                        if let Some(ref asset) = pre_delete {
                            hooks.enqueue_media_after_delete(
                                opendash_core::hooks::ExecutionPrincipal::Admin,
                                asset,
                                Some(actor.user.id),
                                lease.clone(),
                            );
                        }
                        deleted.push(item.id);
                    }
                    _ => errors.push(item.id),
                }
            }
            Err(crate::media_lifecycle::TombstoneError::Referenced(pins)) => {
                pinned.push(serde_json::json!({"id": item.id, "pins": pins}));
            }
            Err(crate::media_lifecycle::TombstoneError::Api(err)) => {
                if matches!(err.0.as_u16(), 409 | 412) {
                    conflicts.push(item.id);
                } else {
                    errors.push(item.id);
                }
            }
        }
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(serde_json::json!({"deleted": deleted, "pinned": pinned, "conflicts": conflicts, "errors": errors}))).into_response())
}
