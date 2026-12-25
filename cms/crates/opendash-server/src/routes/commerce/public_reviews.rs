use std::{net::SocketAddr, time::Duration};

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    app::AppState,
    error::ApiResult,
    l10n::host_extractors::{HostJson, HostPath, HostQuery},
    routes::{
        contact::ExpectedListenerOrigin, customer_auth::require_customer_session_with_csrf,
        settings::no_store_headers,
    },
    storage::{
        commerce::{
            self as commerce_storage, ReviewCustomerAuth, ReviewOrderProof, ReviewPurchaseAuth,
            SubmitProductReviewInput, parse_receipt_cookie,
        },
        customers::resolve_customer_session_from_headers,
    },
};

use super::rate_limit::{CommerceRateLimiter, admit_public_commerce_mutation};

const PUBLIC_REVIEW_RATE_WINDOW: Duration = Duration::from_secs(600);
const PUBLIC_REVIEW_RATE_MAX: usize = 5;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicReviewsQuery {
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

pub async fn get_product_reviews_handler(
    State(state): State<AppState>,
    HostPath(entry_id): HostPath<i64>,
    HostQuery(q): HostQuery<PublicReviewsQuery>,
) -> ApiResult<Response> {
    let page = commerce_storage::load_public_reviews_for_api(
        &state.db,
        entry_id,
        q.limit.unwrap_or(10),
        q.offset.unwrap_or(0),
    )
    .await?;
    Ok((no_store_headers(None), Json(page)).into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn post_product_review_handler(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<CommerceRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostPath(entry_id): HostPath<i64>,
    HostJson(input): HostJson<SubmitProductReviewInput>,
) -> ApiResult<Response> {
    let lease = admit_public_commerce_mutation(
        &state,
        &rate_limiter,
        &listener_origin,
        runtime_cfg.as_ref(),
        connect_info.as_ref(),
        &headers,
        "public_reviews_post",
        PUBLIC_REVIEW_RATE_MAX,
        PUBLIC_REVIEW_RATE_WINDOW,
    )
    .await?;

    let customer_session = if resolve_customer_session_from_headers(&state.db, &headers)
        .await
        .is_some()
    {
        Some(require_customer_session_with_csrf(&headers, &state.db).await?)
    } else {
        None
    };
    let receipt_cookie = parse_receipt_cookie(&headers);

    let auth = ReviewPurchaseAuth {
        customer: customer_session.as_ref().map(|s| ReviewCustomerAuth {
            id: s.customer.id,
            email: &s.customer.email,
            email_verified: s.customer.email_verified,
        }),
        receipt: receipt_cookie.as_ref().map(|(ord, tok)| ReviewOrderProof {
            order_number: ord.as_str(),
            lookup_token: tok.as_str(),
        }),
    };
    let outcome = commerce_storage::submit_product_review(&state.db, entry_id, auth, input).await?;
    if let Some(ref hooks) = outcome.hook_payloads {
        state.hooks.spawn_commerce_custom_hook(
            "commerce/review_submitted",
            hooks.submitted.clone(),
            lease.clone(),
        );
        if let Some(ref approved) = hooks.approved {
            state.hooks.spawn_commerce_custom_hook(
                "commerce/review_approved",
                approved.clone(),
                lease,
            );
        }
    }
    Ok((StatusCode::CREATED, no_store_headers(None), Json(outcome)).into_response())
}
