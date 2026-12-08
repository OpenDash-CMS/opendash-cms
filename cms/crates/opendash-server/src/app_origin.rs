use axum::{
    Extension, Router,
    extract::{ConnectInfo, Request},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::IntoResponse,
};
use std::net::SocketAddr;

use crate::{
    app::{AppState, HostOriginRejected},
    config::BindMode,
};

pub(crate) fn attach_host_origin_guards(
    router: Router<AppState>,
    expected_host: String,
    trusted_host: Option<String>,
    trusted_origin: Option<String>,
    trusted_is_https: bool,
    bind_mode: BindMode,
) -> Router<AppState> {
    let listener_origin = if bind_mode == BindMode::ContainerProxy {
        trusted_origin
            .clone()
            .unwrap_or_else(|| format!("http://{expected_host}"))
    } else {
        format!("http://{expected_host}")
    };
    router
        .layer(Extension(crate::routes::contact::ExpectedListenerOrigin(
            listener_origin,
        )))
        .layer(middleware::from_fn(move |request: Request, next: Next| {
            let (valid_host, origin_valid) = evaluate_host_and_origin(
                &request,
                &expected_host,
                trusted_host.as_deref(),
                trusted_origin.as_deref(),
                trusted_is_https,
                bind_mode,
            );
            async move {
                if !valid_host {
                    let mut response = StatusCode::BAD_REQUEST.into_response();
                    response.extensions_mut().insert(HostOriginRejected);
                    response
                } else if !origin_valid {
                    let mut response =
                        (StatusCode::FORBIDDEN, "Origin không hợp lệ.").into_response();
                    response.extensions_mut().insert(HostOriginRejected);
                    response
                } else {
                    next.run(request).await
                }
            }
        }))
}

fn evaluate_host_and_origin(
    request: &Request,
    expected_host: &str,
    trusted_host: Option<&str>,
    trusted_origin: Option<&str>,
    trusted_is_https: bool,
    bind_mode: BindMode,
) -> (bool, bool) {
    let is_health_get =
        *request.method() == axum::http::Method::GET && request.uri().path() == "/api/health";
    let is_loopback_peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .is_none_or(|ci| ci.0.ip().is_loopback());
    let allow_expected_host =
        bind_mode == BindMode::Loopback || (is_health_get && is_loopback_peer);

    let host_vals: Vec<&str> = request
        .headers()
        .get_all(header::HOST)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    let valid_host =
        host_vals.len() == 1 && request.headers().get_all(header::HOST).iter().count() == 1 && {
            let raw = host_vals[0];
            let clean = !raw.is_empty()
                && !raw.chars().any(|c| c.is_control() || c.is_whitespace())
                && !raw.contains('@')
                && !raw.contains('/');
            let normalized = if trusted_is_https {
                raw.strip_suffix(":443").unwrap_or(raw)
            } else {
                raw.strip_suffix(":80").unwrap_or(raw)
            };
            clean
                && ((allow_expected_host && raw == expected_host)
                    || trusted_host.is_some_and(|th| {
                        normalized.eq_ignore_ascii_case(th) || raw.eq_ignore_ascii_case(th)
                    }))
        };
    let is_mutation = matches!(
        *request.method(),
        axum::http::Method::POST
            | axum::http::Method::PUT
            | axum::http::Method::DELETE
            | axum::http::Method::PATCH
    );

    let has_session_cookie = request
        .headers()
        .get(header::COOKIE)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|c| {
            c.split(';')
                .filter_map(|p| p.trim().split_once('='))
                .any(|(k, _)| {
                    k == crate::auth::SESSION_COOKIE_NAME
                        || k == crate::storage::customers::CUSTOMER_SESSION_COOKIE_NAME
                })
        });
    let has_bearer_only = !has_session_cookie
        && request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .is_some_and(|v| v.starts_with("Bearer "));

    let mut origin_valid = request.headers().get_all(header::ORIGIN).iter().count() <= 1;
    let is_public_ext_mutation = is_mutation && request.uri().path().starts_with("/api/public/p/");
    let is_public_commerce_mutation =
        is_mutation && request.uri().path().starts_with("/api/public/commerce/");
    let is_customer_bootstrap = *request.method() == axum::http::Method::POST
        && matches!(
            request.uri().path(),
            "/api/customer/register" | "/api/customer/login"
        );
    let is_public_contact_submit = (*request.method() == axum::http::Method::POST
        && (request.uri().path().starts_with("/api/public/contact/")
            || request.uri().path() == "/api/public/hub/github-webhook"))
        || is_public_ext_mutation
        || is_public_commerce_mutation
        || is_customer_bootstrap;
    if origin_valid && is_mutation && !is_public_contact_submit {
        let expected_origin = format!("http://{expected_host}");
        let origin_present = request.headers().contains_key(header::ORIGIN);
        let origin_hdr = request
            .headers()
            .get(header::ORIGIN)
            .and_then(|h| h.to_str().ok());
        if origin_present && origin_hdr.is_none() {
            origin_valid = false;
        }
        if let Some(origin) = origin_hdr {
            let clean = !origin.is_empty()
                && !origin.eq_ignore_ascii_case("null")
                && !origin.chars().any(|c| c.is_control() || c.is_whitespace())
                && !origin.contains('@');
            let allow_expected_origin = bind_mode == BindMode::Loopback;
            let allowed = (allow_expected_origin && origin == expected_origin)
                || trusted_origin.is_some_and(|to| origin.eq_ignore_ascii_case(to));
            if !clean || !allowed {
                origin_valid = false;
            }
        } else if trusted_origin.is_some() {
            // Remote/proxy deployment: mandatory Origin header on cookie mutations; Bearer-only requests are exempt.
            if !has_bearer_only {
                origin_valid = false;
            }
        } else if bind_mode == BindMode::Loopback
            && let Some(referer) = request
                .headers()
                .get(header::REFERER)
                .and_then(|h| h.to_str().ok())
        {
            let ref_http = format!("http://{expected_host}/");
            if !referer.starts_with(&ref_http) && referer != expected_origin {
                origin_valid = false;
            }
        }
    }
    (valid_host, origin_valid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use std::net::{IpAddr, Ipv4Addr};

    fn make_req(
        method: &str,
        uri: &str,
        host: &str,
        origin: Option<&str>,
        peer_ip: Option<IpAddr>,
    ) -> Request {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, host);
        if let Some(org) = origin {
            builder = builder.header(header::ORIGIN, org);
        }
        let mut req = builder.body(Body::empty()).unwrap();
        if let Some(ip) = peer_ip {
            req.extensions_mut()
                .insert(ConnectInfo(SocketAddr::new(ip, 44444)));
        }
        req
    }

    #[test]
    fn container_proxy_scopes_loopback_host_strictly_to_loopback_health_get() {
        let expected = "127.0.0.1:18766";
        let th = Some("cms.example.com");
        let to = Some("https://cms.example.com");
        let loopback = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let bridge_peer = Some(IpAddr::V4(Ipv4Addr::new(172, 17, 0, 5)));

        assert_eq!(
            evaluate_host_and_origin(
                &make_req("GET", "/api/health", expected, None, loopback),
                expected,
                th,
                to,
                true,
                BindMode::ContainerProxy
            ),
            (true, true)
        );
        assert_eq!(
            evaluate_host_and_origin(
                &make_req("GET", "/api/health", expected, None, bridge_peer),
                expected,
                th,
                to,
                true,
                BindMode::ContainerProxy
            ),
            (false, true)
        );
        assert_eq!(
            evaluate_host_and_origin(
                &make_req(
                    "POST",
                    "/auth/setup",
                    expected,
                    Some("http://127.0.0.1:18766"),
                    loopback
                ),
                expected,
                th,
                to,
                true,
                BindMode::ContainerProxy
            ),
            (false, false)
        );
        assert_eq!(
            evaluate_host_and_origin(
                &make_req(
                    "POST",
                    "/auth/setup",
                    "cms.example.com",
                    Some("http://127.0.0.1:18766"),
                    bridge_peer
                ),
                expected,
                th,
                to,
                true,
                BindMode::ContainerProxy
            ),
            (true, false)
        );
        assert_eq!(
            evaluate_host_and_origin(
                &make_req(
                    "POST",
                    "/auth/setup",
                    "cms.example.com:443",
                    Some("https://cms.example.com"),
                    bridge_peer
                ),
                expected,
                th,
                to,
                true,
                BindMode::ContainerProxy
            ),
            (true, true)
        );
    }
}
