//! Wave 2 Domain 6B dispatchers: `filter:seo/robots_txt`, `filter:seo/sitemap_entries`,
//! and `filter:public/not_found` with RFC 9309 hardening and redirect safety checks.

use std::collections::HashSet;

use opendash_core::hooks::{
    EnvelopeKind, ExecutionPrincipal, HookEvent, HookExecutionMode, sanitize_plain_text,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::*;
use crate::cache::{ExtensionRenderCache, SiteCacheEpoch};
pub use crate::cache_wave2::harden_robots_txt;
use crate::cache_wave2::{
    NotFoundCacheKey, RobotsTxtCacheKey, escape_xml_text, valid_sitemap_path, valid_w3c_lastmod,
    validate_not_found_redirect,
};
use crate::plugin::manager::ExtensionSubscriber;
use crate::storage::seo::{IndexRouteKey, IndexScope, PreparedIndexRow};
use crate::storage::settings::PublicSiteSettings;

pub struct PublicNotFoundRequest<'a> {
    pub method: &'a str,
    pub lookup_path: &'a str,
    pub raw_query: &'a str,
    pub locale: Option<&'a str>,
    pub origin_host: &'a str,
    pub public_origin: Option<&'a str>,
    pub bypass_cache: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSitemapEntry {
    path: String,
    #[serde(default)]
    lastmod: Option<String>,
    #[serde(default)]
    changefreq: Option<String>,
    #[serde(default)]
    priority: Option<f64>,
    #[serde(default)]
    locale: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    group: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNotFoundDecision {
    decision: String,
    #[serde(default)]
    status: Option<u16>,
    #[serde(default)]
    location: Option<String>,
}

fn valid_robots_candidate(text: &str) -> bool {
    text.len() <= 32 * 1024
        && text.lines().count() <= 500
        && !text
            .chars()
            .any(|c| c == '\0' || (c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
}

fn extract_robots_text(data: Option<Value>) -> Option<Option<String>> {
    match data {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(s)) => Some(Some(s)),
        Some(Value::Object(mut o)) => match o.remove("text") {
            None | Some(Value::Null) => Some(None),
            Some(Value::String(s)) => Some(Some(s)),
            _ => None,
        },
        _ => None,
    }
}

fn sha256_hex_16(input: &str) -> String {
    Sha256::digest(input.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn parse_sitemap_entries_array(data: Option<Value>) -> Option<Vec<RawSitemapEntry>> {
    let arr = match data {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::Array(a)) => a,
        Some(Value::Object(mut o)) => match o.remove("entries") {
            None | Some(Value::Null) => return Some(Vec::new()),
            Some(Value::Array(a)) => a,
            Some(_) => return None,
        },
        _ => return None,
    };
    Some(
        arr.into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
    )
}

impl HookDispatcher {
    async fn healthy_edge_subs(&self, event: HookEvent) -> Vec<ExtensionSubscriber> {
        tokio::time::timeout(
            Duration::from_millis(500),
            self.plugin_manager
                .owner_healthy_filter_subscriptions(event),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
    }

    async fn run_edge_filter(
        &self,
        sub: &ExtensionSubscriber,
        event: HookEvent,
        mode: HookExecutionMode,
        locale: Option<String>,
        payload: Value,
        timeout: Duration,
    ) -> Option<Value> {
        let env = Self::envelope(event, payload);
        let legacy = serde_json::to_value(&env).unwrap_or(Value::Null);
        self.plugin_manager
            .run_owner_dispatch(
                &sub.owner,
                EnvelopeKind::Filter,
                legacy,
                event.as_str(),
                env.occurred_at_ms,
                env.correlation_id,
                locale,
                ExecutionPrincipal::Public,
                0,
                env.payload,
                mode,
                Some(timeout),
            )
            .await
            .ok()
            .and_then(|r| r.data)
    }

    pub async fn filter_robots_txt(
        &self,
        settings: &PublicSiteSettings,
        origin_host: &str,
        render_cache: &ExtensionRenderCache,
    ) -> String {
        let fallback = crate::seo::render_robots_txt(settings);
        if self.plugin_manager.is_safe_mode() || !settings.indexing_enabled {
            return fallback;
        }
        let dev = crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.is_dev_enabled());
        let key = RobotsTxtCacheKey {
            site_data_epoch: SiteCacheEpoch::global().current(),
            origin_host: origin_host.to_owned(),
        };
        if !dev && let Some(hit) = render_cache.wave2().get_robots_txt(&key) {
            return hit;
        }
        let subs = self.healthy_edge_subs(HookEvent::FilterSeoRobotsTxt).await;
        if subs.is_empty() {
            return fallback;
        }
        let (started, budget, call_cap) = (
            Instant::now(),
            Duration::from_millis(1500),
            Duration::from_millis(800),
        );
        let mut current = fallback;
        for sub in subs.into_iter().take(8) {
            let rem = budget.saturating_sub(started.elapsed());
            if rem.is_zero() {
                break;
            }
            let data = self
                .run_edge_filter(
                    &sub,
                    HookEvent::FilterSeoRobotsTxt,
                    HookExecutionMode::FilterPublicEdge,
                    None,
                    json!({
                        "text": current,
                        "indexing_enabled": settings.indexing_enabled,
                        "public_origin": settings.public_origin,
                    }),
                    call_cap.min(rem),
                )
                .await;
            if let Some(Some(cand)) = extract_robots_text(data)
                && valid_robots_candidate(&cand)
            {
                current = cand;
            }
        }
        let hardened = harden_robots_txt(&current, settings.public_origin.as_deref());
        if !dev {
            render_cache
                .wave2()
                .insert_robots_txt(key, hardened.clone());
        }
        hardened
    }

    pub async fn dispatch_seo_sitemap_entries(
        &self,
        public_origin: &str,
        default_locale: &str,
        enabled_locales: &[String],
        global_policy_rev: i64,
    ) -> Vec<PreparedIndexRow> {
        let origin = public_origin.trim_end_matches('/');
        if self.plugin_manager.is_safe_mode() || origin.is_empty() {
            return Vec::new();
        }
        let subs = self
            .healthy_edge_subs(HookEvent::FilterSeoSitemapEntries)
            .await;
        if subs.is_empty() {
            return Vec::new();
        }
        let (started, budget, call_cap) = (
            Instant::now(),
            Duration::from_millis(3000),
            Duration::from_millis(1500),
        );
        let (mut seen, mut rows) = (HashSet::new(), Vec::new());
        for sub in subs.into_iter().take(8) {
            let rem = budget.saturating_sub(started.elapsed());
            if rem.is_zero() || rows.len() >= 2000 {
                break;
            }
            let data = self
                .run_edge_filter(
                    &sub,
                    HookEvent::FilterSeoSitemapEntries,
                    HookExecutionMode::FilterSeoSitemap,
                    None,
                    json!({
                        "public_origin": origin,
                        "default_locale": default_locale,
                        "enabled_locales": enabled_locales,
                    }),
                    call_cap.min(rem),
                )
                .await;
            let Some(entries) = parse_sitemap_entries_array(data) else {
                continue;
            };
            let owner_slug: String = sub
                .owner
                .id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                        c
                    } else {
                        '-'
                    }
                })
                .take(48)
                .collect();
            let owner_slug = if owner_slug.is_empty() {
                "ext"
            } else {
                owner_slug.as_str()
            };
            for e in entries.into_iter().take(500) {
                if rows.len() >= 2000 {
                    break;
                }
                let loc_code = e
                    .locale
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(default_locale);
                if !enabled_locales.iter().any(|l| l == loc_code) {
                    continue;
                }
                let Some(cpath) = valid_sitemap_path(&e.path) else {
                    continue;
                };
                let full_loc = format!("{origin}{cpath}");
                if full_loc.len() > 2047 || !seen.insert((loc_code.to_owned(), cpath.clone())) {
                    continue;
                }
                let mut frag = format!("  <url><loc>{}</loc>", escape_xml_text(&full_loc));
                if let Some(lm) = e.lastmod.as_deref().and_then(valid_w3c_lastmod) {
                    frag.push_str(&format!("<lastmod>{}</lastmod>", escape_xml_text(&lm)));
                }
                if let Some(cf) = e.changefreq.as_deref().map(str::trim).filter(|c| {
                    matches!(
                        *c,
                        "always" | "hourly" | "daily" | "weekly" | "monthly" | "yearly" | "never"
                    )
                }) {
                    frag.push_str(&format!("<changefreq>{cf}</changefreq>"));
                }
                if let Some(pr) = e
                    .priority
                    .filter(|p| p.is_finite() && (0.0..=1.0).contains(p))
                {
                    frag.push_str(&format!("<priority>{pr:.1}</priority>"));
                }
                frag.push_str("</url>\n");
                if frag.len() > 512 * 1024 {
                    continue;
                }
                let ekey = format!(
                    "ext:{}:{owner_slug}:{}",
                    sub.owner.kind.as_str(),
                    sha256_hex_16(&format!("{loc_code}:{cpath}"))
                );
                let label = e
                    .label
                    .as_deref()
                    .map(|s| sanitize_plain_text(s, 200))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| cpath.clone());
                let group = e
                    .group
                    .as_deref()
                    .map(|s| sanitize_plain_text(s, 80))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Extensions".to_owned());
                rows.push(PreparedIndexRow {
                    key: IndexRouteKey {
                        kind: 3,
                        entity_key: ekey,
                        locale: loc_code.to_owned(),
                        numeric_id: 1,
                    },
                    fragment: Some(frag),
                    error: None,
                    path: Some(cpath),
                    label: Some(label),
                    group: Some(group),
                    dependencies: vec![(IndexScope::new("global_policy", ""), global_policy_rev)],
                });
            }
        }
        rows
    }

    pub async fn filter_public_not_found(
        &self,
        req: PublicNotFoundRequest<'_>,
        render_cache: &ExtensionRenderCache,
    ) -> Option<(u16, String)> {
        if self.plugin_manager.is_safe_mode() {
            return None;
        }
        let dev = crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.is_dev_enabled());
        let cacheable =
            !req.bypass_cache && !dev && req.lookup_path.len() <= 512 && req.raw_query.len() <= 256;
        let cache_key = NotFoundCacheKey {
            site_data_epoch: SiteCacheEpoch::global().current(),
            origin_host: req.origin_host.to_owned(),
            locale: req.locale.unwrap_or("").to_owned(),
            lookup_path: req.lookup_path.to_owned(),
            normalized_raw_query: req.raw_query.to_owned(),
        };
        if cacheable && let Some(cached) = render_cache.wave2().get_not_found(&cache_key) {
            return cached;
        }
        let subs = self
            .healthy_edge_subs(HookEvent::FilterPublicNotFound)
            .await;
        if subs.is_empty() {
            return None;
        }
        let (started, budget, call_cap) = (
            Instant::now(),
            Duration::from_millis(1500),
            Duration::from_millis(800),
        );
        let mut chosen = None;
        for sub in subs.into_iter().take(8) {
            let rem = budget.saturating_sub(started.elapsed());
            if rem.is_zero() {
                break;
            }
            let data = self
                .run_edge_filter(
                    &sub,
                    HookEvent::FilterPublicNotFound,
                    HookExecutionMode::FilterPublicEdge,
                    req.locale.map(ToOwned::to_owned),
                    json!({
                        "method": req.method,
                        "path": req.lookup_path,
                        "raw_query": (!req.raw_query.is_empty()).then_some(req.raw_query),
                        "locale": req.locale,
                        "origin_host": req.origin_host,
                    }),
                    call_cap.min(rem),
                )
                .await;
            let Some(val) = data.filter(|v| !v.is_null()) else {
                continue;
            };
            let Ok(dec) = serde_json::from_value::<RawNotFoundDecision>(val) else {
                continue;
            };
            if dec.decision == "redirect"
                && let Some(raw_loc) = dec.location
                && let Some(loc) = validate_not_found_redirect(
                    &raw_loc,
                    req.lookup_path,
                    req.raw_query,
                    req.public_origin,
                    req.origin_host,
                )
            {
                let status = match dec.status {
                    None => 302,
                    Some(s @ (301 | 302 | 307 | 308)) => s,
                    Some(_) => continue,
                };
                chosen = Some((status, loc));
                break;
            }
        }
        if cacheable {
            render_cache
                .wave2()
                .insert_not_found(cache_key, chosen.clone());
        }
        chosen
    }
}
