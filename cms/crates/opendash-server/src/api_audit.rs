use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

const MAX_AUDIT_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_READ_LIMIT: usize = 200;
static AUDIT_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiAuditEntry {
    pub timestamp: String,
    pub token_id: String,
    pub token_prefix: String,
    pub method: String,
    pub target: String,
    pub status: u16,
    pub outcome: String,
}

pub fn append_audit_entry(runtime_dir: &Path, entry: &ApiAuditEntry) {
    let Ok(_guard) = AUDIT_LOCK.lock() else {
        return;
    };
    if fs::create_dir_all(runtime_dir).is_err() {
        return;
    }
    let primary = runtime_dir.join("api-audit.jsonl");
    let backup = runtime_dir.join("api-audit.jsonl.1");
    if let Ok(meta) = fs::metadata(&primary)
        && meta.len() >= MAX_AUDIT_FILE_BYTES
    {
        let _ = fs::remove_file(&backup);
        let _ = fs::rename(&primary, &backup);
    }
    let Ok(line) = serde_json::to_string(entry) else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&primary) {
        let _ = writeln!(file, "{line}");
    }
}

pub fn read_recent_audit_entries(runtime_dir: &Path, limit: usize) -> Vec<ApiAuditEntry> {
    let cap = limit.clamp(1, MAX_READ_LIMIT);
    let Ok(_guard) = AUDIT_LOCK.lock() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for path in [
        runtime_dir.join("api-audit.jsonl"),
        runtime_dir.join("api-audit.jsonl.1"),
    ] {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        for line in raw.lines().rev() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(entry) = serde_json::from_str::<ApiAuditEntry>(trimmed) {
                out.push(entry);
                if out.len() >= cap {
                    return out;
                }
            }
        }
    }
    out
}

pub fn clear_audit_logs(runtime_dir: &Path) {
    let Ok(_guard) = AUDIT_LOCK.lock() else {
        return;
    };
    let _ = fs::remove_file(runtime_dir.join("api-audit.jsonl"));
    let _ = fs::remove_file(runtime_dir.join("api-audit.jsonl.1"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn audit_append_read_newest_first_and_clear() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("od-audit-test-{}-{nanos}", std::process::id()));
        for i in 1..=3 {
            append_audit_entry(
                &dir,
                &ApiAuditEntry {
                    timestamp: format!("2026-12-01T00:00:0{i}Z"),
                    token_id: format!("tok_{i}"),
                    token_prefix: "od_pat_12345678".into(),
                    method: "POST".into(),
                    target: "/api/v1/entries".into(),
                    status: 201,
                    outcome: "ok".into(),
                },
            );
        }
        let entries = read_recent_audit_entries(&dir, 10);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].token_id, "tok_3");
        assert_eq!(entries[2].token_id, "tok_1");
        clear_audit_logs(&dir);
        assert!(read_recent_audit_entries(&dir, 10).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
