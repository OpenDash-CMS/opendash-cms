//! Public storefront customer auth routes & admin customer management.
//! Strictly isolated from CMS Admin users (`users` / `opendash_session`).
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::LazyLock,
};

use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{
        current_time_secs, generate_random_token, hash_password, hash_password_blocking,
        hash_token, require_admin, require_admin_with_csrf, validate_password, verify_csrf_token,
        verify_password_blocking,
    },
    contact::normalize_peer_ip,
    error::{ApiError, ApiResult},
    l10n::host_extractors::{HostJson, HostQuery},
    routes::{contact::ExpectedListenerOrigin, extensions::ExtensionRouteRateLimiter},
    storage::customers::{
        self, CUSTOMER_CSRF_HEADER_NAME, CUSTOMER_SESSION_DURATION_SECS, CustomerSessionContext,
        CustomerUpdateParams, CustomerView, clear_customer_session_cookie_header_with_secure,
        customer_session_cookie_header_with_secure, resolve_customer_session_from_headers,
    },
    storage::settings,
};

static DUMMY_CUSTOMER_TIMING_HASH: LazyLock<String> = LazyLock::new(|| {
    hash_password("opendash-dummy-customer-timing-guard-v1")
        .unwrap_or_else(|_| "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into())
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomerRegisterInput {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub meta: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomerLoginInput {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomerSelfPatchInput {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub meta: Option<Value>,
    #[serde(default)]
    pub merge_meta: Option<bool>,
    #[serde(default)]
    pub current_password: Option<String>,
    #[serde(default)]
    pub new_password: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomerAdminPatchInput {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub email_verified: Option<bool>,
    #[serde(default)]
    pub meta: Option<Value>,
    #[serde(default)]
    pub merge_meta: Option<bool>,
    #[serde(default)]
    pub new_password: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct CustomerAdminListQuery {
    pub search: Option<String>,
    pub status: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Serialize)]
struct CustomerAuthResponse {
    customer: CustomerView,
    csrf_token: String,
}

pub async fn require_customer_session(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<CustomerSessionContext> {
    resolve_customer_session_from_headers(db, headers)
        .await
        .ok_or_else(|| ApiError::unauthorized("Customer authentication required."))
}

pub async fn require_customer_session_with_csrf(
    headers: &HeaderMap,
    db: &SqlitePool,
) -> ApiResult<CustomerSessionContext> {
    let session = require_customer_session(headers, db).await?;
    let provided = headers
        .get(CUSTOMER_CSRF_HEADER_NAME)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::forbidden("Customer CSRF token missing or invalid."))?;
    if !verify_csrf_token(&session.csrf_token, provided) {
        return Err(ApiError::forbidden(
            "Customer CSRF token missing or invalid.",
        ));
    }
    Ok(session)
}

fn check_customer_rate_limit(
    rate_limiter: &ExtensionRouteRateLimiter,
    kind: &str,
    connect_info: Option<&Extension<ConnectInfo<SocketAddr>>>,
) -> Result<(), Box<Response>> {
    let peer_ip = connect_info
        .map(|Extension(ConnectInfo(addr))| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let key = format!("customer:{kind}:{}", normalize_peer_ip(peer_ip));
    if let Err(retry_after) = rate_limiter.check_and_record(&key) {
        let mut resp = (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::CACHE_CONTROL, "no-store".to_owned())],
            Json(json!({
                "ok": false,
                "code": "rate_limited",
                "error": "Too many requests; please try again later."
            })),
        )
            .into_response();
        if let Ok(val) = header::HeaderValue::from_str(&retry_after.to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, val);
        }
        return Err(Box::new(resp));
    }
    Ok(())
}

pub(crate) async fn check_customer_bootstrap_origin(
    headers: &HeaderMap,
    db: &SqlitePool,
    listener_origin: &str,
    runtime_cfg: Option<&Extension<crate::config::RuntimeConfigV1>>,
) -> ApiResult<bool> {
    let trusted = runtime_cfg.and_then(|Extension(cfg)| cfg.trusted_origin_normalized());
    let pub_settings = settings::get_public(db).await?;
    let public_origin = pub_settings
        .public_origin
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let origin_present = headers.contains_key(header::ORIGIN);
    let origin_hdr = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if origin_present {
        let Some(origin) = origin_hdr else {
            return Ok(false);
        };
        if origin.is_empty()
            || origin.eq_ignore_ascii_case("null")
            || origin.chars().any(|c| c.is_control() || c.is_whitespace())
            || origin.contains('@')
        {
            return Ok(false);
        }
        return Ok(origin == listener_origin
            || trusted.is_some_and(|t| origin.eq_ignore_ascii_case(&t))
            || public_origin.is_some_and(|p| origin.eq_ignore_ascii_case(p)));
    }
    if trusted.is_some() || public_origin.is_some() {
        return Ok(false);
    }
    if let Some(referer) = headers.get(header::REFERER).and_then(|v| v.to_str().ok()) {
        let prefix = format!("{listener_origin}/");
        return Ok(referer.starts_with(&prefix) || referer == listener_origin);
    }
    Ok(true)
}

async fn issue_customer_session_response(
    db: &SqlitePool,
    secure: bool,
    status: StatusCode,
    customer: CustomerView,
) -> ApiResult<Response> {
    let token = generate_random_token();
    let token_hash = hash_token(&token);
    let csrf_token = generate_random_token();
    let expires_at = current_time_secs() + CUSTOMER_SESSION_DURATION_SECS;
    if !customers::insert_customer_session(db, &token_hash, customer.id, &csrf_token, expires_at)
        .await?
    {
        return Err(ApiError::unauthorized("Customer account is disabled."));
    }
    let cookie = customer_session_cookie_header_with_secure(&token, secure);
    let hint_cookie = customers::customer_logged_in_hint_cookie_header_with_secure(secure);
    let mut resp_headers = HeaderMap::new();
    if let Ok(v) = header::HeaderValue::from_str(&cookie) {
        resp_headers.append(header::SET_COOKIE, v);
    }
    if let Ok(v) = header::HeaderValue::from_str(&hint_cookie) {
        resp_headers.append(header::SET_COOKIE, v);
    }
    resp_headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    Ok((
        status,
        resp_headers,
        Json(CustomerAuthResponse {
            customer,
            csrf_token,
        }),
    )
        .into_response())
}

#[allow(clippy::too_many_arguments)]
pub async fn customer_register(
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<CustomerRegisterInput>,
) -> ApiResult<Response> {
    if !check_customer_bootstrap_origin(&headers, &state.db, &listener_origin, runtime_cfg.as_ref())
        .await?
    {
        return Ok((StatusCode::FORBIDDEN, "Invalid request origin.").into_response());
    }
    if let Err(resp) = check_customer_rate_limit(&rate_limiter, "register", connect_info.as_ref()) {
        return Ok(*resp);
    }
    let norm_email =
        customers::normalize_and_validate_email(&input.email).map_err(ApiError::bad_request)?;
    validate_password(&input.password).map_err(ApiError::bad_request)?;
    let clean_name = customers::validate_display_name(input.display_name.as_deref().unwrap_or(""))
        .map_err(ApiError::bad_request)?;
    if let Some(m) = input.meta.as_ref() {
        if m.get("commerce_addresses").is_some() {
            return Err(ApiError::bad_request(
                "commerce_addresses must be managed via commerce addresses API.",
            ));
        }
        customers::validate_and_serialize_meta(m).map_err(ApiError::bad_request)?;
    }
    let ip_str = Some(
        crate::auth::rate_limit::extract_client_ip(&headers, connect_info.as_ref()).to_string(),
    );
    if !state.recovery.is_safe_mode()
        && let opendash_core::admin_ui_slots::AuthGuardDecision::Reject { code, message } = state
            .hooks
            .dispatch_customer_before_register(
                &norm_email,
                &clean_name,
                input.meta.as_ref(),
                ip_str.as_deref(),
            )
            .await
    {
        return Err(ApiError::unprocessable(format!("{code}: {message}")));
    }
    let password_hash = hash_password_blocking(input.password).await?;
    let lease = state.coordinator.admit_mutation()?;
    let customer = customers::create_customer(
        &state.db,
        &norm_email,
        &password_hash,
        &clean_name,
        input.meta.as_ref(),
    )
    .await?;
    let hook_customer = customer.clone();
    let secure = runtime_cfg.is_some_and(|Extension(cfg)| cfg.trusted_origin_is_https());
    let resp =
        issue_customer_session_response(&state.db, secure, StatusCode::CREATED, customer).await?;
    state
        .hooks
        .emit_customer_after_register(lease, &hook_customer);
    Ok(resp)
}

#[allow(clippy::too_many_arguments)]
pub async fn customer_login(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    Extension(rate_limiter): Extension<ExtensionRouteRateLimiter>,
    Extension(ExpectedListenerOrigin(listener_origin)): Extension<ExpectedListenerOrigin>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    HostJson(input): HostJson<CustomerLoginInput>,
) -> ApiResult<Response> {
    if !check_customer_bootstrap_origin(&headers, &state.db, &listener_origin, runtime_cfg.as_ref())
        .await?
    {
        return Ok((StatusCode::FORBIDDEN, "Invalid request origin.").into_response());
    }
    if let Err(resp) = check_customer_rate_limit(&rate_limiter, "login", connect_info.as_ref()) {
        return Ok(*resp);
    }
    let invalid = || ApiError::unauthorized("Invalid email or password.");
    if input.email.trim().is_empty()
        || input.email.len() > 254
        || input.password.is_empty()
        || input.password.len() > 128
    {
        return Err(invalid());
    }
    let Some((customer, hash)) =
        customers::find_customer_auth_by_email(&state.db, &input.email).await?
    else {
        let _ = verify_password_blocking(input.password, DUMMY_CUSTOMER_TIMING_HASH.clone()).await;
        return Err(invalid());
    };
    if !verify_password_blocking(input.password, hash).await? || customer.status != "active" {
        return Err(invalid());
    }
    let ip_str = Some(
        crate::auth::rate_limit::extract_client_ip(&headers, connect_info.as_ref()).to_string(),
    );
    let hook_customer = customer.clone();
    let secure = runtime_cfg.is_some_and(|Extension(cfg)| cfg.trusted_origin_is_https());
    let resp = issue_customer_session_response(&state.db, secure, StatusCode::OK, customer).await?;
    state
        .hooks
        .emit_customer_after_login(lease, &hook_customer, ip_str.as_deref());
    Ok(resp)
}

pub async fn customer_me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let session = require_customer_session(&headers, &state.db).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store".to_owned())],
        Json(CustomerAuthResponse {
            customer: session.customer,
            csrf_token: session.csrf_token,
        }),
    )
        .into_response())
}

pub async fn customer_patch_me(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    headers: HeaderMap,
    HostJson(input): HostJson<CustomerSelfPatchInput>,
) -> ApiResult<Response> {
    let session = require_customer_session_with_csrf(&headers, &state.db).await?;
    if input
        .meta
        .as_ref()
        .is_some_and(|m| m.get("commerce_addresses").is_some())
    {
        return Err(ApiError::bad_request(
            "commerce_addresses must be managed via commerce addresses API.",
        ));
    }
    let mut new_password_hash = None;
    if let Some(new_pw) = input.new_password {
        let current_pw = input.current_password.ok_or_else(|| {
            ApiError::bad_request("current_password is required when setting new_password.")
        })?;
        validate_password(&new_pw).map_err(ApiError::bad_request)?;
        let Some((_, stored_hash)) =
            customers::find_customer_auth_by_email(&state.db, &session.customer.email).await?
        else {
            return Err(ApiError::unauthorized("Customer session invalid."));
        };
        if !verify_password_blocking(current_pw, stored_hash).await? {
            return Err(ApiError::unauthorized("Current password is incorrect."));
        }
        new_password_hash = Some(hash_password_blocking(new_pw).await?);
    }
    let rotated = new_password_hash.is_some();
    let updated = customers::update_customer(
        &state.db,
        session.customer.id,
        CustomerUpdateParams {
            display_name: input.display_name,
            status: None,
            email_verified: None,
            meta: input.meta,
            merge_meta: input.merge_meta.unwrap_or(false),
            new_password_hash,
        },
    )
    .await?;
    let hook_customer = updated.clone();
    let resp = if rotated {
        let secure = runtime_cfg.is_some_and(|Extension(cfg)| cfg.trusted_origin_is_https());
        issue_customer_session_response(&state.db, secure, StatusCode::OK, updated).await?
    } else {
        (
            [(header::CACHE_CONTROL, "no-store".to_owned())],
            Json(CustomerAuthResponse {
                customer: updated,
                csrf_token: session.csrf_token,
            }),
        )
            .into_response()
    };
    state
        .hooks
        .emit_customer_after_update(lease, &hook_customer, rotated, "customer");
    Ok(resp)
}

pub async fn customer_logout(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    runtime_cfg: Option<Extension<crate::config::RuntimeConfigV1>>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let session = require_customer_session_with_csrf(&headers, &state.db).await?;
    customers::delete_customer_session_by_token_hash(&state.db, &session.token_hash).await?;
    let secure = runtime_cfg.is_some_and(|Extension(cfg)| cfg.trusted_origin_is_https());
    let clear = clear_customer_session_cookie_header_with_secure(secure);
    let clear_hint = customers::clear_customer_logged_in_hint_cookie_header_with_secure(secure);
    let clear_receipt = crate::storage::commerce::clear_receipt_cookie_header(secure);
    let mut resp_headers = HeaderMap::new();
    if let Ok(v) = header::HeaderValue::from_str(&clear) {
        resp_headers.append(header::SET_COOKIE, v);
    }
    if let Ok(v) = header::HeaderValue::from_str(&clear_hint) {
        resp_headers.append(header::SET_COOKIE, v);
    }
    if let Ok(v) = header::HeaderValue::from_str(&clear_receipt) {
        resp_headers.append(header::SET_COOKIE, v);
    }
    resp_headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    Ok((StatusCode::NO_CONTENT, resp_headers).into_response())
}

pub async fn customer_admin_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<CustomerAdminListQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);
    let (items, total) = customers::list_customers(
        &state.db,
        query.search.as_deref(),
        query.status.as_deref(),
        limit,
        offset,
    )
    .await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "items": items, "total": total })),
    )
        .into_response())
}

pub async fn customer_admin_get(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    require_admin(&headers, &state.db).await?;
    let customer = customers::get_customer_by_id(&state.db, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Customer not found."))?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "customer": customer })),
    )
        .into_response())
}

pub async fn customer_admin_patch(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    HostJson(input): HostJson<CustomerAdminPatchInput>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &state.db).await?;
    let new_password_hash = if let Some(pw) = input.new_password {
        validate_password(&pw).map_err(ApiError::bad_request)?;
        Some(hash_password_blocking(pw).await?)
    } else {
        None
    };
    let password_changed = new_password_hash.is_some();
    let customer = customers::update_customer(
        &state.db,
        id,
        CustomerUpdateParams {
            display_name: input.display_name,
            status: input.status,
            email_verified: input.email_verified,
            meta: input.meta,
            merge_meta: input.merge_meta.unwrap_or(false),
            new_password_hash,
        },
    )
    .await?;
    state
        .hooks
        .emit_customer_after_update(lease, &customer, password_changed, "admin");
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "customer": customer })),
    )
        .into_response())
}

pub async fn customer_admin_delete(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    if !customers::delete_customer(&state.db, id).await? {
        return Err(ApiError::not_found("Customer not found."));
    }
    state
        .hooks
        .emit_customer_after_delete(lease, id, actor.user.id);
    Ok(StatusCode::NO_CONTENT)
}
