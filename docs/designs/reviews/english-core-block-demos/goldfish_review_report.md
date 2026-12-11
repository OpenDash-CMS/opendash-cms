# Goldfish Review Report — `english-core-block-demos`

* **Spec Reviewed:** [english-core-block-demos.md](../../english-core-block-demos.md)
* **Date:** 2026-12-11
* **Reviewers:** `egm-codebase-details` (`pro`), `egm-implementation-readiness` (`pro`)
* **Outcome:** Round 1 completed — all **Blocker** and **Major** findings resolved in spec before Owner Step 4 approval.

---

## Round 1 Findings & Resolutions

| Severity | Reviewer | Finding Summary | Resolution in Spec |
| --- | --- | --- | --- |
| **Blocker** | `egm-codebase-details` | `0081_blueprint_menus_and_post_excerpt.sql:9-40` already rebuilt `seo_profiles` with `ON UPDATE CASCADE`; manual `seo_profiles` delete/reinsert is unnecessary, and `public_site.rs:124` (`apply_single_locale_content_language_in_conn`) already performs single-locale `vi -> en` rename, while `0072` `sitemap_index_dependencies`/`sitemap_index_rows`, `0082` `commerce_orders`, and `0061` `term_field_media_refs` lack cascading FKs. | Updated Part C & S04 to reuse `PUT /api/admin/settings/public` / `blueprint/apply` (`apply_single_locale_content_language_in_conn`) after pre-cleaning `sitemap_index_*`, `sitemap_dirty`, `sitemap_source_versions`, `term_field_media_refs`, and `commerce_orders`. |
| **Blocker** | `egm-codebase-details` | `core/search-form` (`search-form/block.json:60-75`) is disallowed in `part:header` (`data_context: "site"`). | Mandated `core/button` (`/search`, `"Search"`) in `header.html` and kept `core/search-form` in `search.html` (`submit_label: "Search"`). |
| **Blocker** | `egm-implementation-readiness` | `POST /api/public/commerce/products/{id}/reviews` limits to `5` req/`600s` per IP and `2`/24h per email, and Admin `/api/admin/commerce/reviews` has no `POST`. | Updated Part C & S04 to insert `6–8` approved English sample reviews in `commerce_product_reviews` during offline DB prep, then attach store replies via `PATCH /api/admin/commerce/reviews/{id}` (`If-Match: "v1"`). |
| **Blocker** | `egm-implementation-readiness` | Ambiguous `opendash-starter-theme/theme.json` `options` disposition breaks `studio_template_components_e2e.py:96` / `studio_editable_parts_e2e.py:177,396` if stripped blindly. | Listed exact `version: "1.3.0"`, exact **11 retained options** (with English `"default"` on link options), and exact **13 removed dead options** in Part A & S01. |
| **Blocker** / **Major** | Both | Six `opendash-starter-theme` templates/parts hardcode `"date_format": "dmy_dot"`, overriding `mdy_slash` in `blocks_entry.rs:250-251`. | Specified `"date_format": "site_default"` across all 6 templates/parts in S01. |
| **Major** | Both | Unclear disposition for `27` `parts`, `page-context.html` (`page_topics`), `header-cta` (`data-ods-color`/avatar), `home-featured` (`skip_featured` + `.ods-featured` grid), `core/toc` CSS (`.od-toc`), and dead JS/CSS hooks. | Added explicit per-part table (`23` retained core-block parts, `4` unused parts removed: `post-card`, `featured-post`, `pagination`, `topic-directory`), exact `home-featured` `core/list` + `core/stack` `.ods-featured-body` layout, `.od-toc` CSS alignment, and `assets/*.mjs` cleanup retaining `test_starter_theme_browser.mjs` exports. |
| **Major** | `egm-implementation-readiness` | Missing `POST /api/admin/themes/opendash-starter-theme/overrides/reset` + legacy unscoped `base_theme_scope = ''` fallback, Trash+Purge for Storefront's 3 old products, `entry_redirects` cleanup, and FTS `search/status` verification. | Specified all four explicitly in Part C & S04. |
| **Major** | Both | Incomplete `--l10n-extract` / `--l10n-compile` flags, `featured-drop` catalog retention for `check-i18n`, `build-public-tailwind.mjs` asymmetry, and missing `npm run build` / `studio_template_components_e2e.py` / `studio_editable_parts_e2e.py` / `$BIN` in Verification Plan. | Added exact CLI flags, `featured-drop` msgid retention in S02, Tailwind scan notes, and complete commands in `### Verification Plan`. |
| **Minor** | Both | Wave 3 `article-cover.html` anchor note, `phase3_storefront_and_upgrade.rs:373` `"Welcome to OpenDash Store"` retention, `core/contact-form` `"form_id"` key, `npm run test:studio-components`, and outer-workspace paths. | Fixed all 5 minor details across Part A, Part B, S01–S04, and Verification Plan. |
