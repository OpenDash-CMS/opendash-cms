use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{generate_random_token, require_api_scope, require_api_scope_for_mutation},
    cloud_library::CloudLibraryService,
    routes::{cloud_library::resolve_cloud_service, contact::ExpectedListenerOrigin},
};

pub mod block_digest;
pub mod dispatch;
mod tool_catalog;
mod tools_commerce;
mod tools_contact;
mod tools_content;
mod tools_content_entries;
mod tools_design;
mod tools_plugin;
mod tools_plugin_ops;
mod tools_site;

const MAX_MCP_STANDARD_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_MCP_MEDIA_BODY_BYTES: usize = 12 * 1024 * 1024;
const MAX_MCP_SESSIONS: usize = 256;
const MCP_SESSION_TTL: Duration = Duration::from_secs(3600);
const RATE_LIMIT_PER_MIN: usize = 120;

struct McpSessionEntry {
    token_id: String,
    last_seen: Instant,
}

static MCP_SESSIONS: LazyLock<Mutex<HashMap<String, McpSessionEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static MCP_RATE_LIMITS: LazyLock<Mutex<HashMap<String, VecDeque<Instant>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/mcp",
        post(mcp_post)
            .get(mcp_get)
            .delete(mcp_delete)
            .layer(DefaultBodyLimit::max(MAX_MCP_MEDIA_BODY_BYTES)),
    )
}

fn has_json_content_type(headers: &HeaderMap) -> bool {
    let Some(raw) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let mime = raw
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime == "application/json" || (mime.starts_with("application/") && mime.ends_with("+json"))
}

fn is_large_mcp_tool_allowed(req: &Value) -> bool {
    if req.get("method").and_then(Value::as_str) != Some("tools/call") {
        return false;
    }
    matches!(
        req.get("params")
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str),
        Some("upload_media" | "blueprint_apply")
    )
}

fn validate_mcp_origin(
    headers: &HeaderMap,
    expected: &ExpectedListenerOrigin,
    state: &AppState,
) -> Result<(), Response> {
    if headers.get_all(header::ORIGIN).iter().count() > 1 {
        return Err((StatusCode::FORBIDDEN, "Multiple Origin headers.").into_response());
    }
    let Some(raw_hdr) = headers.get(header::ORIGIN) else {
        return Ok(());
    };
    let Ok(origin) = raw_hdr.to_str() else {
        return Err((StatusCode::FORBIDDEN, "Invalid Origin header.").into_response());
    };
    let clean = !origin.is_empty()
        && !origin.eq_ignore_ascii_case("null")
        && !origin.chars().any(|c| c.is_control() || c.is_whitespace())
        && !origin.contains('@');
    let trusted = state.runtime_config.trusted_origin_normalized();
    let allowed = origin == expected.0
        || trusted
            .as_deref()
            .is_some_and(|to| origin.eq_ignore_ascii_case(to));
    if !clean || !allowed {
        return Err((StatusCode::FORBIDDEN, "Origin not allowed on /mcp.").into_response());
    }
    Ok(())
}

fn check_rate_limit(token_id: &str) -> Result<(), Response> {
    let Ok(mut map) = MCP_RATE_LIMITS.lock() else {
        return Ok(());
    };
    let now = Instant::now();
    let window = Duration::from_secs(60);
    let q = map.entry(token_id.to_string()).or_default();
    while q.front().is_some_and(|t| now.duration_since(*t) > window) {
        q.pop_front();
    }
    if q.len() >= RATE_LIMIT_PER_MIN {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": {
                    "code": "rate_limited",
                    "message": "MCP rate limit exceeded (120 req/min)."
                }
            })),
        )
            .into_response());
    }
    q.push_back(now);
    Ok(())
}

fn create_session(token_id: &str) -> String {
    let sid = format!("mcp_{}", &generate_random_token()[..32]);
    if let Ok(mut map) = MCP_SESSIONS.lock() {
        let now = Instant::now();
        map.retain(|_, v| now.duration_since(v.last_seen) < MCP_SESSION_TTL);
        if map.len() >= MAX_MCP_SESSIONS
            && let Some(oldest_key) = map
                .iter()
                .min_by_key(|(_, v)| v.last_seen)
                .map(|(k, _)| k.clone())
        {
            map.remove(&oldest_key);
        }
        map.insert(
            sid.clone(),
            McpSessionEntry {
                token_id: token_id.to_string(),
                last_seen: now,
            },
        );
    }
    sid
}

fn verify_session(headers: &HeaderMap, token_id: &str) -> Result<Option<String>, Response> {
    let Some(sid) = headers
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(None);
    };
    let Ok(mut map) = MCP_SESSIONS.lock() else {
        return Ok(Some(sid.to_string()));
    };
    let now = Instant::now();
    map.retain(|_, v| now.duration_since(v.last_seen) < MCP_SESSION_TTL);
    match map.get_mut(sid) {
        Some(entry) => {
            if entry.token_id != token_id {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": { "code": "forbidden", "message": "MCP session belongs to another token." } })),
                )
                    .into_response());
            }
            entry.last_seen = now;
            Ok(Some(sid.to_string()))
        }
        None => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": { "code": "session_not_found", "message": "Unknown or expired Mcp-Session-Id." } })),
        )
            .into_response()),
    }
}

fn unauthorized_with_resource_metadata(
    state: &AppState,
    expected: &ExpectedListenerOrigin,
    headers: &HeaderMap,
    err: crate::error::ApiError,
) -> Response {
    let mut resp = err.into_response();
    if resp.status() == StatusCode::UNAUTHORIZED {
        let issuer = crate::routes::oauth::effective_issuer(state, expected, headers);
        let hdr_val =
            format!("Bearer resource_metadata=\"{issuer}/.well-known/oauth-protected-resource\"");
        if let Ok(val) = HeaderValue::from_str(&hdr_val) {
            resp.headers_mut().insert(header::WWW_AUTHENTICATE, val);
        }
    }
    resp
}

async fn mcp_post(
    State(state): State<AppState>,
    Extension(expected_origin): Extension<ExpectedListenerOrigin>,
    secrets: Option<Extension<crate::secrets::SecretStore>>,
    cloud_lib: Option<Extension<Arc<CloudLibraryService>>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    if let Err(resp) = validate_mcp_origin(&headers, &expected_origin, &state) {
        return resp;
    }
    let actor = match require_api_scope(&headers, &state.db, ApiScope::McpAccess).await {
        Ok(a) => a,
        Err(err) => {
            return unauthorized_with_resource_metadata(&state, &expected_origin, &headers, err);
        }
    };
    let token_key = actor.token_id.as_deref().unwrap_or("cookie");
    if let Err(resp) = check_rate_limit(token_key) {
        return resp;
    }
    if !has_json_content_type(&headers) {
        return (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Expected request with `Content-Type: application/json`",
        )
            .into_response();
    }
    let Json(req) = match Json::<Value>::from_bytes(&body) {
        Ok(v) => v,
        Err(err) => return err.into_response(),
    };
    if body.len() > MAX_MCP_STANDARD_BODY_BYTES && !is_large_mcp_tool_allowed(&req) {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({
                "error": {
                    "code": "payload_too_large",
                    "message": "MCP request body exceeds 4 MiB limit for this method."
                }
            })),
        )
            .into_response();
    }

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    if id.is_none() || method == "notifications/initialized" {
        return StatusCode::ACCEPTED.into_response();
    }
    let req_id = id.unwrap_or(Value::Null);

    let mut session_id = match verify_session(&headers, token_key) {
        Ok(s) => s,
        Err(resp) => return resp,
    };

    // Preserve existing scopes for old tools and resources.
    let discovery = match method {
        "tools/call" => match params["name"].as_str() {
            Some(
                "list_field_types"
                | "list_field_sets"
                | "get_field_type_schema"
                | "get_field_set_schema",
            ) => true,
            Some("schema_get") => matches!(
                params["arguments"]["kind"].as_str(),
                Some("field" | "field-set")
            ),
            _ => false,
        },
        "resources/read" => matches!(
            params["uri"].as_str(),
            Some("opendash://schemas/field" | "opendash://schemas/field-set")
        ),
        _ => false,
    };
    if discovery && let Err(err) = require_api_scope(&headers, &state.db, ApiScope::SiteRead).await
    {
        return err.into_response();
    }
    let resp_json = match method {
        "initialize" => {
            let new_sid = create_session(token_key);
            session_id = Some(new_sid);
            let proto = headers
                .get("mcp-protocol-version")
                .and_then(|v| v.to_str().ok())
                .filter(|v| *v == "2025-03-26" || *v == "2024-11-05")
                .unwrap_or("2025-03-26");
            json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": proto,
                    "capabilities": {
                        "tools": {},
                        "resources": {},
                        "prompts": {}
                    },
                    "serverInfo": {
                        "name": "opendash-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            })
        }
        "ping" => json!({ "jsonrpc": "2.0", "id": req_id, "result": {} }),
        "tools/list" => {
            let hub_mode = opendash_engine::hub::is_hub_mode_enabled(&state)
                .await
                .unwrap_or(false);
            json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": dispatch::list_http_tools_json(hub_mode)
            })
        }
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let secret_store = secrets.map(|Extension(s)| s).unwrap_or_else(|| {
                crate::secrets::SecretStore::new(state.coordinator.paths().smtp_secrets_dir())
            });
            let cloud_service = resolve_cloud_service(cloud_lib, &state);
            let res = dispatch::call_http_tool(
                &state,
                &headers,
                &actor,
                &secret_store,
                &cloud_service,
                name,
                &args,
            )
            .await;
            json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": res
            })
        }
        "resources/list" => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": dispatch::list_http_resources_json()
        }),
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            match dispatch::read_http_resource(&state, &headers, uri).await {
                Ok(res) => json!({ "jsonrpc": "2.0", "id": req_id, "result": res }),
                Err(msg) => json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": { "code": -32602, "message": msg }
                }),
            }
        }
        "prompts/list" => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": crate::mcp::prompts::list_prompts_json()
        }),
        "prompts/get" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match crate::mcp::prompts::get_prompt_json(name, &args) {
                Ok(res) => json!({ "jsonrpc": "2.0", "id": req_id, "result": res }),
                Err(msg) => json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": { "code": -32602, "message": msg }
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        }),
    };

    let negotiated_proto = headers
        .get("mcp-protocol-version")
        .and_then(|v| v.to_str().ok())
        .filter(|v| *v == "2025-03-26" || *v == "2024-11-05")
        .unwrap_or("2025-03-26")
        .to_owned();

    let mut response = Json(resp_json).into_response();
    if let Some(sid) = session_id
        && let Ok(val) = HeaderValue::from_str(&sid)
    {
        response.headers_mut().insert("mcp-session-id", val);
    }
    if let Ok(val) = HeaderValue::from_str(&negotiated_proto) {
        response.headers_mut().insert("mcp-protocol-version", val);
    }
    response
}

async fn mcp_get(
    State(state): State<AppState>,
    Extension(expected_origin): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = validate_mcp_origin(&headers, &expected_origin, &state) {
        return resp;
    }
    let actor = match require_api_scope(&headers, &state.db, ApiScope::McpAccess).await {
        Ok(a) => a,
        Err(err) => {
            return unauthorized_with_resource_metadata(&state, &expected_origin, &headers, err);
        }
    };
    let token_key = actor.token_id.as_deref().unwrap_or("cookie");
    if let Err(resp) = verify_session(&headers, token_key) {
        return resp;
    }
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        ": connected\n\n",
    )
        .into_response()
}

async fn mcp_delete(
    State(state): State<AppState>,
    Extension(expected_origin): Extension<ExpectedListenerOrigin>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = validate_mcp_origin(&headers, &expected_origin, &state) {
        return resp;
    }
    let actor = match require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::McpAccess,
    )
    .await
    {
        Ok(a) => a,
        Err(err) => {
            return unauthorized_with_resource_metadata(&state, &expected_origin, &headers, err);
        }
    };
    let token_key = actor.token_id.as_deref().unwrap_or("cookie");
    if let Some(sid) = headers.get("mcp-session-id").and_then(|v| v.to_str().ok())
        && let Ok(mut map) = MCP_SESSIONS.lock()
        && map.get(sid).is_some_and(|e| e.token_id == token_key)
    {
        map.remove(sid);
    }
    StatusCode::NO_CONTENT.into_response()
}

mod tools_hub;
mod tools_seo;
mod tools_theme;
mod tools_theme_lifecycle;
