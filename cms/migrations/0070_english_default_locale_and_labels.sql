-- 0070_english_default_locale_and_labels.sql
-- Standardize fresh untouched installs to English ('en') default locale and English built-in content type labels.
-- Existing customized sites (with users, content_entries, or taxonomy_terms) are left untouched.

UPDATE site_public_settings
   SET content_language = 'en'
 WHERE id = 1
   AND lower(content_language) = 'vi'
   AND NOT EXISTS (SELECT 1 FROM users)
   AND NOT EXISTS (SELECT 1 FROM content_entries)
   AND NOT EXISTS (SELECT 1 FROM taxonomy_terms);

UPDATE site_locales
   SET code = 'en',
       bcp47_tag = 'en',
       label = 'English'
 WHERE code = 'vi'
   AND is_default = 1
   AND (SELECT COUNT(*) FROM site_locales) = 1
   AND NOT EXISTS (SELECT 1 FROM users)
   AND NOT EXISTS (SELECT 1 FROM content_entries)
   AND NOT EXISTS (SELECT 1 FROM taxonomy_terms);

UPDATE content_types
   SET schema_json = '{"key":"post","label":"Posts","fields":[{"key":"body","label":"Content","type":"rich_text"},{"key":"featured_image","label":"Featured Image","type":"image"}]}'
 WHERE key = 'post'
   AND schema_json LIKE '%"Bài viết"%'
   AND NOT EXISTS (SELECT 1 FROM users)
   AND NOT EXISTS (SELECT 1 FROM content_entries);

UPDATE content_types
   SET schema_json = '{"key":"page","label":"Pages","fields":[{"key":"body","label":"Content","type":"rich_text"},{"key":"featured_image","label":"Featured Image","type":"image"}]}'
 WHERE key = 'page'
   AND schema_json LIKE '%"Trang"%'
   AND NOT EXISTS (SELECT 1 FROM users)
   AND NOT EXISTS (SELECT 1 FROM content_entries);
