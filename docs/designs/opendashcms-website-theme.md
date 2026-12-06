# OpenDash CMS Official Website Theme (`opendashcms.com`) & Reproducible Site Fixture

- **Author:** Orion / Elephant
- **Date:** 2026-12-04
- **Status:** Approved
- **Baseline:** `origin/main@6126d3f9a` (post PR #672 TinyMCE)
- **Owner Request:** Thiết kế và triển khai website `opendashcms.com` trên chính OpenDash CMS theo gói **Theme Format V1** thống nhất gồm trọn bộ 6 trang (`/`, `/features`, `/docs`, `/showcase`, `/blog`, `/download`), sử dụng thiết kế đã duyệt trên Google Stitch.
- **Approved By:** Owner
- **Approval Evidence:** Owner explicit chat confirmation on 2026-12-04 approving the unified `opendashcms-theme` spec and directing Theme Format V1 packaging plus isolated local OpenDash Panel deployment at `http://127.0.0.1:18769`.
- **Goldfish Review:** Round 1 scoped parallel review (`egm-codebase-details` + `egm-implementation-readiness`, 2026-12-04, baseline `origin/main@6126d3f9a`) — all Blockers (`homepage_page_id`, `ManifestFieldGroupInput` `local_key`/`title`/`default_region`, `FieldSpec` `label`/`max_chars`/`max_items`/`LinkValue`, `CORE_ICONS` `menu_icon: "sparkles"`, `<main>`/`od:layout` boundaries on `archive-post.html`/`single-post.html`/`404.html`), Majors (`core/column` in `header`/`footer` + 4-column footer menu slots, mandatory `core/entry-content` on `page`/`page_layout`/`single`, canonical `entry.public_url` for `/%postname%` blog posts, S03 two-step Builder + `page_layout_key` + `/api/themes/{id}/options` + `menus` contracts, sequential canonical `doc` publish order for `core/entry-nav`, explicit `part_editor` declarations & `"html"` part field constraint), and Minors/Nits resolved in full; `0` remaining Blocker/Major. See [Goldfish Review Report](reviews/opendashcms-website-theme/goldfish_review_report.md).
- **Feature Lane:** `feat/opendashcms-theme` (isolated worktree, 1 Feature PR)
- **SQL Migrations:** None (`0` SQL migrations, `0` new Rust/npm dependencies, `0` core Rust/Admin production changes)
- **Design Source:** [Stitch project](https://stitch.google.com/projects/9435667224375726008) and [six-screen analysis](../research/2026-12-04-opendashcms-stitch-analysis.md)

---

## Overview

Deliver the complete official **opendashcms.com** product, documentation, showcase, blog, and self-host website running directly on **OpenDash CMS itself** ("dogfooding") via:

1. A standalone **Theme Format V1** package at `cms/examples/themes/opendashcms-theme/` (`theme_id: "opendashcms-theme"`) implementing the **OpenDash Hybrid Precision Craft** visual system across all 6 surfaces (`/`, `/features`, `/docs`, `/showcase`, `/blog`, `/download`) with full-document C-SEC templates, Studio Mode 1 editable `header` & `footer`, 11 declarative `block.json` Studio blocks, 4 reusable Studio patterns, custom CPTs/Taxonomies/Field Groups (`doc`, `doc_section`, `doc_meta`, `showcase_item`, `showcase_category`, `showcase_meta`), editable Theme Options for dynamic GitHub/Releases/Live Demo URLs & Changelog/Roadmap rails, self-hosted Latin/Vietnamese fonts, bilingual (`en` default + `vi`) gettext chrome, and progressive ESM modules (`Cmd+K` docs search, right-rail TOC, code copy, mobile drawer).
2. A **separate, reproducible fixture corpus and isolated CLI runner** (`cms/fixtures/opendashcms-site/`, `cms/scripts/opendashcms-site.py`, `cms/scripts/opendashcms_site/`) that seeds an isolated site root (`runtime/opendashcms-site/<run-name>`, default port `18769`, hard-rejecting `18766`) solely via authenticated CMS HTTP APIs—never mutating `dev.py`, `opendash-starter-theme`, or Owner's live-main service.

Installing or activating `opendashcms-theme` remains strictly presentation/schema-only: it never creates, publishes, overwrites, or deletes user content.

---

## The Problem

1. **No official product website theme exists in the repository:** `opendash-starter-theme` demonstrates a personal editorial blog (`1140px`, neutral blog styling) and `feat/opendash-docs-site` (unmerged draft) scopes only a standalone documentation sub-theme, whereas Owner approved uniting all 6 official website surfaces (`/`, `/features`, `/docs`, `/showcase`, `/blog`, `/download`) inside **one unified `opendashcms-theme`** so `opendashcms.com` runs from a single OpenDash instance.
2. **Existing themes lack product & architectural authoring blocks:** Landing hero terminal + Studio preview splits, system architecture schematics, OpenDash-vs-WordPress comparison tables, multi-language code showcases, OS release download cards, and live Changelog/Roadmap rails are needed as Studio-editable declarative blocks/patterns so the Owner can maintain `opendashcms.com` directly inside OpenDash Studio & Admin.
3. **Marketing + Docs must preserve strict C-SEC and RichText safety:** Public HTML must run cleanly without external CDNs, inline `<script>` tags, or weakening [`sanitizer.rs`](../../cms/crates/opendash-core/src/richtext/sanitizer.rs) (`<pre><code>` without untrusted classes), while keeping static routes functional even with JavaScript disabled.

---

## Goals

1. **Unified 6-Surface Theme Format V1 (`opendashcms-theme`):** Pass `opendash check theme` (both directory and `.zip` packaged via `opendash pack theme`) with clean full-document templates, Studio Mode 1 editable `header`/`footer`, self-hosted OFL fonts, and compiled `en`/`vi` `.mo` localization (`opendashcms-theme-vi.{po,mo}`).
2. **Theme-Declared Information Architecture (`0` Migrations):** Declare `doc` (`hierarchical: true`, `draft_publish`, `menu_order_asc`, `rewrite_base: "docs"`) + `doc_section` (`rewrite_base: "docs-section"`) + `doc_meta`, and `showcase_item` (`draft_publish`, `menu_order_asc`, `rewrite_base: "showcase"`) + `showcase_category` (`rewrite_base: "showcase-type"`) + `showcase_meta` inside `theme.json` `declarations`, preserving all user content across theme switches (`A → B → A`).
3. **Studio Authoring & Dynamic Options:** Provide 11 custom `block.json` blocks and 4 Studio patterns (`home_landing`, `features_architecture`, `download_self_host`, `docs_quickstart`) so pages `/`, `/features`, `/download`, `/docs/*`, `/showcase/*` are customizable in Studio Mode 2, while Theme Options let Admins update `version_badge`, `github_link`, `download_link`, `releases_link`, `live_demo_link`, `featured_post`, `changelog_entries`, `roadmap_items`, and `docs_pillars` without touching theme files.
4. **3-Column Docs Reader + `Cmd+K` Live Search + Safe Blog/Showcase Archives:** Support SSR-open `<details>` tree in `docs_sidebar`, sticky TOC (`h2`/`h3` in `.odc-doc-content` / `.od-entry-content`) with Vietnamese diacritic folding, copy-code buttons, `Cmd+K` FTS5 search modal (`/api/public/search` + SSR `/?s=` fallback), and strict `draft` canary isolation.
5. **Reproducible Fixture, Native Rust Tests & Playwright Chrome E2E:** Deliver `cms/scripts/opendashcms-site.py`, `tests/theme/opendashcms_theme.rs`, runner/browser unit tests, and `cms/scripts/opendashcms_site_e2e.py` covering desktop (`1440×900`), tablet (`1024×768`), and mobile (`390×844` / `320px`).

## Non-Goals (Phase 1)

- Modifying Rust core (`opendash-core`, `opendash-server` production code), SQLite schema/migrations, RichText sanitizer, or `cms/admin/src/` React UI.
- Merging, modifying, or deleting the separate `feat/opendash-docs-site` worktree or modifying `dev.py` / `opendash-starter-theme` / live-main (`127.0.0.1:18766`).
- Fabricating GitHub star counts, customer logos, testimonials, Lighthouse scores, benchmark RPS/latency numbers, or locking in a specific OSS license string (`MIT`/`GPL`/`Apache-2.0`)—keep `"Open Source"` per [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md).
- Writing full multi-chapter prose for all future product docs (Phase 1 ships representative 6-pillar outline docs + authentic feature/deployment content verifying every route, block, search, and archive).
- Bilingual `vi` translated entry corpus inside the Phase 1 fixture (Phase 1 ships `en`+`vi` theme chrome `.pot`/`.po`/`.mo`; translated public `post`/`doc` entries can be authored later via Multilingual APIs).

---

## Design Decisions & Trade-offs

| Decision | Chosen Design | Reason & Trade-off |
| --- | --- | --- |
| **Single unified theme (`opendashcms-theme`)** | Combine marketing (`/`, `/features`, `/download`), `/docs`, `/showcase`, and `/blog` in one Theme Format V1 package (Owner decision 2026-12-04). | Ensures one consistent header/footer, shared tokens, single-instance self-hosting (`opendashcms.com`), and cross-site FTS5 search (`/?s=`). Increases total files (~55 files), well within `V2_MAX_FILES` (256). |
| **Pure Theme V1 + Separate Fixture (`0` core edits)** | Zero changes to Rust core or SQLite schema; all custom UI lives in templates/parts/blocks/CSS/ESM. | Zero migration budget impact (`247/256`), zero conflict with other lanes, and validates OpenDash's native dogfooding capability. |
| **Front page & Blog via Reading Settings + Fallbacks** | Seed `home` (`page_layout_key: "landing"`), `features` (`full_width`), `download` (`full_width`), and `blog` (`posts_page_id` → `archive-post.html`); keep `index.html` graceful when unconfigured. | Matches core [`render_home_for_locale`](../../cms/crates/opendash-server/src/routes/public.rs#L32-L120) and [`render_canonical_archive`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs#L210-L260) contracts without inventing custom routers. |
| **Block URL Scopes & Theme-Option Mirroring** | Blocks read only their own `block.json` `fields` (plus `site.*`, `locale.*` excluding `locale.code`, `search.*`, `route.*`) or declare `<key>_source: "theme" \| "custom"` + mirrored option keys in `fields` ([`block_url_scopes.rs`](../../cms/crates/opendash-template-sec/src/template_sec/policy/block_url_scopes.rs#L17-L24)). | Satisfies `BlockSchemaTemplateContext` during `opendash check theme` while allowing CTA blocks (`header-actions`, `hero-terminal-studio`, `os-download-grid`, `cta-banner`, `footer-brand`) to mirror live `options.*` (`github_link`, `download_link`, `releases_link`, `live_demo_link`, `footer_attribution`). |
| **Progressive Enhancement (`0` CDN, safe fallbacks)** | Static HTML & SSR links (`/?s=`, `core/entry-nav`, `<details open>`, native `/showcase-type/*`, `/docs-section/*`, `/blog`) work with JS off; 4 compact `.mjs` modules enhance `Cmd+K`, TOC, copy-code, and mobile drawer; `core/accordion` renders zero-JS `<details name="...">`, while `core/tabs` (`>= 2` tabs outside preview) loads conditional `/assets/opendash-blocks.js` (`< 12 KiB`). | Satisfies strict C-SEC (`script-src 'self'`, zero inline `<script>`) and guarantees zero unnecessary JS on static pages. |

---

## Critical User Journeys (CUJs)

### CUJ 1: Theme Install, Activation & Zero-Mutation Data Preservation
- **Given:** An existing OpenDash site with posts, posts taxonomies, media, and an active theme (e.g. `opendash-starter`).
- **When:** Admin validates, installs, and activates `opendashcms-theme` via `POST /api/admin/themes` and `PUT /api/admin/themes/active`, then switches back `A → B → A`.
- **Then:** Installing/activating writes zero entries, terms, or menus. Switching themes preserves all user content and scoped Studio overrides (`theme:<theme_id>:...`).

### CUJ 2: Home (`/`), Features (`/features`) & Download (`/download`) Marketing Journeys
- **Given:** Seeded site with Reading Settings pointing `homepage_page_id` to `home` (`page_layout_key: "landing"`) plus published `features` and `download` pages (`page_layout_key: "full_width"`).
- **When:** A visitor lands on `/`, inspects the dark CLI + Studio Proof frame, browses OpenDash Studio / Content Models / Built-in MCP / JS+Wasm Sandbox sections, navigates to `/features` (architecture schematic + WordPress comparison table), and navigates to `/download` (OS cards + 4-step Linux VPS guide + FAQ accordion).
- **Then:** All sections render cleanly from editable Builder ASTs/patterns, CTA buttons resolve to configured `github_link` / `download_link` / `releases_link` / `live_demo_link` options, and static pages contain zero fabricated claims or external requests.

### CUJ 3: 3-Column Documentation Reader (`/docs`, `/docs/<slug>`, `/docs-section/<slug>`)
- **Given:** Published `doc` entries across 6 `doc_section` pillars (`getting-started`, `content-studio`, `themes`, `plugins`, `ai-api`, `operations`) wired into the 2-level `docs_sidebar` menu, seeded and published sequentially in canonical sidebar leaf order.
- **When:** A visitor visits `/docs`, drills into `/docs-section/getting-started`, opens `/docs/quickstart`, expands/collapses sidebar sections, clicks right-rail TOC anchors, and clicks `Copy` on a code block.
- **Then:** Desktop (`1440×900`) shows the 3-column reader (`260px` sidebar, `minmax(0, 1fr)` article, `220px` sticky TOC). Active doc shows `aria-current="page"` with ancestor `<details open>` in SSR HTML even with JS off. TOC handles Vietnamese diacritics + duplicate headings cleanly; code copy updates `aria-live` feedback; `[data-odc-pager]` navigates sequentially across docs and matches the canonical-order SSR `core/entry-nav` fallback when JS is disabled.

### CUJ 4: `Cmd+K` Site/Docs Search & Strict Draft Privacy
- **Given:** Published `doc`, `showcase_item`, and `post` entries alongside 3 unpublished draft canaries (`draft-secret-doc`, `draft-secret-showcase`, `draft-secret-post`) containing `CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN`.
- **When:** A visitor presses `Cmd+K` / `Ctrl+K` (or clicks header Search), queries by keyword, uses `ArrowDown`/`Enter`, or navigates directly to `/?s=...` with JS disabled.
- **Then:** Modal queries `GET /api/public/search?s=<q>&limit=10&locale=<locale.code>` (filtering `type=doc` when inside `/docs` routes with an optional "All content" toggle) and builds result DOM safely via `textContent` (zero `innerHTML`). Draft canaries return `0` search hits and HTTP `404` on direct URL requests.

### CUJ 5: Showcase (`/showcase`, `/showcase-type/<slug>`) & Blog / Changelog / Roadmap (`/blog`, `/<slug>`)
- **Given:** 6 published `showcase_item` entries across `Themes (Format V1)`, `Plugins (JS & Wasm)`, `Site Blueprints` plus 5 published blog `post` entries (`posts_page_id` pointing `/blog` to `archive-post.html`, posts resolved dynamically via canonical `entry.public_url` under `/%postname%`), and Theme Options for `featured_post`, `changelog_entries`, and `roadmap_items`.
- **When:** A visitor opens `/showcase` (Live Demo dark spotlight + category links + 6 package cards), drills into `/showcase-type/themes` and `/showcase/opendash-starter-theme`, then visits `/blog` and opens a post via its canonical `entry.public_url`.
- **Then:** Cards render real `showcase_meta` (`package_kind`, `runtime_badge`, `cli_command`, `source_url`, `preview_url`) and `post` data (`featured_post` without hiding normal paginated entries); empty/missing optional links hide cleanly.

### CUJ 6: Authoring in Studio Mode 1 & Mode 2 + Responsive Reflow
- **Given:** An authenticated Admin/Editor opening Studio Mode 1 (`#/studio`), Studio Mode 2 on `home`/`features`/`download`/`doc`, and responsive viewports (`1440×900`, `1024×768`, `390×844`).
- **When:** Admin edits `header`/`footer` parts or Theme Options (`github_link`, `changelog_entries`), edits a `doc` in Classic/TinyMCE or Studio Mode 2, and resizes browser viewports.
- **Then:** Draft edits stay unpublished until Publish; `1024×768` collapses TOC inline; `390×844` collapses docs sidebar into an `Escape`-closable drawer with `>= 44px` tap targets, horizontal scroll wrappers on tables/code, and `0` horizontal page overflow; `/unknown-url` returns HTTP `404` via strict `BlockNode[]`.

---

## Technical Plan (Architecture)

### 1. Theme Manifest & Declarations (`cms/examples/themes/opendashcms-theme/theme.json`)

Validated directly against [`ThemeManifest`](../../cms/crates/opendash-core/src/theme/declarations.rs#L311-L375), [`ThemeManifest::validate`](../../cms/crates/opendash-core/src/theme/enqueue.rs#L48-L191), [`ManifestFieldGroupInput`](../../cms/crates/opendash-core/src/content/definitions.rs#L70-L90), [`FieldSpec`](../../cms/crates/opendash-core/src/field_schema/spec/field_spec.rs#L1-L95), [`CORE_ICONS`](../../cms/crates/opendash-core/src/icons.rs#L4-L167), and [`validate_context_capabilities`](../../cms/crates/opendash-core/src/field_schema/constants/validate_context_caps.rs#L4-L134):

- **Core Identity:**
  - `manifest_version`: `1`
  - `theme_id`: `"opendashcms-theme"`
  - `name`: `"OpenDash CMS Official Theme"`
  - `version`: `"1.0.0"`
  - `default_locale`: `"en"`
  - `text_domain`: `"opendashcms-theme"`
  - `description`: `"Official product, docs, showcase, blog, and self-host theme for opendashcms.com."`
  - `homepage`: `"https://opendashcms.com"`
  - `core_tailwind`: `true`
  - `recent_posts_limit`: `6`
  - `screenshot`: `"assets/screenshot.webp"` (omit `license` from `theme.json`; UI renders `"Open Source"` per PRD)
- **`menus`:** `["primary", "docs_sidebar", "footer_product", "footer_developers", "footer_community"]`
- **`part_editor` (explicitly declared for all 13 parts per [`ThemePartEditor`](../../cms/crates/opendash-core/src/theme/part_editor.rs#L5-L38)):**
  - `"header"`: `{ "label": "Header", "group": "primary", "data_context": "site", "preview_target": "index" }`
  - `"footer"`: `{ "label": "Footer", "group": "primary", "data_context": "site", "preview_target": "index" }`
  - `"docs-sidebar"`: `{ "label": "Docs Sidebar", "group": "advanced", "data_context": "entry", "preview_target": "single:type:doc" }`
  - `"docs-toc"`: `{ "label": "Table of Contents", "group": "advanced", "data_context": "entry", "preview_target": "single:type:doc" }`
  - `"docs-hero"`: `{ "label": "Docs Archive Hero", "group": "advanced", "data_context": "listing", "preview_target": "archive:type:doc" }`
  - `"docs-pillars"`: `{ "label": "Docs Pillars Grid", "group": "advanced", "data_context": "listing", "preview_target": "archive:type:doc" }`
  - `"docs-search-modal"`: `{ "label": "Search Modal", "group": "advanced", "data_context": "site", "preview_target": "index" }`
  - `"showcase-spotlight"`: `{ "label": "Showcase Live Demo Spotlight", "group": "advanced", "data_context": "listing", "preview_target": "archive:type:showcase_item" }`
  - `"showcase-cli-strip"`: `{ "label": "Showcase Developer CLI Strip", "group": "advanced", "data_context": "listing", "preview_target": "archive:type:showcase_item" }`
  - `"blog-header-featured"`: `{ "label": "Blog Header & Featured Post", "group": "advanced", "data_context": "listing", "preview_target": "archive:type:post" }`
  - `"blog-changelog-roadmap"`: `{ "label": "Changelog & Public Roadmap Rail", "group": "advanced", "data_context": "listing", "preview_target": "archive:type:post" }`
  - `"article-meta"`: `{ "label": "Article Metadata", "group": "advanced", "data_context": "entry", "preview_target": "single:type:post" }`
  - `"article-related"`: `{ "label": "Related Articles", "group": "advanced", "data_context": "entry", "preview_target": "single:type:post" }`
- **`declarations` (single canonical object — never duplicate `field_groups` at top level):**
  - **`taxonomy_definitions`:**
    1. `doc_section`: `label: "Doc Sections"`, `hierarchical: true`, `public: true`, `rewrite_base: "docs-section"`, `settings: { "singular_label": "Doc Section", "selection_mode": "single", "picker_style": "select", "show_in_menu": true, "show_admin_column": true }`
    2. `showcase_category`: `label: "Showcase Categories"`, `hierarchical: false`, `public: true`, `rewrite_base: "showcase-type"`, `settings: { "singular_label": "Showcase Category", "selection_mode": "single", "picker_style": "select", "show_in_menu": true, "show_admin_column": true }`
  - **`content_types` (`menu_icon` strictly validated against `CORE_ICONS`):**
    1. `doc`: `label: "Docs"`, `singular_label: "Doc"`, `taxonomies: ["doc_section"]`, `rewrite_base: "docs"`, `settings: { "public": true, "has_archive": true, "publication": "draft_publish", "hierarchical": true, "archive_per_page": 24, "default_sort": "menu_order_asc", "exclude_from_sitemap": false, "menu_icon": "book-open", "menu_position": 24, "show_in_menu": true, "supports": ["editor", "builder", "excerpt", "menu_order", "custom_template"], "list_columns": [{ "kind": "taxonomy", "key": "doc_section", "label": "Section" }, { "kind": "menu_order", "label": "Order" }, { "kind": "parent", "label": "Parent" }] }`
    2. `showcase_item`: `label: "Showcase"`, `singular_label: "Showcase Item"`, `taxonomies: ["showcase_category"]`, `rewrite_base: "showcase"`, `settings: { "public": true, "has_archive": true, "publication": "draft_publish", "hierarchical": false, "archive_per_page": 18, "default_sort": "menu_order_asc", "exclude_from_sitemap": false, "menu_icon": "sparkles", "menu_position": 25, "show_in_menu": true, "supports": ["editor", "featured_image", "builder", "excerpt", "menu_order"], "list_columns": [{ "kind": "taxonomy", "key": "showcase_category", "label": "Kind" }, { "kind": "menu_order", "label": "Order" }] }`
  - **`field_groups` (`ManifestFieldGroupInput` uses `local_key`, `title`, `default_region: "sidebar"`; every `FieldSpec` includes `label`, nested `acl: { "min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public" }`, omits top-level `public`, uses `max_chars` on `text`, and uses `{ "value", "label" }` options):**
    1. `doc_meta` (`local_key: "doc_meta"`, `title: "Documentation Metadata"`, `default_region: "sidebar"`, `location: [[{ "param": "content_type", "op": "eq", "value": "doc" }]]`):
       - `badge` (`type: "text"`, `label: "Badge"`, `max_chars: 32`)
       - `doc_type` (`type: "select"`, `label: "Document Type"`, `allow_null: true`, `options`: `tutorial|guide|reference|explanation|api`)
       - `reading_time` (`type: "text"`, `label: "Reading Time"`, `max_chars: 24`)
       - `edit_url` (`type: "link"`, `label: "Edit Source URL"`)
    2. `showcase_meta` (`local_key: "showcase_meta"`, `title: "Showcase Package Metadata"`, `default_region: "sidebar"`, `location: [[{ "param": "content_type", "op": "eq", "value": "showcase_item" }]]`):
       - `package_kind` (`type: "select"`, `label: "Package Kind"`, `allow_null: true`, `options`: `theme|js_plugin|wasm_plugin|blueprint`)
       - `runtime_badge` (`type: "text"`, `label: "Runtime Badge"`, `max_chars: 48`)
       - `cli_command` (`type: "text"`, `label: "CLI Quick Command"`, `max_chars: 140`)
       - `source_url` (`type: "link"`, `label: "Source Repository Link"`)
       - `preview_url` (`type: "link"`, `label: "Live Preview Link"`)
- **`options` (ALL Theme Options include `label`, `type`, `"public": true`, `max_chars` / `max_items`, and any `link` `default` supplies full `LinkValue` `{"url": "...", "label": "..."}` or omits `default`):**
  - Site Chrome & Editable Links:
    - `version_badge` (`text`, `label: "Version Badge"`, `public: true`, `max_chars: 24`, `default: "v0.1"`)
    - `github_link` (`link`, `label: "GitHub Repository Link"`, `public: true`, `default: { "url": "https://github.com/thientran2359/opendash-cms", "label": "GitHub" }`)
    - `download_link` (`link`, `label: "Header & Primary Download Link"`, `public: true`, omit `default` until seeded/configured)
    - `releases_link` (`link`, `label: "GitHub Releases Link"`, `public: true`, `default: { "url": "https://github.com/thientran2359/opendash-cms/releases", "label": "View GitHub Releases" }`)
    - `live_demo_link` (`link`, `label: "Live Demo Link"`, `public: true`, omit `default` until configured)
    - `footer_summary` (`textarea`, `label: "Footer Brand Summary"`, `public: true`, `translatable: true`, `max_chars: 280`)
    - `footer_attribution` (`text`, `label: "Footer Attribution"`, `public: true`, `translatable: true`, `max_chars: 120`, `default: "© OpenDash Project · Open Source"`)
  - Docs Surface:
    - `docs_hero_title` (`text`, `label: "Docs Archive Title"`, `public: true`, `translatable: true`, `max_chars: 120`, `default: "OpenDash CMS Documentation"`)
    - `docs_hero_description` (`textarea`, `label: "Docs Archive Description"`, `public: true`, `translatable: true`, `max_chars: 320`)
    - `docs_pillars` (`repeater`, `label: "Docs Pillar Cards"`, `public: true`, `max_items: 12`, `fields`: `term` `term_ref` `taxonomy: "doc_section"` `multiple: false`, `description` `textarea`, `icon` `icon` `default: "book-open"`)
    - `enable_toc` (`boolean`, `label: "Show Table of Contents"`, `public: true`, `default: true`)
  - Showcase Surface:
    - `showcase_eyebrow` (`text`, `label: "Showcase Eyebrow"`, `public: true`, `translatable: true`, `max_chars: 80`, `default: "ECOSYSTEM & LIVE DEMO"`)
    - `showcase_title` (`text`, `label: "Showcase Heading"`, `public: true`, `translatable: true`, `max_chars: 140`, `default: "Built with OpenDash. Designed to be owned."`)
    - `showcase_description` (`textarea`, `label: "Showcase Subtitle"`, `public: true`, `translatable: true`, `max_chars: 320`)
    - `demo_spotlight_eyebrow` (`text`, `label: "Demo Spotlight Eyebrow"`, `public: true`, `translatable: true`, `max_chars: 64`)
    - `demo_spotlight_title` (`text`, `label: "Demo Spotlight Title"`, `public: true`, `translatable: true`, `max_chars: 140`)
    - `demo_spotlight_description` (`textarea`, `label: "Demo Spotlight Description"`, `public: true`, `translatable: true`, `max_chars: 320`)
    - `demo_spotlight_bullets` (`repeater`, `label: "Demo Testable Areas"`, `public: true`, `max_items: 6`, `fields`: `label` `text` `label: "Area Label"` `max_chars: 100`)
    - `showcase_category_links` (`term_ref`, `label: "Showcase Filter Categories"`, `public: true`, `taxonomy: "showcase_category"`, `multiple: true`, `max_items: 8`)
  - Blog / Changelog / Roadmap Surface:
    - `blog_eyebrow` (`text`, `label: "Blog Eyebrow"`, `public: true`, `translatable: true`, `max_chars: 80`, `default: "ENGINEERING BLOG & RELEASES"`)
    - `blog_title` (`text`, `label: "Blog Heading"`, `public: true`, `translatable: true`, `max_chars: 140`, `default: "Updates, architecture notes, and what's shipping next."`)
    - `featured_post` (`entry_ref`, `label: "Featured Blog Post"`, `public: true`, `target_types: ["post"]`, `multiple: false`)
    - `blog_category_links` (`term_ref`, `label: "Blog Filter Categories"`, `public: true`, `taxonomy: "category"`, `multiple: true`, `max_items: 8`)
    - `changelog_entries` (`repeater`, `label: "Recent Changelog Entries"`, `public: true`, `max_items: 12`, `fields`: `badge` `text` `max_chars: 32`, `title` `text` `max_chars: 120`, `summary` `textarea` `max_chars: 280`)
    - `roadmap_items` (`repeater`, `label: "Public Roadmap Items"`, `public: true`, `max_items: 12`, `fields`: `stage` `select` `options: shipped|in_progress|post_v1`, `title` `text` `max_chars: 120`, `summary` `textarea` `max_chars: 240`)
- **`design_tokens` (nested under `colors`, `fonts`, `radii`, `spacing` per [`ThemeDesignTokens`](../../cms/crates/opendash-core/src/theme/design_tokens.rs#L5-L18)):**
  - `colors`: `surface: "#f7f9fb"`, `surface_card: "#ffffff"`, `surface_subtle: "#f2f4f6"`, `border: "#e2e8f0"`, `primary: "#091426"`, `ink: "#191c1e"`, `muted: "#45474c"`, `accent: "#2563eb"`, `accent_soft: "#eff6ff"`, `dark_panel: "#111c2d"`, `dark_border: "#334155"`, `emerald: "#10b981"`.
  - `fonts`: `heading: "OpenDash Display, system-ui, sans-serif"`, `body: "OpenDash Sans, system-ui, sans-serif"`, `mono: "OpenDash Mono, monospace"` (matching exact `@font-face` `font-family` rules in `assets/style.css` backed by the 3 Latin/Vietnamese `.woff2` files).
  - `radii`: `card: "8px"`, `button: "6px"`, `pill: "4px"`.
  - `spacing`: `container: "1200px"`, `docs_container: "1280px"`, `header_height: "64px"`.
- **`page_layouts` (`snake_case` keys):**
  - `default` (`page-layouts/default.html`), `full_width` (`page-layouts/full-width.html`), `landing` (`page-layouts/landing.html`), `canvas` (`page-layouts/canvas.html`, `chrome: "none"`).
- **`patterns` (`snake_case` keys):**
  - `home_landing` (`patterns/home-landing.json`), `features_architecture` (`patterns/features-architecture.json`), `download_self_host` (`patterns/download-self-host.json`), `docs_quickstart` (`patterns/docs-quickstart.json`).
- **`assets`, `styles`, `scripts`:**
  - Declare every regular file under `assets/` (`style.css`, `site.mjs`, `docs-reader.mjs`, `code-copy.mjs`, `docs-search.mjs`, `screenshot.webp`, 3 `.woff2` fonts, `fonts/FONT-LICENSES.txt`).
  - Enqueue `assets/style.css` (`conditions: ["all"]`) and `assets/site.mjs` (`module: true`, `location: "footer"`, `strategy: "defer"`, `conditions: ["all"]`). At S01 checkpoint, `theme.json` declares only files already created in S01; S02 updates `theme.json` with S02's files so `theme.json` stays 100% consistent at every slice boundary.

### 2. Full-Document Templates & Parts Graph (C-SEC Verified)

Every root HTML file obeys [`M5_THEME_TEMPLATES.md`](../contracts/M5_THEME_TEMPLATES.md) and [`layout_regions.rs`](../../cms/crates/opendash-engine/src/theme/layout_regions.rs#L153-L374):
- Complete `<!doctype html>`, `<html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}" data-odc-locale="{{ locale.code }}">`, literal `{{ od_head() }}`, literal `{{ od_footer() }}`, explicit `{{ od_part("header") }}` / `{{ od_part("footer") }}` / `{{ od_part("docs-search-modal") }}` outside `<main>`, and a single `<main id="main-content">` whose **direct unconditional child** is `<!-- od:layout {"key":"main"} -->...<!-- /od:layout -->` (no wrapping `<div>` inside `<main>` and no `{{ od_part(...) }}` inside `od:layout`).
- **Entry-content slot invariant (`validate_region_slots`):** Every `Page`, `PageLayout`, `Single`, `SingleCustom`, and `Singular` template contains **exactly one** `core/entry-content` block inside `od:layout`; every `Index`, `Archive`, `Taxonomy`, `Search`, and `NotFound` template contains **zero** `core/entry-content` blocks.
- **Lenient Jinja + Explicit Null Guards:** Theme templates, parts, and `blocks/*/render.html` compile under `UndefinedBehavior::Lenient` with static C-SEC AST/HTML/URL validation enforced; templates/parts still guard all optional values (`{% if x is defined and x %}`) so unconfigured sites render cleanly with zero 500s. Custom CPT fields (`doc_meta`, `showcase_meta`) render via `core/entry-field` inside root templates (never inside `"html"` parts, because `"html"` parts use `without_cpt_entry_fields()`).

| Target (`ThemeTemplateDecl`) | Root File | Layout & `od:layout` Composition |
| --- | --- | --- |
| `index` | `index.html` | Graceful unconfigured fallback (`0` `entry-content`): `core/template-part` `docs-hero` / product summary, `core/list` (`type_key: "post"`, `page_size: 3`, `layout: "grid"`), and `core/list` (`type_key: "doc"`, `page_size: 6`, `layout: "grid"`). |
| `page` / `page_layout:*` | `page.html`, `page-layouts/{default,full-width,landing,canvas}.html` | Each includes **1** `core/entry-content`: `landing.html` serves `/` (`homepage_page_id`) full-bleed; `full-width.html` serves `/features` and `/download`; `default.html` adds boxed page title + `core/entry-content`; `canvas.html` omits header/footer (`chrome: "none"`). |
| `single` (`doc`) | `single-doc.html` | 3-col `<div class="odc-docs-shell">` wrapping `{{ od_part("docs-sidebar") }}`, `<main id="main-content" class="odc-docs-main"><!-- od:layout {"key":"main"} -->` (`core/breadcrumbs`, `core/entry-title`, `core/entry-field` `badge`/`doc_type`/`reading_time` with `hide_if_empty: true`, **1** `core/entry-content` `.odc-doc-content`, `core/entry-field` `edit_url`, `core/entry-nav` `.odc-entry-nav-slot`) `<!-- /od:layout --><nav class="odc-pager" data-odc-pager hidden aria-label="..."></nav></main>`, and `{{ od_part("docs-toc") }}`. |
| `archive` (`doc`) | `archive-doc.html` | 2-col `.odc-docs-shell` (`docs-sidebar` + `<main><!-- od:layout {"key":"main"} -->` with `core/breadcrumbs`, `core/template-part` `docs-hero`, `core/template-part` `docs-pillars`, `core/archive-loop` with non-empty `empty_message`, `core/archive-pagination` `<!-- /od:layout --></main>`). |
| `taxonomy` (`doc_section`) | `taxonomy-doc-section.html` | 2-col `.odc-docs-shell` (`docs-sidebar` + `<main><!-- od:layout {"key":"main"} -->` with `core/breadcrumbs`, `core/archive-title`, `core/archive-description`, `core/archive-loop` with `empty_message`, `core/archive-pagination` `<!-- /od:layout --></main>`). |
| `archive` (`showcase_item`) | `archive-showcase.html` | `<main><!-- od:layout {"key":"main"} -->` with `core/template-part` `showcase-spotlight`, `core/archive-loop` (`empty_message`), `core/archive-pagination`, `core/template-part` `showcase-cli-strip` `<!-- /od:layout --></main>`. |
| `taxonomy` (`showcase_category`) | `taxonomy-showcase-category.html` | `<main><!-- od:layout {"key":"main"} -->` with `core/breadcrumbs`, `core/template-part` `showcase-spotlight`, `core/archive-title`, `core/archive-loop`, `core/archive-pagination`, `core/template-part` `showcase-cli-strip` `<!-- /od:layout --></main>`. |
| `single` (`showcase_item`) | `single-showcase.html` | `<main><!-- od:layout {"key":"main"} -->` with `core/breadcrumbs`, `core/entry-title`, `core/entry-field` (`package_kind`/`runtime_badge`/`cli_command`/`source_url`/`preview_url` with `hide_if_empty: true`), **1** `core/entry-content` `<!-- /od:layout --></main>`. |
| `archive` (`post`) | `archive-post.html` | `/blog` (`posts_page_id`): `<main id="main-content" class="odc-main"><!-- od:layout {"key":"main"} -->` containing Section 1 `core/template-part` `blog-header-featured`, and Section 2 `core/section → core/row (columns: 2) → core/column` (left: `core/archive-loop` + `core/archive-pagination`; right: `core/template-part` `blog-changelog-roadmap`) `<!-- /od:layout --></main>`. |
| `single` (`post`) | `single-post.html` | `<main id="main-content" class="odc-main"><!-- od:layout {"key":"main"} -->` containing Section 1 (`core/breadcrumbs`, `core/entry-title`, `core/template-part` `article-meta`, `core/entry-featured-image`), Section 2 `core/section → core/row (columns: 2) → core/column` (left: **1** `core/entry-content` `.odc-doc-content`, `core/entry-terms`, `core/template-part` `article-related`, `core/entry-nav`; right: `core/template-part` `docs-toc`) `<!-- /od:layout --></main>`. |
| `single`, `archive`, `taxonomy` | `single.html`, `archive.html`, `taxonomy.html` | Clean content-first generic fallbacks (`single.html` includes **1** `core/entry-content`; `archive.html`/`taxonomy.html` include **0** `core/entry-content`). |
| `search` | `search.html` | `<main><!-- od:layout {"key":"main"} -->` with `core/breadcrumbs`, `core/search-form` (`submit_label: "Search"`, `show_type_filter: true`, `preserve_type_filter: true`), `core/search-results` (`show_facets: true`, `show_excerpt: true`, `pagination_style: "numbers"`). |
| `not_found` | `404.html` | Full `<!doctype html>` document with `{{ od_part("header") }}` + `<main><!-- od:layout {"key":"main"} -->` (`core/section → core/row → core/column` wrapping `core/heading` `"404 — Page not found"`, `core/text`, `core/search-form` with `submit_label: "Search"`, and `core/button` links to `/`, `/docs`, `/download`) + `{{ od_part("footer") }}{{ od_footer() }}`. |

**Parts Split (`part_formats`):**
- **`"blocks"` parts (`{ "header": "blocks", "footer": "blocks" }` — editable in Studio Mode 1, strictly wrapping every `core/row` child inside `core/column`):**
  - `template-part/header.html`: `core/section (tag: header)` → `core/row (columns: 3)` → Col 1 `opendashcms-theme/header-brand`, Col 2 `core/menu (source_mode: "slot", slot_key: "primary", layout: "horizontal", max_depth: 2)`, Col 3 `opendashcms-theme/header-actions`.
  - `template-part/footer.html`: `core/section (tag: footer)`:
    - Row 1 (`columns: 4`): Col 1 `opendashcms-theme/footer-brand`, Col 2 (`core/heading` `"Product"` + `core/menu` `source_mode: "slot", slot_key: "footer_product", layout: "vertical", max_depth: 1`), Col 3 (`core/heading` `"Developers"` + `core/menu` `source_mode: "slot", slot_key: "footer_developers", layout: "vertical", max_depth: 1`), Col 4 (`core/heading` `"Community"` + `core/menu` `source_mode: "slot", slot_key: "footer_community", layout: "vertical", max_depth: 1`).
    - Row 2 (`columns: 2`): Col 1 `core/text` (`"Powered by OpenDash CMS"`), Col 2 `core/language-switcher` (`style: "pills"`, `label_mode: "code"`, `align: "right"`).
- **`"html"` parts (guarded for `Lenient` empty/null safety and [`theme_url_scopes.rs`](../../cms/crates/opendash-template-sec/src/template_sec/policy/theme_url_scopes.rs#L3-L120)):**
  - `docs-sidebar.html`, `docs-toc.html` (`{% if options.enable_toc %}`), `docs-hero.html`, `docs-pillars.html`, `docs-search-modal.html` (`<dialog data-odc-search-modal>` + `<form method="get" action="{{ locale.search_url }}">` with zero `method="dialog"`), `showcase-spotlight.html`, `showcase-cli-strip.html`, `blog-header-featured.html`, `blog-changelog-roadmap.html`, `article-meta.html`, `article-related.html`.

### 3. Self-Contained Custom Studio Blocks (`blocks/<slug>/`, `schema_version: 1`)

Each block obeys [`block_url_scopes.rs`](../../cms/crates/opendash-template-sec/src/template_sec/policy/block_url_scopes.rs#L17-L24) & [`PartBlockContext`](../../cms/crates/opendash-template-sec/src/template_sec/policy/part_block_scopes.rs#L67-L105): binds only declared `fields` (plus `site.*`, `locale.*` excluding `locale.code`, `search.*`, `route.*`), declares `<key>_source: "theme" | "custom"` + identically named fields for any mirrored `options.*`, avoids filters on `url`/`media`/`repeater`/`richtext` and arbitrary `[...]` subscripts, and wraps siblings in a single root container:

1. `opendashcms-theme/header-brand`: Geometric square mark + `site.title` (or custom) + mirrored `version_badge` mono pill linking to `locale.home_url`.
2. `opendashcms-theme/header-actions`: `Search ⌘K` trigger (`<a href="{{ locale.search_url }}" data-odc-search-open>`), mobile drawer toggle (`[data-odc-nav-toggle]`), mirrored `github_link` outline button (`github_link_source`), and mirrored `download_link` CTA (`download_link_source`).
3. `opendashcms-theme/footer-brand`: Brand emblem + wordmark + mirrored `footer_summary` (`footer_summary_source`) + mirrored `footer_attribution` (`footer_attribution_source`, default `"© OpenDash Project · Open Source"`).
4. `opendashcms-theme/hero-terminal-studio`: Centered Hero + dark `#091426` Split Proof frame (left CLI log + right Studio mockup) with mirrored `download_link` (`primary_cta_source`), `secondary_cta`, and mirrored `github_link` (`github_cta_source`).
5. `opendashcms-theme/pillar-grid`: 4-column (or 2/3-col) numbered architectural card grid with `od_icon`, title, and description.
6. `opendashcms-theme/architecture-schematic`: Dark `#091426` system flow diagram (`Nginx TLS` → `opendash Single Binary` 4-tile grid → `SQLite WAL + FTS5 + age` + isolated `Plugin Worker 128 MiB`).
7. `opendashcms-theme/comparison-table`: Horizontal-scroll container (`overflow-x: auto`) wrapping structured `OpenDash CMS` vs. `Traditional WordPress Stack` comparison rows.
8. `opendashcms-theme/code-showcase`: Light/dark syntax-labeled code/config panel + copy button + 2–4 highlight bullets (for Built-in MCP, JS vs Rust Wasm side-by-side, and 4-step Linux VPS panels).
9. `opendashcms-theme/docs-callout`: Semantic `note|tip|warning|danger|info` callout block with `od_icon`, optional title, and `richtext` body.
10. `opendashcms-theme/os-download-grid`: 3-column OS distribution cards (Linux `x86_64-unknown-linux-musl` highlighted, macOS, Windows) + mirrored `releases_link` (`releases_link_source`) + copyable `git clone` source strip.
11. `opendashcms-theme/cta-banner`: Pre-footer dark `#091426` rounded CTA card with mirrored `download_link`, secondary quickstart `link`, and mirrored `github_link`.

Built-in core blocks reused directly: `core/tabs` + `core/tab-panel` (conditional `/assets/opendash-blocks.js` `< 12 KiB` when `>= 2` tabs render), `core/accordion` + `core/accordion-item` (zero-JS native `<details>`), `core/search-form` + `core/search-results`, `core/breadcrumbs`, `core/entry-title`, `core/entry-content`, `core/entry-field`, `core/entry-nav`, `core/archive-loop`, `core/archive-pagination`, `core/list`, `core/loop-item`, `core/language-switcher`.

### 4. Progressive ESM JavaScript (`assets/*.mjs`, `<= 25 KiB`) & Localization

- `assets/site.mjs`: Entry orchestrator using `AbortController`; drives mobile header nav drawer, stamps `dataset.odcDocContent` on `.odc-doc-content, .odc-docs-main .od-entry-content`, and boots reader/copy/search modules.
- `assets/docs-reader.mjs`: Generates collision-free Vietnamese-folded heading IDs (`NFD` + `[đĐ] -> d`) for `h2, h3`, renders `[data-odc-toc]` + `IntersectionObserver` scroll-spy (`aria-current="location"`), drives mobile docs drawer (`Escape` + focus return), and computes leaf-only sidebar Prev/Next links (`[data-odc-pager]`) preserving SSR `.odc-entry-nav-slot` when JS is off.
- `assets/code-copy.mjs`: Attaches `Copy` controls + `aria-live="polite"` feedback for `.odc-code-panel` blocks and Classic `<pre><code>`.
- `assets/docs-search.mjs`: Reads `locale.code` from root `data-odc-locale` (`en`/`vi`), binds `Cmd+K` / `Ctrl+K` & `[data-odc-search-open]`, queries `GET /api/public/search?s=<q>&limit=10&locale=<code>`, builds DOM solely with `createElement` + `textContent` (zero `innerHTML`), handles `ArrowUp`/`ArrowDown`/`Enter`/`Escape`, and degrades cleanly to `/?s=`.
- **Localization:** `languages/opendashcms-theme.pot`, `languages/opendashcms-theme-vi.po`, `languages/opendashcms-theme-vi.mo` translating all theme chrome strings (`__(..., "opendashcms-theme")`) into Vietnamese (`vi`).

### 5. Reproducible Fixture & Isolated Seed Runner (`cms/fixtures/opendashcms-site/`, `cms/scripts/opendashcms-site.py`)

Follows [`starter-blog-demo.py`](../../cms/scripts/starter-blog-demo.py) isolation & [`seed.py`](../../cms/scripts/starter_blog/seed.py) HTTP API contracts (importing or cleanly sharing helpers without modifying `starter_blog/`):
- **Strict Isolation:** Site roots restricted to `runtime/opendashcms-site/<run-name>` (`[a-z0-9-]+`). Rejects existing/symlinked/traversal roots and **hard-rejects `--port 18766`** across `seed`, `inspect`, and `serve` (default port **`18769`**).
- **Receipt & Digest Pre-Check:** Validates `manifest.json` SHA-256 checksums before touching disk; writes `0600` `seed-meta.json` with runtime Admin/Editor credentials and deterministic stage receipts (`created → setup → theme-install → reading-and-pages → taxonomies → entries → menus-and-options → complete`).
- **Exact Storage Format 2 API Pipeline (zero direct SQL):**
  1. `POST /api/admin/themes` (`package_theme()` ZIP bytes → returns `package_id`, `revision_id`, `install_generation`), then `GET /api/admin/themes` (verify `storage_format == 2`, read `active.selection_version`), then `PUT /api/admin/themes/active` (`{"theme_id": "opendashcms-theme"}`, `If-Match: "theme-selection-<selection_version>"`).
  2. Seed 4 pages via the exact two-step Builder workflow **after** theme activation:
     - Fetch schema token once (`GET /api/admin/content-types/page/entry-table`).
     - Create draft (`POST /api/admin/content-types/page/entries/composite` with `expected_schema_token`, `page_layout_key: "landing"` for `home` or `"full_width"` for `features`/`download` or default for `blog`, `publication_status: "draft"`, `values: {"body": ""}`).
     - Save Builder AST (`PUT /api/admin/entries/page/{id}/builder`, `If-Match: "v{version}"`, `{"schema_version": 1, "blocks": ...}`) for `home`, `features`, `download`, then `GET /api/admin/entries/page/{id}` for fresh `version`.
     - Publish (`POST /api/admin/entries/page/{id}/publication`, `{"status": "published"}`, `If-Match: "v{version}"`).
     - Set Reading Settings: `GET /api/admin/settings/reading` → `PUT /api/admin/settings/reading` with `{"homepage_page_id": home_id, "posts_page_id": blog_id}` and `If-Match: "v{version}"`.
  3. Create `doc_section` (6 terms) and `showcase_category` (3 terms) via `POST /api/admin/taxonomy/terms` (`{"kind", "name", "slug", "locale": "en"}`).
  4. Create & publish 6 `doc` entries **strictly in canonical `docs_sidebar` leaf order** (`parent_id` if nested, `menu_order` 10..60, `values` for `body`/`doc_meta`, `term_ids`) plus 1 unpublished draft canary (`draft-secret-doc`), 6 `showcase_item` entries (`showcase_meta`, `term_ids`) plus 1 draft canary (`draft-secret-showcase`), and 4 blog categories + 5 published `post` entries + 1 draft canary (`draft-secret-post`). Resolve final `public_url`s via `GET /api/admin/content-types/{kind}/entry-table?limit=100`.
  5. Create 5 menus (`POST /api/admin/menus` `{"menu_key", "title"}` → `PUT /api/admin/menus/{id}` with `If-Match: "v{version}"`, `client_key`/`parent_client_key`) for `primary`, `docs_sidebar`, `footer_product`, `footer_developers`, `footer_community`; assign slots via `PUT /api/admin/menu-slots/opendashcms-theme` with `If-Match`.
  6. Update Theme Options via `GET /api/themes/opendashcms-theme/options` → `PUT /api/themes/opendashcms-theme/options` (`If-Match: "v{version}"`, `{"values": {...}}` — note no `/admin/` prefix) wiring `version_badge`, `github_link`, `download_link` (`features`/`download` canonical URLs), `releases_link`, `live_demo_link`, `featured_post`, `docs_pillars`, `showcase_category_links`, `blog_category_links`, `changelog_entries`, and `roadmap_items`.

---

## Alternatives Considered

1. **Keep Product Marketing and Docs in Two Separate Themes (`opendashcms-theme` + `opendash-docs-theme`):**
   - *Why rejected per Owner direction (2026-12-04):* Running two themes on one domain creates navigation drift, duplicate styling, and split search UX; unifying all 6 surfaces inside `opendashcms-theme` lets `opendashcms.com` run smoothly from one OpenDash binary.
2. **Hardcode Marketing Pages Inside Static `page-*.html` Templates Instead of Studio Builder ASTs:**
   - *Why rejected:* Prevents non-developers from reordering or editing landing, features, or download blocks inside OpenDash Studio Mode 2. Using `page_layouts` + `patterns/` + custom `blocks/` makes every landing/product/download section natively editable in Studio while preserving full C-SEC safety.

---

## Non-Functional Requirements

- **Data Preservation:** Installing, upgrading, or switching away from `opendashcms-theme` preserves all entries, terms, media, and scoped overrides.
- **Security & C-SEC:** Zero inline `<script>` tags, zero external CDN requests, zero `innerHTML` sinks, guarded `Lenient` theme/block expressions passing `opendash check theme` on folder and `.zip`, and 100% draft canary isolation across `doc`, `showcase_item`, and `post`.
- **LOC & Asset Budgets:** Every new source file (`.rs` test, `.py`, `.mjs`) stays **`<= 600` LOC** (note `check-standards.py` checks `MAX_SOURCE_LOC = 600` on Rust/Admin `src/`, so theme JS/Python/test-file LOC limits are enforced via `test_opendashcms_site_runner.py` and review); packaged `.woff2` fonts `<= 500 KiB`; theme `.mjs` modules `<= 25 KiB` total; `assets/style.css` `<= 70 KiB` uncompressed.
- **Accessibility & Responsive Quality:** Semantic landmarks, keyboard-reachable `Cmd+K` modal & mobile drawers with `Escape` focus return, `>= 44×44px` mobile controls, visible focus rings, WCAG AA contrast on both light (`#f7f9fb` / `#091426`) and dark (`#091426` / `#f8fafc`) surfaces, zero hidden scrollbars, and usable navigation with JS disabled.
- **Workspace & Demo Isolation:** Zero changes to `dev.py`, `opendash-starter-theme`, `feat/opendash-docs-site`, or Owner's live-main (`18766`).

---

## Detailed Implementation Plan

### Target Files to Create / Modify

1. **Theme Package (`cms/examples/themes/opendashcms-theme/` — new):**
   - `README.md`, `theme.json`
   - Templates: `index.html`, `page.html`, `single.html`, `archive.html`, `taxonomy.html`, `search.html`, `404.html`, `single-doc.html`, `archive-doc.html`, `taxonomy-doc-section.html`, `archive-showcase.html`, `single-showcase.html`, `taxonomy-showcase-category.html`, `archive-post.html`, `single-post.html`
   - Page layouts: `page-layouts/{default,full-width,landing,canvas}.html`
   - Parts: `template-part/{header,footer,docs-sidebar,docs-toc,docs-hero,docs-pillars,docs-search-modal,showcase-spotlight,showcase-cli-strip,blog-header-featured,blog-changelog-roadmap,article-meta,article-related}.html`
   - Blocks: `blocks/{header-brand,header-actions,footer-brand,hero-terminal-studio,pillar-grid,architecture-schematic,comparison-table,code-showcase,docs-callout,os-download-grid,cta-banner}/{block.json,render.html}`
   - Patterns: `patterns/{home-landing,features-architecture,download-self-host,docs-quickstart}.json`
   - Assets & Fonts: `assets/{style.css,site.mjs,docs-reader.mjs,code-copy.mjs,docs-search.mjs,screenshot.webp}`, `assets/fonts/{inter-latin-vietnamese.woff2,space-grotesk-latin-vietnamese.woff2,jetbrains-mono-latin-vietnamese.woff2,FONT-LICENSES.txt}`
   - L10n: `languages/{opendashcms-theme.pot,opendashcms-theme-vi.po,opendashcms-theme-vi.mo}`
2. **Fixture & Runner (`cms/fixtures/opendashcms-site/`, `cms/scripts/` — new):**
   - `cms/fixtures/opendashcms-site/{README.md,manifest.json,pages.json,docs.json,showcase.json,posts.json}`
   - `cms/scripts/opendashcms-site.py`, `cms/scripts/opendashcms_site/{__init__.py,api.py,fixtures.py,receipts.py,seed.py}`
3. **Tests & Registration:**
   - `cms/crates/opendash-server/tests/theme/opendashcms_theme.rs` (new), `cms/crates/opendash-server/tests/theme.rs` (register module)
   - `cms/scripts/test_opendashcms_site_runner.py` (new), `cms/scripts/test_opendashcms_theme_browser.mjs` (new), `cms/scripts/opendashcms_site_e2e.py` (new)
   - [`cms/scripts/run-tests.py`](../../cms/scripts/run-tests.py) (add path mappings before generic catch-alls: `cms/examples/themes/opendashcms-theme/` → `{"theme", "ops"}`, `cms/fixtures/opendashcms-site/` → `{"theme"}`, leaving `cms/scripts/opendashcms*` unmapped `set()` consistent with `starter_blog` + add `RunTestsSelfTest` cases)
   - `.gitignore` (ensure `runtime/opendashcms-site/` is ignored if not covered)
   - [`SITEMAP.md`](SITEMAP.md) & verification receipt `docs/verification/opendashcms-website-theme.md` (at closure)

### Slice S01: Theme Foundation, Declarations, Chrome, Base Layouts, Fonts & L10n

- **Dependencies:** Owner approval of this Design Spec (`Status: Approved`) and clean worktree `feat/opendashcms-theme`.
- **File Ownership:** `cms/examples/themes/opendashcms-theme/{README.md,theme.json,index.html,page.html,single.html,archive.html,taxonomy.html,search.html,404.html}`, `page-layouts/{default,full-width,landing,canvas}.html`, `template-part/{header,footer,docs-search-modal}.html`, `blocks/{header-brand,header-actions,footer-brand}/{block.json,render.html}`, `assets/{style.css,site.mjs,screenshot.webp}`, `assets/fonts/*`, `languages/{opendashcms-theme.pot,opendashcms-theme-vi.po,opendashcms-theme-vi.mo}` (with `theme.json` declaring only S01 files at checkpoint).
- **Acceptance Criteria:**
  - Manifest passes `ThemeManifest::validate` / `parse_theme_declarations`: `doc`, `doc_section`, `doc_meta`, `showcase_item`, `showcase_category`, `showcase_meta` (nested `acl`, valid `CORE_ICONS`), public `options`, `part_editor`, `design_tokens`, and `part_formats: {"header": "blocks", "footer": "blocks"}`.
  - Self-hosted Latin/Vietnamese `@font-face` bindings (`OpenDash Display`, `OpenDash Sans`, `OpenDash Mono`) load locally; shared sticky header & 4-column `footer` (`core/row -> core/column`) render cleanly; `page`/`page-layouts`/`single` contain 1 `core/entry-content`; `index`/`archive`/`taxonomy`/`search`/`404` contain 0 `core/entry-content`; `404.html` uses full document + `core/button` links + `core/search-form` (`submit_label: "Search"`).
  - Run Tier 0 (`python3 cms/scripts/run-tests.py --check`) and commit Slice checkpoint (deferred `opendash check theme` if no prebuilt debug binary exists yet).
- **Rollback:** Revert S01 commit(s) on `feat/opendashcms-theme`.

### Slice S02: All 6 Surface Templates, Remaining 8 Studio Blocks, Patterns & Progressive ESM JS

- **Dependencies:** S01.
- **File Ownership:** `cms/examples/themes/opendashcms-theme/{single-doc,archive-doc,taxonomy-doc-section,archive-showcase,single-showcase,taxonomy-showcase-category,archive-post,single-post}.html`, `template-part/{docs-sidebar,docs-toc,docs-hero,docs-pillars,showcase-spotlight,showcase-cli-strip,blog-header-featured,blog-changelog-roadmap,article-meta,article-related}.html`, `blocks/{hero-terminal-studio,pillar-grid,architecture-schematic,comparison-table,code-showcase,docs-callout,os-download-grid,cta-banner}/{block.json,render.html}`, `patterns/{home-landing,features-architecture,download-self-host,docs-quickstart}.json`, `assets/{docs-reader.mjs,code-copy.mjs,docs-search.mjs}`, plus updates to `assets/style.css`, `assets/site.mjs`, `theme.json`, and `languages/`.
- **Acceptance Criteria:**
  - Complete manifest/templates/parts/blocks/patterns satisfy full-document `layout_regions` & C-SEC rules (zero wrapper `<div>` inside `<main>`, zero `{{ od_part() }}` inside `od:layout`, 2-col splits via `core/row -> core/column`).
  - All 6 Stitch surfaces (`/`, `/features`, `/docs`, `/showcase`, `/blog`, `/download`) implement the **Hybrid Precision Craft** palette (`#f7f9fb` / `#ffffff` / `#091426` / `#2563eb` / `#10b981`), full responsive breakpoints (`>1120px`, `<=1120px`, `<=768px`), `0` hidden scrollbars, and `<= 600` LOC per `.mjs` file.
  - `docs-reader.mjs` provides Vietnamese-folded TOC, scroll-spy, mobile drawer, and leaf-only Prev/Next; `docs-search.mjs` handles `Cmd+K` safely via `textContent`; `code-copy.mjs` supports copy buttons on both custom code panels and Classic `<pre><code>`.
  - Run Tier 0 (`python3 cms/scripts/run-tests.py --check`) and commit Slice checkpoint.
- **Rollback:** Revert S02 commits on `feat/opendashcms-theme`; S01 foundation remains valid.

### Slice S03: Reproducible Website Fixture & Isolated CLI Seed Runner

- **Dependencies:** S02.
- **File Ownership:** `cms/fixtures/opendashcms-site/*`, `cms/scripts/opendashcms-site.py`, `cms/scripts/opendashcms_site/*`, `.gitignore` (`runtime/opendashcms-site/` if missing).
- **Acceptance Criteria:**
  - `cms/scripts/opendashcms-site.py` enforces `runtime/opendashcms-site/<run-name>`, hard-rejects port `18766` across `seed`/`inspect`/`serve` (default `18769`), validates fixture SHA-256 checksums, writes `0600` `seed-meta.json`, and rejects existing/symlinked site roots.
  - Seeds all 4 Reading/Product pages (`home`, `features`, `download`, `blog`) with two-step Builder ASTs + `homepage_page_id` / `posts_page_id`, 6 `doc_section` terms + 6 docs (created/published strictly in canonical `docs_sidebar` leaf order) + 1 draft canary, 3 `showcase_category` terms + 6 showcase items + 1 draft canary, 4 blog categories + 5 posts + 1 draft canary, 5 menus, and all public Theme Options via CMS HTTP APIs only.
  - Run Tier 0 (`python3 cms/scripts/run-tests.py --check`) and commit Slice checkpoint.
- **Rollback:** Revert S03 commits and remove disposable `runtime/opendashcms-site/*` directories.

### Slice S04: Rust Integration Tests, Unit Tests, Playwright Chrome E2E & Test Wiring

- **Dependencies:** S03.
- **File Ownership:** `cms/crates/opendash-server/tests/theme/opendashcms_theme.rs`, `cms/crates/opendash-server/tests/theme.rs`, `cms/scripts/test_opendashcms_site_runner.py`, `cms/scripts/test_opendashcms_theme_browser.mjs`, `cms/scripts/opendashcms_site_e2e.py`, `cms/scripts/run-tests.py`, `docs/designs/SITEMAP.md`, `docs/verification/opendashcms-website-theme.md`.
- **Acceptance Criteria:**
  - `opendashcms_theme.rs` passes Theme V1 folder/ZIP checks, zero auto-seeding on install/activate, `A → B → A` data/override preservation, `doc`/`showcase_item` schema & option hydration, and draft non-leakage.
  - `test_opendashcms_site_runner.py` & `test_opendashcms_theme_browser.mjs` verify runner guardrails, `<= 600` LOC compliance on all new theme/script/test files, Vietnamese TOC slugging, and safe DOM helpers.
  - `opendashcms_site_e2e.py` uses `tempfile.TemporaryDirectory` + dynamic `free_port()` (`!= 18766`) and passes CUJ 1–CUJ 6 browser checks on Chrome across `1440×900`, `1024×768`, and `390×844` (plus JS-disabled navigation, `Cmd+K` search & draft canary non-leakage, Studio Mode 1/2 edit flow, zero console/CSP errors, zero broken assets, zero horizontal overflow).
  - `cms/scripts/run-tests.py` maps new paths cleanly before generic catch-alls and passes `--self-test` + `--changed`.
- **Rollback:** Revert S04 test/wiring commits on `feat/opendashcms-theme` (keeping S01–S03 intact or reverting the feature branch).

### Verification Plan

- **Between Slices (`S01`–`S03` — Tier 0 only):**
  - `python3 cms/scripts/run-tests.py --check` (no intermediate binary build or full test execution).
- **End-of-Feature Full Verification Batch (after `S04`, before Step 6 Owner report):**
  1. `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  2. `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  3. `python3 .agents/scripts/check-agent-artifacts.py`
  4. `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  5. `git diff --check`
  6. `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash`
  7. `cms/target/debug/opendash --l10n-compile cms/examples/themes/opendashcms-theme/languages/opendashcms-theme-vi.po --out cms/examples/themes/opendashcms-theme/languages/opendashcms-theme-vi.mo --pot cms/examples/themes/opendashcms-theme/languages/opendashcms-theme.pot`
  8. `cms/target/debug/opendash check theme cms/examples/themes/opendashcms-theme`
  9. `cms/target/debug/opendash pack theme cms/examples/themes/opendashcms-theme --out /tmp/opendashcms-theme.zip && cms/target/debug/opendash check theme /tmp/opendashcms-theme.zip`
  10. `python3 cms/scripts/run-tests.py --self-test && python3 cms/scripts/run-tests.py --changed`
  11. `python3 cms/scripts/test_opendashcms_site_runner.py && node cms/scripts/test_opendashcms_theme_browser.mjs`
  12. `python3 cms/scripts/opendashcms-site.py seed --binary cms/target/debug/opendash --run-name verify-a` and `verify-b`, `inspect` parity check, then clean up disposable `runtime/opendashcms-site/verify-{a,b}` runs.
  13. `python3 cms/scripts/opendashcms_site_e2e.py --binary cms/target/debug/opendash`
  14. Run `/egm-drift-report` on `feat/opendashcms-theme` and record receipts in `docs/verification/opendashcms-website-theme.md`.
- **Tier 2 (`--group all --release`):** Deferred to release batch per [`AGENTS.md`](../../AGENTS.md).

*Drafted with EGM.*
