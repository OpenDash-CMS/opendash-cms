-- Owner-approved SEO authoring foundation; 0070 remains reserved by Activity History.
CREATE TABLE seo_site_state (id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL CHECK(version>=1));
INSERT INTO seo_site_state VALUES(1,1);
CREATE TABLE seo_profiles (
    scope_kind TEXT NOT NULL CHECK(scope_kind IN ('site','home','cpt_single','cpt_archive','taxonomy')),
    scope_key TEXT NOT NULL,
    locale TEXT NOT NULL REFERENCES site_locales(code),
    title_template TEXT,
    description_template TEXT,
    include_in_sitemap INTEGER CHECK(include_in_sitemap IN (0,1)),
    robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json)),
    PRIMARY KEY(scope_kind,scope_key,locale)
) WITHOUT ROWID;
ALTER TABLE entry_seo ADD COLUMN robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json));
ALTER TABLE taxonomy_terms ADD COLUMN seo_robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(seo_robots_json));
ALTER TABLE site_home_seo ADD COLUMN robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json));
CREATE TABLE entry_seo_authoring (
    entry_id INTEGER PRIMARY KEY REFERENCES content_entries(id) ON DELETE CASCADE,
    focus_keywords_json TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(focus_keywords_json))
);
CREATE TABLE seo_proposals (
    id TEXT PRIMARY KEY,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    base_entry_version INTEGER NOT NULL,
    base_settings_version INTEGER NOT NULL,
    base_context_digest TEXT NOT NULL,
    before_json TEXT NOT NULL CHECK(json_valid(before_json)),
    patch_json TEXT NOT NULL CHECK(json_valid(patch_json)),
    rationale TEXT NOT NULL,
    creator_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    creator_token_id TEXT NOT NULL,
    client_request_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','accepted','dismissed')),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    expires_at TEXT NOT NULL,
    resolved_at TEXT,
    accepted_fields_json TEXT CHECK(accepted_fields_json IS NULL OR json_valid(accepted_fields_json))
);
CREATE INDEX idx_seo_proposals_entry_status ON seo_proposals(entry_id,status,created_at);
CREATE INDEX idx_seo_proposals_expiry ON seo_proposals(expires_at);
CREATE UNIQUE INDEX idx_seo_proposals_request ON seo_proposals(creator_token_id,client_request_id);
