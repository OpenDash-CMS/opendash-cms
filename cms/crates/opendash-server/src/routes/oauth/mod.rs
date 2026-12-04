use axum::{
    Router,
    extract::{ConnectInfo, State},
    http::HeaderMap,
};
use std::net::SocketAddr;

use crate::{app::AppState, routes::contact::ExpectedListenerOrigin};

pub mod admin;
pub mod discovery;
pub mod endpoints;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(discovery::router())
        .merge(endpoints::router())
        .merge(admin::router())
}

pub(super) fn effective_issuer(
    state: &AppState,
    expected: &ExpectedListenerOrigin,
    headers: &HeaderMap,
) -> String {
    if let Some(trusted) = state.runtime_config.trusted_origin_normalized() {
        return trusted.trim_end_matches('/').to_owned();
    }
    if let Some(host) = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|h| !h.is_empty() && !h.contains('/') && !h.contains('@'))
    {
        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|p| *p == "https" || *p == "http")
            .unwrap_or_else(|| {
                if expected.0.starts_with("https://") {
                    "https"
                } else {
                    "http"
                }
            });
        return format!("{proto}://{host}");
    }
    expected.0.trim_end_matches('/').to_owned()
}

pub(super) fn peer_ip_string(
    peer: Option<&axum::extract::Extension<ConnectInfo<SocketAddr>>>,
) -> String {
    peer.map(|p| p.0.0.ip().to_string())
        .unwrap_or_else(|| "unknown".to_owned())
}

pub(super) fn parse_and_validate_scopes(
    raw: Option<&str>,
) -> Result<Vec<opendash_core::api_auth::ApiScope>, &'static str> {
    let raw_str = raw.unwrap_or("site:read content:read mcp:access").trim();
    if raw_str.is_empty() {
        return Err("scope cannot be empty");
    }
    let mut out = Vec::new();
    for part in raw_str.split_whitespace() {
        let Some(scope) = opendash_core::api_auth::ApiScope::from_str(part) else {
            return Err("invalid_scope");
        };
        if scope == opendash_core::api_auth::ApiScope::LegacyAdmin {
            return Err("admin scope is forbidden for OAuth");
        }
        if !out.contains(&scope) {
            out.push(scope);
        }
    }
    if out.is_empty() {
        return Err("invalid_scope");
    }
    Ok(out)
}
