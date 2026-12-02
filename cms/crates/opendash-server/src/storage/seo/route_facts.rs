pub const INDEXABLE_ROUTES_UNION: &str = r#"
indexable AS (
    SELECT 1 AS route_kind,
           COALESCE(e.id, 0) AS stable_id,
           '' AS archive_key,
           sl.code AS locale,
           CASE
             WHEN reading.homepage_page_id IS NULL THEN
               CASE WHEN sl.is_default = 1 THEN '/' ELSE '/' || sl.code END
             ELSE COALESCE(
               claims.path,
               CASE WHEN sl.is_default = 1 THEN '/' ELSE '/' || sl.code END
             )
           END AS canonical_path,
           CASE WHEN reading.homepage_page_id IS NULL THEN NULL ELSE e.updated_at END AS lastmod,
           (1 AND COALESCE((SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='home' AND scope_key='' AND locale=sl.code),(SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='site' AND scope_key='' AND locale=sl.code),1)=1) AS sitemap_included
      FROM site_locales sl
      LEFT JOIN site_reading_settings reading ON reading.locale = sl.code
      LEFT JOIN content_entries e ON e.id = reading.homepage_page_id
      LEFT JOIN content_types t ON t.key = e.content_type_key
      LEFT JOIN permalink_route_claims claims
        ON claims.target_kind = 'entry'
       AND claims.target_id = CAST(e.id AS TEXT)
       AND claims.locale = sl.code
      LEFT JOIN entry_seo_effective s ON s.entry_id = e.id
      LEFT JOIN site_home_seo_effective h ON h.locale = sl.code
     WHERE sl.enabled = 1
       AND sl.deleted_at IS NULL
       AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
       AND COALESCE(h.noindex, 0) = 0
       AND (
         reading.homepage_page_id IS NULL
         OR (
           e.id IS NOT NULL
           AND e.content_type_key = 'page'
           AND e.locale = sl.code
           AND e.trashed_at IS NULL
           AND e.publication_status = 'published'
           AND t.provider_status = 'active'
           AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1
           AND COALESCE(s.noindex, 0) = 0
         )
       )
       AND (
         (CASE WHEN reading.homepage_page_id IS NULL THEN h.canonical_url ELSE COALESCE(s.canonical_url, h.canonical_url) END) IS NULL
         OR (CASE WHEN reading.homepage_page_id IS NULL THEN h.canonical_url ELSE COALESCE(s.canonical_url, h.canonical_url) END) = (
           rtrim(?1, '/') || CASE
             WHEN reading.homepage_page_id IS NULL THEN
               CASE WHEN sl.is_default = 1 THEN '/' ELSE '/' || sl.code END
             ELSE COALESCE(
               claims.path,
               CASE WHEN sl.is_default = 1 THEN '/' ELSE '/' || sl.code END
             )
           END
         )
         OR (sl.is_default = 1 AND (CASE WHEN reading.homepage_page_id IS NULL THEN h.canonical_url ELSE COALESCE(s.canonical_url, h.canonical_url) END) = rtrim(?1, '/'))
       )

    UNION ALL

    SELECT 2 AS route_kind,
           e.id AS stable_id,
           '' AS archive_key,
           e.locale AS locale,
           claims.path AS canonical_path,
           e.updated_at AS lastmod,
           (COALESCE(json_extract(t.definition_json,'$.settings.exclude_from_sitemap'),0)=0 AND COALESCE((SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='cpt_single' AND scope_key=e.content_type_key AND locale=e.locale),(SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='site' AND scope_key='' AND locale=e.locale),1)=1) AS sitemap_included
      FROM content_entries e
      JOIN site_locales sl ON sl.code = e.locale AND sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
      JOIN content_types t ON t.key = e.content_type_key
      LEFT JOIN permalink_route_claims claims
        ON claims.target_kind = 'entry'
       AND claims.target_id = CAST(e.id AS TEXT)
       AND claims.locale = e.locale
      LEFT JOIN entry_seo_effective s ON s.entry_id = e.id
     WHERE e.trashed_at IS NULL
       AND e.publication_status = 'published'
       AND e.content_type_key NOT IN ('pattern','section')
       AND NOT EXISTS (
           SELECT 1 FROM site_reading_settings reading
            WHERE reading.locale = e.locale
              AND (reading.homepage_page_id = e.id OR reading.posts_page_id = e.id)
       )
       AND t.provider_status = 'active'
       AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1
       AND COALESCE(s.noindex, 0) = 0
       AND (
         s.canonical_url IS NULL
         OR (claims.path IS NOT NULL AND s.canonical_url = (rtrim(?1, '/') || claims.path))
       )

    UNION ALL

    SELECT 3 AS route_kind,
           t.rowid AS stable_id,
           t.key AS archive_key,
           sl.code AS locale,
           claims.path AS canonical_path,
           NULL AS lastmod,
           (COALESCE(json_extract(t.definition_json,'$.settings.exclude_from_sitemap'),0)=0 AND COALESCE((SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='cpt_archive' AND scope_key=t.key AND locale=sl.code),(SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='site' AND scope_key='' AND locale=sl.code),1)=1) AS sitemap_included
      FROM content_types t
      JOIN site_locales sl ON sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
      LEFT JOIN permalink_route_claims claims
        ON claims.target_kind = 'archive'
       AND claims.target_id = t.key
       AND claims.locale = sl.code
     WHERE t.provider_status = 'active'
       AND t.key != 'pattern' AND NOT EXISTS(SELECT 1 FROM seo_profiles p WHERE p.locale=sl.code AND (p.scope_kind='site' OR (p.scope_kind='cpt_archive' AND p.scope_key=t.key)) AND json_extract(p.robots_json,'$.noindex')=1)
       AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1
       AND COALESCE(json_extract(t.definition_json, '$.settings.has_archive'), 1) = 1
       -- A posts archive claimed by Reading Settings is not indexable when
       -- its assigned Page was withdrawn/deleted. That URL serves 404 noindex.
       AND NOT (t.key = 'post' AND EXISTS (
         SELECT 1 FROM site_reading_settings reading
           LEFT JOIN content_entries blog
             ON blog.id = reading.posts_page_id AND blog.locale = reading.locale
           LEFT JOIN content_types blog_type ON blog_type.key = blog.content_type_key
          WHERE reading.locale = sl.code
            AND reading.posts_page_id IS NOT NULL
            AND (blog.id IS NULL OR blog.content_type_key != 'page'
              OR blog.trashed_at IS NOT NULL
              OR blog.publication_status != 'published'
              OR blog_type.provider_status IS NULL OR blog_type.provider_status != 'active'
              OR COALESCE(json_extract(blog_type.definition_json, '$.settings.public'), 1) != 1)
       ))
       AND EXISTS (
           SELECT 1 FROM content_entries e
            WHERE e.content_type_key = t.key
              AND e.locale = sl.code
              AND e.trashed_at IS NULL
              AND e.publication_status = 'published'
       )

    UNION ALL

    SELECT 4 AS route_kind,
           tm.id AS stable_id,
           '' AS archive_key,
           tm.locale AS locale,
           claims.path AS canonical_path,
           NULL AS lastmod,
           (1 AND COALESCE((SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='taxonomy' AND scope_key=tm.kind AND locale=tm.locale),(SELECT include_in_sitemap FROM seo_profiles WHERE scope_kind='site' AND scope_key='' AND locale=tm.locale),1)=1) AS sitemap_included
      FROM taxonomy_terms tm
      JOIN site_locales sl ON sl.code = tm.locale AND sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)
      JOIN taxonomy_definitions td ON td.key = tm.kind
      LEFT JOIN permalink_route_claims claims
        ON claims.target_kind = 'term'
       AND claims.target_id = CAST(tm.id AS TEXT)
       AND claims.locale = tm.locale
     WHERE td.public = 1
       AND td.provider_status = 'active'
       AND td.declaration_state = 'declared'
       AND (SELECT noindex FROM taxonomy_policy WHERE id=tm.id)=0
       AND (
         tm.seo_canonical_url IS NULL
         OR (claims.path IS NOT NULL AND tm.seo_canonical_url = (rtrim(?1, '/') || claims.path))
       )
       AND EXISTS (
         SELECT 1
           FROM entry_terms et
           JOIN content_entries e ON e.id = et.entry_id
           JOIN content_types ct ON ct.key = e.content_type_key
          WHERE et.term_id = tm.id
            AND e.locale = tm.locale
            AND e.trashed_at IS NULL
            AND e.publication_status = 'published'
            AND ct.provider_status = 'active'
            AND e.content_type_key NOT IN ('pattern','section')
            AND COALESCE(json_extract(ct.definition_json, '$.settings.public'), 1) = 1
            AND (
              EXISTS (
                SELECT 1 FROM content_type_taxonomy_overrides ov
                JOIN json_each(ov.taxonomies_json) selected
                  ON selected.value = tm.kind
               WHERE ov.content_type_key = e.content_type_key
              )
              OR (
                NOT EXISTS (
                  SELECT 1 FROM content_type_taxonomy_overrides ov
                   WHERE ov.content_type_key = e.content_type_key
                )
                AND EXISTS (
                  SELECT 1 FROM content_type_taxonomy_eligibility eligible
                   WHERE eligible.content_type_key = e.content_type_key
                     AND eligible.taxonomy_kind = tm.kind
                     AND eligible.provider_status = 'active'
                     AND eligible.declaration_state = 'declared'
                )
              )
            )
     )
)
"#;
