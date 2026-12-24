use url::Url;

use crate::id::valid_kebab_segment_with_limit;

use super::MAX_SOURCE_SCOPE_BYTES;

pub fn decode_percent_utf8_lossy(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (
                char::from(bytes[i + 1]).to_digit(16),
                char::from(bytes[i + 2]).to_digit(16),
            )
        {
            out.push(((h << 4) | l) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn transliterate_char(ch: char) -> Option<char> {
    if ch.is_ascii_alphanumeric() {
        return Some(ch.to_ascii_lowercase());
    }
    let mapped = match ch {
        'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ' | 'ặ'
        | 'ẳ' | 'ẵ' | 'À' | 'Á' | 'Ạ' | 'Ả' | 'Ã' | 'Â' | 'Ầ' | 'Ấ' | 'Ậ' | 'Ẩ' | 'Ẫ' | 'Ă'
        | 'Ằ' | 'Ắ' | 'Ặ' | 'Ẳ' | 'Ẵ' | 'ä' | 'å' | 'æ' | 'Ä' | 'Å' | 'Æ' => 'a',
        'đ' | 'Đ' | 'ð' | 'Ð' => 'd',
        'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' | 'È' | 'É' | 'Ẹ' | 'Ẻ'
        | 'Ẽ' | 'Ê' | 'Ề' | 'Ế' | 'Ệ' | 'Ể' | 'Ễ' | 'ë' | 'Ë' => 'e',
        'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' | 'Ì' | 'Í' | 'Ị' | 'Ỉ' | 'Ĩ' | 'î' | 'ï' | 'Î' | 'Ï' => {
            'i'
        }
        'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ' | 'ợ'
        | 'ở' | 'ỡ' | 'Ò' | 'Ó' | 'Ọ' | 'Ỏ' | 'Õ' | 'Ô' | 'Ồ' | 'Ố' | 'Ộ' | 'Ổ' | 'Ỗ' | 'Ơ'
        | 'Ờ' | 'Ớ' | 'Ợ' | 'Ở' | 'Ỡ' | 'ö' | 'ø' | 'Ö' | 'Ø' | 'œ' | 'Œ' => 'o',
        'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' | 'Ù' | 'Ú' | 'Ụ' | 'Ủ'
        | 'Ũ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ự' | 'Ử' | 'Ữ' | 'ü' | 'û' | 'Ü' | 'Û' => 'u',
        'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' | 'Ỳ' | 'Ý' | 'Ỵ' | 'Ỷ' | 'Ỹ' | 'ÿ' | 'Ÿ' => {
            'y'
        }
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ß' => 's',
        'ž' | 'Ž' => 'z',
        'š' | 'Š' => 's',
        'č' | 'Č' => 'c',
        'ř' | 'Ř' => 'r',
        'ł' | 'Ł' => 'l',
        _ => return None,
    };
    Some(mapped)
}

/// Sanitizes an arbitrary WordPress/UTF-8 slug or title into a canonical OpenDash
/// `[a-z][a-z0-9-]*` kebab segment up to `max_len` bytes.
pub fn normalize_kebab_slug(
    raw: &str,
    fallback_stem: &str,
    digit_prefix: &str,
    max_len: usize,
) -> String {
    let decoded = decode_percent_utf8_lossy(raw.trim());
    let mut slug = sanitize_ascii_kebab(&decoded);
    if slug.is_empty() {
        slug = sanitize_ascii_kebab(&decode_percent_utf8_lossy(fallback_stem));
    }
    if slug.is_empty() {
        slug = format!("{digit_prefix}item");
    }
    if slug
        .as_bytes()
        .first()
        .is_some_and(|b| !b.is_ascii_lowercase())
    {
        slug = format!("{digit_prefix}{slug}");
    }
    truncate_kebab(&mut slug, max_len.clamp(2, 64));
    debug_assert!(valid_kebab_segment_with_limit(&slug, 64));
    slug
}

fn sanitize_ascii_kebab(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(96));
    let mut prev_dash = false;
    for ch in input.chars() {
        if let Some(ascii) = transliterate_char(ch) {
            out.push(ascii);
            prev_dash = false;
        } else if !('\u{0300}'..='\u{036F}').contains(&ch) && !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn truncate_kebab(slug: &mut String, max_len: usize) {
    if slug.len() > max_len {
        slug.truncate(max_len);
        while slug.ends_with('-') {
            slug.pop();
        }
    }
}

pub fn fit_slug_with_suffix(base: &str, suffix_num: usize, max_len: usize) -> String {
    let cap = max_len.clamp(8, 64);
    let suffix = format!("-{suffix_num}");
    let head_cap = cap.saturating_sub(suffix.len()).max(1);
    let mut stem = base.to_owned();
    truncate_kebab(&mut stem, head_cap);
    if stem.is_empty()
        || stem
            .as_bytes()
            .first()
            .is_some_and(|b| !b.is_ascii_lowercase())
    {
        stem = "p".to_owned();
    }
    let out = format!("{stem}{suffix}");
    debug_assert!(valid_kebab_segment_with_limit(&out, 64));
    out
}

pub fn clamp_plain_text(raw: &str, max_chars: usize) -> (String, bool) {
    let filtered: String = raw
        .chars()
        .filter(|&c| c == ' ' || c == '\n' || c == '\t' || !c.is_control())
        .collect();
    let trimmed = filtered.trim();
    let count = trimmed.chars().count();
    if count <= max_chars {
        return (trimmed.to_owned(), false);
    }
    let clamped: String = trimmed.chars().take(max_chars).collect();
    (clamped.trim_end().to_owned(), true)
}

pub fn normalize_entry_title(raw: &str, post_id: &str) -> (String, bool) {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.is_empty() {
        let fb = format!("Untitled (#{post_id})");
        return (fb.chars().take(200).collect(), true);
    }
    let count = clean.chars().count();
    if count > 200 {
        return (clean.chars().take(200).collect(), true);
    }
    (clean, false)
}

pub fn normalize_term_name(raw: &str, external_id: &str) -> (String, bool) {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.is_empty() {
        let fb = format!("Term (#{external_id})");
        return (fb.chars().take(120).collect(), true);
    }
    let count = clean.chars().count();
    if count > 120 {
        return (clean.chars().take(120).collect(), true);
    }
    (clean, false)
}

pub fn normalize_excerpt(raw: &str) -> (String, bool) {
    clamp_plain_text(raw, 2_000)
}

/// Normalizes a site URL into a deterministic `source_scope` (`host[:port][/path]`)
/// bounded to `MAX_SOURCE_SCOPE_BYTES = 255`.
pub fn normalize_source_scope_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = Url::parse(trimmed)
        .or_else(|_| Url::parse(&format!("https://{trimmed}")))
        .ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let mut scope = match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    };
    let path = parsed.path().trim_matches('/');
    if !path.is_empty() {
        scope.push('/');
        scope.push_str(&path.to_ascii_lowercase());
    }
    if scope.len() <= MAX_SOURCE_SCOPE_BYTES {
        return Some(scope);
    }
    let digest = fnv1a_128_hex(scope.as_bytes());
    let host_only = parsed.host_str()?.to_ascii_lowercase();
    let prefix_len = MAX_SOURCE_SCOPE_BYTES.saturating_sub(digest.len() + 1);
    let head = host_only
        .get(..prefix_len.min(host_only.len()))
        .unwrap_or("scope");
    Some(format!("{head}#{digest}"))
}

fn fnv1a_128_hex(bytes: &[u8]) -> String {
    let mut hash: u128 = 0x6c62272e07bb0142_62b821756295c58d;
    for &b in bytes {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(0x0000000001000000_000000000000013b);
    }
    format!("{hash:032x}")
}

/// Validates and converts `YYYY-MM-DD HH:MM:SS` UTC into canonical `YYYY-MM-DDTHH:MM:SSZ`.
pub fn parse_wp_gmt_datetime(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.len() != 19 || t.starts_with("0000-") {
        return None;
    }
    let b = t.as_bytes();
    if b[4] != b'-'
        || b[7] != b'-'
        || (b[10] != b' ' && b[10] != b'T')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, m, d, hh, mm, ss): (i32, u32, u32, u32, u32, u32) = (
        t[0..4].parse().ok()?,
        t[5..7].parse().ok()?,
        t[8..10].parse().ok()?,
        t[11..13].parse().ok()?,
        t[14..16].parse().ok()?,
        t[17..19].parse().ok()?,
    );
    if !(1970..=2100).contains(&y) || !(1..=12).contains(&m) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let max_day = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        _ => 28,
    };
    (1..=max_day)
        .contains(&d)
        .then(|| format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z"))
}

pub(crate) fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';').filter(|&i| i > 0 && i <= 12) {
            let ent = &after[..semi];
            let decoded = match ent {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(|v| (v != 0).then(|| char::from_u32(v)).flatten())
                }
                _ if ent.starts_with('#') => ent[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(|v| (v != 0).then(|| char::from_u32(v)).flatten()),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

pub(crate) fn attr_get<'a>(attrs: &'a [(String, String)], key: &str) -> &'a str {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

pub(crate) fn meta_find(meta: &[(String, String)], key: &str) -> Option<String> {
    meta.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim().to_owned())
}

pub(crate) fn may_need_more_prefix(rem: &[u8]) -> bool {
    b"<![CDATA[".starts_with(rem) || b"<!--".starts_with(rem) || b"<?".starts_with(rem)
}

pub(crate) fn find_tag_close(rem: &[u8]) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, &b) in rem.iter().enumerate() {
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

pub(crate) fn utf8_safe_split(bytes: &[u8]) -> usize {
    for back in 0..bytes.len().min(3) {
        let idx = bytes.len() - 1 - back;
        let b = bytes[idx];
        if b & 0b1000_0000 == 0 {
            return bytes.len();
        }
        if b & 0b1100_0000 == 0b1100_0000 {
            let need = if b & 0b1110_0000 == 0b1100_0000 {
                2
            } else if b & 0b1111_0000 == 0b1110_0000 {
                3
            } else {
                4
            };
            return if bytes.len() - idx < need {
                idx
            } else {
                bytes.len()
            };
        }
    }
    bytes.len()
}

pub(crate) fn parse_xml_start_tag(
    body: &str,
) -> Result<(String, Vec<(String, String)>), super::WxrParseError> {
    let mut parts = body.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or("").trim();
    if name.is_empty() {
        return Err(super::WxrParseError::InvalidXml(
            "Missing XML tag name.".into(),
        ));
    }
    let mut attrs = Vec::new();
    if let Some(rest) = parts.next() {
        let (b, mut i) = (rest.as_bytes(), 0);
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
            let k = rest[ks..i].to_owned();
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= b.len() || b[i] != b'=' {
                continue;
            }
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                i += 1;
                let vs = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                attrs.push((k, decode_xml_entities(&rest[vs..i])));
                if i < b.len() {
                    i += 1;
                }
            }
        }
    }
    Ok((name.to_owned(), attrs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_vietnamese_percent_encoded_and_digit_slugs() {
        assert_eq!(
            normalize_kebab_slug("Hướng Dẫn Đọc Báo Cáo 2026!", "", "p-", 64),
            "huong-dan-doc-bao-cao-2026"
        );
        assert_eq!(
            normalize_kebab_slug("h%C6%B0%E1%BB%9Bng-d%E1%BA%ABn", "", "p-", 64),
            "huong-dan"
        );
        assert_eq!(
            normalize_kebab_slug("2026-sale", "", "p-", 64),
            "p-2026-sale"
        );
        assert_eq!(normalize_kebab_slug("123", "", "t-", 64), "t-123");
    }

    #[test]
    fn suffix_and_clamps_stay_within_core_bounds() {
        let long_base = "a".repeat(64);
        let suffixed = fit_slug_with_suffix(&long_base, 12, 64);
        assert_eq!(suffixed.len(), 64);
        assert!(valid_kebab_segment_with_limit(&suffixed, 64));

        let (title, changed) = normalize_entry_title(&"b".repeat(250), "42");
        assert!(changed);
        assert_eq!(title.chars().count(), 200);

        let (term, tchanged) = normalize_term_name(&"c".repeat(150), "9");
        assert!(tchanged);
        assert_eq!(term.chars().count(), 120);
    }

    #[test]
    fn normalizes_source_scope_consistently() {
        assert_eq!(
            normalize_source_scope_url("HTTPS://Example.COM/Blog/"),
            Some("example.com/blog".to_owned())
        );
        let very_long = format!("https://example.com/{}", "segment/".repeat(40));
        let compact = normalize_source_scope_url(&very_long).unwrap();
        assert!(compact.len() <= MAX_SOURCE_SCOPE_BYTES);
    }
}
