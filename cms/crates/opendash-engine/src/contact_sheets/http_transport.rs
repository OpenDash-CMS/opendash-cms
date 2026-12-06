use std::{future::Future, pin::Pin, sync::Arc, time::Instant};

use opendash_core::sheets::{
    AppsScriptRedirectTarget, AppsScriptResponseClass, parse_apps_script_json_outcome,
    validate_apps_script_redirect_url, validate_apps_script_webhook_url,
};
use reqwest::header::{CONTENT_TYPE, LOCATION};

use super::{
    MAX_SHEET_REQUEST_BYTES, MAX_SHEET_RESPONSE_BYTES, SHEET_CONNECT_TIMEOUT, SHEET_TOTAL_DEADLINE,
    SheetDeliveryError, SheetDeliveryRequest, SheetDeliverySender,
};
use crate::plugin::egress::{PinnedDnsResolver, resolve_and_pin_addrs_async};

#[cfg(test)]
#[derive(Clone)]
struct TestEndpointOverrides {
    post_origin: String,
    echo_origin: String,
    allow_loopback: bool,
}

#[derive(Default)]
pub struct AppsScriptSheetSender {
    #[cfg(test)]
    test_overrides: Option<TestEndpointOverrides>,
}

impl AppsScriptSheetSender {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub fn with_test_base_urls(
        post_origin: impl Into<String>,
        echo_origin: impl Into<String>,
        allow_loopback: bool,
    ) -> Self {
        Self {
            test_overrides: Some(TestEndpointOverrides {
                post_origin: post_origin.into(),
                echo_origin: echo_origin.into(),
                allow_loopback,
            }),
        }
    }

    async fn build_pinned_client(
        &self,
        url: &url::Url,
        deadline: Instant,
        is_hop_two: bool,
    ) -> Result<reqwest::Client, SheetDeliveryError> {
        let map_err = |code: &'static str, msg: String| {
            if is_hop_two {
                SheetDeliveryError::unknown("redirect_followup_unknown", msg)
            } else {
                SheetDeliveryError::failed(code, msg)
            }
        };

        let host = url
            .host_str()
            .ok_or_else(|| map_err("invalid_webhook_url", "missing host".into()))?
            .trim_start_matches('[')
            .trim_end_matches(']');
        let port = url
            .port_or_known_default()
            .ok_or_else(|| map_err("invalid_webhook_url", "missing port".into()))?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(SheetDeliveryError::unknown(
                if is_hop_two {
                    "redirect_followup_unknown"
                } else {
                    "transport_error_or_timeout"
                },
                "deadline exceeded",
            ));
        }

        #[cfg(test)]
        let allow_loopback = self
            .test_overrides
            .as_ref()
            .is_some_and(|ov| ov.allow_loopback);
        #[cfg(not(test))]
        let allow_loopback = false;

        let dns_timeout = std::cmp::min(SHEET_CONNECT_TIMEOUT, remaining);
        let pinned_addrs = resolve_and_pin_addrs_async(host, port, allow_loopback, dns_timeout)
            .await
            .map_err(|err| {
                let code = if err.contains("permission_denied") {
                    "ssrf_blocked"
                } else {
                    "dns_or_connect_failed"
                };
                map_err(code, err)
            })?;

        let connect_timeout = std::cmp::min(SHEET_CONNECT_TIMEOUT, remaining);
        #[cfg(test)]
        let https_only = self.test_overrides.is_none();
        #[cfg(not(test))]
        let https_only = true;

        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .pool_max_idle_per_host(0)
            .connect_timeout(connect_timeout)
            .timeout(remaining)
            .dns_resolver(Arc::new(PinnedDnsResolver::new(pinned_addrs)));
        if https_only {
            builder = builder.https_only(true);
        }
        builder
            .build()
            .map_err(|e| map_err("dns_or_connect_failed", e.to_string()))
    }

    fn map_response_body(body: &[u8]) -> Result<(), SheetDeliveryError> {
        match parse_apps_script_json_outcome(body) {
            AppsScriptResponseClass::Ok => Ok(()),
            AppsScriptResponseClass::InvalidSecret => Err(SheetDeliveryError::failed(
                "invalid_secret",
                "Apps Script rejected secret",
            )),
            AppsScriptResponseClass::Rejected => Err(SheetDeliveryError::failed(
                "apps_script_rejected",
                "Apps Script returned ok=false",
            )),
            AppsScriptResponseClass::HtmlOrNonJsonError => Err(SheetDeliveryError::failed(
                "apps_script_html_response",
                "Apps Script returned HTML or non-JSON response",
            )),
        }
    }

    async fn read_bounded_body(mut resp: reqwest::Response) -> Result<Vec<u8>, ()> {
        let mut out = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|_| ())? {
            if out.len().saturating_add(chunk.len()) > MAX_SHEET_RESPONSE_BYTES {
                return Err(());
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }

    #[cfg(test)]
    fn rewrite_test_url(&self, canonical_url: &str, is_hop_two: bool) -> url::Url {
        let parsed = url::Url::parse(canonical_url).expect("validated canonical URL");
        let Some(ov) = &self.test_overrides else {
            return parsed;
        };
        let origin = if is_hop_two {
            &ov.echo_origin
        } else {
            &ov.post_origin
        };
        let mut target = url::Url::parse(origin).expect("valid test origin");
        target.set_path(parsed.path());
        target.set_query(parsed.query());
        target
    }

    #[cfg(not(test))]
    fn rewrite_test_url(&self, canonical_url: &str, _is_hop_two: bool) -> url::Url {
        url::Url::parse(canonical_url).expect("validated canonical URL")
    }

    async fn execute_send(&self, req: &SheetDeliveryRequest) -> Result<(), SheetDeliveryError> {
        let canonical_post = validate_apps_script_webhook_url(&req.webhook_url)
            .map_err(|e| SheetDeliveryError::failed("invalid_webhook_url", e))?;
        let post_url = self.rewrite_test_url(&canonical_post, false);

        let body_bytes = serde_json::to_vec(&req.payload)
            .map_err(|e| SheetDeliveryError::failed("payload_encode_failed", e.to_string()))?;
        if body_bytes.len() > MAX_SHEET_REQUEST_BYTES {
            return Err(SheetDeliveryError::failed(
                "payload_too_large",
                "JSON payload exceeds MAX_SHEET_REQUEST_BYTES",
            ));
        }

        let deadline = Instant::now() + SHEET_TOTAL_DEADLINE;
        let hop1_client = self.build_pinned_client(&post_url, deadline, false).await?;
        let resp1 = hop1_client
            .post(post_url)
            .header(CONTENT_TYPE, "application/json")
            .body(body_bytes)
            .send()
            .await
            .map_err(|err| {
                if err.is_connect() {
                    SheetDeliveryError::failed("dns_or_connect_failed", err.to_string())
                } else {
                    SheetDeliveryError::unknown("transport_error_or_timeout", err.to_string())
                }
            })?;

        let status1 = resp1.status();
        if status1 == reqwest::StatusCode::OK {
            let body = Self::read_bounded_body(resp1).await.map_err(|_| {
                SheetDeliveryError::failed(
                    "apps_script_html_response",
                    "Hop-1 response read/size error",
                )
            })?;
            return Self::map_response_body(&body);
        }

        if status1 == reqwest::StatusCode::FOUND || status1 == reqwest::StatusCode::SEE_OTHER {
            let loc = resp1
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| {
                    SheetDeliveryError::failed(
                        "unexpected_redirect_host",
                        "Missing or non-ASCII Location header",
                    )
                })?;
            let target = validate_apps_script_redirect_url(loc)
                .map_err(|e| SheetDeliveryError::failed("unexpected_redirect_host", e))?;
            let canonical_echo = match target {
                AppsScriptRedirectTarget::AuthWall => {
                    return Err(SheetDeliveryError::failed(
                        "apps_script_auth_required",
                        "Apps Script redirected to accounts.google.com",
                    ));
                }
                AppsScriptRedirectTarget::ContentEcho(url_str) => url_str,
            };

            let hop2_url = self.rewrite_test_url(&canonical_echo, true);
            let hop2_client = self.build_pinned_client(&hop2_url, deadline, true).await?;
            let resp2 = hop2_client.get(hop2_url).send().await.map_err(|err| {
                SheetDeliveryError::unknown("redirect_followup_unknown", err.to_string())
            })?;
            if resp2.status() != reqwest::StatusCode::OK {
                return Err(SheetDeliveryError::unknown(
                    "redirect_followup_unknown",
                    format!("Hop-2 HTTP status {}", resp2.status()),
                ));
            }
            let body2 = Self::read_bounded_body(resp2).await.map_err(|_| {
                SheetDeliveryError::unknown(
                    "redirect_followup_unknown",
                    "Hop-2 response read/size error",
                )
            })?;
            return Self::map_response_body(&body2);
        }

        if status1.is_client_error() {
            return Err(SheetDeliveryError::failed(
                "http_4xx",
                format!("HTTP status {status1}"),
            ));
        }

        Err(SheetDeliveryError::unknown(
            "http_5xx",
            format!("HTTP status {status1}"),
        ))
    }
}

impl SheetDeliverySender for AppsScriptSheetSender {
    fn send_sheet<'a>(
        &'a self,
        req: &'a SheetDeliveryRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), SheetDeliveryError>> + Send + 'a>> {
        Box::pin(self.execute_send(req))
    }
}
