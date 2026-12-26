use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Extension, Json,
    body::Bytes,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
};

const WEBHOOK_RATE_WINDOW: Duration = Duration::from_secs(60);
const WEBHOOK_RATE_LIMIT: usize = 30;
const WEBHOOK_DELIVERY_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const WEBHOOK_DELIVERY_MAX_ENTRIES: usize = 4096;
static WEBHOOK_RATE_MAP: LazyLock<Mutex<HashMap<String, VecDeque<Instant>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static WEBHOOK_DELIVERY_CACHE: LazyLock<Mutex<HashMap<(String, String), Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn check_and_record_delivery(site_scope: &str, headers: &HeaderMap) -> bool {
    let Some(delivery_id) = headers
        .get("x-github-delivery")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
    else {
        return false;
    };
    let Ok(mut map) = WEBHOOK_DELIVERY_CACHE.lock() else {
        return false;
    };
    let now = Instant::now();
    let key = (site_scope.to_owned(), delivery_id.to_owned());
    if let Some(&seen_at) = map.get(&key) {
        if now.duration_since(seen_at) < WEBHOOK_DELIVERY_TTL {
            return true;
        }
        map.remove(&key);
    }
    if map.len() >= WEBHOOK_DELIVERY_MAX_ENTRIES {
        map.retain(|_, &mut seen_at| now.duration_since(seen_at) < WEBHOOK_DELIVERY_TTL);
        if map.len() >= WEBHOOK_DELIVERY_MAX_ENTRIES
            && let Some(oldest_key) = map
                .iter()
                .min_by_key(|(_, seen_at)| **seen_at)
                .map(|(k, _)| k.clone())
        {
            map.remove(&oldest_key);
        }
    }
    map.insert(key, now);
    false
}

fn check_webhook_rate_limit(peer_ip: IpAddr) -> Result<(), ApiError> {
    let key = opendash_engine::contact::normalize_peer_ip(peer_ip);
    let Ok(mut map) = WEBHOOK_RATE_MAP.lock() else {
        return Ok(());
    };
    let now = Instant::now();
    let q = map.entry(key).or_default();
    while q
        .front()
        .is_some_and(|t| now.duration_since(*t) > WEBHOOK_RATE_WINDOW)
    {
        q.pop_front();
    }
    if q.len() >= WEBHOOK_RATE_LIMIT {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "GitHub webhook rate limit exceeded.".into(),
        ));
    }
    q.push_back(now);
    Ok(())
}

fn decode_hex_bytes(hex: &str) -> Option<Vec<u8>> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(32);
    for pair in trimmed.as_bytes().chunks_exact(2) {
        let s = std::str::from_utf8(pair).ok()?;
        out.push(u8::from_str_radix(s, 16).ok()?);
    }
    Some(out)
}

fn verify_github_webhook_signature(headers: &HeaderMap, body: &[u8]) -> Result<(), ApiError> {
    let Some(secret) = opendash_engine::config::env_hub_webhook_secret() else {
        return Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "GitHub webhook secret is not configured.".into(),
        ));
    };
    let raw_sig = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            ApiError(
                StatusCode::UNAUTHORIZED,
                "Missing X-Hub-Signature-256 header.".into(),
            )
        })?;
    let hex_part = raw_sig
        .strip_prefix("sha256=")
        .ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "Invalid signature format.".into()))?;
    let sig_bytes = decode_hex_bytes(hex_part).ok_or_else(|| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            "Malformed SHA-256 signature.".into(),
        )
    })?;
    if !opendash_engine::secrets::verify_hmac_sha256(secret.as_bytes(), body, &sig_bytes) {
        return Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "Invalid X-Hub-Signature-256.".into(),
        ));
    }
    Ok(())
}

pub async fn hub_github_webhook(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    if !opendash_engine::hub::is_hub_mode_enabled(&state).await? {
        return Err(ApiError::not_found(
            "Hub Publisher is not enabled on this site.",
        ));
    }
    let peer_ip = peer.map_or(
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        |Extension(ConnectInfo(addr))| addr.ip(),
    );
    check_webhook_rate_limit(peer_ip)?;
    verify_github_webhook_signature(&headers, &body)?;
    let site_scope = state
        .coordinator
        .paths()
        .site_root()
        .to_string_lossy()
        .into_owned();
    if check_and_record_delivery(&site_scope, &headers) {
        return Ok(
            Json(json!({ "ok": true, "ignored": true, "reason": "duplicate_delivery" }))
                .into_response(),
        );
    }

    let event = headers
        .get("x-github-event")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("ping");
    let payload: Value = serde_json::from_slice(&body)
        .map_err(|e| ApiError::bad_request(format!("Invalid GitHub webhook JSON payload: {e}")))?;
    if event == "ping" {
        return Ok(Json(json!({ "ok": true, "event": "ping" })).into_response());
    }

    let repo_str = payload
        .get("repository")
        .and_then(|r| {
            r.get("html_url")
                .and_then(Value::as_str)
                .or_else(|| r.get("full_name").and_then(Value::as_str))
        })
        .ok_or_else(|| ApiError::bad_request("Webhook payload missing repository identifier."))?;

    let (tag_ref, release_zip_url, is_branch_push): (String, Option<String>, bool) = match event {
        "release" => {
            let action = payload.get("action").and_then(Value::as_str).unwrap_or("");
            if action != "published" {
                return Ok(Json(
                    json!({ "ok": true, "ignored": true, "reason": "non_published_release" }),
                )
                .into_response());
            }
            let release = payload
                .get("release")
                .ok_or_else(|| ApiError::bad_request("Release event missing release object."))?;
            let tag = release
                .get("tag_name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ApiError::bad_request("Release event missing tag_name."))?;
            let zip_asset = release
                .get("assets")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter().find_map(|a| {
                        let url = a
                            .get("browser_download_url")
                            .and_then(Value::as_str)?
                            .trim();
                        url.ends_with(".zip").then(|| url.to_owned())
                    })
                });
            (tag.to_owned(), zip_asset, false)
        }
        "push" => {
            if payload.get("deleted") == Some(&Value::Bool(true)) {
                return Ok(Json(
                    json!({ "ok": true, "ignored": true, "reason": "deleted_ref_push" }),
                )
                .into_response());
            }
            let ref_raw = payload.get("ref").and_then(Value::as_str).unwrap_or("");
            if let Some(tag) = ref_raw.strip_prefix("refs/tags/") {
                let trimmed = tag.trim();
                if trimmed.is_empty() {
                    return Ok(Json(
                        json!({ "ok": true, "ignored": true, "reason": "empty_tag_push" }),
                    )
                    .into_response());
                }
                (trimmed.to_owned(), None, false)
            } else if let Some(branch) = ref_raw.strip_prefix("refs/heads/") {
                let trimmed = branch.trim();
                if trimmed.is_empty() {
                    return Ok(Json(
                        json!({ "ok": true, "ignored": true, "reason": "empty_branch_push" }),
                    )
                    .into_response());
                }
                (trimmed.to_owned(), None, true)
            } else {
                return Ok(Json(
                    json!({ "ok": true, "ignored": true, "reason": "unsupported_ref_push" }),
                )
                .into_response());
            }
        }
        _ => {
            return Ok(Json(json!({ "ok": true, "ignored": true, "event": event })).into_response());
        }
    };

    let _lease = state.coordinator.admit_mutation()?;
    let peer_str = opendash_engine::contact::normalize_peer_ip(peer_ip);
    let allow_loopback = opendash_engine::updates::allow_updates_loopback(&state.runtime_config);
    let updated = opendash_engine::storage::hub::apply_github_webhook_event(
        &state.db,
        repo_str,
        &tag_ref,
        release_zip_url.as_deref(),
        is_branch_push,
        Some(&peer_str),
        event,
        allow_loopback,
    )
    .await?;
    if updated > 0 {
        state.hooks.notify_hub_sync_dirty();
    }

    Ok(Json(json!({
        "ok": true,
        "event": event,
        "tag_ref": tag_ref,
        "updated_entries": updated,
    }))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_replay_cache_deduplicates_per_site() {
        let mut h = HeaderMap::new();
        h.insert("x-github-delivery", "deliv-unit-1".parse().unwrap());
        assert!(!check_and_record_delivery("site-a", &h));
        assert!(check_and_record_delivery("site-a", &h));
        assert!(!check_and_record_delivery("site-b", &h));
        assert!(!check_and_record_delivery("site-a", &HeaderMap::new()));
    }
}
