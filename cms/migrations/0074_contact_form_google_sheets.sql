CREATE TABLE IF NOT EXISTS contact_form_sheet_configs (
    form_id INTEGER PRIMARY KEY REFERENCES contact_forms(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    webhook_url TEXT NOT NULL DEFAULT '',
    sheet_name TEXT NOT NULL DEFAULT '',
    secret_ref TEXT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS contact_sheet_delivery_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    submission_id INTEGER NOT NULL REFERENCES contact_submissions(id) ON DELETE CASCADE,
    attempt_number INTEGER NOT NULL CHECK (attempt_number BETWEEN 1 AND 3),
    state TEXT NOT NULL CHECK (state IN ('pending', 'sending', 'sent', 'failed', 'unknown')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    diagnostic_code TEXT NULL,
    transport_snapshot_json TEXT NOT NULL,
    started_at TEXT NULL,
    finished_at TEXT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(submission_id, attempt_number)
);

ALTER TABLE contact_submissions
    ADD COLUMN sheet_sync_state TEXT NOT NULL DEFAULT 'disabled'
    CHECK (sheet_sync_state IN ('disabled', 'pending', 'sending', 'sent', 'failed', 'unknown'));
