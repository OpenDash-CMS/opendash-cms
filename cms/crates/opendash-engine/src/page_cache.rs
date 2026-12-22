//! Site-local finalized HTML. Only the server can decide whether a render is shareable.
pub mod audit;
pub mod policy;
use crate::cache::SiteCacheEpoch;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::sync::watch;

const MAX_PAGE: usize = 512 * 1024;
const MAX_PAGES: usize = 256;
#[cfg(test)]
const TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub epoch: u64,
    pub generation: i64,
    pub maintenance: u64,
    pub origin: String,
    pub path: String,
    pub locale: String,
    pub theme: String,
    pub target: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Disabled,
    Mode,
    Request,
    Origin,
    Route,
    Commerce,
    Extension,
    Dynamic,
    Error,
    Capacity,
    Timeout,
}
use Reason::*;
#[derive(Default, Clone, Serialize)]
pub struct Stats {
    pub enabled: bool,
    pub entries: usize,
    pub payload_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub bypasses: u64,
    pub evictions: u64,
    pub bypass_by_reason: BTreeMap<Reason, u64>,
}
struct Page {
    key: Key,
    html: Arc<str>,
    created: Instant,
}
type Signal = watch::Sender<Option<Result<(), Reason>>>;
#[derive(Default)]
struct Inner {
    epoch: u64,
    pages: VecDeque<Page>,
    pending: HashMap<Key, Signal>,
    stats: Stats,
    recovery: bool,
    pending_commit: bool,
    config_unavailable: bool,
    poisoned: bool,
    policy: policy::Policy,
    window: policy::Window,
    observation: Option<(u64, i64)>,
    maintenance: u64,
}
impl Inner {
    fn sync(&mut self, now: Instant) -> u64 {
        let epoch = SiteCacheEpoch::global().current();
        if self.epoch != epoch {
            self.reset(epoch)
        }
        let ttl = Duration::from_secs(self.policy.ttl_seconds);
        let had = !self.pages.is_empty();
        self.pages
            .retain(|p| now.saturating_duration_since(p.created) < ttl);
        if had && self.pages.is_empty() {
            self.window = policy::Window::new(self.window.id.wrapping_add(1));
        }
        self.stats.payload_bytes = self.pages.iter().map(|p| p.html.len()).sum();
        self.stats.entries = self.pages.len();
        epoch
    }
    fn reset(&mut self, epoch: u64) {
        self.window = policy::Window::new(self.window.id.wrapping_add(1));
        self.epoch = epoch;
        self.pages.clear();
        self.stats.entries = 0;
        self.stats.payload_bytes = 0;
        for (_, tx) in self.pending.drain() {
            let _ = tx.send(Some(Err(Dynamic)));
        }
    }
    fn hit(&mut self, key: &Key) -> Option<Arc<str>> {
        let index = self.pages.iter().position(|p| &p.key == key)?;
        let p = self.pages.remove(index)?;
        let html = p.html.clone();
        self.pages.push_back(p);
        Some(html)
    }
}
#[derive(Default)]
pub struct WarmQueue {
    /// None for manual runs. The throttle timestamp is not a trigger.
    pub auto_revision: Option<u64>,
    pub source_entry: Option<i64>,
    pub retry_key: Option<Key>,
    pub running: bool,
    pub status: Option<serde_json::Value>,
    pub manual: Option<Instant>,
    pub deadline: Option<Instant>,
    pub due: Option<Instant>,
    pub stamp: (u64, i64, u64),
    pub updated: Option<String>,
    pub id: u64,
}
pub struct FullPageCache {
    pub warm: tokio::sync::Mutex<WarmQueue>,
    inner: Mutex<Inner>,
    pub writer: tokio::sync::Mutex<()>,
    env_enabled: bool,
    pub generation: crate::storage::page_generation::PageGeneration,
}
impl Default for FullPageCache {
    fn default() -> Self {
        Self::new(false)
    }
}
pub enum Lookup {
    Hit(Arc<str>),
    Build(Leader),
    Bypass(Reason),
}
pub struct Leader {
    cache: Arc<FullPageCache>,
    key: Key,
    done: bool,
}
impl Drop for Leader {
    fn drop(&mut self) {
        if !self.done {
            self.reject(Error)
        }
    }
}
impl Leader {
    pub fn reject(&mut self, reason: Reason) {
        if self.done {
            return;
        }
        self.done = true;
        if let Some(tx) = self.cache.lock().pending.remove(&self.key) {
            let _ = tx.send(Some(Err(reason)));
        }
    }
    pub fn publish(mut self, html: Arc<str>) -> Result<(), Reason> {
        if html.len() > MAX_PAGE {
            self.reject(Capacity);
            return Err(Capacity);
        }
        let mut s = self.cache.lock();
        let now = Instant::now();
        if s.sync(now) != self.key.epoch || s.blocked() {
            return Err(Dynamic);
        }
        let tx = s.pending.remove(&self.key).ok_or(Dynamic)?;
        self.done = true;
        while s.pages.len() >= MAX_PAGES
            || s.stats.payload_bytes + html.len() > s.policy.max_mib * 1024 * 1024
        {
            if let Some(old) = s.pages.pop_front() {
                s.stats.payload_bytes -= old.html.len();
                s.stats.evictions += 1;
            } else {
                break;
            }
        }
        s.stats.payload_bytes += html.len();
        s.pages.push_back(Page {
            key: self.key.clone(),
            html,
            created: now,
        });
        s.stats.entries = s.pages.len();
        let _ = tx.send(Some(Ok(())));
        Ok(())
    }
}
impl FullPageCache {
    pub fn new(enabled: bool) -> Self {
        let mut inner = Inner::default();
        inner.stats.enabled = enabled;
        for r in [
            Disabled, Mode, Request, Origin, Route, Commerce, Extension, Dynamic, Error, Capacity,
            Timeout,
        ] {
            inner.stats.bypass_by_reason.insert(r, 0);
        }
        Self {
            inner: Mutex::new(inner),
            warm: Default::default(),
            writer: Default::default(),
            env_enabled: enabled,
            generation: Default::default(),
        }
    }
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| {
            let mut s = e.into_inner();
            s.poisoned = true;
            s
        })
    }
    /// A toolbar observation must not touch recency, counters or observation windows.
    pub fn peek(&self, key: &Key) -> bool {
        let s = self.lock();
        !s.blocked()
            && s.stats.enabled
            && s.epoch == key.epoch
            && s.pages.iter().any(|p| {
                &p.key == key && p.created.elapsed() < Duration::from_secs(s.policy.ttl_seconds)
            })
    }
    pub fn status(&self) -> Result<(), Reason> {
        let s = self.lock();
        if !s.stats.enabled {
            Err(Disabled)
        } else if s.blocked() {
            Err(Mode)
        } else {
            Ok(())
        }
    }
    pub fn recovery(&self, blocked: bool) {
        let mut s = self.lock();
        s.recovery = blocked;
        s.reset(SiteCacheEpoch::global().bump());
    }
    pub fn clear(&self) -> u64 {
        let mut s = self.lock();
        let epoch = SiteCacheEpoch::global().bump();
        s.reset(epoch);
        epoch
    }
    pub fn stats(&self) -> Stats {
        let mut s = self.lock();
        s.sync(Instant::now());
        s.stats.clone()
    }
    pub fn record(&self, result: Result<bool, Reason>) {
        self.record_window(result, None, false)
    }
    pub fn record_window(&self, result: Result<bool, Reason>, window: Option<u64>, content: bool) {
        let mut s = self.lock();
        if window.is_some() {
            s.sync(Instant::now());
            if window == Some(s.window.id) {
                match result {
                    Ok(true) => s.window.eligible_hits += 1,
                    Ok(false) => s.window.eligible_misses += 1,
                    Err(Capacity) => s.window.capacity_rejections += 1,
                    Err(Dynamic) if content => s.window.content_rejections += 1,
                    _ => (),
                }
            }
        }
        match result {
            Ok(true) => s.stats.hits += 1,
            Ok(false) => s.stats.misses += 1,
            Err(r) => {
                s.stats.bypasses += 1;
                *s.stats.bypass_by_reason.entry(r).or_default() += 1;
            }
        }
    }
    pub async fn lookup(self: &Arc<Self>, key: Key) -> Lookup {
        self.lookup_window(key, &std::sync::OnceLock::new()).await
    }
    pub async fn lookup_window(
        self: &Arc<Self>,
        key: Key,
        window: &std::sync::OnceLock<u64>,
    ) -> Lookup {
        if let Err(r) = self.status() {
            return Lookup::Bypass(r);
        }
        let mut rx = {
            let mut s = self.lock();
            if s.sync(Instant::now()) != key.epoch
                || s.blocked()
                || !s.stats.enabled
                || s.observation.is_some_and(|(_, v)| v != key.generation)
                || s.maintenance != key.maintenance
            {
                return Lookup::Bypass(Dynamic);
            }
            let _ = window.set(s.window.id);
            if key.origin.len()
                + key.path.len()
                + key.locale.len()
                + key.theme.len()
                + key.target.len()
                > 4096
            {
                return Lookup::Bypass(Capacity);
            }
            if let Some(html) = s.hit(&key) {
                return Lookup::Hit(html);
            }
            if let Some(tx) = s.pending.get(&key) {
                tx.subscribe()
            } else {
                if s.pending.len() >= 32 {
                    return Lookup::Bypass(Capacity);
                }
                s.pending.insert(key.clone(), watch::channel(None).0);
                return Lookup::Build(Leader {
                    cache: self.clone(),
                    key,
                    done: false,
                });
            }
        };
        match tokio::time::timeout(Duration::from_millis(150), rx.changed()).await {
            Err(_) => return Lookup::Bypass(Timeout),
            Ok(Err(_)) => return Lookup::Bypass(Error),
            _ => {}
        }
        if let Some(Err(reason)) = *rx.borrow() {
            return Lookup::Bypass(reason);
        }
        let mut s = self.lock();
        if s.sync(Instant::now()) != key.epoch
            || s.blocked()
            || !s.stats.enabled
            || s.observation.is_some_and(|(_, v)| v != key.generation)
            || s.maintenance != key.maintenance
        {
            return Lookup::Bypass(Dynamic);
        }
        s.hit(&key)
            .map(Lookup::Hit)
            .unwrap_or(Lookup::Bypass(Dynamic))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_expiry_even_after_hit() {
        let now = Instant::now();
        let mut state = Inner::default();
        let epoch = state.sync(now);
        let key = Key {
            epoch,
            generation: 1,
            maintenance: 0,
            origin: "https://example.org".into(),
            path: "/".into(),
            locale: "vi".into(),
            theme: "starter".into(),
            target: "index".into(),
        };
        state.pages.push_back(Page {
            key: key.clone(),
            html: Arc::from("body"),
            created: now,
        });
        assert!(state.hit(&key).is_some());
        state.sync(now + TTL);
        assert_eq!(state.stats.payload_bytes, 0);
        assert!(state.hit(&key).is_none());
    }

    #[test]
    fn diagnostic_totals_and_disabled_default() {
        let cache = FullPageCache::default();
        assert_eq!(cache.status(), Err(Disabled));
        cache.record(Ok(true));
        cache.record(Ok(false));
        cache.record(Err(Disabled));
        cache.record(Err(Timeout));
        let stats = cache.stats();
        assert_eq!((stats.hits, stats.misses, stats.bypasses), (1, 1, 2));
        assert_eq!(stats.bypass_by_reason.values().sum::<u64>(), stats.bypasses);
        assert_eq!(
            serde_json::to_value(&stats).unwrap()["bypass_by_reason"]["timeout"],
            1
        );
    }
}
