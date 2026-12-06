-- 0081: Allow multiple blueprint menus per origin_provenance, add ON UPDATE CASCADE on seo_profiles.locale,
-- and enable ContentSupport::Excerpt on built-in 'post' (+0 net sqlite_schema objects).

DROP INDEX IF EXISTS idx_site_menus_origin_provenance;
CREATE UNIQUE INDEX IF NOT EXISTS idx_site_menus_origin_provenance
    ON site_menus (origin_provenance, menu_key)
    WHERE origin_provenance IS NOT NULL;

CREATE TABLE seo_profiles_0081 (
    scope_kind TEXT NOT NULL CHECK(scope_kind IN ('site','home','cpt_single','cpt_archive','taxonomy')),
    scope_key TEXT NOT NULL,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    title_template TEXT,
    description_template TEXT,
    include_in_sitemap INTEGER CHECK(include_in_sitemap IN (0,1)),
    robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json)),
    PRIMARY KEY(scope_kind,scope_key,locale)
) WITHOUT ROWID;

INSERT INTO seo_profiles_0081 (
    scope_kind,
    scope_key,
    locale,
    title_template,
    description_template,
    include_in_sitemap,
    robots_json
)
SELECT
    scope_kind,
    scope_key,
    locale,
    title_template,
    description_template,
    include_in_sitemap,
    robots_json
FROM seo_profiles;

DROP TABLE seo_profiles;
ALTER TABLE seo_profiles_0081 RENAME TO seo_profiles;

CREATE TRIGGER sitemap_seo_profiles_insert AFTER INSERT ON seo_profiles BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_update AFTER UPDATE ON seo_profiles WHEN OLD."scope_kind" IS NOT NEW."scope_kind" OR OLD."scope_key" IS NOT NEW."scope_key" OR OLD."locale" IS NOT NEW."locale" OR OLD."title_template" IS NOT NEW."title_template" OR OLD."description_template" IS NOT NEW."description_template" OR OLD."include_in_sitemap" IS NOT NEW."include_in_sitemap" OR OLD."robots_json" IS NOT NEW."robots_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_delete AFTER DELETE ON seo_profiles BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;

UPDATE content_types
SET definition_json = json_set(
    definition_json,
    '$.settings.supports',
    (
        SELECT json_group_array(s_val)
        FROM (
            SELECT DISTINCT s_val
            FROM (
                SELECT se.value AS s_val
                FROM json_each(
                    CASE
                        WHEN json_type(content_types.definition_json, '$.settings.supports') = 'array'
                        THEN json_extract(content_types.definition_json, '$.settings.supports')
                        ELSE '[]'
                    END
                ) AS se
                WHERE se.type = 'text'
                UNION ALL
                SELECT 'excerpt'
            )
            ORDER BY CASE s_val
                WHEN 'editor' THEN 0
                WHEN 'featured_image' THEN 1
                WHEN 'builder' THEN 2
                WHEN 'excerpt' THEN 3
                WHEN 'menu_order' THEN 4
                WHEN 'custom_template' THEN 5
                ELSE 99
            END, s_val
            LIMIT -1
        )
    )
)
WHERE key = 'post'
  AND owner_kind = 'core'
  AND json_type(definition_json, '$.settings') = 'object';
