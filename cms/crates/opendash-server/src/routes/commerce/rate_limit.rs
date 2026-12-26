use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Extension,
    extract::ConnectInfo,
    http::{HeaderMap, header},
};

use crate::{
    app::AppState,
    error::{ApiError, ApiResult},
};

const MAX_BUCKETS: usize = 4096;

#[derive(Clone, Default)]
pub struct CommerceRateLimiter {
    buckets: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
    guest_resv_carts: Arc<Mutex<HashMap<String, HashMap<String, Instant>>>>,
}

impl CommerceRateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_and_track_guest_reservation_cart(
        &self,
        peer_ip: &str,
        cart_token_hash: &str,
        max_distinct_carts: usize,
        ttl: Duration,
    ) -> Result<(), u64> {
        let now = Instant::now();
        let mut guard = self
            .guest_resv_carts
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_BUCKETS && !guard.contains_key(peer_ip) {
            guard.retain(|_, carts| {
                carts.retain(|_, ts| now.duration_since(*ts) < ttl);
                !carts.is_empty()
            });
            if guard.len() >= MAX_BUCKETS
                && let Some(evict_key) = guard.keys().next().cloned()
            {
                guard.remove(&evict_key);
            }
        }
        let carts = guard.entry(peer_ip.to_owned()).or_default();
        carts.retain(|_, ts| now.duration_since(*ts) < ttl);
        if let Some(ts) = carts.get_mut(cart_token_hash) {
            *ts = now;
            return Ok(());
        }
        if carts.len() >= max_distinct_carts {
            let oldest = carts.values().copied().min().unwrap_or(now);
            let retry_after = ttl
                .saturating_sub(now.duration_since(oldest))
                .as_secs()
                .max(1);
            return Err(retry_after);
        }
        carts.insert(cart_token_hash.to_owned(), now);
        Ok(())
    }

    pub fn release_guest_reservation_cart(&self, peer_ip: &str, cart_token_hash: &str) {
        let mut guard = self
            .guest_resv_carts
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(carts) = guard.get_mut(peer_ip) {
            carts.remove(cart_token_hash);
            if carts.is_empty() {
                guard.remove(peer_ip);
            }
        }
    }

    pub fn check_and_record(
        &self,
        key: &str,
        max_requests: usize,
        window: Duration,
    ) -> Result<(), u64> {
        let now = Instant::now();
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_BUCKETS && !guard.contains_key(key) {
            guard.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < window));
            if guard.len() >= MAX_BUCKETS
                && let Some(evict_key) = guard.keys().next().cloned()
            {
                guard.remove(&evict_key);
            }
        }
        let q = guard.entry(key.to_owned()).or_default();
        while q.front().is_some_and(|t| now.duration_since(*t) >= window) {
            q.pop_front();
        }
        if q.len() >= max_requests {
            let oldest = q.front().copied().unwrap_or(now);
            let retry_after = window
                .saturating_sub(now.duration_since(oldest))
                .as_secs()
                .max(1);
            return Err(retry_after);
        }
        q.push_back(now);
        Ok(())
    }
}

pub(crate) fn peer_ip_key(connect_info: Option<&Extension<ConnectInfo<SocketAddr>>>) -> String {
    let ip = connect_info
        .map(|Extension(ConnectInfo(addr))| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    crate::contact::normalize_peer_ip(ip)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn admit_public_commerce_mutation(
    state: &AppState,
    rate_limiter: &CommerceRateLimiter,
    listener_origin: &str,
    runtime_cfg: Option<&Extension<crate::config::RuntimeConfigV1>>,
    connect_info: Option<&Extension<ConnectInfo<SocketAddr>>>,
    headers: &HeaderMap,
    bucket_scope: &str,
    max_requests: usize,
    window: Duration,
) -> ApiResult<crate::operations::MutationLease> {
    if !crate::storage::settings::is_commerce_enabled(&state.db).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    if state.recovery.is_safe_mode() {
        return Err(ApiError::service_unavailable(
            "safe_mode_active: Hệ thống đang ở chế độ an toàn; tạm dừng giao dịch công khai.",
        ));
    }
    let trusted_origin_match = runtime_cfg
        .and_then(|Extension(cfg)| cfg.trusted_origin_normalized())
        .is_some_and(|trusted| {
            headers
                .get(header::ORIGIN)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|o| o == trusted)
        });
    if !trusted_origin_match
        && !crate::routes::contact::check_strict_contact_origin(headers, &state.db, listener_origin)
            .await?
    {
        return Err(ApiError::forbidden("Invalid request origin."));
    }
    let rate_key = format!("commerce:{bucket_scope}:{}", peer_ip_key(connect_info));
    if let Err(_retry_after) = rate_limiter.check_and_record(&rate_key, max_requests, window) {
        return Err(ApiError::too_many_requests(
            "rate_limited: Thao tác quá nhanh, vui lòng thử lại sau.",
        ));
    }
    state
        .coordinator
        .admit_mutation()
        .map_err(|_| ApiError::service_unavailable("Máy chủ đang bận xử lý giao dịch khác."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_ip_scoping_isolates_per_order_lookup_buckets() {
        let limiter = CommerceRateLimiter::new();
        let peer_a = peer_ip_key(Some(&Extension(ConnectInfo(SocketAddr::from((
            [198, 51, 100, 10],
            1234,
        ))))));
        let peer_b = peer_ip_key(Some(&Extension(ConnectInfo(SocketAddr::from((
            [203, 0, 113, 20],
            5678,
        ))))));
        assert_ne!(peer_a, peer_b);

        let key_a = format!("lookup_ord:{peer_a}:OD-2026-000001");
        let key_b = format!("lookup_ord:{peer_b}:OD-2026-000001");
        for _ in 0..10 {
            assert!(
                limiter
                    .check_and_record(&key_a, 10, Duration::from_secs(300))
                    .is_ok()
            );
        }
        assert!(
            limiter
                .check_and_record(&key_a, 10, Duration::from_secs(300))
                .is_err()
        );
        assert!(
            limiter
                .check_and_record(&key_b, 10, Duration::from_secs(300))
                .is_ok()
        );
    }
}
