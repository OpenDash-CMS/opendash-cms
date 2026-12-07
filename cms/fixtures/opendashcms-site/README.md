# `opendashcms-site` Reproducible Fixture Corpus

This fixture populates an isolated OpenDash CMS instance for `opendashcms.com` using the `opendashcms-theme` Theme Format V1 package via authenticated CMS HTTP APIs only (zero direct SQL writes).

## Contents

- `pages.json`: 4 pages (`home` landing, `features` full-width, `download` full-width, `blog` posts index).
- `docs.json`: 6 `doc_section` taxonomy terms, 6 published `doc` entries created in canonical `docs_sidebar` leaf order, and 1 unpublished draft canary (`draft-secret-doc`).
- `hub_catalog.json`:
  - `theme_category` terms (2), published `theme_package` entries (2) + 1 unpublished draft canary (`draft-secret-theme`).
  - `plugin_category` terms (2), published `plugin_package` entries (2) + 1 unpublished draft canary (`draft-secret-plugin`).
  - Published `core_release` entries (2, including `0.2.0`) + 1 unpublished draft canary (`draft-secret-release`).
  - Unpublished `cloud_template` draft canary (`draft-secret-template`) alongside the 26 published templates imported from `cms/cloud-library/`.
- `posts.json`: 4 `category` terms, 5 published blog `post` entries, Theme Options payloads (Changelog + Roadmap), and 1 unpublished draft canary (`draft-secret-post`).
- `manifest.json`: SHA-256 checksums and expected live inspection counts verified before seeding.

All draft canaries contain `CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN` and must remain unreachable (HTTP `404`) and excluded from public search (`/api/public/search` & `/?s=`).
