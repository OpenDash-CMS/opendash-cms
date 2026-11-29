-- 0064: Entry author attribution + multi-theme scoped template_overrides (+0 net sqlite_schema objects, stays at 244/256)

ALTER TABLE content_entries
    ADD COLUMN author_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL;

CREATE TABLE template_overrides_0064_copy AS SELECT * FROM template_overrides;
CREATE TABLE template_override_media_refs_0064_copy AS SELECT * FROM template_override_media_refs;

DROP TABLE template_override_media_refs;
DROP TABLE template_overrides;

CREATE TABLE template_overrides (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    target_kind TEXT NOT NULL CHECK (target_kind IN (
        'page', 'page_layout', 'single', 'single_custom', 'archive',
        'taxonomy', 'singular', 'index', 'not_found', 'search', 'part'
    )),
    canonical_target_key TEXT NOT NULL,
    base_theme_scope TEXT NOT NULL DEFAULT '',
    target_json TEXT NOT NULL CHECK (json_valid(target_json)),
    ast_json TEXT NOT NULL CHECK (json_valid(ast_json)),
    base_theme_id TEXT NULL,
    base_revision_digest TEXT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (canonical_target_key, base_theme_scope)
);

INSERT INTO template_overrides (
    id,
    target_kind,
    canonical_target_key,
    base_theme_scope,
    target_json,
    ast_json,
    base_theme_id,
    base_revision_digest,
    version,
    updated_at
)
SELECT
    id,
    target_kind,
    canonical_target_key,
    COALESCE(base_theme_id, ''),
    target_json,
    ast_json,
    base_theme_id,
    base_revision_digest,
    version,
    updated_at
FROM template_overrides_0064_copy;

CREATE INDEX idx_template_overrides_kind ON template_overrides (target_kind);

CREATE TABLE template_override_media_refs (
    override_id INTEGER NOT NULL REFERENCES template_overrides(id) ON DELETE CASCADE,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    ref_role TEXT NOT NULL CHECK (ref_role IN ('image', 'video', 'poster', 'file', 'any')),
    PRIMARY KEY (override_id, media_id, ref_role)
);

INSERT INTO template_override_media_refs (override_id, media_id, ref_role)
SELECT override_id, media_id, ref_role
FROM template_override_media_refs_0064_copy;

CREATE INDEX idx_template_override_media_refs_media
    ON template_override_media_refs (media_id);

DROP TABLE template_override_media_refs_0064_copy;
DROP TABLE template_overrides_0064_copy;
