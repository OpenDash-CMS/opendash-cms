# `opendashcms-site` Reproducible Fixture Corpus

This fixture populates an isolated OpenDash CMS instance for `opendashcms.com` using the `opendashcms-theme` Theme Format V1 package via authenticated CMS HTTP APIs only (zero direct SQL writes).

## Contents

- `pages.json`: 4 pages (`home` landing, `features` full-width, `download` full-width, `blog` posts index).
- `docs.json`: 6 `doc_section` taxonomy terms, 6 published `doc` entries created in canonical `docs_sidebar` leaf order, and 1 unpublished draft canary (`draft-secret-doc`).
- `showcase.json`: 3 `showcase_category` terms, 6 published `showcase_item` packages, and 1 unpublished draft canary (`draft-secret-showcase`).
- `posts.json`: 4 `category` terms, 5 published blog `post` entries, Theme Options payloads (Changelog + Roadmap), and 1 unpublished draft canary (`draft-secret-post`).
- `manifest.json`: SHA-256 checksums and expected live inspection counts verified before seeding.

All three draft canaries contain `CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN` and must remain unreachable (HTTP `404`) and excluded from public search (`/api/public/search` & `/?s=`).
