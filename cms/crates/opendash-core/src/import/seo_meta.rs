use std::collections::BTreeSet;
use url::Url;

use super::{WxrSeoFields, clamp_plain_text};

#[derive(Debug, Default)]
struct SeoCandidate {
    title: Option<String>,
    description: Option<String>,
    canonical_url: Option<String>,
    noindex: bool,
    og_image_attachment_id: Option<String>,
    og_image_url: Option<String>,
}

pub fn extract_wxr_seo(postmeta: &[(String, String)], post_title: &str) -> WxrSeoFields {
    let mut yoast = SeoCandidate::default();
    let mut rank_math = SeoCandidate::default();
    let mut aioseo = SeoCandidate::default();

    for (key, val) in postmeta {
        let k = key.trim();
        let v = val.trim();
        if v.is_empty() {
            continue;
        }
        match k {
            "_yoast_wpseo_title" => yoast.title = Some(v.to_owned()),
            "_yoast_wpseo_metadesc" => yoast.description = Some(v.to_owned()),
            "_yoast_wpseo_canonical" => yoast.canonical_url = Some(v.to_owned()),
            "_yoast_wpseo_meta-robots-noindex" if v == "1" => yoast.noindex = true,
            "_yoast_wpseo_opengraph-image-id" => {
                yoast.og_image_attachment_id = normalize_positive_id(v);
            }
            "_yoast_wpseo_opengraph-image" => yoast.og_image_url = Some(v.to_owned()),

            "rank_math_title" => rank_math.title = Some(v.to_owned()),
            "rank_math_description" => rank_math.description = Some(v.to_owned()),
            "rank_math_canonical_url" => rank_math.canonical_url = Some(v.to_owned()),
            "rank_math_robots" if contains_noindex_token(v) => rank_math.noindex = true,
            "rank_math_facebook_image_id" => {
                rank_math.og_image_attachment_id = normalize_positive_id(v);
            }
            "rank_math_facebook_image" => rank_math.og_image_url = Some(v.to_owned()),

            "_aioseo_title" => aioseo.title = Some(v.to_owned()),
            "_aioseo_description" => aioseo.description = Some(v.to_owned()),
            _ => {}
        }
    }

    // Strict plugin precedence: Yoast > RankMath > AIOSEO
    let raw_title = yoast.title.or(rank_math.title).or(aioseo.title);
    let raw_desc = yoast
        .description
        .or(rank_math.description)
        .or(aioseo.description);
    let raw_canonical = yoast.canonical_url.or(rank_math.canonical_url);
    let og_id = yoast
        .og_image_attachment_id
        .or(rank_math.og_image_attachment_id);
    let og_url = yoast.og_image_url.or(rank_math.og_image_url);

    WxrSeoFields {
        title: raw_title
            .map(|t| resolve_seo_template(&t, post_title))
            .and_then(|s| non_empty_clamped(&s, 120)),
        description: raw_desc
            .map(|d| resolve_seo_template(&d, post_title))
            .and_then(|s| non_empty_clamped(&s, 320)),
        canonical_url: raw_canonical.and_then(|u| sanitize_canonical_url(&u)),
        noindex: yoast.noindex || rank_math.noindex,
        og_image_attachment_id: og_id,
        og_image_url: og_url.and_then(|u| sanitize_canonical_url(&u)),
    }
}

fn normalize_positive_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit()) && trimmed != "0")
        .then(|| trimmed.to_owned())
}

fn contains_noindex_token(raw: &str) -> bool {
    raw.to_ascii_lowercase().contains("noindex")
}

fn resolve_seo_template(raw: &str, post_title: &str) -> String {
    let replaced = raw
        .replace("%%title%%", post_title)
        .replace("%title%", post_title);
    let mut out = String::with_capacity(replaced.len());
    let chars: Vec<char> = replaced.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            let dbl = i + 1 < chars.len() && chars[i + 1] == '%';
            let delim = if dbl { 2 } else { 1 };
            if let Some(end_rel) = find_closing_token(&chars[i + delim..], dbl) {
                let token: String = chars[i + delim..i + delim + end_rel].iter().collect();
                if !token.is_empty()
                    && token.len() <= 24
                    && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    i += delim + end_rel + delim;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    cleaned
        .trim_matches(|c: char| c == '-' || c == '|' || c == ' ')
        .to_owned()
}

fn find_closing_token(slice: &[char], double: bool) -> Option<usize> {
    let mut j = 0;
    while j < slice.len() && j < 26 {
        if double {
            if j + 1 < slice.len() && slice[j] == '%' && slice[j + 1] == '%' {
                return Some(j);
            }
        } else if slice[j] == '%' {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn non_empty_clamped(raw: &str, max_chars: usize) -> Option<String> {
    let (clamped, _) = clamp_plain_text(raw, max_chars);
    (!clamped.is_empty()).then_some(clamped)
}

/// Validates canonical URLs identically to `opendash_engine::seo::validate_seo_input`:
/// `http`/`https`, `<= 2048` bytes, no fragment, no userinfo, no control chars.
pub fn sanitize_canonical_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.chars().any(char::is_control)
        || trimmed.contains('#')
    {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
    {
        return None;
    }
    Some(parsed.to_string())
}

pub fn has_meaningful_seo(seo: &WxrSeoFields) -> bool {
    seo.title.is_some()
        || seo.description.is_some()
        || seo.canonical_url.is_some()
        || seo.noindex
        || seo.og_image_attachment_id.is_some()
        || seo.og_image_url.is_some()
}

pub fn collect_seo_og_urls(seo_urls: &[Option<String>]) -> BTreeSet<String> {
    seo_urls.iter().flatten().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_yoast_over_rankmath_and_clamps_fields() {
        let meta = vec![
            ("rank_math_title".into(), "RM Title".into()),
            (
                "_yoast_wpseo_title".into(),
                "%%title%% %%sep%% %%sitename%%".into(),
            ),
            ("_yoast_wpseo_metadesc".into(), "d".repeat(350)),
            (
                "_yoast_wpseo_canonical".into(),
                "https://old.example.com/post/#bad".into(),
            ),
            ("_yoast_wpseo_meta-robots-noindex".into(), "1".into()),
            ("_yoast_wpseo_opengraph-image-id".into(), "88".into()),
        ];
        let seo = extract_wxr_seo(&meta, "Hello World");
        assert_eq!(seo.title.as_deref(), Some("Hello World"));
        assert_eq!(
            seo.description.as_ref().map(|d| d.chars().count()),
            Some(320)
        );
        assert!(seo.canonical_url.is_none());
        assert!(seo.noindex);
        assert_eq!(seo.og_image_attachment_id.as_deref(), Some("88"));
    }

    #[test]
    fn falls_back_to_rankmath_and_aioseo() {
        let meta = vec![
            ("_aioseo_title".into(), "AIO Title".into()),
            ("rank_math_robots".into(), "index,nofollow".into()),
            (
                "rank_math_canonical_url".into(),
                "https://blog.example.com/clean-url".into(),
            ),
        ];
        let seo = extract_wxr_seo(&meta, "Post");
        assert_eq!(seo.title.as_deref(), Some("AIO Title"));
        assert!(!seo.noindex);
        assert_eq!(
            seo.canonical_url.as_deref(),
            Some("https://blog.example.com/clean-url")
        );
    }
}
