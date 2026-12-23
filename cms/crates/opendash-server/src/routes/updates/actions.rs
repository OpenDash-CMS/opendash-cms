//! Admin API routes for Official OpenDash Update Center (`UpdatesV1`).

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, Extension, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::updates::{UPDATES_SCHEMA_VERSION, UpdatesPolicyV1};
use serde::Deserialize;

use crate::{
    app::AppState,
    auth::{rate_limit::extract_client_ip, require_admin, require_admin_with_csrf},
    error::ApiError,
    l10n::host_extractors::{HostJson, HostQuery},
    routes::settings::no_store_headers,
    updates::{
        ApplyOfficialUpdateRequest, RollbackOfficialUpdateRequest, UpdatesActionError,
        apply_manual_update, build_updates_status, build_updates_summary, rollback_official_update,
        write_updates_activity_log,
    },
};
use opendash_engine::storage::updates::load_updates_policy;

#[derive(Debug, Deserialize, Default)]
pub struct UpdatesStatusQuery {
    #[serde(default)]
    pub refresh: bool,
    #[serde(default)]
    pub include_status: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PutUpdatesPolicyRequest {
    #[serde(default = "default_updates_schema_version")]
    pub schema_version: u8,
    pub check_enabled: bool,
    pub policy_guard: Option<opendash_engine::updates::inventory::PolicyGuard>,
    #[serde(default)]
    pub auto_update_packages: Vec<String>,
}

fn default_updates_schema_version() -> u8 {
    UPDATES_SCHEMA_VERSION
}

pub enum UpdatesRouteError {
    Api(ApiError),
    Action(UpdatesActionError),
}

impl From<ApiError> for UpdatesRouteError {
    fn from(err: ApiError) -> Self {
        Self::Api(err)
    }
}

impl From<UpdatesActionError> for UpdatesRouteError {
    fn from(err: UpdatesActionError) -> Self {
        Self::Action(err)
    }
}

impl From<opendash_engine::updates::UpdatesServiceError> for UpdatesRouteError {
    fn from(err: opendash_engine::updates::UpdatesServiceError) -> Self {
        Self::Action(UpdatesActionError::from(err))
    }
}

impl From<sqlx::Error> for UpdatesRouteError {
    fn from(err: sqlx::Error) -> Self {
        Self::Api(ApiError::from(err))
    }
}

impl IntoResponse for UpdatesRouteError {
    fn into_response(self) -> Response {
        match self {
            Self::Api(err) => err.into_response(),
            Self::Action(err) => err.into_http_response(),
        }
    }
}

fn verify_optional_pkg_if_match(
    headers: &HeaderMap,
    expected_generation: i64,
) -> Result<(), UpdatesActionError> {
    let Some(raw) = headers.get(header::IF_MATCH) else {
        return Ok(());
    };
    let s = raw
        .to_str()
        .map_err(|_| {
            UpdatesActionError::simple(
                StatusCode::BAD_REQUEST,
                "updates.invalid_request",
                "The If-Match header must use valid UTF-8.",
            )
        })?
        .trim()
        .trim_matches('"');
    let parsed = s
        .strip_prefix("pkg-")
        .and_then(|num| num.parse::<i64>().ok())
        .ok_or_else(|| {
            UpdatesActionError::simple(
                StatusCode::BAD_REQUEST,
                "updates.invalid_request",
                "The If-Match header must use the \"pkg-<N>\" format.",
            )
        })?;
    if parsed != expected_generation {
        return Err(UpdatesActionError::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Package installation generation mismatched the If-Match header.",
        ));
    }
    Ok(())
}

pub async fn updates_status_get(
    State(state): State<AppState>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<UpdatesStatusQuery>,
) -> Result<Response, UpdatesRouteError> {
    let _admin = require_admin(&headers, &state.db).await?;

    let (feed_snap, degraded_error) = if query.refresh {
        match state
            .updates_service
            .get_or_refresh_feed(&state.db, &state.coordinator, true)
            .await
        {
            Ok(snap) => (Some(snap), None),
            Err(e) if query.include_status => (None, Some(e.code().into())),
            Err(e) => return Err(e.into()),
        }
    } else {
        let cached = state.updates_service.cached_snapshot().await;
        if let Some(ref snap) = cached
            && !snap.stale
        {
            (cached, None)
        } else {
            let policy = load_updates_policy(&state.db).await?;
            if policy.check_enabled
                && !state.updates_service.is_safe_mode()
                && !state.updates_service.is_disabled()
            {
                match state
                    .updates_service
                    .get_or_refresh_feed(&state.db, &state.coordinator, false)
                    .await
                {
                    Ok(snap) => (Some(snap), None),
                    Err(err) => (cached, Some(err.to_string())),
                }
            } else {
                (cached, None)
            }
        }
    };

    let status = build_updates_status(&state, feed_snap, degraded_error).await?;
    Ok((no_store_headers(None), Json(status)).into_response())
}

pub async fn updates_summary_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, UpdatesRouteError> {
    let _admin = require_admin(&headers, &state.db).await?;
    let summary = build_updates_summary(&state).await?;
    Ok((no_store_headers(None), Json(summary)).into_response())
}

pub async fn updates_policy_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    HostJson(input): HostJson<PutUpdatesPolicyRequest>,
) -> Result<Response, UpdatesRouteError> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    if state.updates_service.is_safe_mode() {
        return Err(UpdatesActionError::simple(
            StatusCode::SERVICE_UNAVAILABLE,
            "updates.disabled_or_safe_mode",
            "Official update policy cannot be modified in Safe Mode.",
        )
        .into());
    }
    if input.schema_version != UPDATES_SCHEMA_VERSION {
        return Err(UpdatesActionError::simple(
            StatusCode::BAD_REQUEST,
            "updates.invalid_request",
            "Unsupported updates policy schema_version.",
        )
        .into());
    }
    let next_policy = UpdatesPolicyV1 {
        schema_version: UPDATES_SCHEMA_VERSION,
        check_enabled: input.check_enabled,
        auto_update_packages: input.auto_update_packages,
    };
    let saved =
        opendash_engine::updates::inventory::save(&state, input.policy_guard, next_policy).await?;
    let ip_address = Some(extract_client_ip(&headers, connect_info.as_ref()).to_string());
    let meta_json = serde_json::json!({
        "check_enabled": saved.check_enabled,
        "auto_update_packages_count": saved.auto_update_packages.len(),
    })
    .to_string();
    write_updates_activity_log(
        &state,
        Some(&admin),
        ip_address,
        "updates.policy_updated",
        "updates",
        Some("policy"),
        Some("Official Update Center policy"),
        "ok",
        200,
        Some(meta_json),
    )
    .await;
    Ok((no_store_headers(None), Json(saved)).into_response())
}

pub async fn updates_apply_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    HostJson(req): HostJson<ApplyOfficialUpdateRequest>,
) -> Result<Response, UpdatesRouteError> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    verify_optional_pkg_if_match(&headers, req.expected_generation)?;
    let ip_address = Some(extract_client_ip(&headers, connect_info.as_ref()).to_string());
    let resp = apply_manual_update(&state, req, &admin, ip_address).await?;
    Ok((no_store_headers(None), Json(resp)).into_response())
}

pub async fn updates_rollback_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    HostJson(req): HostJson<RollbackOfficialUpdateRequest>,
) -> Result<Response, UpdatesRouteError> {
    let admin = require_admin_with_csrf(&headers, &state.db).await?;
    verify_optional_pkg_if_match(&headers, req.expected_generation)?;
    let ip_address = Some(extract_client_ip(&headers, connect_info.as_ref()).to_string());
    let resp = rollback_official_update(&state, req, &admin, ip_address).await?;
    Ok((no_store_headers(None), Json(resp)).into_response())
}
