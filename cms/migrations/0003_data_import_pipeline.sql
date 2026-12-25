-- Wave 1 Core Data Import Pipeline (`data-import-wave1-wp`)
-- Provides source-agnostic job staging/execution state and cross-run idempotency mapping
-- with optional Wave 2 commerce target references.

CREATE TABLE data_import_jobs (
    id TEXT PRIMARY KEY CHECK (length(id) = 64),
    source_kind TEXT NOT NULL CHECK (
        length(source_kind) BETWEEN 1 AND 64
        AND source_kind GLOB '[a-z][a-z0-9_]*'
    ),
    source_scope TEXT NOT NULL CHECK (length(source_scope) BETWEEN 1 AND 255),
    target_locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE CASCADE,
    actor_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    state TEXT NOT NULL CHECK (state IN (
        'staged', 'queued', 'running', 'succeeded', 'failed', 'cancelled', 'interrupted', 'rolled_back'
    )),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    original_filename TEXT NOT NULL DEFAULT '',
    file_sha256 TEXT NOT NULL DEFAULT '',
    file_bytes INTEGER NOT NULL DEFAULT 0 CHECK (file_bytes >= 0),
    staged_rel_path TEXT,
    options_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(options_json) AND json_type(options_json) = 'object'),
    preflight_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(preflight_json) AND json_type(preflight_json) = 'object'),
    progress_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(progress_json) AND json_type(progress_json) = 'object'),
    summary_json TEXT,
    warnings_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(warnings_json) AND json_type(warnings_json) = 'array'),
    cancel_requested INTEGER NOT NULL DEFAULT 0 CHECK (cancel_requested IN (0, 1)),
    error_code TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    started_at TEXT,
    finished_at TEXT,
    rolled_back_at TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX idx_data_import_jobs_single_active
    ON data_import_jobs ((1))
    WHERE state IN ('queued', 'running');

CREATE INDEX idx_data_import_jobs_state_created
    ON data_import_jobs (state, created_at DESC, id DESC);

CREATE TABLE data_import_source_map (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_kind TEXT NOT NULL CHECK (
        length(source_kind) BETWEEN 1 AND 64
        AND source_kind GLOB '[a-z][a-z0-9_]*'
    ),
    source_scope TEXT NOT NULL CHECK (length(source_scope) BETWEEN 1 AND 255),
    target_locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE CASCADE,
    source_entity_kind TEXT NOT NULL CHECK (
        source_entity_kind IN ('term', 'entry', 'media', 'redirect', 'commerce_variant', 'commerce_discount')
    ),
    source_external_id TEXT NOT NULL CHECK (length(source_external_id) BETWEEN 1 AND 255),
    target_entry_id INTEGER REFERENCES content_entries(id) ON DELETE CASCADE,
    target_term_id INTEGER REFERENCES taxonomy_terms(id) ON DELETE CASCADE,
    target_media_id TEXT REFERENCES media_assets(id) ON DELETE CASCADE,
    target_redirect_id INTEGER REFERENCES manual_redirects(id) ON DELETE CASCADE,
    target_variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE CASCADE,
    target_discount_id INTEGER REFERENCES commerce_discounts(id) ON DELETE CASCADE,
    created_by_job_id TEXT REFERENCES data_import_jobs(id) ON DELETE SET NULL,
    last_job_id TEXT REFERENCES data_import_jobs(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (source_kind, source_scope, target_locale, source_entity_kind, source_external_id),
    CHECK (
        (CASE WHEN target_entry_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_term_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_media_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_redirect_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_variant_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_discount_id IS NOT NULL THEN 1 ELSE 0 END)
        = 1
    )
);

CREATE INDEX idx_data_import_source_map_created_job
    ON data_import_source_map (created_by_job_id, source_entity_kind)
    WHERE created_by_job_id IS NOT NULL;

CREATE INDEX idx_data_import_source_map_entry
    ON data_import_source_map (target_entry_id)
    WHERE target_entry_id IS NOT NULL;
