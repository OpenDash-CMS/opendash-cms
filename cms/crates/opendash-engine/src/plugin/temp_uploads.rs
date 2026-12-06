use std::collections::HashMap;
use std::sync::Mutex;

pub const MAX_INFLIGHT_UPLOAD_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ScopedUploadEntry {
    pub scope_id: String,
    pub owner_id: String,
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
struct TempUploadState {
    entries: HashMap<String, ScopedUploadEntry>,
    total_bytes: usize,
}

#[derive(Default)]
pub struct TempUploadStore {
    state: Mutex<TempUploadState>,
}

impl TempUploadStore {
    pub fn insert_scoped(
        &self,
        scope_id: &str,
        owner_id: &str,
        filename: String,
        content_type: String,
        bytes: Vec<u8>,
    ) -> Result<String, &'static str> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Temp upload store lock poisoned.")?;
        if guard.total_bytes.saturating_add(bytes.len()) > MAX_INFLIGHT_UPLOAD_BYTES {
            return Err("Too many in-flight multipart uploads; please retry shortly.");
        }
        guard.total_bytes += bytes.len();
        let token = format!("upl_{}", &crate::auth::generate_random_token()[..24]);
        guard.entries.insert(
            token.clone(),
            ScopedUploadEntry {
                scope_id: scope_id.to_owned(),
                owner_id: owner_id.to_owned(),
                filename,
                content_type,
                bytes,
            },
        );
        Ok(token)
    }

    pub fn take_scoped(
        &self,
        scope_id: &str,
        owner_id: &str,
        token: &str,
    ) -> Option<ScopedUploadEntry> {
        let mut guard = self.state.lock().ok()?;
        let entry = guard.entries.get(token)?;
        if entry.scope_id != scope_id || entry.owner_id != owner_id {
            return None;
        }
        let removed = guard.entries.remove(token)?;
        guard.total_bytes = guard.total_bytes.saturating_sub(removed.bytes.len());
        Some(removed)
    }

    pub fn clear_scope(&self, scope_id: &str) {
        if let Ok(mut guard) = self.state.lock() {
            let mut freed = 0usize;
            guard.entries.retain(|_, v| {
                if v.scope_id == scope_id {
                    freed += v.bytes.len();
                    false
                } else {
                    true
                }
            });
            guard.total_bytes = guard.total_bytes.saturating_sub(freed);
        }
    }
}
