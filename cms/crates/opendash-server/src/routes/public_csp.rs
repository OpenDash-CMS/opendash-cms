//! Configurable Public CSP (`Off` / `Permissive` / `Strict`) and Admin HTML CSP headers.

use axum::{
    http::{HeaderMap, header},
    response::{Html, IntoResponse, Response},
};
use opendash_core::runtime_policies::PublicCspMode;
use sqlx::SqlitePool;

use crate::{
    config::RuntimeConfigV1, routes::public_content::PublicRenderServices, storage::settings,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PublicCspPolicy {
    pub mode: PublicCspMode,
    pub recovery_safe_mode: bool,
    pub extra_script_origins: Vec<String>,
    pub extra_style_origins: Vec<String>,
    pub extra_frame_origins: Vec<String>,
}

impl PublicCspPolicy {
    pub fn from_portable(cfg: &opendash_core::backup::PortableRuntimeConfigV1) -> Self {
        Self::from_runtime(cfg, cfg.recovery_safe_mode)
    }

    pub fn from_runtime(
        cfg: &opendash_core::backup::PortableRuntimeConfigV1,
        recovery_safe_mode: bool,
    ) -> Self {
        let canonicalize = |items: &[String]| -> Vec<String> {
            let mut out = Vec::new();
            for item in items.iter().take(16) {
                let lower = item.to_ascii_lowercase();
                if item.contains('*') || item.contains(';') || lower.contains("unsafe-eval") {
                    continue;
                }
                if let Ok(canon) = opendash_core::backup::canonicalize_trusted_origin(item)
                    && canon.starts_with("https://")
                    && !out.contains(&canon)
                {
                    out.push(canon);
                }
            }
            out
        };
        Self {
            mode: if recovery_safe_mode {
                PublicCspMode::Strict
            } else {
                cfg.public_csp_mode.unwrap_or_default()
            },
            recovery_safe_mode,
            extra_script_origins: canonicalize(&cfg.csp_extra_script_origins),
            extra_style_origins: canonicalize(&cfg.csp_extra_style_origins),
            extra_frame_origins: canonicalize(&cfg.csp_extra_frame_origins),
        }
    }
}

pub async fn effective_public_csp_policy(
    db: &SqlitePool,
    base: &PublicCspPolicy,
) -> PublicCspPolicy {
    let mode =
        settings::effective_public_csp_mode_in_db(db, base.mode, base.recovery_safe_mode).await;
    PublicCspPolicy {
        mode,
        ..base.clone()
    }
}

pub(crate) async fn resolve_services_csp_policy(
    db: &SqlitePool,
    services: Option<&PublicRenderServices>,
) -> PublicCspPolicy {
    match services {
        Some(svc) => effective_public_csp_policy(db, &svc.csp_policy).await,
        None => effective_public_csp_policy(db, &PublicCspPolicy::default()).await,
    }
}

fn append_extra_origins(out: &mut String, origins: &[String]) {
    for origin in origins {
        out.push(' ');
        out.push_str(origin);
    }
}

pub fn rendered_layout_with_csp_policy(
    html: String,
    allow_form_self: bool,
    policy: &PublicCspPolicy,
) -> Response {
    let allow_form_self = allow_form_self || crate::document::contains_html_form_tag(&html);
    let referrer_policy = if allow_form_self {
        "same-origin"
    } else {
        "no-referrer"
    };
    let csp_opt = match policy.mode {
        PublicCspMode::Off => None,
        PublicCspMode::Permissive => Some(
            "default-src * data: blob: 'unsafe-inline' 'unsafe-eval'; script-src * data: blob: 'unsafe-inline' 'unsafe-eval'; style-src * data: blob: 'unsafe-inline'; img-src * data: blob:; font-src * data: blob:; frame-src * data: blob:; connect-src * ws: wss:; object-src 'self'; base-uri 'self'".to_owned(),
        ),
        PublicCspMode::Strict => {
            let mut csp = String::from(
                "default-src 'self'; img-src 'self' data: https:; media-src 'self' https:; font-src 'self' data: https:; style-src 'self' 'unsafe-inline'",
            );
            append_extra_origins(&mut csp, &policy.extra_style_origins);
            csp.push_str("; script-src 'self' 'unsafe-inline'");
            append_extra_origins(&mut csp, &policy.extra_script_origins);
            csp.push_str("; connect-src 'self'; frame-src 'self'");
            append_extra_origins(&mut csp, &policy.extra_frame_origins);
            csp.push_str("; object-src 'none'; base-uri 'none'; form-action ");
            csp.push_str(if allow_form_self { "'self'" } else { "'none'" });
            csp.push_str("; frame-ancestors 'none'");
            Some(csp)
        }
    };
    let mut response = (
        [
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            (header::X_FRAME_OPTIONS, "SAMEORIGIN".to_owned()),
            (header::REFERRER_POLICY, referrer_policy.to_owned()),
            (header::CACHE_CONTROL, "no-store".to_owned()),
            (header::VARY, "Cookie".to_owned()),
        ],
        Html(html),
    )
        .into_response();
    if let Some(csp) = csp_opt
        && let Ok(val) = axum::http::HeaderValue::from_str(&csp)
    {
        response
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, val);
    }
    response
}

pub async fn rendered_layout_with_effective_csp(
    db: &SqlitePool,
    html: String,
    allow_form_self: bool,
    base: &PublicCspPolicy,
) -> Response {
    let effective = effective_public_csp_policy(db, base).await;
    rendered_layout_with_csp_policy(html, allow_form_self, &effective)
}

pub fn rendered_layout_with_form_csp(html: String, allow_form_self: bool) -> Response {
    rendered_layout_with_csp_policy(html, allow_form_self, &PublicCspPolicy::default())
}

pub fn rendered_layout(html: String) -> Response {
    rendered_layout_with_form_csp(html, false)
}

/// Fixed same-origin Admin iframe response for authenticated `/api/p/{pkg}/*` UI views.
pub fn rendered_admin_plugin_frame_response(html: String) -> Response {
    let csp = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'self'";
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CONTENT_SECURITY_POLICY, csp),
            (header::X_FRAME_OPTIONS, "SAMEORIGIN"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "same-origin"),
            (header::CACHE_CONTROL, "no-store"),
            (header::VARY, "Cookie"),
        ],
        Html(html),
    )
        .into_response()
}

fn safe_host_origin(headers: &HeaderMap, runtime_cfg: Option<&RuntimeConfigV1>) -> Option<String> {
    if let Some(host_raw) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) {
        let host = host_raw.trim();
        let host_ok = !host.is_empty()
            && host.len() <= 255
            && host.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']')
            });
        if host_ok {
            let trust_forwarded = runtime_cfg.is_none_or(|c| {
                c.portable.trusted_public_origin.is_none()
                    && c.bind_mode == crate::config::BindMode::Loopback
            });
            let is_https = runtime_cfg.is_some_and(RuntimeConfigV1::trusted_origin_is_https)
                || (trust_forwarded
                    && headers
                        .get("x-forwarded-proto")
                        .and_then(|v| v.to_str().ok())
                        .is_some_and(|p| p.trim().eq_ignore_ascii_case("https")));
            let scheme = if is_https { "https" } else { "http" };
            let candidate = format!("{scheme}://{host}");
            if let Ok(canon) = opendash_core::backup::canonicalize_trusted_origin(&candidate) {
                return Some(canon);
            }
        }
    }
    runtime_cfg
        .and_then(|c| c.portable.trusted_public_origin.as_deref())
        .and_then(|o| opendash_core::backup::canonicalize_trusted_origin(o).ok())
}

/// SHA-256 digest of `BRIDGE_SCRIPT` in `cms/admin/src/builder/previewFrameBridge.ts`.
/// Required in parent Admin CSP because `about:srcdoc` sandbox iframes intersect the
/// parent document's `script-src` with their own `<meta>` CSP; keeps `'unsafe-inline'` forbidden.
pub const STUDIO_PREVIEW_BRIDGE_SCRIPT_SHA256: &str =
    "eIRJEQaCNTJOcw3sZCuMtYcVilsoC/fvF0Swlm5kWA0=";

/// Builds the Admin SPA CSP header, resolving the current validated origin so
/// `BuilderPreviewFrame`'s opaque `sandbox="allow-scripts" srcDoc` iframe can still
/// load same-site static assets and preview styles/media safely.
pub fn admin_html_csp_header(headers: &HeaderMap, runtime_cfg: Option<&RuntimeConfigV1>) -> String {
    let origin_token = safe_host_origin(headers, runtime_cfg)
        .map(|o| format!(" {o}"))
        .unwrap_or_default();
    format!(
        "default-src 'self'{origin_token}; \
         script-src 'self'{origin_token} 'sha256-{STUDIO_PREVIEW_BRIDGE_SCRIPT_SHA256}'; \
         worker-src 'self'{origin_token} blob:; \
         connect-src 'self'{origin_token}; \
         style-src 'self'{origin_token} 'unsafe-inline' blob: https:; \
         img-src 'self'{origin_token} data: blob: https: http:; \
         media-src 'self'{origin_token} data: blob: https: http:; \
         font-src 'self'{origin_token} data: https:; \
         frame-src 'self'{origin_token} https:; \
         object-src 'none'; \
         frame-ancestors 'none'; \
         base-uri 'self'; \
         form-action 'self'"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_csp_off_permissive_strict_and_safe_mode_override() {
        let mut portable = opendash_core::backup::PortableRuntimeConfigV1::default();
        assert_eq!(
            PublicCspPolicy::from_runtime(&portable, false).mode,
            PublicCspMode::Off
        );
        assert_eq!(
            PublicCspPolicy::from_runtime(&portable, true).mode,
            PublicCspMode::Strict
        );

        portable.public_csp_mode = Some(PublicCspMode::Permissive);
        assert_eq!(
            PublicCspPolicy::from_runtime(&portable, true).mode,
            PublicCspMode::Strict
        );

        let html = "<!doctype html><html><head></head><body><main>hi</main></body></html>";
        let off_resp =
            rendered_layout_with_csp_policy(html.into(), false, &PublicCspPolicy::default());
        assert!(
            !off_resp
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );
        assert_eq!(
            off_resp.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(off_resp.headers()[header::X_FRAME_OPTIONS], "SAMEORIGIN");

        let perm_policy = PublicCspPolicy {
            mode: PublicCspMode::Permissive,
            ..Default::default()
        };
        let perm_resp = rendered_layout_with_csp_policy(html.into(), false, &perm_policy);
        assert_eq!(perm_resp.headers()[header::X_FRAME_OPTIONS], "SAMEORIGIN");
        let perm_csp = perm_resp.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(perm_csp.contains("unsafe-eval") && perm_csp.contains("frame-src * data: blob:"));

        let strict_policy = PublicCspPolicy {
            mode: PublicCspMode::Strict,
            ..Default::default()
        };
        let strict_resp = rendered_layout_with_csp_policy(html.into(), false, &strict_policy);
        assert_eq!(strict_resp.headers()[header::X_FRAME_OPTIONS], "SAMEORIGIN");
        let strict_csp = strict_resp.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            strict_csp.contains("default-src 'self'")
                && strict_csp.contains("frame-ancestors 'none'")
        );

        let mut hdrs = HeaderMap::new();
        hdrs.insert(header::HOST, "127.0.0.1:8080".parse().unwrap());
        let admin_csp = admin_html_csp_header(&hdrs, None);
        assert!(admin_csp.contains("'self' http://127.0.0.1:8080"));
        assert!(admin_csp.contains("frame-ancestors 'none'"));
        assert!(admin_csp.contains(&format!(
            "script-src 'self' http://127.0.0.1:8080 'sha256-{STUDIO_PREVIEW_BRIDGE_SCRIPT_SHA256}';"
        )));
        assert!(!admin_csp.contains("script-src 'self' http://127.0.0.1:8080 'unsafe-inline'"));
        assert!(admin_csp.contains("worker-src 'self' http://127.0.0.1:8080 blob:;"));
        assert!(
            admin_csp
                .contains("style-src 'self' http://127.0.0.1:8080 'unsafe-inline' blob: https:")
        );
    }
}
