use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::AppState,
    auth::{require_admin, require_admin_with_csrf, require_session, require_session_with_csrf},
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostPath, HostQuery},
    routes::settings::{no_store_headers, parse_if_match},
    smtp::SmtpService,
    storage::commerce::{
        self as commerce_storage, AdminOrderQuery, DiscountInput, FulfillmentTransitionInput,
        OrderNoteInput, PaymentTransitionInput, ShippingZoneInput,
    },
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplaceShippingZonesRequest {
    pub zones: Vec<ShippingZoneInput>,
}

pub(super) fn resolve_cas_version(
    headers: &HeaderMap,
    body_expected: Option<i64>,
) -> ApiResult<i64> {
    if headers.contains_key(axum::http::header::IF_MATCH) {
        let hdr_ver = parse_if_match(headers)?;
        if let Some(body_ver) = body_expected
            && body_ver != hdr_ver
        {
            return Err(ApiError::precondition_failed(
                "Phiên bản đơn hàng không khớp giữa If-Match và body.",
            ));
        }
        return Ok(hdr_ver);
    }
    body_expected.ok_or_else(|| {
        ApiError::precondition_required("Thiếu header If-Match hoặc trường expected_version.")
    })
}

pub(super) fn ensure_not_safe_mode(state: &AppState) -> ApiResult<()> {
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; thao tác ghi bị tạm khóa.",
        ));
    }
    Ok(())
}

pub async fn list_discounts_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let items = commerce_storage::list_discounts(&state.db).await?;
    Ok((no_store_headers(None), Json(json!({ "items": items }))).into_response())
}

pub async fn create_discount_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<DiscountInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let created = commerce_storage::create_discount(&state.db, &actor, input).await?;
    Ok((StatusCode::CREATED, no_store_headers(None), Json(created)).into_response())
}

pub async fn update_discount_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<DiscountInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let updated = commerce_storage::update_discount(&state.db, &actor, id, input).await?;
    Ok((StatusCode::OK, no_store_headers(None), Json(updated)).into_response())
}

pub async fn delete_discount_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    commerce_storage::delete_discount(&state.db, &actor, id).await?;
    Ok((StatusCode::NO_CONTENT, no_store_headers(None)).into_response())
}

pub async fn list_shipping_zones_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let zones = commerce_storage::list_shipping_zones(&state.db).await?;
    Ok((no_store_headers(None), Json(json!({ "zones": zones }))).into_response())
}

pub async fn put_shipping_zones_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostJson(input): HostJson<ReplaceShippingZonesRequest>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let zones = commerce_storage::replace_shipping_zones(&state.db, &actor, &input.zones).await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok((
        StatusCode::OK,
        no_store_headers(None),
        Json(json!({ "zones": zones })),
    )
        .into_response())
}

pub async fn list_orders_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<AdminOrderQuery>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let list = commerce_storage::list_admin_orders(&state.db, &query).await?;
    Ok((no_store_headers(None), Json(list)).into_response())
}

pub async fn get_order_detail_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let detail = commerce_storage::get_admin_order_detail(&state.db, id).await?;
    Ok((no_store_headers(Some(detail.order.version)), Json(detail)).into_response())
}

pub async fn transition_order_fulfillment_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    smtp: Option<Extension<SmtpService>>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<FulfillmentTransitionInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = resolve_cas_version(&headers, input.expected_version)?;
    let outcome = commerce_storage::transition_order_fulfillment(
        &state.db,
        &actor,
        id,
        expected_version,
        input,
    )
    .await?;
    if let Some(event) = outcome.hook_event {
        state
            .hooks
            .spawn_commerce_custom_hook(event, outcome.hook_payload, lease.clone());
    }
    if let (Some(job), Some(Extension(smtp_svc))) = (outcome.email_job, smtp) {
        smtp_svc.spawn_commerce_order_email(job, lease);
    }
    Ok((
        StatusCode::OK,
        no_store_headers(Some(outcome.detail.order.version)),
        Json(outcome.detail),
    )
        .into_response())
}

pub(crate) fn resolve_commerce_public_origin(
    state: &AppState,
    listener_origin: Option<&Extension<crate::routes::contact::ExpectedListenerOrigin>>,
) -> String {
    state
        .runtime_config
        .portable
        .trusted_public_origin
        .as_deref()
        .or_else(|| listener_origin.map(|Extension(o)| o.0.as_str()))
        .unwrap_or("")
        .trim_end_matches('/')
        .to_owned()
}

pub async fn transition_order_payment_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    smtp: Option<Extension<SmtpService>>,
    listener_origin: Option<Extension<crate::routes::contact::ExpectedListenerOrigin>>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<PaymentTransitionInput>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = resolve_cas_version(&headers, input.expected_version)?;
    let public_origin = resolve_commerce_public_origin(&state, listener_origin.as_ref());
    let outcome = commerce_storage::transition_order_payment(
        &state.db,
        &actor,
        id,
        expected_version,
        input,
        &public_origin,
    )
    .await?;
    if let Some(event) = outcome.hook_event {
        state
            .hooks
            .spawn_commerce_custom_hook(event, outcome.hook_payload, lease.clone());
    }
    if let (Some(job), Some(Extension(smtp_svc))) = (outcome.email_job, smtp) {
        smtp_svc.spawn_commerce_order_email(job, lease);
    }
    Ok((
        StatusCode::OK,
        no_store_headers(Some(outcome.detail.order.version)),
        Json(outcome.detail),
    )
        .into_response())
}

pub async fn add_order_note_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<OrderNoteInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = resolve_cas_version(&headers, input.expected_version)?;
    let detail =
        commerce_storage::add_order_note(&state.db, &actor, id, expected_version, input).await?;
    Ok((
        StatusCode::OK,
        no_store_headers(Some(detail.order.version)),
        Json(detail),
    )
        .into_response())
}

pub async fn update_order_shipping_handler(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<commerce_storage::OrderShippingUpdateInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let expected_version = resolve_cas_version(&headers, input.expected_version)?;
    let detail =
        commerce_storage::update_order_shipping(&state.db, &actor, id, expected_version, input)
            .await?;
    Ok((
        StatusCode::OK,
        no_store_headers(Some(detail.order.version)),
        Json(detail),
    )
        .into_response())
}

pub async fn resend_order_email_handler(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    smtp: Option<Extension<crate::smtp::SmtpService>>,
    listener_origin: Option<Extension<crate::routes::contact::ExpectedListenerOrigin>>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostJson(input): HostJson<commerce_storage::ResendOrderEmailInput>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &state.db).await?;
    ensure_not_safe_mode(&state)?;
    let public_origin = resolve_commerce_public_origin(&state, listener_origin.as_ref());
    let (detail, job) = commerce_storage::queue_resend_order_email(
        &state.db,
        &actor,
        id,
        input.kind,
        &public_origin,
    )
    .await?;
    if let Some(Extension(smtp_svc)) = smtp {
        smtp_svc.spawn_commerce_order_email(job, lease);
    }
    Ok((
        StatusCode::OK,
        no_store_headers(Some(detail.order.version)),
        Json(detail),
    )
        .into_response())
}

pub async fn print_order_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    HostQuery(query): HostQuery<commerce_storage::OrderPrintQuery>,
) -> ApiResult<Response> {
    require_session(&headers, &state.db).await?;
    let html =
        commerce_storage::render_order_print_html(&state.db, id, query.kind.unwrap_or_default())
            .await?;
    let mut resp = (StatusCode::OK, html).into_response();
    let hdrs = resp.headers_mut();
    hdrs.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("text/html; charset=utf-8"),
    );
    hdrs.insert(
        axum::http::header::CONTENT_SECURITY_POLICY,
        axum::http::HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data:; script-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
    );
    hdrs.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    hdrs.insert(
        axum::http::header::REFERRER_POLICY,
        axum::http::HeaderValue::from_static("no-referrer"),
    );
    hdrs.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("private, no-store"),
    );
    hdrs.insert(
        axum::http::header::HeaderName::from_static("x-robots-tag"),
        axum::http::HeaderValue::from_static("noindex, nofollow"),
    );
    Ok(resp)
}
