ALTER TABLE plugins ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE plugin_revisions ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '{}';

CREATE TABLE plugin_cron_runs (
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    job_id TEXT NOT NULL,
    last_run_at TEXT,
    next_run_at TEXT,
    last_status TEXT NOT NULL DEFAULT 'pending' CHECK (last_status IN ('pending', 'ok', 'error')),
    last_error TEXT,
    PRIMARY KEY (plugin_id, job_id)
) STRICT, WITHOUT ROWID;
