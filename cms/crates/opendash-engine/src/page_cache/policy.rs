//! Persisted limits and the observation window are deliberately separate from lifetime totals.
use super::*;
use serde::Deserialize;
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub schema_version: u8,
    pub revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    pub ttl_seconds: u64,
    pub max_mib: usize,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            schema_version: 1,
            revision: 0,
            enabled: None,
            ttl_seconds: 60,
            max_mib: 32,
        }
    }
}
impl Policy {
    pub fn valid(&self) -> bool {
        self.schema_version == 1
            && (1..=60).contains(&self.ttl_seconds)
            && (1..=32).contains(&self.max_mib)
    }
}
#[derive(Serialize, Clone)]
pub struct Window {
    #[serde(skip)]
    pub id: u64,
    pub observed_since: String,
    pub eligible_hits: u64,
    pub eligible_misses: u64,
    pub content_rejections: u64,
    pub capacity_rejections: u64,
}
impl Window {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            observed_since: jiff::Timestamp::now().to_string(),
            eligible_hits: 0,
            eligible_misses: 0,
            content_rejections: 0,
            capacity_rejections: 0,
        }
    }
    fn state(&self, enabled: bool, reasons: &mut Vec<&'static str>) -> &'static str {
        if !enabled {
            return "disabled";
        }
        if !reasons.is_empty() {
            return "inactive";
        }
        if self.content_rejections > 0 {
            reasons.push("content")
        }
        if self.capacity_rejections > 0 {
            reasons.push("capacity")
        }
        if !reasons.is_empty() {
            "limited"
        } else if self.eligible_hits > 0 {
            "active"
        } else {
            "warming_up"
        }
    }
}
impl Default for Window {
    fn default() -> Self {
        Self::new(0)
    }
}
#[derive(Serialize)]
pub struct Runtime {
    pub state: &'static str,
    pub reasons: Vec<&'static str>,
    #[serde(flatten)]
    pub window: Window,
}
#[derive(Serialize)]
pub struct Snapshot {
    pub defaults: serde_json::Value,
    pub settings: serde_json::Value,
    pub revision: u64,
    pub enabled_source: &'static str,
    pub runtime: Runtime,
    pub stats: Stats,
    pub blocked_by: Vec<&'static str>,
    pub can_edit: bool,
    pub can_clear: bool,
}
impl Inner {
    pub(super) fn blocked(&self) -> bool {
        self.recovery || self.pending_commit || self.config_unavailable || self.poisoned
    }
    fn blockers(&self, safe: bool, maintenance: bool) -> Vec<&'static str> {
        [
            (safe, "safe_mode"),
            (maintenance, "maintenance"),
            (self.recovery, "recovery"),
            (self.pending_commit, "pending_commit"),
            (self.config_unavailable, "config_unavailable"),
            (self.poisoned, "poisoned"),
        ]
        .into_iter()
        .filter_map(|(set, label)| set.then_some(label))
        .collect()
    }
    fn observe(&mut self, seq: u64, version: i64) -> bool {
        if let Some((last, v)) = self.observation {
            if seq <= last {
                return version == v;
            }
            if v != version {
                self.reset(self.epoch);
            }
        }
        self.observation = Some((seq, version));
        true
    }
}
impl FullPageCache {
    pub fn writable(&self) -> bool {
        !self.lock().blocked()
    }
    pub fn committing(&self) {
        self.lock().pending_commit = true;
    }
    pub fn install(&self, policy: Option<Policy>) {
        let mut s = self.lock();
        s.config_unavailable = policy.is_none();
        if let Some(p) = policy {
            s.policy = p;
            s.stats.enabled = p.enabled.unwrap_or(self.env_enabled);
        }
        s.reset(SiteCacheEpoch::global().bump());
        s.pending_commit = false;
    }
    pub fn maintenance(&self, epoch: u64) {
        let mut s = self.lock();
        if epoch > s.maintenance {
            s.maintenance = epoch;
            s.reset(SiteCacheEpoch::global().current());
        }
    }
    pub async fn observe(&self, db: &sqlx::SqlitePool) -> Result<i64, Reason> {
        let (seq, version) = self.generation.read(db).await.map_err(|_| Error)?;
        if self.lock().observe(seq, version) {
            Ok(version)
        } else {
            Err(Dynamic)
        }
    }
    pub fn snapshot(
        &self,
        safe: bool,
        maintenance: bool,
        mut reasons: Vec<&'static str>,
    ) -> Snapshot {
        let mut s = self.lock();
        s.sync(Instant::now());
        let blocked_by = s.blockers(safe, maintenance);
        let can_edit = blocked_by.is_empty();
        reasons.extend(blocked_by.iter().copied());
        let state = if s.config_unavailable {
            "inactive"
        } else {
            s.window.state(s.stats.enabled, &mut reasons)
        };
        let p = s.policy;
        Snapshot {
            runtime: Runtime {
                state,
                reasons,
                window: s.window.clone(),
            },
            can_edit,
            can_clear: can_edit,
            blocked_by,
            stats: s.stats.clone(),
            revision: p.revision,
            defaults: serde_json::json!({"enabled":self.env_enabled,"enabled_source":if self.env_enabled {"environment"}else{"default"},"ttl_seconds":60,"max_mib":32}),
            settings: serde_json::json!({"enabled":s.stats.enabled,"ttl_seconds":p.ttl_seconds,"max_mib":p.max_mib}),
            enabled_source: if p.enabled.is_some() {
                "site"
            } else if self.env_enabled {
                "environment"
            } else {
                "default"
            },
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_completion_cannot_restore_a_window() {
        let mut s = Inner::default();
        assert!(s.observe(1, 12));
        assert!(s.observe(3, 13));
        let id = s.window.id;
        assert!(!s.observe(2, 12));
        assert!(s.observe(4, 13));
        assert_eq!(s.window.id, id);
    }
    #[test]
    fn recovery_is_independent_and_late_hits_only_affect_lifetime_totals() {
        let c = FullPageCache::new(true);
        let id = c.snapshot(false, false, vec![]).runtime.window.id;
        c.recovery(true);
        c.committing();
        c.install(Some(Policy::default()));
        assert_eq!(c.status(), Err(Mode));
        c.recovery(false);
        c.clear();
        c.record_window(Ok(true), Some(id), false);
        let snap = c.snapshot(false, false, vec![]);
        assert_eq!(snap.stats.hits, 1);
        assert_eq!(snap.runtime.state, "warming_up");
        c.record_window(Err(Capacity), Some(snap.runtime.window.id), false);
        assert_eq!(c.snapshot(false, false, vec![]).runtime.state, "limited");
    }
}
