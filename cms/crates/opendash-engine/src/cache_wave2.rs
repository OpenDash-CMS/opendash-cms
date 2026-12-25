//! Bounded epoch- and host-keyed LRU caches for Wave 2 public edge filters
//! (`filter:nav/menu_items`, `filter:seo/robots_txt`, `filter:public/not_found`),
//! embedded inside [`crate::cache::ExtensionRenderCache`].

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    hash::Hash,
    sync::Mutex,
};

use crate::storage::menu::MenuViewModel;
use opendash_core::id::is_reserved_system_root;
use opendash_core::redirects::{decode_safe_legacy_request_path, normalize_redirect_target_url};

pub const NAV_MENU_CACHE_MAX_ENTRIES: usize = 128;
pub const NAV_MENU_CACHE_MAX_BYTES: usize = 64 * 1024;
pub const ROBOTS_TXT_CACHE_MAX_ENTRIES: usize = 8;
pub const ROBOTS_TXT_CACHE_MAX_BYTES: usize = 32 * 1024;
pub const NOT_FOUND_CACHE_MAX_ENTRIES: usize = 256;
pub const NOT_FOUND_CACHE_MAX_BYTES: usize = 4 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NavMenuCacheKey {
    pub site_data_epoch: u64,
    pub origin_host: String,
    pub menu_key: String,
    pub locale: String,
    pub is_customer_logged_in: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RobotsTxtCacheKey {
    pub site_data_epoch: u64,
    pub origin_host: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NotFoundCacheKey {
    pub site_data_epoch: u64,
    pub origin_host: String,
    pub locale: String,
    pub lookup_path: String,
    pub normalized_raw_query: String,
}

struct LruBucket<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K, V> Default for LruBucket<K, V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

struct BoundedLruMap<K, V> {
    max_entries: usize,
    max_bytes: usize,
    inner: Mutex<LruBucket<K, V>>,
}

impl<K: Eq + Hash + Clone, V: Clone> BoundedLruMap<K, V> {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes,
            inner: Mutex::new(LruBucket::default()),
        }
    }

    fn get(&self, key: &K) -> Option<V> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let val = guard.map.get(key).cloned()?;
        if let Some(pos) = guard.order.iter().position(|k| k == key) {
            guard.order.remove(pos);
        }
        guard.order.push_back(key.clone());
        Some(val)
    }

    fn insert(&self, key: K, val: V, approx_bytes: usize) {
        if approx_bytes > self.max_bytes {
            return;
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.map.contains_key(&key) {
            if let Some(pos) = guard.order.iter().position(|k| k == &key) {
                guard.order.remove(pos);
            }
        } else {
            while guard.map.len() >= self.max_entries {
                if let Some(oldest) = guard.order.pop_front() {
                    guard.map.remove(&oldest);
                } else {
                    break;
                }
            }
        }
        guard.map.insert(key.clone(), val);
        guard.order.push_back(key);
    }

    fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.map.clear();
        guard.order.clear();
    }
}

pub struct Wave2Caches {
    nav_menus: BoundedLruMap<NavMenuCacheKey, MenuViewModel>,
    robots_txt: BoundedLruMap<RobotsTxtCacheKey, String>,
    not_found_redirects: BoundedLruMap<NotFoundCacheKey, Option<(u16, String)>>,
}

impl Default for Wave2Caches {
    fn default() -> Self {
        Self::new()
    }
}

impl Wave2Caches {
    pub fn new() -> Self {
        Self {
            nav_menus: BoundedLruMap::new(NAV_MENU_CACHE_MAX_ENTRIES, NAV_MENU_CACHE_MAX_BYTES),
            robots_txt: BoundedLruMap::new(
                ROBOTS_TXT_CACHE_MAX_ENTRIES,
                ROBOTS_TXT_CACHE_MAX_BYTES,
            ),
            not_found_redirects: BoundedLruMap::new(
                NOT_FOUND_CACHE_MAX_ENTRIES,
                NOT_FOUND_CACHE_MAX_BYTES,
            ),
        }
    }

    pub fn get_nav_menu(&self, key: &NavMenuCacheKey) -> Option<MenuViewModel> {
        self.nav_menus.get(key)
    }

    pub fn insert_nav_menu(&self, key: NavMenuCacheKey, val: MenuViewModel) {
        let bytes = serde_json::to_vec(&val)
            .map(|b| b.len())
            .unwrap_or(usize::MAX);
        self.nav_menus.insert(key, val, bytes);
    }

    pub fn get_robots_txt(&self, key: &RobotsTxtCacheKey) -> Option<String> {
        self.robots_txt.get(key)
    }

    pub fn insert_robots_txt(&self, key: RobotsTxtCacheKey, val: String) {
        let bytes = val.len();
        self.robots_txt.insert(key, val, bytes);
    }

    pub fn get_not_found(&self, key: &NotFoundCacheKey) -> Option<Option<(u16, String)>> {
        self.not_found_redirects.get(key)
    }

    pub fn insert_not_found(&self, key: NotFoundCacheKey, val: Option<(u16, String)>) {
        let bytes = match &val {
            Some((_, loc)) => 16 + loc.len(),
            None => 16,
        };
        self.not_found_redirects.insert(key, val, bytes);
    }

    pub fn clear(&self) {
        self.nav_menus.clear();
        self.robots_txt.clear();
        self.not_found_redirects.clear();
    }
}

const SENTINEL_PREFIXES: &[&str] = &[
    "__OD_CHILDREN_NONCE_",
    "__OD_",
    "OD_RT_",
    "OD_RICHTEXT_",
    "OD_IMG_",
    "OD_ICON_",
    "OD_HOOK_",
    "OD_BLOCK_",
    "OD_COMMERCE_",
    "OD_TPL_",
    "OD_SLOT_",
];

fn match_sentinel_at(bytes: &[u8], i: usize) -> Option<usize> {
    let rest = std::str::from_utf8(&bytes[i..]).ok()?;
    for prefix in SENTINEL_PREFIXES {
        if rest.starts_with(prefix) {
            let mut end = i + prefix.len();
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_' || bytes[end] == b'-')
            {
                end += 1;
            }
            return Some(end);
        }
    }
    None
}

pub fn extract_od_token_multiset(text: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let at_boundary = i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
        if at_boundary && let Some(end) = match_sentinel_at(bytes, i) {
            if let Ok(tok) = std::str::from_utf8(&bytes[i..end]) {
                *counts.entry(tok.to_owned()).or_insert(0) += 1;
            }
            i = end;
            continue;
        }
        i += 1;
    }
    counts
}

pub fn has_untrusted_od_sentinel(text: &str) -> bool {
    text.contains('\0') || !extract_od_token_multiset(text).is_empty()
}

pub fn validate_builder_token_multiset(baseline: &BTreeMap<String, usize>, output: &str) -> bool {
    if output.contains('\0') {
        return false;
    }
    extract_od_token_multiset(output)
        .into_iter()
        .all(|(tok, cnt)| baseline.get(&tok).is_some_and(|&base_cnt| cnt <= base_cnt))
}

const RESERVED_DISALLOW: [&str; 4] = ["/admin", "/builder", "/api", "/auth"];
const RESERVED_SITEMAP_PREFIXES: [&str; 10] = [
    "/admin",
    "/api",
    "/auth",
    "/builder",
    "/preview",
    "/mcp",
    "/oauth",
    "/sitemap.xml",
    "/sitemaps",
    "/robots.txt",
];

fn decode_path_opt(raw: &str) -> Option<String> {
    if raw.contains('%') {
        decode_safe_legacy_request_path(raw).ok()
    } else {
        Some(raw.to_owned())
    }
}

fn origin_matches_url(origin: Option<&str>, url_str: &str) -> bool {
    let Some(base) = origin.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let (Ok(o), Ok(u)) = (url::Url::parse(base), url::Url::parse(url_str)) else {
        return false;
    };
    o.scheme().eq_ignore_ascii_case(u.scheme())
        && o.port_or_known_default() == u.port_or_known_default()
        && o.host_str()
            .is_some_and(|oh| u.host_str().is_some_and(|uh| oh.eq_ignore_ascii_case(uh)))
}

fn decode_robots_rule_path(raw: &str) -> Option<String> {
    let mut cur = raw.replace('\\', "/");
    for _ in 0..2 {
        if !cur.contains('%') {
            return Some(cur);
        }
        let b = cur.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                if i + 2 >= b.len() {
                    return None;
                }
                let hi = char::from(b[i + 1]).to_digit(16)?;
                let lo = char::from(b[i + 2]).to_digit(16)?;
                let byte = ((hi << 4) | lo) as u8;
                if byte <= 0x1F || byte == 0x7F {
                    return None;
                }
                out.push(byte);
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        cur = String::from_utf8(out).ok()?;
    }
    (!cur.contains('%')).then_some(cur)
}

fn is_reserved_allow_rule(rule_val: &str) -> bool {
    let raw = rule_val.split('#').next().unwrap_or(rule_val).trim();
    if raw.is_empty() || raw == "/" {
        return false;
    }
    let prefix = raw.split('*').next().unwrap_or(raw).trim_end_matches('$');
    // Fail closed on invalid/control percent escapes or backslash aliasing in robots Allow rules.
    let Some(decoded) = decode_robots_rule_path(prefix) else {
        return true;
    };
    let check = format!("/{}", decoded.trim_start_matches('/').to_ascii_lowercase());
    RESERVED_DISALLOW.iter().any(|r| {
        check == *r || check.starts_with(&format!("{r}/")) || check.starts_with(&format!("{r}?"))
    })
}

pub fn harden_robots_txt(raw_text: &str, public_origin: Option<&str>) -> String {
    let mut out = Vec::new();
    let (mut has_star, mut in_group, mut has_dir) = (false, false, false);
    let mut seen = [false; 4];
    let flush = |out: &mut Vec<String>, seen: &mut [bool; 4]| {
        for (i, res) in RESERVED_DISALLOW.iter().enumerate() {
            if !seen[i] {
                out.push(format!("Disallow: {res}"));
            }
        }
        *seen = [false; 4];
    };
    let canon_sitemap = public_origin
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|o| format!("{}/sitemap.xml", o.trim_end_matches('/')));

    for line in raw_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let Some((k, v_raw)) = line.split_once(':') else {
            continue;
        };
        let (key, val) = (k.trim(), v_raw.split('#').next().unwrap_or(v_raw).trim());
        if val.is_empty() {
            continue;
        }
        if key.eq_ignore_ascii_case("user-agent") {
            if in_group && has_dir {
                flush(&mut out, &mut seen);
            }
            has_star |= val == "*";
            (in_group, has_dir) = (true, false);
            out.push(format!("User-agent: {val}"));
        } else if key.eq_ignore_ascii_case("sitemap") {
            if in_group {
                flush(&mut out, &mut seen);
                (in_group, has_dir) = (false, false);
            }
            if origin_matches_url(public_origin, val) && canon_sitemap.as_deref() != Some(val) {
                out.push(format!("Sitemap: {val}"));
            }
        } else if in_group && key.eq_ignore_ascii_case("allow") {
            if !is_reserved_allow_rule(val) {
                has_dir = true;
                out.push(format!("Allow: {val}"));
            }
        } else if in_group && key.eq_ignore_ascii_case("disallow") {
            has_dir = true;
            for (i, r) in RESERVED_DISALLOW.iter().enumerate() {
                if val == *r {
                    seen[i] = true;
                }
            }
            out.push(format!("Disallow: {val}"));
        } else if in_group {
            has_dir = true;
            out.push(format!("{key}: {val}"));
        }
    }
    if in_group {
        flush(&mut out, &mut seen);
    }
    if !has_star {
        out.extend(["User-agent: *".into(), "Allow: /".into()]);
        out.extend(RESERVED_DISALLOW.iter().map(|r| format!("Disallow: {r}")));
    }
    if let Some(s) = canon_sitemap {
        out.push(format!("Sitemap: {s}"));
    }
    let mut joined = out.join("\n");
    joined.push('\n');
    joined
}

pub fn escape_xml_text(input: &str) -> String {
    input
        .chars()
        .fold(String::with_capacity(input.len()), |mut acc, c| {
            match c {
                '&' => acc.push_str("&amp;"),
                '<' => acc.push_str("&lt;"),
                '>' => acc.push_str("&gt;"),
                '"' => acc.push_str("&quot;"),
                '\'' => acc.push_str("&apos;"),
                _ => acc.push(c),
            }
            acc
        })
}

pub fn valid_w3c_lastmod(raw: &str) -> Option<String> {
    let t = raw.trim();
    let b = t.as_bytes();
    if t.len() < 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !(b[0..4].iter().chain(&b[5..7]).chain(&b[8..10])).all(u8::is_ascii_digit)
    {
        return None;
    }
    let (m, d): (u8, u8) = (t[5..7].parse().ok()?, t[8..10].parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    if t.len() >= 19
        && (b[10] == b'T' || b[10] == b' ')
        && b[13] == b':'
        && b[16] == b':'
        && (b[11..13].iter().chain(&b[14..16]).chain(&b[17..19])).all(u8::is_ascii_digit)
    {
        return Some(format!("{}T{}Z", &t[..10], &t[11..19]));
    }
    Some(t[..10].to_owned())
}

pub fn valid_sitemap_path(raw: &str) -> Option<String> {
    if !raw.starts_with('/')
        || raw.contains("//")
        || raw.contains('?')
        || raw.contains('#')
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let canon = if raw.len() > 1 {
        raw.trim_end_matches('/').to_owned()
    } else {
        raw.to_owned()
    };
    let lower = decode_path_opt(&canon)?.to_ascii_lowercase();
    if RESERVED_SITEMAP_PREFIXES
        .iter()
        .any(|p| lower == *p || lower.starts_with(&format!("{p}/")))
    {
        return None;
    }
    Some(canon)
}

pub fn validate_not_found_redirect(
    raw_loc: &str,
    lookup_path: &str,
    raw_query: &str,
    public_origin: Option<&str>,
    origin_host: &str,
) -> Option<String> {
    if raw_loc.len() > 2048 {
        return None;
    }
    let norm = normalize_redirect_target_url(raw_loc).ok()?;
    let req_pq = if raw_query.is_empty() {
        lookup_path.to_owned()
    } else {
        format!("{lookup_path}?{raw_query}")
    };
    if norm == req_pq || (raw_query.is_empty() && norm == lookup_path) {
        return None;
    }
    if norm.starts_with('/') {
        let decoded = decode_path_opt(norm.split(['?', '#']).next().unwrap_or(&norm))?;
        let seg = decoded[1..].split('/').next().unwrap_or("");
        return (seg.is_empty() || !is_reserved_system_root(&seg.to_ascii_lowercase()))
            .then_some(norm);
    }
    let u = url::Url::parse(&norm).ok()?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    let req_host = origin_host.split(':').next().unwrap_or(origin_host);
    if origin_matches_url(public_origin, &norm)
        || u.host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case(req_host))
    {
        let decoded = decode_path_opt(u.path())?;
        let seg = decoded
            .trim_start_matches('/')
            .split('/')
            .next()
            .unwrap_or("");
        if !seg.is_empty() && is_reserved_system_root(&seg.to_ascii_lowercase()) {
            return None;
        }
        let p = if u.path().len() > 1 {
            u.path().trim_end_matches('/')
        } else {
            "/"
        };
        let pq = u
            .query()
            .filter(|q| !q.is_empty())
            .map_or_else(|| p.to_owned(), |q| format!("{p}?{q}"));
        if pq == req_pq {
            return None;
        }
    }
    Some(norm)
}
