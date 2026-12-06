use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Extension, Json,
    extract::ConnectInfo,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

pub const RATE_LIMIT_MAX_BUCKETS: usize = 4096;
pub const AUTH_WINDOW: Duration = Duration::from_secs(15 * 60);

struct RateBucket {
    timestamps: VecDeque<Instant>,
    window: Duration,
    last_seen: Instant,
}

impl RateBucket {
    fn prune(&mut self, now: Instant) {
        while let Some(&front) = self.timestamps.front() {
            if now.duration_since(front) >= self.window {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct AuthRateLimiter {
    buckets: Arc<Mutex<HashMap<String, RateBucket>>>,
}

impl AuthRateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure_capacity(guard: &mut HashMap<String, RateBucket>, key: &str, now: Instant) {
        if guard.len() < RATE_LIMIT_MAX_BUCKETS || guard.contains_key(key) {
            return;
        }
        guard.retain(|_, bucket| {
            bucket.prune(now);
            !bucket.timestamps.is_empty()
        });
        while guard.len() >= RATE_LIMIT_MAX_BUCKETS {
            let Some(evict_key) = guard
                .iter()
                .min_by_key(|(_, bucket)| bucket.last_seen)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            guard.remove(&evict_key);
        }
    }

    pub fn check_only(&self, key: &str, window: Duration, max_requests: usize) -> Result<(), u64> {
        let now = Instant::now();
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let Some(bucket) = guard.get_mut(key) else {
            return Ok(());
        };
        bucket.window = window;
        bucket.prune(now);
        if bucket.timestamps.len() >= max_requests {
            let retry_after = bucket
                .timestamps
                .front()
                .map(|&oldest| {
                    window
                        .saturating_sub(now.duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return Err(retry_after);
        }
        if bucket.timestamps.is_empty() {
            guard.remove(key);
        }
        Ok(())
    }

    pub fn record_hit(&self, key: &str, window: Duration) {
        let now = Instant::now();
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        Self::ensure_capacity(&mut guard, key, now);
        let bucket = guard
            .entry(key.to_owned())
            .or_insert_with(|| RateBucket {
                timestamps: VecDeque::new(),
                window,
                last_seen: now,
            });
        bucket.window = window;
        bucket.prune(now);
        bucket.timestamps.push_back(now);
        bucket.last_seen = now;
    }

    pub fn check_and_record(
        &self,
        key: &str,
        window: Duration,
        max_requests: usize,
    ) -> Result<(), u64> {
        let now = Instant::now();
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        Self::ensure_capacity(&mut guard, key, now);
        let bucket = guard
            .entry(key.to_owned())
            .or_insert_with(|| RateBucket {
                timestamps: VecDeque::new(),
                window,
                last_seen: now,
            });
        bucket.window = window;
        bucket.prune(now);
        bucket.last_seen = now;
        if bucket.timestamps.len() >= max_requests {
            let retry_after = bucket
                .timestamps
                .front()
                .map(|&oldest| {
                    window
                        .saturating_sub(now.duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return Err(retry_after);
        }
        bucket.timestamps.push_back(now);
        Ok(())
    }

    pub fn clear_key(&self, key: &str) {
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(key);
    }
}

fn canonicalize_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    }
}

/// Extract client IP using only `ConnectInfo` for non-loopback peers.
/// Forwarded headers are consulted only when the socket peer is loopback,
/// selecting the rightmost non-loopback valid IP hop in `X-Forwarded-For`
/// or valid `X-Real-IP`.
pub fn extract_client_ip(
    headers: &HeaderMap,
    connect_info: Option<&Extension<ConnectInfo<SocketAddr>>>,
) -> IpAddr {
    let peer = connect_info
        .map(|Extension(ConnectInfo(addr))| canonicalize_ip(addr.ip()))
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

    if !peer.is_loopback() {
        return peer;
    }

    if let Some(xff) = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
    {
        for raw_hop in xff.rsplit(',') {
            let trimmed = raw_hop.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(parsed) = trimmed.parse::<IpAddr>() {
                let canon = canonicalize_ip(parsed);
                if !canon.is_loopback() {
                    return canon;
                }
            }
        }
    }

    if let Some(real_ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok())
        && let Ok(parsed) = real_ip.trim().parse::<IpAddr>()
    {
        let canon = canonicalize_ip(parsed);
        if !canon.is_loopback() {
            return canon;
        }
    }

    peer
}

pub fn rate_limit_response(retry_after_secs: u64) -> Response {
    let mut resp = (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::CACHE_CONTROL, "no-store".to_owned())],
        Json(json!({
            "code": "rate_limited",
            "message": "Too many requests; please try again later.",
            "retry_after_secs": retry_after_secs
        })),
    )
        .into_response();
    if let Ok(val) = HeaderValue::from_str(&retry_after_secs.to_string()) {
        resp.headers_mut().insert(header::RETRY_AFTER, val);
    }
    resp
}
