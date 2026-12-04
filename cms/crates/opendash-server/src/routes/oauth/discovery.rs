use axum::{
    Extension, Json, Router,
    extract::State,
    http::{HeaderMap, header},
    response::IntoResponse,
    routing::get,
};
use opendash_core::api_auth::oauth_supported_scopes;
use serde_json::json;

use crate::{app::AppState, routes::contact::ExpectedListenerOrigin};

use super::effective_issuer;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/.well-known/oauth-protected-resource",
            get(protected_resource_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(authorization_server_metadata),
        )
}

async fn protected_resource_metadata(
    State(state): State<AppState>,
    Extension(expected): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let issuer = effective_issuer(&state, &expected, &headers);
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "resource": format!("{issuer}/mcp"),
            "authorization_servers": [issuer],
            "scopes_supported": oauth_supported_scopes(),
            "bearer_methods_supported": ["header"],
        })),
    )
}

async fn authorization_server_metadata(
    State(state): State<AppState>,
    Extension(expected): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let issuer = effective_issuer(&state, &expected, &headers);
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "issuer": issuer,
            "authorization_endpoint": format!("{issuer}/oauth/authorize"),
            "token_endpoint": format!("{issuer}/oauth/token"),
            "registration_endpoint": format!("{issuer}/oauth/register"),
            "revocation_endpoint": format!("{issuer}/oauth/revoke"),
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["none", "client_secret_post", "client_secret_basic"],
            "scopes_supported": oauth_supported_scopes(),
        })),
    )
}
