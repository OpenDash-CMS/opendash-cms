-- Current descriptors and explicit media locations; no file mutations in SQL migrations.
CREATE TABLE installed_packages (
 kind TEXT NOT NULL CHECK(kind IN ('theme','plugin')),
 package_id TEXT NOT NULL,
 folder_slug TEXT,
 display_version TEXT NOT NULL DEFAULT '',
 source_origin TEXT NOT NULL CHECK(source_origin IN ('zip','folder','builtin')),
 manifest_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(manifest_json)),
 file_digests_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(file_digests_json)),
 blocks_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(blocks_json)),
 content_digest TEXT,
 install_generation INTEGER NOT NULL CHECK(install_generation >= 1),
 availability TEXT NOT NULL CHECK(availability IN ('ready','missing','invalid','removed')),
 last_transaction_id TEXT NOT NULL,
 error_code TEXT,
 created_at TEXT NOT NULL DEFAULT (datetime('now')),
 updated_at TEXT NOT NULL DEFAULT (datetime('now')),
 PRIMARY KEY(kind, package_id),
 UNIQUE(kind, folder_slug),
 CHECK((availability = 'removed' AND folder_slug IS NULL AND content_digest IS NULL AND manifest_json = '{}' AND file_digests_json = '{}') OR
       (availability != 'removed' AND folder_slug IS NOT NULL AND length(content_digest) = 64))
) STRICT, WITHOUT ROWID;
CREATE TABLE site_storage_layout (
 id INTEGER PRIMARY KEY CHECK(id = 1),
 format INTEGER NOT NULL DEFAULT 1 CHECK(format IN (1,2)),
 run_id TEXT,
 phase TEXT NOT NULL DEFAULT 'idle' CHECK(phase IN ('idle','preparing','copying','cutover','verifying','cleanup_pending','complete','failed')),
 manifest_relative_path TEXT,
 manifest_sha256 TEXT,
 last_error TEXT
) STRICT, WITHOUT ROWID;
INSERT INTO site_storage_layout(id) VALUES(1);
ALTER TABLE media_assets ADD COLUMN original_relative_path TEXT;
ALTER TABLE media_assets ADD COLUMN thumbnail_relative_path TEXT;
CREATE UNIQUE INDEX idx_media_assets_original_path ON media_assets(original_relative_path) WHERE original_relative_path IS NOT NULL;
ALTER TABLE theme_active_selection ADD COLUMN theme_id TEXT REFERENCES theme_packages(theme_id) ON DELETE RESTRICT;
-- Read adapters, not retained history: only one descriptor per package in format 2.
CREATE VIEW runtime_theme_revisions AS
 SELECT r.* FROM theme_revisions r WHERE (SELECT format FROM site_storage_layout WHERE id=1)=1
 UNION ALL
 SELECT 'current:' || p.package_id || ':' || p.install_generation AS revision_id,
 p.package_id AS theme_id, p.display_version || '@folder:' || p.folder_slug AS version,
 p.content_digest AS revision_digest, 'v1' AS source_format, p.manifest_json,
 p.file_digests_json, json_object('source','folder','folder_slug',p.folder_slug) AS provenance_json, p.created_at
 FROM installed_packages p WHERE kind='theme' AND availability!='removed'
 AND (SELECT format FROM site_storage_layout WHERE id=1)=2;
CREATE VIEW runtime_theme_selection AS
 SELECT a.id, CASE WHEN s.format=1 THEN a.revision_id ELSE
 (SELECT 'current:' || p.package_id || ':' || p.install_generation FROM installed_packages p WHERE p.kind='theme' AND p.package_id=a.theme_id AND p.availability!='removed') END AS revision_id,
 a.version, a.theme_id FROM theme_active_selection a JOIN site_storage_layout s ON s.id=a.id;
CREATE VIEW runtime_plugin_revisions AS
 SELECT r.id,r.plugin_id,r.version,r.revision_digest,r.manifest_schema,r.manifest_json,r.created_at,r.blocks_json,r.provenance_json FROM plugin_revisions r WHERE (SELECT format FROM site_storage_layout WHERE id=1)=1
 UNION ALL
 SELECT p.install_generation AS id,p.package_id AS plugin_id,p.display_version AS version,
 p.content_digest AS revision_digest,COALESCE(json_extract(p.manifest_json,'$.manifest_schema'),1) AS manifest_schema,p.manifest_json,p.created_at,p.blocks_json,
 json_object('source','folder','folder_slug',p.folder_slug) AS provenance_json
 FROM installed_packages p WHERE kind='plugin' AND availability!='removed'
 AND (SELECT format FROM site_storage_layout WHERE id=1)=2;

CREATE VIEW runtime_media_assets AS SELECT * FROM media_assets;
