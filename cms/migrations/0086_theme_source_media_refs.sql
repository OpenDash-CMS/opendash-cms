-- Single current projection. Runtime revision identities are views, not FK targets.
-- Sources are locale-neutral. Join enabled locales at read time, including new locales.
CREATE TABLE theme_media_generation (
 id INTEGER PRIMARY KEY CHECK(id=1), theme_id TEXT NOT NULL, revision_id TEXT NOT NULL,
 digest TEXT NOT NULL, selection_version INTEGER NOT NULL, sources_json TEXT NOT NULL
);
CREATE VIEW theme_media_locales AS
 SELECT g.theme_id, g.revision_id, g.digest, g.selection_version, sl.code AS locale
 FROM theme_media_generation g JOIN runtime_theme_selection a
 ON a.id=g.id AND a.revision_id=g.revision_id AND a.version=g.selection_version
 JOIN runtime_theme_revisions r ON r.revision_id=g.revision_id AND r.theme_id=g.theme_id AND r.revision_digest=g.digest
 JOIN site_locales sl ON sl.enabled=1 AND sl.deleted_at IS NULL AND
 (sl.is_default=1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id=1)=1);
CREATE TABLE theme_media_nodes (
 node TEXT PRIMARY KEY, target_kind TEXT NOT NULL, target_json TEXT NOT NULL, region TEXT NOT NULL, source_identity TEXT NOT NULL
);
CREATE TABLE theme_media_edges (parent TEXT NOT NULL, child TEXT NOT NULL, PRIMARY KEY(parent,child)) WITHOUT ROWID;
CREATE TABLE theme_media_paths (node TEXT NOT NULL, root TEXT NOT NULL, PRIMARY KEY(node,root)) WITHOUT ROWID;
CREATE TABLE theme_media_links (
 media_id TEXT NOT NULL, node TEXT NOT NULL, role TEXT NOT NULL, effective INTEGER NOT NULL,
 PRIMARY KEY(media_id,node,role,effective)
) WITHOUT ROWID;
CREATE TABLE theme_media_patterns (pattern_id INTEGER NOT NULL,node TEXT NOT NULL, PRIMARY KEY(pattern_id,node)) WITHOUT ROWID;
