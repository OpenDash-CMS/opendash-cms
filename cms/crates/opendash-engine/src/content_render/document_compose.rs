use super::*;

pub(super) fn escape_html_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Normalizes header/body/footer through the bounded document normalizer and emits
/// a single trusted `<head>` from `SeoView`. Replaces legacy literal composition.
pub fn compose_document_with_seo(
    header_html: Option<&str>,
    rendered_layout: &str,
    footer_html: Option<&str>,
    seo: &crate::seo::SeoView,
) -> ApiResult<String> {
    compose_document_with_seo_with_body_classes(header_html, rendered_layout, footer_html, seo, &[])
}

/// Returns true when `html` contains a `<style ... type="text/tailwindcss">` tag.
fn contains_tailwind_runtime_style_tag(lower_html: &str) -> bool {
    let mut idx = 0usize;
    while let Some(rel) = lower_html[idx..].find("<style") {
        let start = idx + rel + "<style".len();
        let next = lower_html.as_bytes().get(start).copied();
        if (matches!(next, Some(b'>') | Some(b'/'))
            || next.is_some_and(|b| b.is_ascii_whitespace()))
            && let Some(gt_rel) = lower_html[start..].find('>')
        {
            let tag = &lower_html[start..start + gt_rel];
            if tag.contains("text/tailwindcss") {
                return true;
            }
            idx = start + gt_rel + 1;
            continue;
        }
        idx = start;
    }
    false
}

/// Auto-injects `/assets/opendash-tailwind-runtime.js?v=<hash>` before `</head>`
/// (or prepends for fragment previews) whenever `<style type="text/tailwindcss">` is present
/// after `finalize_document_richtext`, avoiding duplicate `<script>` tags.
pub fn inject_tailwind_runtime_if_needed(html: String) -> String {
    let lower = html.to_ascii_lowercase();
    if lower.contains("/assets/opendash-tailwind-runtime.js")
        || !contains_tailwind_runtime_style_tag(&lower)
    {
        return html;
    }
    let script = format!(
        "<script src=\"/assets/opendash-tailwind-runtime.js?v={}\"></script>",
        crate::builtin_themes::public_tailwind_runtime_js_version_hash()
    );
    if let Some(head_close) = lower.find("</head>") {
        let mut out = String::with_capacity(html.len() + script.len());
        out.push_str(&html[..head_close]);
        out.push_str(&script);
        out.push_str(&html[head_close..]);
        out
    } else {
        format!("{script}{html}")
    }
}

/// Strips server-only head markers (`HEAD_END_MARKER` and `COMMERCE_CSS_MARKER`)
/// for preview paths that do not run the commerce shell finalizer.
pub fn strip_internal_markers(mut html: String) -> String {
    if html.contains(HEAD_END_MARKER) {
        html = html.replace(HEAD_END_MARKER, "");
    }
    if html.contains(COMMERCE_CSS_MARKER) {
        html = html.replace(COMMERCE_CSS_MARKER, "");
    }
    html
}

/// Injects `/assets/opendash-commerce.css?v=<hash>` (CSS-only, zero JS) for Studio iframe previews
/// when Commerce is active, occupying `COMMERCE_CSS_MARKER` first (stripping duplicates) or falling back before `</head>`.
pub fn inject_commerce_css_if_enabled(mut html: String, commerce_enabled: bool) -> String {
    if !commerce_enabled || html.contains("/assets/opendash-commerce.css") {
        if html.contains(COMMERCE_CSS_MARKER) {
            html = html.replace(COMMERCE_CSS_MARKER, "");
        }
        return html;
    }
    let link = format!(
        "<link rel=\"stylesheet\" href=\"/assets/opendash-commerce.css?v={}\">",
        crate::builtin_themes::public_commerce_css_version_hash()
    );
    if html.contains(COMMERCE_CSS_MARKER) {
        return html
            .replacen(COMMERCE_CSS_MARKER, &link, 1)
            .replace(COMMERCE_CSS_MARKER, "");
    }
    let lower = html.to_ascii_lowercase();
    if let Some(head_close) = lower.rfind("</head>") {
        let mut out = String::with_capacity(html.len() + link.len());
        out.push_str(&html[..head_close]);
        out.push_str(&link);
        out.push_str(&html[head_close..]);
        out
    } else {
        format!("{link}{html}")
    }
}

pub struct CommerceShellConfig {
    pub locale: String,
    pub prefix: String,
    pub slugs: opendash_core::commerce::StorefrontSlugsV1,
}

/// Injects `/assets/opendash-commerce.css`, `#od-commerce-config`, and `/assets/opendash-commerce.js`
/// onto public HTML documents strictly when Commerce is active (`cfg` is `Some`).
pub fn finalize_document_commerce_shell(
    mut html: String,
    cfg: Option<&CommerceShellConfig>,
) -> ApiResult<String> {
    if html.contains(HEAD_END_MARKER) {
        html = html.replace(HEAD_END_MARKER, "");
    }
    let Some(cfg) = cfg else {
        if html.contains(COMMERCE_CSS_MARKER) {
            html = html.replace(COMMERCE_CSS_MARKER, "");
        }
        return Ok(html);
    };
    if html.contains("/assets/opendash-commerce.css") {
        if html.contains(COMMERCE_CSS_MARKER) {
            html = html.replace(COMMERCE_CSS_MARKER, "");
        }
    } else {
        let link = format!(
            "<link rel=\"stylesheet\" href=\"/assets/opendash-commerce.css?v={}\">",
            crate::builtin_themes::public_commerce_css_version_hash()
        );
        if html.contains(COMMERCE_CSS_MARKER) {
            html = html
                .replacen(COMMERCE_CSS_MARKER, &link, 1)
                .replace(COMMERCE_CSS_MARKER, "");
        } else {
            let lower = html.to_ascii_lowercase();
            if let Some(head_close) = lower.rfind("</head>") {
                let mut next = String::with_capacity(html.len() + link.len());
                next.push_str(&html[..head_close]);
                next.push_str(&link);
                next.push_str(&html[head_close..]);
                html = next;
            }
        }
    }
    let mut body_inject = String::new();
    if !html.contains("id=\"od-commerce-config\"") {
        use opendash_core::commerce::StorefrontSlugRole as R;
        let p = cfg.prefix.as_str();
        let cfg_val = serde_json::json!({
            "locale": cfg.locale,
            "prefix": cfg.prefix,
            "shop_url": cfg.slugs.url_for(p, R::Shop),
            "cart_url": cfg.slugs.url_for(p, R::Cart),
            "checkout_url": cfg.slugs.url_for(p, R::Checkout),
            "order_received_url": cfg.slugs.url_for(p, R::OrderReceived),
            "orders_lookup_url": cfg.slugs.url_for(p, R::OrdersLookup),
            "account_url": cfg.slugs.url_for(p, R::Account),
            "account_orders_url": cfg.slugs.url_for(p, R::AccountOrders),
            "labels": opendash_core::commerce::commerce_shell_labels_json(&cfg.locale),
        });
        let escaped = serde_json::to_string(&cfg_val)
            .unwrap_or_else(|_| "{}".to_owned())
            .replace('<', "\\u003c");
        body_inject.push_str(&format!(
            "<script type=\"application/json\" id=\"od-commerce-config\">{escaped}</script>"
        ));
    }
    if !html.contains("/assets/opendash-commerce.js") {
        body_inject.push_str(&format!(
            "<script src=\"/assets/opendash-commerce.js?v={}\" defer></script>",
            crate::builtin_themes::public_commerce_js_version_hash()
        ));
    }
    if body_inject.is_empty() {
        return Ok(html);
    }
    if let Some(pos) = crate::template_sec::find_top_level_body_close(&html) {
        let mut out = String::with_capacity(html.len() + body_inject.len());
        out.push_str(&html[..pos]);
        out.push_str(&body_inject);
        out.push_str(&html[pos..]);
        Ok(out)
    } else {
        Ok(html)
    }
}

/// Server-owned SVG substitution happens only after document normalization.
/// Conditionally inject `/assets/opendash-blocks.js?v=<hash>` right before the
/// top-level `</body>` closing tag when at least one interactive Core block needs it.
pub fn finalize_document_blocks_js(mut html: String, needs_blocks_js: bool) -> ApiResult<String> {
    if html.contains(HEAD_END_MARKER) {
        html = html.replace(HEAD_END_MARKER, "");
    }
    html = inject_tailwind_runtime_if_needed(html);
    let mut injected = String::new();
    if needs_blocks_js {
        if html.contains(" data-od-bg-policy=")
            || html.contains(" data-od-near=")
            || html.contains(" data-od-player=")
        {
            injected.push_str(&format!(
                r#"<script src="/assets/opendash-media.js?v={}" defer></script>"#,
                crate::builtin_themes::public_media_js_version_hash()
            ));
        }
        injected.push_str(&format!(
            "<script src=\"/assets/opendash-blocks.js?v={}\" defer></script>",
            crate::builtin_themes::public_blocks_js_version_hash()
        ));
    }
    if crate::dev_mode::DevOverlayConfig::global().is_some_and(|d| d.is_dev_enabled()) {
        injected.push_str("<script>(function(){if(typeof EventSource==='undefined')return;var es=new EventSource('/api/dev/events');es.onmessage=function(e){try{var d=JSON.parse(e.data);if(d.kind==='theme_changed'||d.kind==='plugin_changed'||d.kind==='error')location.reload();}catch(_){location.reload();}};})();</script>");
    }
    if injected.is_empty() {
        return Ok(html);
    }
    if let Some(pos) = crate::template_sec::find_top_level_body_close(&html) {
        let mut out = String::with_capacity(html.len() + injected.len());
        out.push_str(&html[..pos]);
        out.push_str(&injected);
        out.push_str(&html[pos..]);
        Ok(out)
    } else {
        Ok(html)
    }
}

pub fn finalize_document_icons(
    mut html: String,
    icon_nonces: &crate::template_sec::IconNonceTable,
) -> ApiResult<String> {
    if html.contains(HEAD_END_MARKER) {
        html = html.replace(HEAD_END_MARKER, "");
    }
    if icon_nonces.is_empty() {
        return Ok(html);
    }
    icon_nonces
        .substitute_into_document(html)
        .map_err(ApiError::internal)
}

/// Server-owned responsive `<picture>` / `<img>` substitution happens only after document normalization.
pub fn finalize_document_images(
    mut html: String,
    image_nonces: &crate::template_sec::ImageNonceTable,
) -> ApiResult<String> {
    if html.contains(HEAD_END_MARKER) {
        html = html.replace(HEAD_END_MARKER, "");
    }
    if image_nonces.is_empty() {
        return Ok(html);
    }
    image_nonces
        .substitute_into_document(html)
        .map_err(ApiError::internal)
}

/// Server-owned sanitized RichText nonce substitution happens strictly after
/// document normalization inside safe `HtmlScanState::Body` regions.
pub fn finalize_document_richtext(
    mut html: String,
    richtext_nonces: &crate::template_sec::RichTextNonceTable,
) -> ApiResult<String> {
    if html.contains(HEAD_END_MARKER) {
        html = html.replace(HEAD_END_MARKER, "");
    }
    if richtext_nonces.is_empty() {
        return Ok(html);
    }
    richtext_nonces
        .substitute_into_document(html)
        .map_err(ApiError::internal)
}

/// Applies already-sanitized per-subscriber render-hook outputs (`OD_HOOK_<32hex>` slots,
/// `filter:render/head` fragments/styles/scripts, and `filter:render/footer` fragments)
/// strictly AFTER `compose_document_with_seo_with_assets` and BEFORE `finalize_document_icons`.
pub fn apply_render_hooks_to_document(
    mut html: String,
    head_html: &str,
    head_styles: &[String],
    head_scripts: &[String],
    footer_html: &str,
    slot_replacements: &[(String, String)],
) -> ApiResult<String> {
    let apply = || -> Result<String, &'static str> {
        if !slot_replacements.is_empty() {
            let mut matches: Vec<(usize, &str, &str)> = Vec::new();
            for (nonce, replacement) in slot_replacements {
                let mut search_from = 0;
                while let Some(rel) = html[search_from..].find(nonce.as_str()) {
                    let offset = search_from + rel;
                    matches.push((offset, nonce.as_str(), replacement.as_str()));
                    search_from = offset + nonce.len();
                }
            }
            matches.sort_by_key(|(offset, _, _)| *offset);
            let mut out = String::with_capacity(html.len());
            let mut cursor = 0usize;
            for (offset, nonce, replacement) in matches {
                if offset < cursor {
                    continue;
                }
                out.push_str(&html[cursor..offset]);
                out.push_str(replacement);
                cursor = offset + nonce.len();
                if out.len() > MAX_RENDER_HOOK_DOCUMENT_BYTES {
                    return Err("Document with render hooks exceeds HTML size limit.");
                }
            }
            out.push_str(&html[cursor..]);
            html = out;
        }

        let has_head_additions =
            !head_styles.is_empty() || !head_scripts.is_empty() || !head_html.is_empty();
        if let Some(marker_pos) = html.find(HEAD_END_MARKER) {
            let mut injected = String::new();
            if has_head_additions {
                for style in head_styles {
                    injected.push_str(style);
                }
                for script in head_scripts {
                    injected.push_str(script);
                }
                injected.push_str(head_html);
            }
            let new_len = html
                .len()
                .saturating_sub(HEAD_END_MARKER.len())
                .saturating_add(injected.len());
            if new_len > MAX_RENDER_HOOK_DOCUMENT_BYTES {
                return Err("Document with render hooks exceeds HTML size limit.");
            }
            html.replace_range(marker_pos..marker_pos + HEAD_END_MARKER.len(), &injected);
        } else if has_head_additions && let Some(pos) = html.find("</head>") {
            let mut injected = String::new();
            for style in head_styles {
                injected.push_str(style);
            }
            for script in head_scripts {
                injected.push_str(script);
            }
            injected.push_str(head_html);
            if html.len().saturating_add(injected.len()) > MAX_RENDER_HOOK_DOCUMENT_BYTES {
                return Err("Document with render hooks exceeds HTML size limit.");
            }
            html.insert_str(pos, &injected);
        }

        if !footer_html.is_empty()
            && let Some(pos) = html.rfind("</body>")
        {
            if html.len().saturating_add(footer_html.len()) > MAX_RENDER_HOOK_DOCUMENT_BYTES {
                return Err("Document with render hooks exceeds HTML size limit.");
            }
            html.insert_str(pos, footer_html);
        }

        if html.len() > MAX_RENDER_HOOK_DOCUMENT_BYTES {
            return Err("Document with render hooks exceeds HTML size limit.");
        }
        Ok(html)
    };
    apply().map_err(ApiError::internal)
}

pub fn compose_document_with_seo_with_body_classes(
    header_html: Option<&str>,
    rendered_layout: &str,
    footer_html: Option<&str>,
    seo: &crate::seo::SeoView,
    body_classes: &[&str],
) -> ApiResult<String> {
    compose_document_with_seo_with_assets(
        header_html,
        rendered_layout,
        footer_html,
        seo,
        body_classes,
        &ResolvedEnqueuedAssets::default(),
        false,
    )
}

/// Compose a public document with trusted theme assets, preserving the strict
/// normalizer for callers which do not explicitly opt into theme markup.
pub fn compose_document_with_seo_with_assets(
    header_html: Option<&str>,
    rendered_layout: &str,
    footer_html: Option<&str>,
    seo: &crate::seo::SeoView,
    body_classes: &[&str],
    enqueued: &ResolvedEnqueuedAssets,
    allow_trusted_theme_markup: bool,
) -> ApiResult<String> {
    compose_document_with_seo_with_policy(
        header_html,
        rendered_layout,
        footer_html,
        seo,
        body_classes,
        enqueued,
        allow_trusted_theme_markup,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn compose_document_with_seo_with_policy(
    header_html: Option<&str>,
    rendered_layout: &str,
    footer_html: Option<&str>,
    seo: &crate::seo::SeoView,
    body_classes: &[&str],
    enqueued: &ResolvedEnqueuedAssets,
    allow_trusted_theme_markup: bool,
    allow_admin_media_preview: bool,
) -> ApiResult<String> {
    let _ = (header_html, footer_html);
    let head = full_document_head(seo, enqueued);
    crate::document::finalize_full_document(
        rendered_layout,
        &head,
        &enqueued.footer_scripts.concat(),
        &seo.lang,
        &seo.dir,
        body_classes,
        crate::document::DocumentNormalizeOptions {
            allow_trusted_theme_markup,
            allow_admin_media_preview,
        },
    )
    .map_err(ApiError::internal)
}
