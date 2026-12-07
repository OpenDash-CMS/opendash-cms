# OpenDash CMS Official Theme (`opendashcms-theme`)

Theme Format V1 (`manifest_version: 1`) powering **opendashcms.com** on OpenDash CMS: Home (`/`), Features & Architecture (`/features`), Documentation (`/docs`, `/docs/<slug>`, `/docs-section/<slug>`), Cloud Template Library (`/templates`, `/templates/<slug>`, `/template-category/<slug>`, `/template-collection/<slug>`), Theme Catalog (`/theme-catalog`, `/theme-catalog/<slug>`), Plugin Catalog (`/plugins`, `/plugins/<slug>`), Core Releases (`/releases`, `/releases/<slug>`), Engineering Blog (`/blog`), and Download & Self-Host (`/download`).

## Package Structure

- `theme.json` — Theme declarations (`doc`, `doc_section`, `doc_meta`, `cloud_template`, `template_category`, `template_collection`, `template_meta`, `theme_package`, `theme_category`, `theme_package_meta`, `plugin_package`, `plugin_category`, `plugin_package_meta`, `core_release`, `core_release_meta`), 5 menu slots (`primary`, `docs_sidebar`, `footer_product`, `footer_developers`, `footer_community`), public Theme Options, `design_tokens`, `part_editor`, page layouts, and Studio patterns.
- `page-layouts/` — Full HTML document layouts (`default`, `full_width`, `landing`, `canvas`).
- `template-part/` — Studio Mode 1 editable `"blocks"` parts (`header`, `footer`) and C-SEC guarded `"html"` parts (`docs-sidebar`, `docs-toc`, `docs-search-modal`, blog/changelog/roadmap).
- `blocks/` — Self-contained declarative Studio blocks (`schema_version: 1`).
- `patterns/` — Reusable full-page Studio patterns (`home_landing`, `features_architecture`, `download_self_host`, `docs_quickstart`, `templates_cloud_library`).
- `assets/` — Self-hosted Latin + Vietnamese OFL `.woff2` fonts, `style.css`, and progressive ESM modules (`site.mjs`, `cloud-gallery.mjs`, `docs-reader.mjs`, `code-copy.mjs`, `docs-search.mjs`).
- `languages/` — Gettext `.pot`, `.po`, and compiled `.mo` translations (`en` default + `vi`).

## Local Validation & Isolated Launch

Installing or activating `opendashcms-theme` never seeds or mutates user content. For an isolated reproducible demo site with seeded content, use `cms/scripts/opendashcms-site.py`:

```sh
python3 cms/scripts/opendashcms-site.py seed --binary cms/target/debug/opendash --run-name live-panel
python3 cms/scripts/opendashcms-site.py serve --binary cms/target/debug/opendash --run-name live-panel --port 18769
```
