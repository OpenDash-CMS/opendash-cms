use std::collections::{BTreeMap, BTreeSet};

use url::Url;

use crate::redirects::normalize_redirect_source_path;
use crate::richtext::decode_html5_entities;

const FORBIDDEN_OPENDASH_MARKERS: &[&str] = &[
    "OD_CONTENT_SLOT_COMPILE_MARKER",
    "OD_CONTENT_",
    "OD_RICHTEXT_",
    "__OD_CHILDREN_NONCE_",
    "OD_ICON_",
    "OD_IMAGE_",
    "OD_HOOK_",
    "OD_PREVIEW_PART_",
    "<!-- OD_FULL_DOCUMENT_HEAD -->",
    "<!-- OD_FULL_DOCUMENT_FOOTER -->",
    "<!-- opendash-head-end -->",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WxrRedirectSkipReason {
    MissingOrExternalHost,
    RootOrQueryPath,
    ReservedSystemRoot,
    InvalidOrUnsafePath,
}

pub fn clean_wp_html(raw: &str, strip_shortcodes: bool) -> String {
    let mut s = raw.replace('\0', "");
    s = strip_wp_block_comments(&s);
    if strip_shortcodes {
        s = strip_wp_shortcodes(&s);
    }
    neutralize_internal_markers(&s)
}

fn strip_wp_block_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find("<!--") {
        let after = &rest[idx..];
        let is_wp = after.starts_with("<!-- wp:") || after.starts_with("<!-- /wp:");
        if is_wp && let Some(end_idx) = after.find("-->") {
            out.push_str(&rest[..idx]);
            rest = &after[end_idx + 3..];
            continue;
        }
        out.push_str(&rest[..idx + 4]);
        rest = &rest[idx + 4..];
    }
    out.push_str(rest);
    out
}

fn strip_wp_shortcodes(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let after = &input[i + 1..];
            let trimmed = after.strip_prefix('/').unwrap_or(after);
            let is_tag = trimmed
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic);
            if is_tag && let Some(close) = find_shortcode_end(after) {
                let inner = &after[..close];
                let tag_name = inner
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '=' || c == '/')
                    .next()
                    .unwrap_or("");
                if is_wp_shortcode_tag(tag_name) {
                    i += 1 + close + 1;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_shortcode_end(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in s.bytes().enumerate() {
        if idx > 1024 {
            return None;
        }
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'<' || b == b'\n' => return None,
            None if b == b']' => return Some(idx),
            None => {}
        }
    }
    None
}

fn is_wp_shortcode_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 40
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        && (tag.contains('_')
            || matches!(
                tag.to_ascii_lowercase().as_str(),
                "caption"
                    | "gallery"
                    | "audio"
                    | "video"
                    | "embed"
                    | "playlist"
                    | "vc"
                    | "row"
                    | "column"
                    | "tab"
                    | "tabs"
                    | "button"
            ))
}

fn neutralize_internal_markers(input: &str) -> String {
    let mut out = input
        .replace("<!-- od:", "<!-- x-od:")
        .replace("<!-- /od:", "<!-- /x-od:");
    for marker in FORBIDDEN_OPENDASH_MARKERS {
        if out.contains(marker) {
            out = out.replace(marker, "");
        }
    }
    out
}

pub fn extract_candidate_image_urls(html: &str, base_site_url: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut cursor = 0;
    let lower = html.to_ascii_lowercase();
    while let Some(rel) = lower[cursor..].find("<img") {
        let start = cursor + rel;
        let next_char = lower.as_bytes().get(start + 4).copied();
        if !matches!(next_char, Some(b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>')) {
            cursor = start + 4;
            continue;
        }
        let Some(end_rel) = find_tag_end(&html[start..]) else {
            break;
        };
        let tag = &html[start..start + end_rel + 1];
        let attrs = parse_tag_attrs(tag);
        let candidate = pick_img_src(&attrs)
            .and_then(|raw| resolve_image_url(&decode_html5_entities(&raw), base_site_url));
        if let Some(url) = candidate
            && seen.insert(url.clone())
        {
            out.push(url);
        }
        cursor = start + end_rel + 1;
    }
    out
}

pub fn rewrite_html_media_urls(
    html: &str,
    url_to_media_id: &BTreeMap<String, String>,
    base_site_url: Option<&str>,
) -> String {
    if url_to_media_id.is_empty() {
        return html.to_owned();
    }
    let out = rewrite_imgs(html, url_to_media_id, base_site_url);
    rewrite_wrapping_attachment_links(&out, url_to_media_id, base_site_url)
}

fn rewrite_imgs(
    html: &str,
    url_to_media_id: &BTreeMap<String, String>,
    base_site_url: Option<&str>,
) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find("<img") {
        let start = cursor + rel;
        let next_char = lower.as_bytes().get(start + 4).copied();
        if !matches!(next_char, Some(b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>')) {
            out.push_str(&html[cursor..start + 4]);
            cursor = start + 4;
            continue;
        }
        let Some(end_rel) = find_tag_end(&html[start..]) else {
            break;
        };
        out.push_str(&html[cursor..start]);
        let tag = &html[start..start + end_rel + 1];
        let attrs = parse_tag_attrs(tag);
        let mapped_id = pick_img_src(&attrs)
            .and_then(|raw| resolve_image_url(&decode_html5_entities(&raw), base_site_url))
            .and_then(|resolved| url_to_media_id.get(&resolved).cloned());
        if let Some(media_id) = mapped_id {
            let alt = attr_value(&attrs, "alt")
                .map(|v| clamp_alt(&decode_html5_entities(&v)))
                .unwrap_or_default();
            out.push_str("<img src=\"/media/");
            out.push_str(&media_id);
            out.push_str("/file\" data-od-media-id=\"");
            out.push_str(&media_id);
            out.push_str("\" alt=\"");
            push_attr_escaped(&mut out, &alt);
            out.push_str("\">");
        } else {
            out.push_str(tag);
        }
        cursor = start + end_rel + 1;
    }
    out.push_str(&html[cursor..]);
    out
}

fn rewrite_wrapping_attachment_links(
    html: &str,
    url_to_media_id: &BTreeMap<String, String>,
    base_site_url: Option<&str>,
) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find("<a") {
        let start = cursor + rel;
        if !matches!(
            lower.as_bytes().get(start + 2),
            Some(b' ' | b'\t' | b'\r' | b'\n')
        ) {
            out.push_str(&html[cursor..start + 2]);
            cursor = start + 2;
            continue;
        }
        let Some(open_end_rel) = find_tag_end(&html[start..]) else {
            break;
        };
        let open_tag = &html[start..start + open_end_rel + 1];
        let body_start = start + open_end_rel + 1;
        let Some(close_rel) = lower[body_start..].find("</a>") else {
            break;
        };
        let inner = html[body_start..body_start + close_rel].trim();
        let attrs = parse_tag_attrs(open_tag);
        let mapped = attr_value(&attrs, "href")
            .and_then(|href| resolve_image_url(&decode_html5_entities(&href), base_site_url))
            .and_then(|u| url_to_media_id.get(&u))
            .filter(|id| {
                inner.starts_with("<img ")
                    && inner.ends_with('>')
                    && !inner[5..inner.len() - 1].contains('<')
                    && inner.contains(&format!("/media/{id}/file"))
            });
        if let Some(media_id) = mapped {
            out.push_str(&html[cursor..start]);
            out.push_str("<a href=\"/media/");
            out.push_str(media_id);
            out.push_str("/file\">");
            out.push_str(&html[body_start..body_start + close_rel]);
            out.push_str("</a>");
            cursor = body_start + close_rel + 4;
            continue;
        }
        out.push_str(&html[cursor..body_start]);
        cursor = body_start;
    }
    out.push_str(&html[cursor..]);
    out
}

pub fn extract_wp_path(
    raw_link: &str,
    base_site_url: Option<&str>,
) -> Result<String, WxrRedirectSkipReason> {
    let trimmed = raw_link.trim();
    if trimmed.is_empty() {
        return Err(WxrRedirectSkipReason::MissingOrExternalHost);
    }
    let parsed = Url::parse(trimmed).map_err(|_| WxrRedirectSkipReason::InvalidOrUnsafePath)?;
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(WxrRedirectSkipReason::RootOrQueryPath);
    }
    let mut base_prefix = String::new();
    if let Some(base_raw) = base_site_url
        && let Ok(base_url) = Url::parse(base_raw)
    {
        if base_url.host_str().map(str::to_ascii_lowercase)
            != parsed.host_str().map(str::to_ascii_lowercase)
        {
            return Err(WxrRedirectSkipReason::MissingOrExternalHost);
        }
        let bpath = base_url.path().trim_end_matches('/');
        if !bpath.is_empty() && bpath != "/" {
            base_prefix = bpath.to_owned();
        }
    }
    let mut rel_path = parsed.path().to_owned();
    if !base_prefix.is_empty() {
        if let Some(rest) = rel_path.strip_prefix(&base_prefix)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            rel_path = if rest.is_empty() {
                "/".to_owned()
            } else {
                rest.to_owned()
            };
        } else {
            return Err(WxrRedirectSkipReason::MissingOrExternalHost);
        }
    }
    if rel_path == "/" {
        return Err(WxrRedirectSkipReason::RootOrQueryPath);
    }
    match normalize_redirect_source_path(&rel_path) {
        Ok(norm) => Ok(norm),
        Err(crate::redirects::RedirectValidationError::SourcePathReservedRoot) => {
            Err(WxrRedirectSkipReason::ReservedSystemRoot)
        }
        Err(_) => Err(WxrRedirectSkipReason::InvalidOrUnsafePath),
    }
}

pub fn resolve_image_url(raw: &str, base_site_url: Option<&str>) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with("data:") {
        return None;
    }
    let base = base_site_url.and_then(|b| Url::parse(b).ok());
    let resolved = if trimmed.starts_with("//") {
        let scheme = base.as_ref().map(|u| u.scheme()).unwrap_or("https");
        Url::parse(&format!("{scheme}:{trimmed}")).ok()?
    } else if let Ok(abs) = Url::parse(trimmed) {
        abs
    } else {
        base?.join(trimmed).ok()?
    };
    if !matches!(resolved.scheme(), "http" | "https") || resolved.host_str().is_none() {
        return None;
    }
    Some(resolved.to_string())
}

fn find_tag_end(tag_slice: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in tag_slice.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_tag_attrs(tag: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let inner = tag
        .trim_start_matches(|c: char| c != ' ' && c != '\t' && c != '\n' && c != '\r' && c != '>')
        .trim_end_matches('>')
        .trim_end_matches('/')
        .trim();
    let b = inner.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let ks = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' {
            i += 1;
        }
        if i == ks {
            break;
        }
        let key = inner[ks..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != b'=' {
            attrs.push((key, String::new()));
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let val = if b[i] == b'"' || b[i] == b'\'' {
            let q = b[i];
            i += 1;
            let vs = i;
            while i < b.len() && b[i] != q {
                i += 1;
            }
            let out = inner[vs..i].to_owned();
            if i < b.len() {
                i += 1;
            }
            out
        } else {
            let vs = i;
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            inner[vs..i].to_owned()
        };
        attrs.push((key, val));
    }
    attrs
}

fn attr_value(attrs: &[(String, String)], key: &str) -> Option<String> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn pick_img_src(attrs: &[(String, String)]) -> Option<String> {
    let src = attr_value(attrs, "src");
    if let Some(ref s) = src
        && !s.trim().is_empty()
        && !s.trim_start().starts_with("data:")
    {
        return Some(s.clone());
    }
    attr_value(attrs, "data-src")
        .or_else(|| attr_value(attrs, "data-lazy-src"))
        .or_else(|| attr_value(attrs, "data-orig-file"))
        .filter(|s| !s.trim().is_empty() && !s.trim_start().starts_with("data:"))
}

fn clamp_alt(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn push_attr_escaped(out: &mut String, raw: &str) {
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::richtext::{MAX_RICHTEXT_INPUT_BYTES, validate_unfiltered_html};

    #[test]
    fn rewrites_canonical_img_and_wrapping_link_preserving_alt() {
        let id = "a".repeat(64);
        let raw = "<!-- wp:image --><a href=\"https://wp.example.com/wp-content/uploads/hero.jpg\"><img src=\"https://wp.example.com/wp-content/uploads/hero.jpg\" srcset=\"https://wp.example.com/hero-300.jpg 300w\" data-attachment-id=\"7\" alt=\"Hero &quot;Banner&quot;\"></a><!-- /wp:image -->";
        let cleaned = clean_wp_html(raw, true);
        let mut map = BTreeMap::new();
        map.insert(
            "https://wp.example.com/wp-content/uploads/hero.jpg".to_owned(),
            id.clone(),
        );
        let rewritten = rewrite_html_media_urls(&cleaned, &map, Some("https://wp.example.com"));
        assert!(rewritten.contains(&format!("<img src=\"/media/{id}/file\" data-od-media-id=\"{id}\" alt=\"Hero &quot;Banner&quot;\">")));
        assert!(rewritten.contains(&format!("<a href=\"/media/{id}/file\">")));
        assert!(!rewritten.contains("srcset"));
        assert!(!rewritten.contains("<!-- wp:"));
        assert!(validate_unfiltered_html(&rewritten, MAX_RICHTEXT_INPUT_BYTES, false).is_ok());
    }

    #[test]
    fn neutralizes_internal_markers_and_extracts_redirect_paths() {
        let dirty = "<!-- od:core/text -->OD_CONTENT_SLOT_COMPILE_MARKER\0<p>Hi</p>";
        let cleaned = clean_wp_html(dirty, true);
        assert!(validate_unfiltered_html(&cleaned, MAX_RICHTEXT_INPUT_BYTES, false).is_ok());

        assert_eq!(
            extract_wp_path(
                "https://old.site/blog/2026/01/hello-world/",
                Some("https://old.site/blog")
            ),
            Ok("/2026/01/hello-world".to_owned())
        );
        assert_eq!(
            extract_wp_path("https://old.site/admin/foo", Some("https://old.site")),
            Err(WxrRedirectSkipReason::ReservedSystemRoot)
        );
    }
}
