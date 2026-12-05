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
}

impl CommerceRateLimiter {
    pub fn new() -> Self {
        Self::default()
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
        && !crate::routes::contact::check_strict_contact_origin(
            headers,
            &state.db,
            listener_origin,
        )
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
