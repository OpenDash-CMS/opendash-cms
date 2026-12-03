-- Owner-approved derived sitemap index; migration0071 remains the SEO foundation.
CREATE TABLE sitemap_index_state (
 id INTEGER PRIMARY KEY CHECK(id=1), format_version INTEGER NOT NULL DEFAULT 1,
 policy_revision INTEGER NOT NULL DEFAULT 1 CHECK(typeof(policy_revision)='integer' AND policy_revision>0),
 source_revision INTEGER NOT NULL DEFAULT 1 CHECK(typeof(source_revision)='integer' AND source_revision>0),
 phase TEXT NOT NULL DEFAULT 'unbuilt' CHECK(phase IN ('unbuilt','building','ready','error')),
 enum_kind INTEGER NOT NULL DEFAULT 1, enum_cursor TEXT NOT NULL DEFAULT 'null' CHECK(json_valid(enum_cursor)),
 high_water TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(high_water)), cutoff_revision INTEGER NOT NULL DEFAULT 0,
 queue_count INTEGER NOT NULL DEFAULT 0 CHECK(queue_count>=0), overflowed INTEGER NOT NULL DEFAULT 0,
 last_completed_at TEXT, last_error_code TEXT
);
INSERT INTO sitemap_index_state(id) VALUES(1);
CREATE TABLE sitemap_source_versions (
 scope_kind TEXT NOT NULL, scope_key TEXT NOT NULL, revision INTEGER NOT NULL,
 PRIMARY KEY(scope_kind,scope_key)
) WITHOUT ROWID;
CREATE TABLE sitemap_dirty (
 scope_kind TEXT NOT NULL, scope_key TEXT NOT NULL, revision INTEGER NOT NULL,
 expansion_cursor TEXT NOT NULL DEFAULT 'null', attempts INTEGER NOT NULL DEFAULT 0,
 next_attempt_at INTEGER NOT NULL DEFAULT 0, error_code TEXT,
 created_at INTEGER NOT NULL DEFAULT (unixepoch()), PRIMARY KEY(scope_kind,scope_key)
) WITHOUT ROWID;
CREATE INDEX idx_sitemap_dirty_due ON sitemap_dirty(next_attempt_at,revision);
CREATE TABLE sitemap_index_parts (
 id INTEGER PRIMARY KEY CHECK(id BETWEEN 1 AND 200), stored_count INTEGER NOT NULL CHECK(stored_count BETWEEN 0 AND 5000),
 stored_bytes INTEGER NOT NULL CHECK(stored_bytes BETWEEN 0 AND 50331648), revision INTEGER NOT NULL DEFAULT 1,
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE sitemap_index_rows (
 route_kind INTEGER NOT NULL CHECK(route_kind BETWEEN 1 AND 4), entity_key TEXT NOT NULL, locale TEXT NOT NULL,
 numeric_id INTEGER NOT NULL, source_key TEXT NOT NULL, part_id INTEGER REFERENCES sitemap_index_parts(id),
 policy_revision INTEGER NOT NULL, source_digest TEXT NOT NULL, row_state TEXT NOT NULL CHECK(row_state IN ('ready','blocked')),
 error_code TEXT, blocked_at TEXT, xml_fragment TEXT, fragment_bytes INTEGER NOT NULL DEFAULT 0 CHECK(fragment_bytes BETWEEN 0 AND 524288),
 public_label TEXT, canonical_path TEXT, public_group TEXT,
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 PRIMARY KEY(route_kind,entity_key,locale),
 CHECK((row_state='blocked' AND xml_fragment IS NULL AND part_id IS NULL AND public_label IS NULL AND canonical_path IS NULL) OR
       (row_state='ready' AND xml_fragment IS NOT NULL AND part_id IS NOT NULL AND fragment_bytes=length(CAST(xml_fragment AS BLOB))))
) WITHOUT ROWID;
CREATE INDEX idx_sitemap_rows_part ON sitemap_index_rows(part_id,route_kind,numeric_id,entity_key,locale);
CREATE INDEX idx_sitemap_rows_status ON sitemap_index_rows(policy_revision,row_state);
CREATE INDEX idx_sitemap_rows_locale ON sitemap_index_rows(locale,route_kind,numeric_id,entity_key);
CREATE TABLE sitemap_index_dependencies (
 route_kind INTEGER NOT NULL, entity_key TEXT NOT NULL, locale TEXT NOT NULL, scope_kind TEXT NOT NULL, scope_key TEXT NOT NULL,
 PRIMARY KEY(route_kind,entity_key,locale,scope_kind,scope_key),
 FOREIGN KEY(route_kind,entity_key,locale) REFERENCES sitemap_index_rows(route_kind,entity_key,locale) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE INDEX idx_sitemap_dependencies_source ON sitemap_index_dependencies(scope_kind,scope_key,route_kind,entity_key,locale);
CREATE TRIGGER sitemap_queue_insert AFTER INSERT ON sitemap_dirty BEGIN
 UPDATE sitemap_index_state SET queue_count=queue_count+1 WHERE id=1;
END;
CREATE TRIGGER sitemap_queue_delete AFTER DELETE ON sitemap_dirty BEGIN
 UPDATE sitemap_index_state SET queue_count=queue_count-1 WHERE id=1;
END;
CREATE TRIGGER sitemap_queue_overflow AFTER UPDATE OF queue_count ON sitemap_index_state WHEN NEW.queue_count>100000 BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,phase='unbuilt' WHERE id=1;
 DELETE FROM sitemap_dirty;
END;
CREATE TRIGGER sitemap_content_types_insert AFTER INSERT ON content_types BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_types_update AFTER UPDATE ON content_types WHEN OLD."key" IS NOT NEW."key" OR OLD."definition_json" IS NOT NEW."definition_json" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."provider_status" IS NOT NEW."provider_status" OR OLD."declaration_state" IS NOT NEW."declaration_state" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_types_delete AFTER DELETE ON content_types BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_taxonomy_definitions_insert AFTER INSERT ON taxonomy_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_taxonomy_definitions_update AFTER UPDATE ON taxonomy_definitions WHEN OLD."key" IS NOT NEW."key" OR OLD."label" IS NOT NEW."label" OR OLD."hierarchical" IS NOT NEW."hierarchical" OR OLD."public" IS NOT NEW."public" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."provider_status" IS NOT NEW."provider_status" OR OLD."declaration_state" IS NOT NEW."declaration_state" OR OLD."settings_json" IS NOT NEW."settings_json" OR OLD."rewrite_base" IS NOT NEW."rewrite_base" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_taxonomy_definitions_delete AFTER DELETE ON taxonomy_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_eligibility_insert AFTER INSERT ON content_type_taxonomy_eligibility BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_eligibility_update AFTER UPDATE ON content_type_taxonomy_eligibility WHEN OLD."content_type_key" IS NOT NEW."content_type_key" OR OLD."taxonomy_kind" IS NOT NEW."taxonomy_kind" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."declaration_state" IS NOT NEW."declaration_state" OR OLD."provider_status" IS NOT NEW."provider_status" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_eligibility_delete AFTER DELETE ON content_type_taxonomy_eligibility BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_overrides_insert AFTER INSERT ON content_type_taxonomy_overrides BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_overrides_update AFTER UPDATE ON content_type_taxonomy_overrides WHEN OLD."content_type_key" IS NOT NEW."content_type_key" OR OLD."taxonomies_json" IS NOT NEW."taxonomies_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_overrides_delete AFTER DELETE ON content_type_taxonomy_overrides BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_groups_insert AFTER INSERT ON content_field_groups BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_groups_update AFTER UPDATE ON content_field_groups WHEN OLD."group_id" IS NOT NEW."group_id" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."local_key" IS NOT NEW."local_key" OR OLD."title" IS NOT NEW."title" OR OLD."description" IS NOT NEW."description" OR OLD."fields_json" IS NOT NEW."fields_json" OR OLD."default_region" IS NOT NEW."default_region" OR OLD."default_order" IS NOT NEW."default_order" OR OLD."collapsible" IS NOT NEW."collapsible" OR OLD."status" IS NOT NEW."status" OR OLD."domain" IS NOT NEW."domain" OR OLD."location_rules_json" IS NOT NEW."location_rules_json" OR OLD."presentation_json" IS NOT NEW."presentation_json" OR OLD."active" IS NOT NEW."active" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_groups_delete AFTER DELETE ON content_field_groups BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_group_targets_insert AFTER INSERT ON content_field_group_targets BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_group_targets_update AFTER UPDATE ON content_field_group_targets WHEN OLD."group_id" IS NOT NEW."group_id" OR OLD."target_kind" IS NOT NEW."target_kind" OR OLD."target_key" IS NOT NEW."target_key" OR OLD."association_state" IS NOT NEW."association_state" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_group_targets_delete AFTER DELETE ON content_field_group_targets BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_builder_block_definitions_insert AFTER INSERT ON builder_block_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_builder_block_definitions_update AFTER UPDATE ON builder_block_definitions WHEN OLD."block_id" IS NOT NEW."block_id" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."provider_status" IS NOT NEW."provider_status" OR OLD."declaration_state" IS NOT NEW."declaration_state" OR OLD."schema_json" IS NOT NEW."schema_json" OR OLD."template" IS NOT NEW."template" OR OLD."revision_digest" IS NOT NEW."revision_digest" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_builder_block_definitions_delete AFTER DELETE ON builder_block_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_public_settings_insert AFTER INSERT ON site_public_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_public_settings_update AFTER UPDATE ON site_public_settings WHEN OLD."id" IS NOT NEW."id" OR OLD."public_origin" IS NOT NEW."public_origin" OR OLD."content_language" IS NOT NEW."content_language" OR OLD."indexing_enabled" IS NOT NEW."indexing_enabled" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_public_settings_delete AFTER DELETE ON site_public_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_insert AFTER INSERT ON site_locales BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_update AFTER UPDATE ON site_locales WHEN OLD."code" IS NOT NEW."code" OR OLD."bcp47_tag" IS NOT NEW."bcp47_tag" OR OLD."label" IS NOT NEW."label" OR OLD."direction" IS NOT NEW."direction" OR OLD."is_default" IS NOT NEW."is_default" OR OLD."enabled" IS NOT NEW."enabled" OR OLD."position" IS NOT NEW."position" OR OLD."deleted_at" IS NOT NEW."deleted_at" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_delete AFTER DELETE ON site_locales BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_state_insert AFTER INSERT ON site_locales_state BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_state_update AFTER UPDATE ON site_locales_state WHEN OLD."id" IS NOT NEW."id" OR OLD."rename_in_progress" IS NOT NEW."rename_in_progress" OR OLD."multilingual_enabled" IS NOT NEW."multilingual_enabled" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_state_delete AFTER DELETE ON site_locales_state BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_reading_settings_insert AFTER INSERT ON site_reading_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_reading_settings_update AFTER UPDATE ON site_reading_settings WHEN OLD."locale" IS NOT NEW."locale" OR OLD."homepage_page_id" IS NOT NEW."homepage_page_id" OR OLD."posts_page_id" IS NOT NEW."posts_page_id" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_reading_settings_delete AFTER DELETE ON site_reading_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_permalink_settings_insert AFTER INSERT ON site_permalink_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_permalink_settings_update AFTER UPDATE ON site_permalink_settings WHEN OLD."id" IS NOT NEW."id" OR OLD."post_structure" IS NOT NEW."post_structure" OR OLD."content_type_bases_json" IS NOT NEW."content_type_bases_json" OR OLD."taxonomy_bases_json" IS NOT NEW."taxonomy_bases_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_permalink_settings_delete AFTER DELETE ON site_permalink_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_home_seo_insert AFTER INSERT ON site_home_seo BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_home_seo_update AFTER UPDATE ON site_home_seo WHEN OLD."locale" IS NOT NEW."locale" OR OLD."title" IS NOT NEW."title" OR OLD."description" IS NOT NEW."description" OR OLD."og_image_id" IS NOT NEW."og_image_id" OR OLD."canonical_url" IS NOT NEW."canonical_url" OR OLD."noindex" IS NOT NEW."noindex" OR OLD."robots_json" IS NOT NEW."robots_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_home_seo_delete AFTER DELETE ON site_home_seo BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_insert AFTER INSERT ON seo_profiles BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_update AFTER UPDATE ON seo_profiles WHEN OLD."scope_kind" IS NOT NEW."scope_kind" OR OLD."scope_key" IS NOT NEW."scope_key" OR OLD."locale" IS NOT NEW."locale" OR OLD."title_template" IS NOT NEW."title_template" OR OLD."description_template" IS NOT NEW."description_template" OR OLD."include_in_sitemap" IS NOT NEW."include_in_sitemap" OR OLD."robots_json" IS NOT NEW."robots_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_delete AFTER DELETE ON seo_profiles BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_plugins_insert AFTER INSERT ON plugins BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_plugins_update AFTER UPDATE ON plugins WHEN OLD."id" IS NOT NEW."id" OR OLD."name" IS NOT NEW."name" OR OLD."description" IS NOT NEW."description" OR OLD."manifest_json" IS NOT NEW."manifest_json" OR OLD."wasm_blob" IS NOT NEW."wasm_blob" OR OLD."enabled" IS NOT NEW."enabled" OR OLD."last_error" IS NOT NEW."last_error" OR OLD."installed_at" IS NOT NEW."installed_at" OR OLD."active_revision_id" IS NOT NEW."active_revision_id" OR OLD."revision_generation" IS NOT NEW."revision_generation" OR OLD."cas_version" IS NOT NEW."cas_version" OR OLD."provenance_json" IS NOT NEW."provenance_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_plugins_delete AFTER DELETE ON plugins BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_installed_packages_insert AFTER INSERT ON installed_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_installed_packages_update AFTER UPDATE ON installed_packages WHEN OLD."kind" IS NOT NEW."kind" OR OLD."package_id" IS NOT NEW."package_id" OR OLD."folder_slug" IS NOT NEW."folder_slug" OR OLD."display_version" IS NOT NEW."display_version" OR OLD."source_origin" IS NOT NEW."source_origin" OR OLD."manifest_json" IS NOT NEW."manifest_json" OR OLD."file_digests_json" IS NOT NEW."file_digests_json" OR OLD."blocks_json" IS NOT NEW."blocks_json" OR OLD."content_digest" IS NOT NEW."content_digest" OR OLD."install_generation" IS NOT NEW."install_generation" OR OLD."availability" IS NOT NEW."availability" OR OLD."error_code" IS NOT NEW."error_code" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_installed_packages_delete AFTER DELETE ON installed_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_active_theme_insert AFTER INSERT ON site_active_theme BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_active_theme_update AFTER UPDATE ON site_active_theme WHEN OLD."id" IS NOT NEW."id" OR OLD."block_id" IS NOT NEW."block_id" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_active_theme_delete AFTER DELETE ON site_active_theme BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_active_selection_insert AFTER INSERT ON theme_active_selection BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_active_selection_update AFTER UPDATE ON theme_active_selection WHEN OLD."id" IS NOT NEW."id" OR OLD."revision_id" IS NOT NEW."revision_id" OR OLD."theme_id" IS NOT NEW."theme_id" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_active_selection_delete AFTER DELETE ON theme_active_selection BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_revisions_insert AFTER INSERT ON theme_revisions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_revisions_update AFTER UPDATE ON theme_revisions WHEN OLD."revision_id" IS NOT NEW."revision_id" OR OLD."theme_id" IS NOT NEW."theme_id" OR OLD."revision_digest" IS NOT NEW."revision_digest" OR OLD."source_format" IS NOT NEW."source_format" OR OLD."manifest_json" IS NOT NEW."manifest_json" OR OLD."file_digests_json" IS NOT NEW."file_digests_json" OR OLD."provenance_json" IS NOT NEW."provenance_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_revisions_delete AFTER DELETE ON theme_revisions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_packages_insert AFTER INSERT ON theme_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_packages_update AFTER UPDATE ON theme_packages WHEN OLD."theme_id" IS NOT NEW."theme_id" OR OLD."display_name" IS NOT NEW."display_name" OR OLD."source_format" IS NOT NEW."source_format" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_packages_delete AFTER DELETE ON theme_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_storage_layout_insert AFTER INSERT ON site_storage_layout BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_storage_layout_update AFTER UPDATE ON site_storage_layout WHEN OLD."id" IS NOT NEW."id" OR OLD."format" IS NOT NEW."format" OR OLD."run_id" IS NOT NEW."run_id" OR OLD."phase" IS NOT NEW."phase" OR OLD."manifest_relative_path" IS NOT NEW."manifest_relative_path" OR OLD."manifest_sha256" IS NOT NEW."manifest_sha256" OR OLD."last_error" IS NOT NEW."last_error" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_storage_layout_delete AFTER DELETE ON site_storage_layout BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_entries_insert AFTER INSERT ON content_entries BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_entries_update AFTER UPDATE ON content_entries BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'pattern',CAST(OLD.id AS TEXT) WHERE OLD.content_type_key='pattern' UNION SELECT 'pattern',CAST(NEW.id AS TEXT) WHERE NEW.content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'pattern',CAST(OLD.id AS TEXT) WHERE OLD.content_type_key='pattern' UNION SELECT 'pattern',CAST(NEW.id AS TEXT) WHERE NEW.content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_entries_delete BEFORE DELETE ON content_entries BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_seo_insert AFTER INSERT ON entry_seo BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_seo_update AFTER UPDATE ON entry_seo BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_seo_delete BEFORE DELETE ON entry_seo BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_documents_insert AFTER INSERT ON entry_builder_documents BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_documents_update AFTER UPDATE ON entry_builder_documents BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_documents_delete BEFORE DELETE ON entry_builder_documents BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_media_refs_insert AFTER INSERT ON entry_builder_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_media_refs_update AFTER UPDATE ON entry_builder_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_media_refs_delete BEFORE DELETE ON entry_builder_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_pattern_refs_insert AFTER INSERT ON entry_pattern_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_pattern_refs_update AFTER UPDATE ON entry_pattern_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_pattern_refs_delete BEFORE DELETE ON entry_pattern_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_public_paths_insert AFTER INSERT ON entry_public_paths BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_public_paths_update AFTER UPDATE ON entry_public_paths BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_public_paths_delete BEFORE DELETE ON entry_public_paths BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_seo_public_media_refs_insert AFTER INSERT ON seo_public_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_seo_public_media_refs_update AFTER UPDATE ON seo_public_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo' UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo' UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_seo_public_media_refs_delete BEFORE DELETE ON seo_public_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_terms_insert AFTER INSERT ON entry_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_terms_update AFTER UPDATE ON entry_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_terms_delete BEFORE DELETE ON entry_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_taxonomy_terms_insert AFTER INSERT ON taxonomy_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_taxonomy_terms_update AFTER UPDATE ON taxonomy_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id) UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id) UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_taxonomy_terms_delete BEFORE DELETE ON taxonomy_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_term_field_media_refs_insert AFTER INSERT ON term_field_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_term_field_media_refs_update AFTER UPDATE ON term_field_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_term_field_media_refs_delete BEFORE DELETE ON term_field_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugin_entry_projections_insert AFTER INSERT ON plugin_entry_projections BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugin_entry_projections_update AFTER UPDATE ON plugin_entry_projections BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugin_entry_projections_delete BEFORE DELETE ON plugin_entry_projections BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_assets_insert AFTER INSERT ON media_assets BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_assets_update AFTER UPDATE ON media_assets BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_assets_delete BEFORE DELETE ON media_assets BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_generations_insert AFTER INSERT ON media_generations BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_generations_update AFTER UPDATE ON media_generations BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_generations_delete BEFORE DELETE ON media_generations BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_permalink_route_claims_insert AFTER INSERT ON permalink_route_claims BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_permalink_route_claims_update AFTER UPDATE ON permalink_route_claims BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive' UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive' UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_permalink_route_claims_delete BEFORE DELETE ON permalink_route_claims BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_entries_membership_update AFTER UPDATE ON content_entries WHEN OLD.publication_status IS NOT NEW.publication_status OR OLD.trashed_at IS NOT NEW.trashed_at OR OLD.content_type_key IS NOT NEW.content_type_key OR OLD.locale IS NOT NEW.locale OR OLD.translation_group_id IS NOT NEW.translation_group_id BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
