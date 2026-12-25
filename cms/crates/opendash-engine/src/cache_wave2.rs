//! Bounded epoch- and host-keyed LRU caches for Wave 2 public edge filters
//! (`filter:nav/menu_items`, `filter:seo/robots_txt`, `filter:public/not_found`),
//! embedded inside [`crate::cache::ExtensionRenderCache`].

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    hash::Hash,
    sync::Mutex,
};

use crate::storage::menu::MenuViewModel;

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
