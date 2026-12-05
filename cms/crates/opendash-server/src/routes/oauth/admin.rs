use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post},
};
use opendash_core::api_auth::ApiScope;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::{
    app::AppState,
    auth::{generate_random_token, hash_token, require_admin, require_admin_with_csrf},
    error::{ApiError, ApiResult},
    operations::AdmittedMutation,
    routes::contact::ExpectedListenerOrigin,
    storage::oauth::{
        create_auth_code, find_active_oauth_client, list_oauth_clients, revoke_oauth_client,
    },
};

use super::{effective_issuer, endpoints::is_valid_pkce_challenge, parse_and_validate_scopes};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/oauth/authorize/context", get(authorize_context))
        .route(
            "/api/admin/oauth/authorize/decision",
            post(authorize_decision),
        )
        .route("/api/admin/oauth/clients", get(clients_list))
        .route(
            "/api/admin/oauth/clients/{client_id}",
            delete(client_revoke),
        )
}

#[derive(Deserialize)]
struct ContextQuery {
    client_id: String,
    redirect_uri: String,
    code_challenge: String,
    scope: Option<String>,
    state: Option<String>,
    resource: Option<String>,
}

async fn authorize_context(
    State(state): State<AppState>,
    Extension(expected): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
    Query(q): Query<ContextQuery>,
) -> ApiResult<Json<Value>> {
    require_admin(&headers, &state.db).await?;
    let client = find_active_oauth_client(&state.db, q.client_id.trim())
        .await?
        .ok_or_else(|| {
            ApiError::bad_request("The OAuth client does not exist or has been revoked.")
        })?;
    if !client.redirect_uris.iter().any(|u| u == &q.redirect_uri) {
        return Err(ApiError::bad_request(
            "The redirect_uri does not match the registered client.",
        ));
    }
    if !is_valid_pkce_challenge(&q.code_challenge) {
        return Err(ApiError::bad_request("Invalid PKCE S256 code_challenge."));
    }
    let scopes = parse_and_validate_scopes(q.scope.as_deref()).map_err(ApiError::bad_request)?;
    for s in &scopes {
        if !client.scopes.iter().any(|cs| cs == s.as_str()) {
            return Err(ApiError::bad_request(
                "Requested scopes exceed the client's registered scopes.",
            ));
        }
    }
    if let Some(res) = q.resource.as_deref() {
        let issuer = effective_issuer(&state, &expected, &headers);
        if res != format!("{issuer}/mcp") {
            return Err(ApiError::bad_request("The resource does not match /mcp."));
        }
    }
    let redirect_origin = Url::parse(&q.redirect_uri)
        .ok()
        .and_then(|u| u.host_str().map(|h| format!("{}://{h}", u.scheme())))
        .unwrap_or_else(|| q.redirect_uri.clone());

    Ok(Json(json!({
        "client_id": client.client_id,
        "client_name": client.client_name,
        "redirect_uri": q.redirect_uri,
        "redirect_origin": redirect_origin,
        "scopes": scopes.iter().map(ApiScope::as_str).collect::<Vec<_>>(),
        "state": q.state,
        "code_challenge": q.code_challenge,
        "resource": q.resource,
        "high_risk_theme_code": scopes.contains(&ApiScope::ThemeCodeWrite),
        "high_risk_plugin_code": scopes.contains(&ApiScope::PluginCodeWrite),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecisionBody {
    client_id: String,
    redirect_uri: String,
    code_challenge: String,
    scopes: Vec<String>,
    state: Option<String>,
    resource: Option<String>,
    approve: bool,
}

async fn authorize_decision(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(expected): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
    Json(input): Json<DecisionBody>,
) -> ApiResult<Json<Value>> {
    let session = require_admin_with_csrf(&headers, &state.db).await?;
    let client = find_active_oauth_client(&state.db, input.client_id.trim())
        .await?
        .ok_or_else(|| {
            ApiError::bad_request("The OAuth client does not exist or has been revoked.")
        })?;
    if !client
        .redirect_uris
        .iter()
        .any(|u| u == &input.redirect_uri)
    {
        return Err(ApiError::bad_request(
            "The redirect_uri does not match the registered client.",
        ));
    }
    if !is_valid_pkce_challenge(&input.code_challenge) {
        return Err(ApiError::bad_request("Invalid PKCE S256 code_challenge."));
    }
    if let Some(res) = input.resource.as_deref() {
        let issuer = effective_issuer(&state, &expected, &headers);
        if res != format!("{issuer}/mcp") {
            return Err(ApiError::bad_request("The resource does not match /mcp."));
        }
    }

    let joined_scopes = input.scopes.join(" ");
    let parsed_scopes =
        parse_and_validate_scopes(Some(&joined_scopes)).map_err(ApiError::bad_request)?;
    for s in &parsed_scopes {
        if !client.scopes.iter().any(|cs| cs == s.as_str()) {
            return Err(ApiError::bad_request(
                "Requested scopes exceed the client's registered scopes.",
            ));
        }
    }

    let mut url = Url::parse(&input.redirect_uri)
        .map_err(|_| ApiError::bad_request("Invalid redirect_uri."))?;
    if !input.approve {
        url.query_pairs_mut().append_pair("error", "access_denied");
        if let Some(st) = input.state.as_deref() {
            url.query_pairs_mut().append_pair("state", st);
        }
        return Ok(Json(json!({ "redirect_to": url.to_string() })));
    }

    let raw_code = format!("od_oac_{}", generate_random_token());
    let code_hash = hash_token(&raw_code);
    create_auth_code(
        &state.db,
        &code_hash,
        &client.client_id,
        session.user.id,
        &input.redirect_uri,
        &parsed_scopes,
        &input.code_challenge,
        input.resource.as_deref(),
    )
    .await?;

    url.query_pairs_mut().append_pair("code", &raw_code);
    if let Some(st) = input.state.as_deref() {
        url.query_pairs_mut().append_pair("state", st);
    }
    Ok(Json(json!({ "redirect_to": url.to_string() })))
}

async fn clients_list(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    require_admin(&headers, &state.db).await?;
    let clients = list_oauth_clients(&state.db).await?;
    Ok(Json(json!({ "items": clients })))
}

async fn client_revoke(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(client_id): Path<String>,
) -> ApiResult<StatusCode> {
    require_admin_with_csrf(&headers, &state.db).await?;
    let revoked = revoke_oauth_client(&state.db, client_id.trim()).await?;
    if revoked {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found("Active OAuth client not found."))
    }
}
