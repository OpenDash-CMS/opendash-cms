CREATE TABLE plugin_jobs (
    id TEXT PRIMARY KEY,
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    job_name TEXT NOT NULL,
    idempotency_key TEXT,
    payload_json TEXT NOT NULL DEFAULT '{}',
    enqueued_by_principal TEXT NOT NULL DEFAULT 'system' CHECK (enqueued_by_principal IN ('admin', 'editor', 'public', 'system')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'succeeded', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 5 CHECK (max_attempts BETWEEN 1 AND 10),
    available_at TEXT NOT NULL,
    locked_at TEXT,
    last_error TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE INDEX idx_plugin_jobs_due
    ON plugin_jobs(status, available_at, created_at);

CREATE UNIQUE INDEX idx_plugin_jobs_idempotency
    ON plugin_jobs(plugin_id, job_name, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
