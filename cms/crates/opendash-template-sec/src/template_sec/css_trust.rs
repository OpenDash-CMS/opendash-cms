//! CSS breakout guards, IE `behavior:` detection, and internal template marker helpers.

/// Returns true only when `lower` contains an actual IE CSS `behavior:` property,
/// NOT legitimate standard properties like `scroll-behavior:`, `overscroll-behavior:`,
/// or custom properties like `--scroll-behavior:`.
pub(crate) fn has_css_ie_behavior_property(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let needle = b"behavior";
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find("behavior") {
        let abs = idx + pos;
        let boundary_ok = if abs == 0 {
            true
        } else {
            let prev = bytes[abs - 1];
            prev.is_ascii_whitespace()
                || matches!(prev, b';' | b'{')
                || lower[..abs].ends_with("*/")
        };
        if boundary_ok {
            let after = abs + needle.len();
            let rest = lower[after..].trim_start();
            if rest.starts_with(':') {
                return true;
            }
        }
        idx = abs + needle.len();
    }
    false
}

/// Shared banned directive scanner used by `css.rs` so `css.rs` stays under 600 LOC.
/// Always blocks `</style`, `expression(`, `-moz-binding`, and token-boundary `behavior:`.
/// `@import` is blocked unless `allow_trusted_theme_markup == true` AND every `@import`
/// target passes trusted URL / path validation.
#[cfg(test)]
pub(crate) fn validate_css_banned_directives(
    raw: &str,
    lower: &str,
    css_rel_path: Option<&str>,
    allow_trusted_theme_markup: bool,
) -> Result<(), &'static str> {
    if lower.contains("</style")
        || lower.contains("expression(")
        || lower.contains("-moz-binding")
        || has_css_ie_behavior_property(lower)
    {
        return Err(
            "CSS vi phạm chính sách template chặt (chứa @import/expression/binding/breakout).",
        );
    }
    if lower.contains("@import") {
        if !allow_trusted_theme_markup {
            return Err(
                "CSS vi phạm chính sách template chặt (chứa @import/expression/binding/breakout).",
            );
        }
        validate_trusted_css_imports(raw, lower, css_rel_path)?;
    }
    Ok(())
}

#[cfg(test)]
fn validate_trusted_css_imports(
    raw: &str,
    lower: &str,
    css_rel_path: Option<&str>,
) -> Result<(), &'static str> {
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find("@import") {
        let abs = idx + pos + "@import".len();
        let tail_raw = raw[abs..].trim_start();
        let tail_lower = lower[abs..].trim_start();
        if tail_lower.starts_with("url(") {
            let after_url = &tail_raw["url(".len()..];
            let Some(end_paren) = after_url.find(')') else {
                return Err("CSS @import url(...) is missing its closing parenthesis.");
            };
            let inner = after_url[..end_paren]
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .trim();
            if !is_safe_trusted_import_target(inner, css_rel_path) {
                return Err(
                    "CSS @import chỉ cho phép asset cục bộ tương đối hoặc /theme/... hợp lệ.",
                );
            }
            let consumed =
                tail_raw.as_ptr() as usize - raw.as_ptr() as usize + "url(".len() + end_paren + 1;
            idx = consumed;
            continue;
        }
        let quote = tail_raw.as_bytes().first().copied();
        if matches!(quote, Some(b'\'' | b'"')) {
            let q = quote.unwrap() as char;
            let rest = &tail_raw[1..];
            let Some(end_q) = rest.find(q) else {
                return Err("Invalid CSS @import.");
            };
            let target = rest[..end_q].trim();
            if !is_safe_trusted_import_target(target, css_rel_path) {
                return Err(
                    "CSS @import only allows local relative assets or valid /theme/... URLs.",
                );
            }
            let consumed = tail_raw.as_ptr() as usize - raw.as_ptr() as usize + 1 + end_q + 1;
            idx = consumed;
            continue;
        }
        return Err("CSS @import only allows url(...) or a valid quoted URL.");
    }
    Ok(())
}

#[cfg(test)]
fn is_safe_trusted_import_target(target: &str, css_rel_path: Option<&str>) -> bool {
    if target.is_empty() || target.contains('\n') || target.contains('\r') || target.contains('\0')
    {
        return false;
    }
    if ((target.starts_with("/theme/") || target.starts_with("/media/")) && !target.contains(".."))
        || opendash_core::package_storage::parse_readable_theme_asset_path(target).is_some()
    {
        return true;
    }
    if (target.starts_with("./") || target.starts_with("../"))
        && let Some(rel) = css_rel_path
    {
        let path_only = target.split(['?', '#']).next().unwrap_or("").trim();
        let mut stack: Vec<&str> = rel
            .rsplit_once('/')
            .map(|(dir, _)| dir.split('/').filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        for seg in path_only.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    if stack.pop().is_none() {
                        return false;
                    }
                }
                _ => stack.push(seg),
            }
        }
        return !stack.is_empty();
    }
    false
}

/// Validates `<style>...</style>` CSS according to `allow_trusted_theme_markup`.
#[cfg(test)]
pub(crate) fn validate_style_tag_css(
    css: &str,
    allow_trusted_theme_markup: bool,
) -> Result<(), &'static str> {
    validate_safe_css_for_path_and_trust(css, None, allow_trusted_theme_markup)
}

/// Validates a post-render inline `style="..."` attribute value.
/// Decodes HTML5 character references first (browsers decode attribute entities like
/// `&#x2f;` emitted by MiniJinja `AutoEscape::Html` before CSS parsing), then strips
/// harmless empty `url('')` / `url("")` / `url()` before CSS validation.
#[cfg(test)]
pub(crate) fn validate_inline_style_attr_post_render(
    val: &str,
    allow_trusted_theme_markup: bool,
) -> Result<(), &'static str> {
    let decoded = opendash_core::richtext::decode_html5_entities(val);
    let cleaned = strip_empty_css_urls(&decoded);
    validate_style_tag_css(&cleaned, allow_trusted_theme_markup)
}

#[cfg(test)]
fn strip_empty_css_urls(css: &str) -> String {
    let lower = css.to_ascii_lowercase();
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len());
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find("url(") {
        let abs = idx + pos;
        out.push_str(&css[idx..abs]);
        let start = abs + 4;
        if let Some(end_abs) = find_css_url_close_local(bytes, start) {
            let raw_inner = css[start..end_abs].trim();
            let is_empty = if (raw_inner.starts_with('\'')
                && raw_inner.ends_with('\'')
                && raw_inner.len() >= 2)
                || (raw_inner.starts_with('"') && raw_inner.ends_with('"') && raw_inner.len() >= 2)
            {
                raw_inner[1..raw_inner.len() - 1].trim().is_empty()
            } else {
                raw_inner.is_empty()
            };
            if is_empty {
                out.push_str("none");
            } else {
                out.push_str(&css[abs..=end_abs]);
            }
            idx = end_abs + 1;
        } else {
            out.push_str(&css[abs..]);
            idx = css.len();
            break;
        }
    }
    if idx < css.len() {
        out.push_str(&css[idx..]);
    }
    out
}

#[cfg(test)]
fn find_css_url_close_local(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i = i.saturating_add(2);
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'\'' || b == b'"' {
            quote = Some(b);
        } else if b == b')' {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Validates CSS authored by an authenticated admin (Theme CSS asset / inline CSS):
/// permits `@import "https://..."`, modern CSS, custom properties, data/font URIs,
/// and blocks only NUL bytes and raw `</style` breakout.
pub fn validate_trusted_css_breakout_only(css: &str) -> Result<(), &'static str> {
    if css.contains('\0') {
        return Err("CSS không được chứa ký tự NUL.");
    }
    if css.to_ascii_lowercase().contains("</style") {
        return Err("CSS vi phạm an toàn thẻ đóng </style.");
    }
    Ok(())
}

/// Rejects forged internal server nonce/marker prefixes in authored template sources.
/// Full-document head/footer markers are excluded here because `prepare_full_document_source`
/// legitimately inserts them before composition compilation (while guarding raw source beforehand).
pub(crate) fn contains_forbidden_internal_marker(src: &str) -> bool {
    src.contains(super::CONTENT_SLOT_TOKEN)
        || src.contains("OD_CONTENT_")
        || src.contains(super::BLOCK_RICHTEXT_NONCE_PREFIX)
        || src.contains(super::BLOCK_CHILDREN_NONCE_PREFIX)
        || src.contains(super::ICON_NONCE_PREFIX)
        || src.contains(super::IMAGE_NONCE_PREFIX)
        || src.contains(super::HOOK_NONCE_PREFIX)
        || src.contains(super::PREVIEW_PART_NONCE_PREFIX)
        || src.contains(super::HEAD_END_MARKER)
        || src.contains(super::COMMERCE_CSS_MARKER)
}

/// Rejects all internal markers including full-document markers in declarative block templates.
pub(crate) fn contains_forbidden_block_marker(src: &str) -> bool {
    contains_forbidden_internal_marker(src)
        || src.contains(super::FULL_HEAD_MARKER)
        || src.contains(super::FULL_FOOTER_MARKER)
}

/// Lightweight post-render guard for inline `<style>...</style>` tags in trusted
/// theme and block output, skipping `<script>...</script>` rawtext so JS string
/// literals containing `<style` do not trigger false positives.
pub(crate) fn validate_trusted_rendered_style_tags(html: &str) -> Result<(), &'static str> {
    if html.contains('\0') {
        return Err("Template HTML chứa ký tự NUL.");
    }
    let bytes = html.as_bytes();
    let lower = html.to_ascii_lowercase();
    let mut i = 0usize;
    while i < bytes.len() {
        let next_style = lower[i..].find("<style").map(|p| i + p);
        let next_script = lower[i..].find("<script").map(|p| i + p);
        if let Some(script_pos) = next_script
            && next_style.is_none_or(|style_pos| script_pos < style_pos)
        {
            let after_script_name = bytes.get(script_pos + 7).copied();
            if (matches!(after_script_name, Some(b'>') | Some(b'/'))
                || after_script_name.is_some_and(|b| b.is_ascii_whitespace()))
                && let Some(open_gt) = lower[script_pos + 7..].find('>')
            {
                let content_start = script_pos + 7 + open_gt + 1;
                if let Some(end_rel) = lower[content_start..].find("</script")
                    && let Some(end_gt) = lower[content_start + end_rel + 8..].find('>')
                {
                    i = content_start + end_rel + 8 + end_gt + 1;
                    continue;
                }
            }
            i = script_pos + 7;
            continue;
        }
        let Some(tag_start) = next_style else {
            break;
        };
        let after_name = bytes.get(tag_start + 6).copied();
        if !(matches!(after_name, Some(b'>') | Some(b'/'))
            || after_name.is_some_and(|b| b.is_ascii_whitespace()))
        {
            i = tag_start + 6;
            continue;
        }
        let Some(gt_rel) = lower[tag_start + 6..].find('>') else {
            return Err("Thẻ <style> chưa được đóng.");
        };
        let open_end = tag_start + 6 + gt_rel + 1;
        if let Some(close_rel) = lower[open_end..].find("</style") {
            let close_pos = open_end + close_rel + "</style".len();
            if bytes.get(close_pos).copied() != Some(b'>') {
                return Err("Thẻ đóng </style> không được chứa khoảng trắng hoặc thuộc tính.");
            }
            i = close_pos + 1;
        } else {
            return Err("Thẻ <style> thiếu thẻ đóng </style>.");
        }
    }
    Ok(())
}

#[cfg(test)]
fn find_css_url_close(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b')' {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
fn safe_relative_css_url(css_rel_path: &str, url_ref: &str) -> bool {
    let path_only = url_ref.split(['?', '#']).next().unwrap_or("").trim();
    if path_only.is_empty() || path_only.starts_with('/') {
        return false;
    }
    let mut stack: Vec<&str> = css_rel_path
        .rsplit_once('/')
        .map(|(dir, _)| dir.split('/').filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    for seg in path_only.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if stack.pop().is_none() {
                    return false;
                }
            }
            other => {
                if other.contains('\\') || other.contains('\0') {
                    return false;
                }
                stack.push(other);
            }
        }
    }
    !stack.is_empty()
}

#[cfg(test)]
fn validate_safe_css_for_path_and_trust(
    css: &str,
    css_rel_path: Option<&str>,
    allow_remote_https: bool,
) -> Result<(), &'static str> {
    let lower = css.to_ascii_lowercase();
    validate_css_banned_directives(css, &lower, css_rel_path, allow_remote_https)?;

    let bytes = css.as_bytes();
    let mut idx = 0;
    while let Some(pos) = lower[idx..].find("url(") {
        let start = idx + pos + 4;
        let Some(end_abs) = find_css_url_close(bytes, start) else {
            return Err("CSS url(...) không hợp lệ.");
        };
        let raw_inner = css[start..end_abs].trim();
        let inner = raw_inner
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| {
                raw_inner
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
            })
            .unwrap_or(raw_inner)
            .trim();
        let inner_lower = inner.to_ascii_lowercase();
        if inner_lower.starts_with("javascript:")
            || inner_lower.starts_with("vbscript:")
            || inner_lower.starts_with("data:text/")
            || inner_lower.starts_with("data:application/javascript")
        {
            return Err("CSS url(...) chứa giao thức nguy hiểm.");
        }
        let is_safe_root_or_remote = ((inner.starts_with("/theme/")
            || inner.starts_with("/media/"))
            && !inner.contains(".."))
            || opendash_core::package_storage::parse_readable_theme_asset_path(inner).is_some()
            || opendash_core::media::valid_media_render_url(inner, false)
            || (allow_remote_https
                && (inner_lower.starts_with("https://")
                    || inner_lower.starts_with("data:image/")
                    || inner_lower.starts_with("data:font/")));
        let is_safe_rel = css_rel_path.is_some_and(|rel| {
            (inner.starts_with("./") || inner.starts_with("../"))
                && safe_relative_css_url(rel, inner)
        });
        if !is_safe_root_or_remote && !is_safe_rel {
            return Err("CSS url(...) is invalid or escapes the theme root.");
        }
        idx = end_abs + 1;
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn commerce_css_marker_is_forbidden_internal_marker() {
    assert!(contains_forbidden_internal_marker(
        "<head><!--OD_COMMERCE_CSS_SLOT--></head>"
    ));
    assert!(contains_forbidden_block_marker(
        "<!--OD_COMMERCE_CSS_SLOT-->"
    ));
}
