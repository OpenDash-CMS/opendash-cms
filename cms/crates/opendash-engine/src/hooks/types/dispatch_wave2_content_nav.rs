//! Wave 2 Domain 4 dispatchers: `filter:content/render_html` and `filter:nav/menu_items`.

use std::collections::{BTreeMap, HashSet};

use opendash_core::hooks::ExtensionOwnerKind;
use opendash_core::plugin::RenderCachePolicy;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::*;
use crate::cache::{CachedRenderFragment, ExtensionRenderCache, RenderCacheKey, SiteCacheEpoch};
use crate::cache_wave2::NavMenuCacheKey;
pub use crate::cache_wave2::{
    extract_od_token_multiset, has_untrusted_od_sentinel, validate_builder_token_multiset,
};
use crate::plugin::manager::RenderFilterSubscriber;
use crate::storage::menu::{
    MenuItemView, MenuViewModel, parse_menu_view_models_from_json, recompute_menu_active_flags,
    write_menu_view_models_to_json,
};

const MAX_RENDER_HTML_SUBSCRIBERS: usize = 8;
const MAX_NAV_MENU_SUBSCRIBERS: usize = 8;
const NAV_MENU_CALL_TIMEOUT: Duration = Duration::from_millis(500);
const NAV_MENU_PHASE_BUDGET: Duration = Duration::from_millis(1000);
const MAX_MENU_DEPTH: usize = 8;
const MAX_MENU_ITEMS: usize = 200;

#[derive(Debug, Clone, Copy)]
pub struct ContentRenderHtmlRequest<'a> {
    pub entry_id: i64,
    pub type_key: &'a str,
    pub version: i64,
    pub locale: &'a str,
    pub origin_host: &'a str,
    pub content_mode: &'a str,
    pub allow_unfiltered: bool,
    pub bypass_cache: bool,
}

#[derive(Debug, Deserialize)]
struct NavMenuItemInput {
    #[serde(default)]
    id: Option<i64>,
    label: String,
    url: String,
    #[serde(default)]
    children: Vec<NavMenuItemInput>,
}

pub fn sub_chain_fingerprint(subs: &[RenderFilterSubscriber]) -> String {
    let mut parts: Vec<String> = subs
        .iter()
        .map(|s| {
            format!(
                "{}:{}:{}",
                s.owner.kind.as_str(),
                s.owner.id,
                s.revision_key
            )
        })
        .collect();
    parts.sort();
    let digest = Sha256::digest(parts.join("|").as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn extract_render_html_output(data: Option<Value>) -> Option<Option<String>> {
    match data {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(s)) => Some(Some(s)),
        Some(Value::Object(mut obj)) => obj.remove("html").and_then(|v| match v {
            Value::String(s) => Some(Some(s)),
            Value::Null => Some(None),
            _ => None,
        }),
        _ => None,
    }
}

fn serialize_menu_items_payload(items: &[MenuItemView]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|item| {
                serde_json::json!({
                    "id": item.id,
                    "label": item.label,
                    "url": item.url,
                    "is_external": item.is_external,
                    "children": serialize_menu_items_payload(&item.children),
                })
            })
            .collect(),
    )
}

fn build_validated_menu_tree(
    inputs: &[NavMenuItemInput],
    depth: usize,
    total_count: &mut usize,
    used_ids: &mut HashSet<i64>,
    next_synth_id: &mut i64,
) -> Option<Vec<MenuItemView>> {
    if depth > MAX_MENU_DEPTH {
        return None;
    }
    let mut out = Vec::with_capacity(inputs.len());
    for item in inputs {
        *total_count += 1;
        if *total_count > MAX_MENU_ITEMS {
            return None;
        }
        let trimmed_label = item.label.trim();
        if trimmed_label.is_empty()
            || trimmed_label.chars().count() > 160
            || trimmed_label.chars().any(|c| c.is_control())
        {
            return None;
        }
        let url = opendash_core::id::valid_blueprint_menu_url(&item.url).ok()?;
        let id = match item.id.filter(|&v| v > 0 && !used_ids.contains(&v)) {
            Some(valid) => valid,
            None => {
                while used_ids.contains(next_synth_id) {
                    *next_synth_id -= 1;
                }
                let synth = *next_synth_id;
                *next_synth_id -= 1;
                synth
            }
        };
        used_ids.insert(id);
        let is_external = !url.starts_with('/');
        let children = build_validated_menu_tree(
            &item.children,
            depth + 1,
            total_count,
            used_ids,
            next_synth_id,
        )?;
        out.push(MenuItemView {
            id,
            label: trimmed_label.to_owned(),
            url,
            is_active: false,
            is_ancestor: false,
            is_external,
            depth,
            children,
        });
    }
    Some(out)
}

fn parse_nav_menu_output(data: Option<Value>) -> Option<Option<Vec<MenuItemView>>> {
    let raw_items = match data {
        None | Some(Value::Null) => return Some(None),
        Some(Value::Array(arr)) => arr,
        Some(Value::Object(mut obj)) => match obj.remove("items") {
            Some(Value::Null) | None => return Some(None),
            Some(Value::Array(arr)) => arr,
            Some(_) => return None,
        },
        _ => return None,
    };
    let parsed: Vec<NavMenuItemInput> = serde_json::from_value(Value::Array(raw_items)).ok()?;
    let mut total_count = 0usize;
    let mut used_ids = HashSet::new();
    let mut next_synth_id = -1i64;
    let tree = build_validated_menu_tree(
        &parsed,
        1,
        &mut total_count,
        &mut used_ids,
        &mut next_synth_id,
    )?;
    Some(Some(tree))
}

impl HookDispatcher {
    /// Applies `filter:content/render_html` to pre-nonce Classic (`content_mode = "editor"`)
    /// or unexpanded-sentinel Builder (`content_mode = "builder"`) HTML.
    /// Returns `Some(sanitized_html)` only when modified or served from cache.
    pub async fn filter_content_render_html(
        &self,
        req: ContentRenderHtmlRequest<'_>,
        raw_html: &str,
        render_cache: &ExtensionRenderCache,
    ) -> Option<String> {
        if self.plugin_manager.is_safe_mode() || raw_html.len() > MAX_RENDER_SUBSCRIBER_OUTPUT_BYTES
        {
            return None;
        }
        let Ok(Ok(subs)) = tokio::time::timeout(
            Duration::from_millis(500),
            self.plugin_manager
                .owner_render_content_filter_subscriptions(
                    HookEvent::FilterContentRenderHtml,
                    req.type_key,
                ),
        )
        .await
        else {
            return None;
        };
        if subs.is_empty() {
            return None;
        }

        let cacheable_chain = !req.bypass_cache
            && !crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.is_dev_enabled())
            && subs
                .iter()
                .all(|s| s.render_cache != RenderCachePolicy::None);
        let cache_key = RenderCacheKey {
            owner_kind: ExtensionOwnerKind::Plugin,
            owner_id: "__content_render_html__".to_owned(),
            revision_digest_or_generation: sub_chain_fingerprint(&subs),
            hook_or_slot_name: HookEvent::FilterContentRenderHtml.as_str().to_owned(),
            arg_hash: format!("{}:{}", req.content_mode, u8::from(req.allow_unfiltered)),
            locale: req.locale.to_owned(),
            canonical_route_and_query_or_global: format!(
                "{}:{}:v{}",
                req.type_key, req.entry_id, req.version
            ),
            origin_host: req.origin_host.to_owned(),
            site_data_epoch: SiteCacheEpoch::global().current(),
        };
        if cacheable_chain && let Some(hit) = render_cache.get(&cache_key) {
            return Some(hit.html);
        }

        let baseline_tokens = if req.content_mode == "builder" {
            Some(extract_od_token_multiset(raw_html))
        } else {
            None
        };

        let started = Instant::now();
        let mut current = raw_html.to_owned();
        let mut modified = false;
        for sub in subs.into_iter().take(MAX_RENDER_HTML_SUBSCRIBERS) {
            let remaining = RENDER_HOOK_PHASE_BUDGET.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            let payload = serde_json::json!({
                "entry_id": req.entry_id,
                "type_key": req.type_key,
                "version": req.version,
                "locale": req.locale,
                "content_mode": req.content_mode,
                "html": current,
            });
            let envelope = Self::envelope(HookEvent::FilterContentRenderHtml, payload);
            let legacy_env = serde_json::to_value(&envelope).unwrap_or(Value::Null);
            let run_res = self
                .plugin_manager
                .run_owner_dispatch(
                    &sub.owner,
                    EnvelopeKind::Filter,
                    legacy_env,
                    HookEvent::FilterContentRenderHtml.as_str(),
                    envelope.occurred_at_ms,
                    envelope.correlation_id.clone(),
                    Some(req.locale.to_owned()),
                    ExecutionPrincipal::Public,
                    0,
                    envelope.payload,
                    HookExecutionMode::FilterRender,
                    Some(RENDER_HOOK_CALL_TIMEOUT.min(remaining)),
                )
                .await;
            match run_res {
                Ok(resp) => match extract_render_html_output(resp.data) {
                    Some(None) => {}
                    Some(Some(next_html)) => {
                        let valid = next_html.len() <= MAX_RENDER_SUBSCRIBER_OUTPUT_BYTES
                            && match baseline_tokens {
                                Some(ref baseline) => {
                                    validate_builder_token_multiset(baseline, &next_html)
                                }
                                None => !has_untrusted_od_sentinel(&next_html),
                            };
                        if valid && next_html != current {
                            current = next_html;
                            modified = true;
                        }
                    }
                    None => {
                        eprintln!(
                            "filter:content/render_html {} ({}): invalid HTML return shape; failing open",
                            sub.owner.kind.as_str(),
                            sub.owner.id
                        );
                    }
                },
                Err((_, resp)) => {
                    let msg = opendash_core::hooks::sanitize_plain_text(
                        resp.error.as_deref().unwrap_or("render_html failed"),
                        256,
                    );
                    eprintln!(
                        "filter:content/render_html {} ({}): {msg}",
                        sub.owner.kind.as_str(),
                        sub.owner.id
                    );
                }
            }
        }
        if !modified {
            return None;
        }

        let sanitized = if req.content_mode == "builder" {
            let Ok(parts) =
                crate::document::normalize_public_document_with_options(&current, false)
            else {
                return None;
            };
            parts.body_fragment
        } else {
            let Ok(clean) = opendash_core::richtext::sanitize_richtext_with_limits(
                &current,
                MAX_RENDER_SUBSCRIBER_OUTPUT_BYTES,
                MAX_RENDER_SUBSCRIBER_OUTPUT_BYTES,
            ) else {
                return None;
            };
            clean
        };

        if cacheable_chain && !has_untrusted_od_sentinel(&sanitized) {
            render_cache.insert(
                cache_key,
                CachedRenderFragment {
                    html: sanitized.clone(),
                    authorized_styles: Vec::new(),
                    authorized_head_scripts: Vec::new(),
                },
            );
        }
        Some(sanitized)
    }

    /// Runs `filter:nav/menu_items` once per distinct `(origin_host, menu_key, locale, is_customer_logged_in)`
    /// cached under `SiteCacheEpoch`, then recomputes `is_active`/`is_ancestor` per request path.
    #[allow(clippy::too_many_arguments)]
    pub async fn filter_public_menu_map(
        &self,
        menus: &mut BTreeMap<String, MenuViewModel>,
        locale: &str,
        current_path: Option<&str>,
        is_customer_logged_in: bool,
        origin_host: &str,
        cache: &ExtensionRenderCache,
        bypass_cache: bool,
    ) {
        if menus.is_empty() || self.plugin_manager.is_safe_mode() {
            return;
        }
        let Ok(Ok(subs)) = tokio::time::timeout(
            Duration::from_millis(500),
            self.plugin_manager
                .owner_healthy_filter_subscriptions(HookEvent::FilterNavMenuItems),
        )
        .await
        else {
            return;
        };
        if subs.is_empty() {
            return;
        }
        let effective_bypass = bypass_cache
            || crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.is_dev_enabled());
        let epoch = SiteCacheEpoch::global().current();

        for view in menus.values_mut() {
            let key = NavMenuCacheKey {
                site_data_epoch: epoch,
                origin_host: origin_host.to_owned(),
                menu_key: view.menu_key.clone(),
                locale: locale.to_owned(),
                is_customer_logged_in,
            };
            if !effective_bypass && let Some(cached) = cache.wave2().get_nav_menu(&key) {
                view.items = cached.items;
                recompute_menu_active_flags(&mut view.items, current_path);
                continue;
            }

            let started = Instant::now();
            let mut candidate_items = view.items.clone();
            for sub in subs.iter().take(MAX_NAV_MENU_SUBSCRIBERS) {
                let remaining = NAV_MENU_PHASE_BUDGET.saturating_sub(started.elapsed());
                if remaining.is_zero() {
                    break;
                }
                let payload = serde_json::json!({
                    "menu_id": view.menu_id,
                    "menu_key": view.menu_key,
                    "title": view.title,
                    "locale": locale,
                    "is_customer_logged_in": is_customer_logged_in,
                    "items": serialize_menu_items_payload(&candidate_items),
                });
                let envelope = Self::envelope(HookEvent::FilterNavMenuItems, payload);
                let legacy_env = serde_json::to_value(&envelope).unwrap_or(Value::Null);
                let run_res = self
                    .plugin_manager
                    .run_owner_dispatch(
                        &sub.owner,
                        EnvelopeKind::Filter,
                        legacy_env,
                        HookEvent::FilterNavMenuItems.as_str(),
                        envelope.occurred_at_ms,
                        envelope.correlation_id.clone(),
                        Some(locale.to_owned()),
                        ExecutionPrincipal::Public,
                        0,
                        envelope.payload,
                        HookExecutionMode::FilterPublicEdge,
                        Some(NAV_MENU_CALL_TIMEOUT.min(remaining)),
                    )
                    .await;
                match run_res {
                    Ok(resp) => match parse_nav_menu_output(resp.data) {
                        Some(None) => {}
                        Some(Some(next_items)) => candidate_items = next_items,
                        None => {
                            eprintln!(
                                "filter:nav/menu_items {} ({}): invalid menu tree output; failing open",
                                sub.owner.kind.as_str(),
                                sub.owner.id
                            );
                        }
                    },
                    Err((_, resp)) => {
                        let msg = opendash_core::hooks::sanitize_plain_text(
                            resp.error.as_deref().unwrap_or("nav menu filter failed"),
                            256,
                        );
                        eprintln!(
                            "filter:nav/menu_items {} ({}): {msg}",
                            sub.owner.kind.as_str(),
                            sub.owner.id
                        );
                    }
                }
            }
            if !effective_bypass {
                let mut cacheable_view = view.clone();
                cacheable_view.items = candidate_items.clone();
                recompute_menu_active_flags(&mut cacheable_view.items, None);
                cache.wave2().insert_nav_menu(key, cacheable_view);
            }
            view.items = candidate_items;
            recompute_menu_active_flags(&mut view.items, current_path);
        }
    }

    pub async fn filter_public_menu_json_map(
        &self,
        menus: &mut BTreeMap<String, Value>,
        locale: &str,
        current_path: Option<&str>,
        is_customer_logged_in: bool,
        origin_host: &str,
        cache: &ExtensionRenderCache,
        bypass_cache: bool,
    ) {
        let mut typed = parse_menu_view_models_from_json(menus);
        if typed.is_empty() {
            return;
        }
        self.filter_public_menu_map(
            &mut typed,
            locale,
            current_path,
            is_customer_logged_in,
            origin_host,
            cache,
            bypass_cache,
        )
        .await;
        write_menu_view_models_to_json(menus, typed);
    }

    /// Applies `filter:content/render_html` to Builder body output while keeping host
    /// `authorized_styles` intact and rejecting plugin `<style>` or `OD_*`/`__OD_*` forgeries.
    pub async fn transform_builder_entry_body(
        &self,
        req: ContentRenderHtmlRequest<'_>,
        raw_body_html: &str,
        render_cache: &ExtensionRenderCache,
    ) -> (String, Option<String>) {
        let host_parts =
            crate::document::normalize_public_document_with_options(raw_body_html, true).ok();
        let candidate_fragment = host_parts
            .as_ref()
            .map(|p| p.body_fragment.as_str())
            .unwrap_or(raw_body_html);
        let filtered = self
            .filter_content_render_html(req, candidate_fragment, render_cache)
            .await;
        let styles_prefix = host_parts
            .as_ref()
            .map(|p| p.authorized_styles.concat())
            .unwrap_or_default();
        if let Some(filtered_body) = filtered {
            let mut rebuilt = styles_prefix;
            rebuilt.push_str(&filtered_body);
            (rebuilt.clone(), Some(rebuilt))
        } else {
            let unchanged = match host_parts {
                Some(parts) => {
                    let mut frag = parts.authorized_styles.concat();
                    frag.push_str(&parts.body_fragment);
                    frag
                }
                None => raw_body_html.to_owned(),
            };
            (unchanged, None)
        }
    }

    /// Applies `filter:content/render_html` to Classic (`editor`) RichText body, updating an
    /// existing hydrated `OD_RT_*` nonce in place and preserving `view.richtext_html["body"]`.
    #[allow(clippy::too_many_arguments)]
    pub async fn transform_classic_entry_body(
        &self,
        req: ContentRenderHtmlRequest<'_>,
        hydrated_html: Option<String>,
        existing_nonce: Option<String>,
        raw_fallback_body: Option<String>,
        view_richtext_html: &mut BTreeMap<String, String>,
        richtext_nonces: &mut crate::template_sec::RichTextNonceTable,
        render_cache: &ExtensionRenderCache,
    ) -> Option<String> {
        if let Some(hydrated) = hydrated_html {
            let filtered = self
                .filter_content_render_html(req, &hydrated, render_cache)
                .await;
            if let Some(clean_filtered) = filtered {
                view_richtext_html.insert("body".to_owned(), clean_filtered.clone());
                if let Some(ref nonce) = existing_nonce
                    && richtext_nonces.replace_sanitized(nonce, clean_filtered.clone())
                {
                    return Some(nonce.clone());
                }
                return richtext_nonces.register_sanitized(clean_filtered).ok();
            }
            if let Some(nonce) = existing_nonce {
                return Some(nonce);
            }
            return richtext_nonces.register_sanitized(hydrated).ok();
        }
        let raw_frag = raw_fallback_body?;
        let final_html = self
            .filter_content_render_html(req, &raw_frag, render_cache)
            .await
            .unwrap_or(raw_frag);
        richtext_nonces.register_sanitized(final_html).ok()
    }
}
