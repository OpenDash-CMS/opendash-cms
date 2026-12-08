use std::{net::SocketAddr, time::Duration};

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use opendash_core::commerce::UpdateCustomerAddressesInput;
use serde_json::json;

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath},
    routes::{
        contact::ExpectedListenerOrigin,
        customer_auth::{require_customer_session, require_customer_session_with_csrf},
        settings::no_store_headers,
    },
    storage::{commerce as commerce_storage, settings as settings_storage},
};

use super::rate_limit::{CommerceRateLimiter, admit_public_commerce_mutation};

const ACCOUNT_ADDR_RATE_WINDOW: Duration = Duration::from_secs(60);
const ACCOUNT_ADDR_RATE_MAX: usize = 30;

async fn ensure_commerce_active(state: &AppState) -> ApiResult<()> {
    if !settings_storage::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    Ok(())
}

pub async fn list_account_orders_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    ensure_commerce_active(&state).await?;
    let session = require_customer_session(&headers, &state.db).await?;
    let items = commerce_storage::list_customer_orders(&state.db, session.customer.id).await?;
    Ok((no_store_headers(None), Json(json!({ "items": items }))).into_response())
}

pub async fn get_account_order_detail_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(order_number): HostPath<String>,
) -> ApiResult<Response> {
    ensure_commerce_active(&state).await?;
    let session = require_customer_session(&headers, &state.db).await?;
    let detail =
        commerce_storage::get_customer_order_detail(&state.db, session.customer.id, &order_number)
            .await?;
    Ok((no_store_headers(None), Json(detail)).into_response())
}

pub async fn get_account_addresses_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    ensure_commerce_active(&state).await?;
    let session = require_customer_session(&headers, &state.db).await?;
    let addresses =
        commerce_storage::load_saved_customer_addresses(&state.db, session.customer.id).await?;
    Ok((
        no_store_headers(None),
        Json(json!({ "addresses": addresses })),
    )
        .into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn put_account_addresses_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<UpdateCustomerAddressesInput>,
) -> ApiResult<Response> {
    let _lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "account_addresses",
        ACCOUNT_ADDR_RATE_MAX,
        ACCOUNT_ADDR_RATE_WINDOW,
    )
    .await?;
    let session = require_customer_session_with_csrf(&headers, &state.db).await?;
    let addresses =
        commerce_storage::save_customer_addresses(&state.db, session.customer.id, input.addresses)
            .await?;
    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({ "addresses": addresses })),
    )
        .into_response())
}
