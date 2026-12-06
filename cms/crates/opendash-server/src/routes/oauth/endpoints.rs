use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Extension, Form, Json, Router,
    extract::{ConnectInfo, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use opendash_core::api_auth::{ApiScope, oauth_supported_scopes};
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::{
    app::AppState,
    auth::{generate_random_token, hash_token},
    operations::AdmittedMutation,
    routes::contact::ExpectedListenerOrigin,
    storage::oauth::{
        consume_auth_code_and_issue_tokens, find_active_oauth_client, register_oauth_client,
        revoke_token_by_hash, rotate_refresh_token,
    },
};

use super::{effective_issuer, parse_and_validate_scopes, peer_ip_string};

const DCR_RATE_LIMIT_PER_HOUR: usize = 10;
const DCR_RATE_LIMIT_MAX_IPS: usize = 512;

static DCR_RATE_LIMITS: LazyLock<Mutex<HashMap<String, VecDeque<Instant>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/oauth/register", post(dcr_register))
        .route("/oauth/authorize", get(authorize_redirect))
        .route("/oauth/token", post(token_exchange))
        .route("/oauth/revoke", post(revoke_token))
}

fn check_dcr_rate_limit(ip: &str) -> Result<(), Response> {
    let Ok(mut map) = DCR_RATE_LIMITS.lock() else {
        return Ok(());
    };
    let now = Instant::now();
    let window = Duration::from_secs(3600);
    if map.len() > DCR_RATE_LIMIT_MAX_IPS {
        map.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < window));
    }
    let q = map.entry(ip.to_owned()).or_default();
    while q.front().is_some_and(|t| now.duration_since(*t) > window) {
        q.pop_front();
    }
    if q.len() >= DCR_RATE_LIMIT_PER_HOUR {
        return Err(oauth_error(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_requests",
            "DCR rate limit exceeded (10 registrations/hour).",
        ));
    }
    q.push_back(now);
    Ok(())
}

fn oauth_error(status: StatusCode, code: &str, desc: &str) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "error": code,
            "error_description": desc,
        })),
    )
        .into_response()
}

pub(super) fn is_valid_redirect_uri(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    if url.fragment().is_some() || raw.contains('*') {
        return false;
    }
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(
            url.host_str(),
            Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
        ),
        _ => false,
    }
}

pub(super) fn is_valid_pkce_challenge(ch: &str) -> bool {
    (43..=128).contains(&ch.len())
        && ch
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Deserialize)]
struct DcrRequest {
    client_name: Option<String>,
    redirect_uris: Option<Vec<String>>,
    token_endpoint_auth_method: Option<String>,
    grant_types: Option<Vec<String>>,
    scope: Option<String>,
}

async fn dcr_register(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(input): Json<DcrRequest>,
) -> Response {
    let ip = peer_ip_string(peer.as_ref());
    if let Err(resp) = check_dcr_rate_limit(&ip) {
        return resp;
    }
    let client_name = input
        .client_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 120)
        .unwrap_or("MCP Client");
    let Some(redirect_uris) = input
        .redirect_uris
        .filter(|v| !v.is_empty() && v.len() <= 8)
    else {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_redirect_uri",
            "redirect_uris must be a non-empty array (max 8).",
        );
    };
    for uri in &redirect_uris {
        if !is_valid_redirect_uri(uri) {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_redirect_uri",
                "redirect_uri must be https:// or loopback http:// without fragments or wildcards.",
            );
        }
    }
    let auth_method = input
        .token_endpoint_auth_method
        .as_deref()
        .unwrap_or("none");
    if !matches!(
        auth_method,
        "none" | "client_secret_post" | "client_secret_basic"
    ) {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "Unsupported token_endpoint_auth_method.",
        );
    }
    let grant_types = input
        .grant_types
        .unwrap_or_else(|| vec!["authorization_code".to_owned(), "refresh_token".to_owned()]);
    let scopes: Vec<String> = match input.scope.as_deref() {
        Some(s) => match parse_and_validate_scopes(Some(s)) {
            Ok(list) => list.into_iter().map(|sc| sc.as_str().to_owned()).collect(),
            Err(msg) => return oauth_error(StatusCode::BAD_REQUEST, "invalid_scope", msg),
        },
        None => oauth_supported_scopes()
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
    };

    let client_id = format!("od_cid_{}", &generate_random_token()[..24]);
    let raw_secret = if auth_method == "none" {
        None
    } else {
        Some(format!("od_cs_{}", generate_random_token()))
    };
    let secret_hash = raw_secret.as_deref().map(hash_token);

    match register_oauth_client(
        &state.db,
        &client_id,
        client_name,
        &redirect_uris,
        auth_method,
        secret_hash.as_deref(),
        &grant_types,
        &scopes,
        Some(&ip),
    )
    .await
    {
        Ok(rec) => {
            let mut body = json!({
                "client_id": rec.client_id,
                "client_name": rec.client_name,
                "redirect_uris": rec.redirect_uris,
                "token_endpoint_auth_method": rec.token_endpoint_auth_method,
                "grant_types": rec.grant_types,
                "scope": rec.scopes.join(" "),
            });
            if let Some(sec) = raw_secret {
                body["client_secret"] = Value::String(sec);
                body["client_secret_expires_at"] = json!(0);
            }
            (StatusCode::CREATED, Json(body)).into_response()
        }
        Err(err) => oauth_error(err.0, "invalid_client_metadata", &err.1),
    }
}

#[derive(Deserialize)]
struct AuthorizeQuery {
    client_id: String,
    redirect_uri: String,
    response_type: String,
    code_challenge: String,
    code_challenge_method: Option<String>,
    scope: Option<String>,
    state: Option<String>,
    resource: Option<String>,
}

async fn authorize_redirect(
    State(state): State<AppState>,
    Extension(expected): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
    Query(q): Query<AuthorizeQuery>,
) -> Response {
    if q.response_type != "code" {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "unsupported_response_type",
            "response_type must be code.",
        );
    }
    if q.code_challenge_method.as_deref() != Some("S256")
        || !is_valid_pkce_challenge(&q.code_challenge)
    {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "code_challenge_method=S256 and valid code_challenge are required.",
        );
    }
    let Ok(Some(client)) = find_active_oauth_client(&state.db, q.client_id.trim()).await else {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_client",
            "Unknown client_id.",
        );
    };
    if !client.redirect_uris.iter().any(|u| u == &q.redirect_uri) {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_redirect_uri",
            "redirect_uri does not match registered client.",
        );
    }
    let scopes = match parse_and_validate_scopes(q.scope.as_deref()) {
        Ok(s) => s,
        Err(msg) => return oauth_error(StatusCode::BAD_REQUEST, "invalid_scope", msg),
    };
    for s in &scopes {
        if !client.scopes.iter().any(|cs| cs == s.as_str()) {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_scope",
                "Requested scope exceeds client registration.",
            );
        }
    }
    if let Some(res) = q.resource.as_deref() {
        let issuer = effective_issuer(&state, &expected, &headers);
        let expected_res = format!("{issuer}/mcp");
        if res != expected_res {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_target",
                "resource does not match /mcp endpoint.",
            );
        }
    }

    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("client_id", &client.client_id);
    ser.append_pair("redirect_uri", &q.redirect_uri);
    ser.append_pair("code_challenge", &q.code_challenge);
    ser.append_pair(
        "scope",
        &scopes
            .iter()
            .map(ApiScope::as_str)
            .collect::<Vec<_>>()
            .join(" "),
    );
    if let Some(st) = q.state.as_deref() {
        ser.append_pair("state", st);
    }
    if let Some(res) = q.resource.as_deref() {
        ser.append_pair("resource", res);
    }
    let target = format!("/admin/#/oauth/authorize?{}", ser.finish());
    Redirect::temporary(&target).into_response()
}

#[derive(Deserialize)]
struct TokenForm {
    grant_type: String,
    code: Option<String>,
    redirect_uri: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    resource: Option<String>,
}

fn extract_basic_client_creds(headers: &HeaderMap) -> Option<(String, String)> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let b64 = raw.strip_prefix("Basic ")?.trim();
    let decoded = base64_decode_standard(b64)?;
    let text = String::from_utf8(decoded).ok()?;
    let (id, sec) = text.split_once(':')?;
    Some((id.to_owned(), sec.to_owned()))
}

fn base64_decode_standard(input: &str) -> Option<Vec<u8>> {
    let clean = input.trim_end_matches('=');
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for b in clean.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

async fn token_exchange(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Extension(expected): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
    Form(form): Form<TokenForm>,
) -> Response {
    let basic = extract_basic_client_creds(&headers);
    let client_id = form
        .client_id
        .as_deref()
        .or_else(|| basic.as_ref().map(|(id, _)| id.as_str()))
        .map(str::trim)
        .unwrap_or("");
    let client_secret = form
        .client_secret
        .as_deref()
        .or_else(|| basic.as_ref().map(|(_, sec)| sec.as_str()));

    if client_id.is_empty() {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "client_id is required.",
        );
    }
    if let Some(res) = form.resource.as_deref() {
        let issuer = effective_issuer(&state, &expected, &headers);
        if res != format!("{issuer}/mcp") {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_target",
                "Invalid resource.",
            );
        }
    }

    match form.grant_type.as_str() {
        "authorization_code" => {
            let (Some(code), Some(redirect_uri), Some(verifier)) = (
                form.code.as_deref(),
                form.redirect_uri.as_deref(),
                form.code_verifier.as_deref(),
            ) else {
                return oauth_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "code, redirect_uri, and code_verifier are required.",
                );
            };
            let code_hash = hash_token(code);
            match consume_auth_code_and_issue_tokens(
                &state.db,
                &code_hash,
                client_id,
                redirect_uri,
                verifier,
                form.resource.as_deref(),
                client_secret,
            )
            .await
            {
                Ok(pair) => ([(header::CACHE_CONTROL, "no-store")], Json(pair)).into_response(),
                Err(err) => {
                    if err.0 == StatusCode::FORBIDDEN && err.1.starts_with("mfa_setup_required:") {
                        oauth_error(StatusCode::FORBIDDEN, "mfa_setup_required", &err.1)
                    } else {
                        oauth_error(StatusCode::BAD_REQUEST, "invalid_grant", &err.1)
                    }
                }
            }
        }
        "refresh_token" => {
            let Some(rt) = form.refresh_token.as_deref() else {
                return oauth_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "refresh_token is required.",
                );
            };
            let rt_hash = hash_token(rt);
            match rotate_refresh_token(&state.db, &rt_hash, client_id, client_secret).await {
                Ok(pair) => ([(header::CACHE_CONTROL, "no-store")], Json(pair)).into_response(),
                Err(err) => {
                    if err.0 == StatusCode::FORBIDDEN && err.1.starts_with("mfa_setup_required:") {
                        oauth_error(StatusCode::FORBIDDEN, "mfa_setup_required", &err.1)
                    } else {
                        oauth_error(StatusCode::BAD_REQUEST, "invalid_grant", &err.1)
                    }
                }
            }
        }
        _ => oauth_error(
            StatusCode::BAD_REQUEST,
            "unsupported_grant_type",
            "Only authorization_code and refresh_token are supported.",
        ),
    }
}

#[derive(Deserialize)]
struct RevokeForm {
    token: String,
}

async fn revoke_token(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    Form(form): Form<RevokeForm>,
) -> Response {
    let token_hash = hash_token(form.token.trim());
    let _ = revoke_token_by_hash(&state.db, &token_hash).await;
    StatusCode::OK.into_response()
}
