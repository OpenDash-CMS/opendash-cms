use std::{net::SocketAddr, time::Duration};

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use opendash_core::commerce::{MAX_WISHLIST_ITEMS, WishlistMergeInput, WishlistWriteInput};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath, HostQuery},
    routes::{
        contact::ExpectedListenerOrigin,
        customer_auth::{require_customer_session, require_customer_session_with_csrf},
        settings::no_store_headers,
    },
    storage::{commerce as commerce_storage, settings as settings_storage},
};

use super::rate_limit::{CommerceRateLimiter, admit_public_commerce_mutation};

const WISHLIST_WRITE_RATE_WINDOW: Duration = Duration::from_secs(60);
const WISHLIST_WRITE_RATE_MAX: usize = 60;
const WISHLIST_MERGE_RATE_WINDOW: Duration = Duration::from_secs(60);
const WISHLIST_MERGE_RATE_MAX: usize = 20;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WishlistLocaleQuery {
    #[serde(default)]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WishlistDeleteQuery {
    #[serde(default)]
    pub variant_id: Option<i64>,
    #[serde(default)]
    pub locale: Option<String>,
}

async fn ensure_commerce_active(state: &AppState) -> ApiResult<()> {
    if !settings_storage::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    Ok(())
}

pub async fn get_wishlist_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WishlistLocaleQuery>,
) -> ApiResult<Response> {
    ensure_commerce_active(&state).await?;
    let session = require_customer_session(&headers, &state.db).await?;
    let items = commerce_storage::list_customer_wishlist(
        &state.db,
        session.customer.id,
        query.locale.as_deref(),
    )
    .await?;
    Ok((
        no_store_headers(None),
        Json(json!({
            "items": items,
            "total": items.len(),
            "max_items": MAX_WISHLIST_ITEMS,
        })),
    )
        .into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn add_wishlist_item_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WishlistLocaleQuery>,
    HostJson(input): HostJson<WishlistWriteInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "wishlist_write",
        WISHLIST_WRITE_RATE_MAX,
        WISHLIST_WRITE_RATE_WINDOW,
    )
    .await?;
    let session = require_customer_session_with_csrf(&headers, &state.db).await?;
    let (added, items) = commerce_storage::add_customer_wishlist_item(
        &state.db,
        session.customer.id,
        input.entry_id,
        input.variant_id,
        query.locale.as_deref(),
    )
    .await?;
    Ok((
        no_store_headers(None),
        Json(json!({
            "added": added,
            "items": items,
            "total": items.len(),
            "max_items": MAX_WISHLIST_ITEMS,
        })),
    )
        .into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn remove_wishlist_item_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
    HostQuery(query): HostQuery<WishlistDeleteQuery>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "wishlist_write",
        WISHLIST_WRITE_RATE_MAX,
        WISHLIST_WRITE_RATE_WINDOW,
    )
    .await?;
    let session = require_customer_session_with_csrf(&headers, &state.db).await?;
    let (removed, items) = commerce_storage::remove_customer_wishlist_item(
        &state.db,
        session.customer.id,
        entry_id,
        query.variant_id,
        query.locale.as_deref(),
    )
    .await?;
    Ok((
        no_store_headers(None),
        Json(json!({
            "removed": removed,
            "items": items,
            "total": items.len(),
            "max_items": MAX_WISHLIST_ITEMS,
        })),
    )
        .into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn merge_wishlist_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<WishlistLocaleQuery>,
    HostJson(input): HostJson<WishlistMergeInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "wishlist_merge",
        WISHLIST_MERGE_RATE_MAX,
        WISHLIST_MERGE_RATE_WINDOW,
    )
    .await?;
    let session = require_customer_session_with_csrf(&headers, &state.db).await?;
    let (merged_count, skipped_count, items) = commerce_storage::merge_customer_wishlist(
        &state.db,
        session.customer.id,
        &input.items,
        query.locale.as_deref(),
    )
    .await?;
    Ok((
        no_store_headers(None),
        Json(json!({
            "merged_count": merged_count,
            "skipped_count": skipped_count,
            "items": items,
            "total": items.len(),
            "max_items": MAX_WISHLIST_ITEMS,
        })),
    )
        .into_response())
}
