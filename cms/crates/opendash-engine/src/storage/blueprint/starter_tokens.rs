//! Per-process, per-site opaque previews. A token is only a precondition, never authority.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

type Hash = [u8; 32];
#[derive(Clone)]
struct Preview {
    at: Instant,
    actor: Hash,
    plan: Hash,
}
type Site = BTreeMap<String, Preview>;
static TOKENS: LazyLock<Mutex<BTreeMap<PathBuf, Site>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(obj) => Value::Object(
            obj.iter()
                .map(|(k, v)| (k.clone(), canonical(v)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        _ => value.clone(),
    }
}
pub(super) fn digest(v: &Value) -> Hash {
    Sha256::digest(canonical(v).to_string().as_bytes()).into()
}
pub(super) fn actor(s: &crate::auth::SessionContext) -> Hash {
    digest(&json!([s.user.id, s.token_id, s.session_id, s.token_hash]))
}
pub fn clear_starter_previews() {
    TOKENS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}
pub(super) fn issue(root: &Path, actor: Hash, plan: Hash) -> String {
    let mut registry = TOKENS.lock().unwrap_or_else(|e| e.into_inner());
    let site = registry.entry(root.to_owned()).or_default();
    site.retain(|_, r| r.at.elapsed() < Duration::from_secs(600));
    if site.len() >= 256
        && let Some(key) = site
            .iter()
            .min_by_key(|(_, v)| v.at)
            .map(|(k, _)| k.clone())
    {
        site.remove(&key);
    }
    let token = crate::auth::generate_random_token();
    site.insert(
        token.clone(),
        Preview {
            at: Instant::now(),
            actor,
            plan,
        },
    );
    token
}
pub(super) fn consume(root: &Path, actor: Hash, token: &str) -> Option<Hash> {
    let mut registry = TOKENS.lock().unwrap_or_else(|e| e.into_inner());
    let site = registry.get_mut(root)?;
    if site.get(token)?.actor != actor {
        return None;
    }
    site.remove(token)
        .filter(|p| p.at.elapsed() < Duration::from_secs(600))
        .map(|p| p.plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bound_once_and_expired() {
        let site = Path::new("test-site");
        let actor = [1; 32];
        let plan = digest(&json!({"b":[1,2],"a":0}));
        assert_eq!(plan, digest(&json!({"a":0,"b":[1,2]})));
        assert_ne!(plan, digest(&json!({"a":0,"b":[2,1]})));
        let key = issue(site, actor, plan);
        assert_eq!(consume(Path::new("another-site"), actor, &key), None);
        assert_eq!(consume(site, [2; 32], &key), None);
        assert_eq!(consume(site, actor, &key), Some(plan));
        assert_eq!(consume(site, actor, &key), None);
        let key = issue(site, actor, plan);
        TOKENS
            .lock()
            .unwrap()
            .get_mut(site)
            .unwrap()
            .get_mut(&key)
            .unwrap()
            .at -= Duration::from_secs(601);
        assert_eq!(consume(site, actor, &key), None);
    }
}
