# Design Spec: English Core-Block Demo Sites & Theme Modernization (`english-core-block-demos`)

* **Status:** Verified (Tier-2 `--release` [2026-12-12](../verification/2026-12-12-v0-4-0-release-verified.md))
* **Approved By:** Owner
* **Approval Evidence:** Owner chat approval ("duyệt. mình k cần sao lưu backup gì đâu nhé, bỏ bản cũ đi thôi") on 2026-12-11
* **Date:** 2026-12-11
* **Author:** Orion / Elephant
* **Feature Branch:** `feat/english-core-block-demos`
* **Reserved Migrations:** None (`0` SQL migrations; schema remains at `0084`, `468/1,024` `sqlite_schema` objects = `45.7%`)
* **New Dependencies:** None (`0` new Cargo crates or npm packages)
* **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md)
* **Goldfish Review:** [Goldfish Round 1](reviews/english-core-block-demos/goldfish_review_report.md) (`egm-codebase-details` + `egm-implementation-readiness`; 2026-12-11; baseline `5f08711d`; all Blocker/Major findings resolved)

---

## Overview

Convert both OpenDash demo ecosystems — the editorial blog demo (`opendash-starter-theme` + outer-workspace `sites/opendash-starter` on port `18767`) and the commerce storefront demo (`opendash-storefront-theme` + `cms/fixtures/storefront-demo/` + outer-workspace `sites/opendash-storefront` on port `18768`) — into polished **100% English demos** whose templates, template parts, patterns, and Builder pages are composed exclusively with OpenDash's **built-in `core/*` blocks** (`69` native core blocks).

All theme, pattern, fixture, translation catalog, and test updates live cleanly inside `opendash-cms` on branch `feat/english-core-block-demos`, while the two local demo instances (`sites/opendash-starter` and `sites/opendash-storefront`) are backed up and migrated end-to-end to English (`locale = en`, USD `$` currency, 8 products with generated WebP imagery, sample approved reviews, and 24 translated Starter articles).

## The Problem

1. **Legacy custom blocks & Vietnamese copy in `opendash-starter-theme`:** `cms/examples/themes/opendash-starter-theme/` still relies on **19 custom theme blocks** (`blocks/*`) authored before Core Blocks Waves 1–3, hardcodes `"date_format": "dmy_dot"` across 6 templates/parts (`override`ing site `mdy_slash`), leaves link options without English defaults, and embeds Vietnamese prose in `patterns/*.json` and `assets/*.mjs`.
2. **Mixed-locale demo data & placeholder commerce fixtures:**
   - `sites/opendash-starter` runs in `locale = vi` with 24 Vietnamese posts, 2 Vietnamese drafts, 3 Vietnamese pages (`chu-de`, `gioi-thieu`, `lien-he`), 16 Vietnamese terms, Vietnamese theme options, and 2 stale Studio `template_overrides` referencing custom blocks.
   - `cms/fixtures/storefront-demo/blueprint.json` and `sites/opendash-storefront` use `locale = vi`, VND currency, Vietnamese COD/VietQR payment labels, 3 Vietnamese products with 256×256 solid-color PNG placeholders, and a `WELCOME10` discount whose `value_minor: 10` evaluates to `0.10%` (`10` bps) instead of `10.00%` (`1000` bps). Additionally, `opendash-storefront-theme/patterns/product_showcase.json` references the custom block `opendash-storefront/featured-drop` instead of `core/product-list`.

## Goals

1. **100% Core-Block Composition on Rendered Surfaces:**
   - Migrate all templates (`index.html`, `archive.html`, `archive-post.html`, `taxonomy.html`, `single.html`, `single-post.html`, `page.html`, `search.html`, `404.html`), all retained `template-part/*.html` files, and all `patterns/*.json` in `cms/examples/themes/opendash-starter-theme/` to **100% `core/*` blocks** and delete the 19 retired custom blocks under `blocks/`.
   - Ensure all templates, `template-part/{header,footer}.html`, `patterns/*.json` (replacing `opendash-storefront/featured-drop` in `product_showcase.json` with `core/product-list`), and demo pages in `cms/examples/themes/opendash-storefront-theme/` and `cms/fixtures/storefront-demo/` use **100% `core/*` blocks**.
2. **100% English Storefront Theme, Fixture & Demo (`opendash-storefront`, `18768`):**
   - Switch currency to **USD (`$`, before, 2 decimals)**, payment methods to English (`Cash on Delivery (COD)`, `Bank Transfer` with `bank_bin: ""` and neutral US demo bank details), and shipping zones to `United States (Domestic)` (`$6.00` Standard / `$18.00` Express) + `International` (`$18.00`).
   - Fix `WELCOME10` to `value_minor: 1000` (`10.00%`, `$50.00` min subtotal) and add `FREESHIP75` (`free_shipping`, `$75.00` min subtotal).
   - Expand `cms/fixtures/storefront-demo/blueprint.json` to **8 English products** across 4 categories (`apparel`, `accessories`, `workspace`, `digital-kits`), with freshly generated WebP product photos, rich descriptions, plus `about` and `contact` Builder pages (`core/contact-form` bound to `"form_id": "$form:store-contact"`).
   - Seed `6–8` sample approved English reviews + store owner replies on `sites/opendash-storefront` so ratings (`rating_avg`, `review_count`, `AggregateRating` JSON-LD) render on `/shop`, `/`, and `/products/*`.
3. **100% English Starter Theme & Demo (`opendash-starter`, `18767`):**
   - Translate `opendash-starter-theme` patterns (`patterns/*.json`) and browser scripts (`assets/{starter,preferences,reader-tools}.mjs`) to English, switch `entry-meta` `date_format` to `"site_default"`, and keep `.pot` / `-vi.po` / `-vi.mo` gettext catalogs valid under `check-i18n.mjs --strict`.
   - Migrate `sites/opendash-starter` cleanly from `vi` to `en`, translating all **24 published posts, 2 drafts, 3 Builder pages (`topics`, `about`, `contact`), 6 categories, 10 tags, primary/footer menus, contact form, 12 media `alt_text`/`title` entries, site settings (`mdy_slash`), and theme options** to natural English, while removing stale `template_overrides` for custom blocks.
4. **Full Compatibility with Existing Tests & CI Gates:**
   - Preserve test anchors required by `block_field_sets_wave3_e2e.py`, `studio_editable_parts_e2e.py`, `studio_template_components_e2e.py`, `starter_blog.rs`, `commerce_phase3_e2e_steps.py`, and `block_field_sets_wave1_e2e.py`, and update affected unit/integration tests (`test-studio-components.mjs`, `phase3_storefront_and_upgrade.rs`) cleanly.

## Non-Goals

- **No Core Rust engine, SQLite schema (`0084`), or dependency changes:** Do not add new `core/*` blocks, new `FieldSet` definitions, migrations, or npm/Cargo packages.
- **Keep `blocks/featured-drop/` directory on disk (unused) in `opendash-storefront-theme`:** `cms/scripts/block_field_sets_wave1_e2e.py` explicitly tests `opendash-storefront/featured-drop` on a disposable E2E page. Keeping that optional example block folder unused by any template, template part, pattern, or demo page preserves Wave 1 E2E coverage while achieving 100% `core/*` block usage across every rendered theme surface.
- **Keep runtime legacy upgrade helper `component_expansion.ts`:** Do not remove production expansion rules in `cms/admin/src/builder/document/component_expansion.ts` so older saved user databases keep migrating safely.
- **Do not touch `18766` (live-main) or `repos/opendash-cms` (`main`):** All repository edits stay in the `feat/english-core-block-demos` worktree; outer-workspace `sites/opendash-starter` (`18767`) and `sites/opendash-storefront` (`18768`) are updated with explicit backups first.

---

## Critical User Journeys (CUJs)

1. **CUJ-1 — English Starter Blog Browsing & Topic Filtering (`18767`):**
   - **Given** `sites/opendash-starter` runs on `locale = en` (`date_format = mdy_slash`) with `opendash-starter-theme` reloaded,
   - **When** a visitor opens `/`, `/topics`, `/about`, `/contact`, `/category/<slug>`, `/search?s=design`, or `/<post-slug>`,
   - **Then** every visible heading, post card, metadata date (`MM/DD/YYYY`), taxonomy filter pill, table of contents (`core/toc`), social share/copy button (`core/social-share`), contact form (`core/contact-form`), and 404/search state renders in clean English using only `core/*` blocks, with zero console errors or horizontal overflow (`1440px`, `768px`, `390px`, `320px`).
2. **CUJ-2 — English Storefront Shopping, Reviews & USD Checkout (`18768`):**
   - **Given** `sites/opendash-storefront` runs on `locale = en` with `USD` settings, US/International shipping, `WELCOME10` (`10%`), `FREESHIP75`, 8 English products with WebP photography, and approved sample reviews,
   - **When** a shopper visits `/`, `/shop`, `/product-category/apparel`, `/products/opendash-heavyweight-tee`, uses live `core/product-search`, quick-adds items, applies `WELCOME10`, and completes `/checkout` with Cash on Delivery or Bank Transfer,
   - **Then** prices format as `$XX.XX`, discounts deduct 10%, shipping computes for US/International addresses, reviews & `AggregateRating` JSON-LD display on product pages, and `/cart`, `/checkout`, `/orders/lookup`, `/account` remain responsive with zero horizontal overflow.
3. **CUJ-3 — Visual Studio Editing Without Custom-Block Drift:**
   - **Given** an admin opens Studio (`/admin/#/studio/...`) on either `opendash-starter` (`18767`) or `opendash-storefront` (`18768`),
   - **When** inspecting `part:header`, `part:footer`, `index`, `single-post`, `single-product`, or Mode 2 pages (`about`, `contact`, `store-home`),
   - **Then** every editable node is a native `core/*` block inspectable/editable with standard Studio controls, and `opendash check theme` + `check_theme_quality.py` pass with zero errors.

---

## Technical Plan (Architecture)

### Part A — `opendash-starter-theme` 100% Core-Block Migration & English Polish

Replace the 19 custom theme blocks in `cms/examples/themes/opendash-starter-theme/blocks/` with native `core/*` blocks across every template and retained template part, while keeping the visual design (`assets/style.css`, OpenDash Sans/Display/Mono fonts, neutral gray & navy palette) and preserving all E2E hooks:

1. **Custom Block → Native `core/*` Replacement Matrix:**
   - `header-brand` / `footer-brand` → `core/site-brand` + `core/text` (`"Powered by OpenDash CMS."` in footer; note legacy `header-cta` theme-mode toggle & avatar link are retired cleanly in favor of `core/*` header chrome, and `assets/preferences.mjs` skips dark-mode toggling gracefully when no `[data-ods-color]` button is present).
   - `header-navigation` / `footer-navigation` → `core/menu` (`slot_key: "primary"`, `mobile_drawer: true`, `mobile_style: "drawer_right"` in header; `slot_key: "footer"` in footer).
   - `header-search` → `core/button` (`link_source: "custom"`, `cta: {"url": "/search", "label": "Search"}`, `variant: "ghost"`, `icon: "search"`, `size: "sm"`). **Mandatory:** `core/search-form` (`search-form/block.json:60-75`) is disallowed in `part:header` (`data_context: "site"`), so the search form itself remains in `search.html` (`submit_label: "Search"` to satisfy `studio_editable_parts_e2e.py:435`).
   - `header-language` → `core/language-switcher` (`style: "dropdown"`, `label_mode: "code"`).
   - `header-cta` / `option-link` → `core/button` (`link_source: "option"`, `option_key` for `contact_cta`, `hero_primary`, `hero_secondary`, `posts_link`, and `intro_page` inside `editorial-profile.html`; `link_source: "custom"` for `not-found-3.html` `"/"` and `not-found-4.html` `"/search"`).
   - `hero-layout` → `core/section`, `core/row`, `core/column`, `core/stack`, `core/card` (keeping `.ods-hero`, `.ods-hero-note`, `.ods-callout`, `.ods-author`, `.ods-section-heading` meta class names).
   - `option-text` / `option-image` → `core/heading`, `core/text`, `core/badge`, `core/image` (directly Studio-editable without indirection).
   - `featured-story` → `core/list` (`query_mode: "dynamic"`, `type_key: "post"`, `sort: "published_at_desc"`, `limit: 1`, `columns: 1`, `pagination_mode: "none"`) wrapping `core/loop-item` (`layout: "horizontal"`, `surface: "none"`, `padding: {"top":0,"right":0,"bottom":0,"left":0}`, `card_link_to_entry: true`, `meta: {"class_name": "ods-featured"}`) containing `core/entry-featured-image` (`meta: {"class_name": "ods-featured-image"}`) + `core/stack` (`direction: "column"`, `gap: 12`, `meta: {"class_name": "ods-featured-body"}`) holding `core/badge` (`"Featured Story"`), `core/entry-title`, `core/entry-excerpt`, and `core/entry-meta` (`date_format: "site_default"`). *(Explicit trade-off: `core/archive-loop` has no `offset`/`skip_featured` prop, so `index.html`'s `Latest Stories` loop renders all published posts chronologically without skipping post #1.)*
   - `post-card` / `post-card-layout` / `bookmark-action` → `core/loop-item` (`layout: "vertical"`, `surface: "bordered"`, `radius: "lg"`, `card_link_to_entry: true`, `meta: {"class_name": "ods-post-card"}`) wrapping `core/entry-featured-image`, `core/entry-meta`, `core/entry-title`, `core/entry-excerpt`, `core/entry-terms`.
   - `topic-directory` → `core/archive-loop` (`show_taxonomy_filter: true`, `filter_taxonomy: "category"`, `filter_all_label: "All Topics"`) in `index.html` / `archive.html` / `archive-post.html`, plus `core/card` / `core/feature-list` on the `topics` Builder page (`page-context.html` simplified to `core/section` + `core/breadcrumbs` + `core/badge`, dropping the legacy `page_topics` branch).
   - `toc-list` → `core/toc` (`title: "On this page"`, `max_level: "h3"`, `style: "bordered"`) inside `article-toc.html` and `article-sidebar.html`; extend `assets/style.css` to style `.od-toc` alongside `.ods-toc-inline` / `.ods-toc-sidebar`.
   - `entry-tools` → `core/social-share` (`display_style: "pill"`, `show_copy_link: true`) inside `article-tools.html`.
   - `entry-navigation` → `core/entry-nav` (`style: "minimal"`, `show_thumbnail: false`) inside `single-post.html`.

2. **Explicit `theme.json` Disposition (`version: "1.3.0"`):**
   - **Retained `options` (11 keys):** `hero_primary`, `hero_secondary`, `posts_link`, `contact_cta` (adding English `"default": {"url": ..., "label": ...}` objects so `resolve_option_cta` renders defaults even on blank sites), `featured_post`, `intro_page`, `editorial_avatar`, `enable_color_mode`, `color_primary`, `color_surface`, `color_accent`. Retaining `featured_post`, `intro_page`, `editorial_avatar`, `contact_cta`, and `enable_color_mode` guarantees `studio_template_components_e2e.py:96` and `studio_editable_parts_e2e.py:177-181,396` continue to pass without `400 Bad Request` on `PUT /api/themes/opendash-starter-theme/options`.
   - **Removed dead `options` (13 keys):** `hero_eyebrow`, `hero_title`, `hero_description`, `repository_link`, `topics_page`, `topic_cards`, `tag_links`, `editorial_name`, `editorial_bio`, `social_links`, `enable_bookmarks`, `enable_toc`, `footer_text` (no longer read by any template/block or test).
   - **Retained `parts` (`23` parts, all rewritten to `core/*` with `<!-- od:core/section ...>` root):** `header`, `footer`, `home-hero`, `home-featured`, `home-latest-heading`, `archive-heading`, `article-breadcrumb`, `article-meta`, `article-tools`, `article-cover`, `article-toc`, `article-tags-profile`, `article-sidebar`, `article-related`, `editorial-profile`, `contact-cta`, `page-context`, `search-heading`, `not-found-0..4`. **Removed `4` unused parts** from `theme.json` and `template-part/`: `post-card.html`, `featured-post.html`, `pagination.html`, `topic-directory.html` (zero references in templates, patterns, or E2E scripts). Keep `home-hero` (`index.html`) and `editorial-profile` (`article-tags-profile.html`) for `studio_template_components_e2e.py:158,204`.

3. **Exact `date_format` & E2E Anchor Preservation:**
   - Replace `"date_format":"dmy_dot"` with `"date_format":"site_default"` in **6 files**: `index.html`, `archive.html`, `archive-post.html`, `taxonomy.html`, `template-part/article-meta.html`, `template-part/article-related.html` so `site_general_settings.date_format` (`mdy_slash`) controls rendering.
   - Preserve exact Wave 3 E2E string anchors in `single-post.html` (`"props":{"tag":"h1","size":"4xl"}`), `template-part/article-related.html` (`"props":{"heading":"","columns":3}` plus `"meta":{"class_name":"ods-related"}` on `core/entry-related` and `"meta":{"class_name":"ods-post-card"}` on its `core/loop-item` for `studio_editable_parts_e2e.py:489`), `archive-post.html` & `index.html` (`"props":{"pagination_mode":"numbers","appearance":"plain"}`), and `taxonomy.html` (`<!-- od:core/archive-title {"id":"element-archive-title","props":{"size":"4xl"}} /-->`).
   - Preserve `header.ods-header`, `footer.ods-footer` (`template-part/{header,footer}.html`), and `.ods-article-layout` + `.od-entry-content` (`single-post.html`) for `studio_editable_parts_e2e.py:203-204` and `starter.mjs:11-13`.
   - Keep `cms/admin/scripts/test-studio-components.mjs` passing by migrating its `expandCardLayout` fixture to an inline `BlockSchema` array inside the test script (leaving production `component_expansion.ts` untouched) and asserting `core/archive-loop` + `core/loop-item` with zero `opendash-starter-theme/` blocks in `index.html`.

4. **English Patterns, Scripts, Tailwind & Gettext Catalogs:**
   - Translate `patterns/{blog-hero,feature-grid,showcase-grid,tools-grid,contact-intro}.json` into natural English.
   - Translate Vietnamese UI strings in `assets/{starter,preferences,reader-tools}.mjs` to English, removing dead `[data-ods-directory*]` search logic while keeping exported helper functions in `preferences.mjs` and `reader-tools.mjs` so `cms/scripts/test_starter_theme_browser.mjs` remains green.
   - Re-run `npm --prefix cms/admin run build:public-tailwind` if any new Tailwind classes are added to `opendash-starter-theme`.
   - Re-extract & recompile catalogs:
     - `cms/target/debug/opendash --l10n-extract cms/examples/themes/opendash-starter-theme --out cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme.pot --domain opendash-starter-theme`
     - Update `opendash-starter-theme-vi.po` (drop obsolete custom-block msgids, ensure all remaining/new msgids have clean Vietnamese `msgstr`s), then compile with `--l10n-compile ... --out ...-vi.mo --pot ...`.

### Part B — `opendash-storefront-theme` Polish & English USD 8-Product Fixture (`storefront-demo`)

1. **Theme Surfaces (`cms/examples/themes/opendash-storefront-theme/`):**
   - Replace `opendash-storefront/featured-drop` in `patterns/product_showcase.json` with `core/product-list` (`layout: "grid"`, `on_sale_only: true`, `columns: 4`, `show_quick_add: true`, `show_badges: true`, `show_rating: true`) so **100% of templates, `template-part/{header,footer}.html`, and `patterns/*.json` use exclusively `core/*` blocks**.
   - Keep `blocks/featured-drop/` directory on disk unused so `cms/scripts/block_field_sets_wave1_e2e.py` passes untouched, and **retain** its 6 `block.json` msgids (`CTA Label`, `CTA URL`, `Drop Products`, `Eyebrow`, `Featured Drop`, `Heading`) inside `languages/opendash-storefront.{pot,-vi.po}` so `check-i18n.mjs --strict` passes.
   - Refine `index.html`, `template-part/{header,footer}.html`, `patterns/store_hero.json`, and `assets/style.css` (using Tailwind utilities already in `opendash-tailwind.css` or CSS inside `assets/style.css`, since `build-public-tailwind.mjs` does not scan `opendash-storefront-theme`) plus `[data-od-product-search-input]` / `[data-od-product-search-results]` preserved for `commerce_phase3_e2e_steps.py`. Re-extract & compile `languages/opendash-storefront.*` if template strings change.

2. **Fixture Blueprint (`cms/fixtures/storefront-demo/blueprint.json` + `README.md`):**
   - **`site`:** `title: "OpenDash Store"`, `tagline: "Thoughtfully crafted essentials, workspace gear, and digital kits"`, `timezone: "America/New_York"`, `content_language: "en"`, `cms_locale: "en"`.
   - **`commerce.settings`:**
     - `currency`: `code: "USD"`, `symbol: "$"`, `symbol_position: "before"`, `decimal_digits: 2`, `thousand_sep: ","`, `decimal_sep: "."`.
     - `payments`: `cod_enabled: true`, `cod_label: "Cash on Delivery (COD)"`, `bank_transfer_enabled: true`, `bank_transfer_label: "Bank Transfer"`, `bank_bin: ""`, `bank_name: "OpenDash Demo Bank"`, `account_number: "100023456789"`, `account_name: "OPENDASH STOREFRONT LLC"`.
     - `reviews`: `enabled: true`, `require_verified_purchase: false`, `auto_approve_verified: true`.
   - **`commerce.shipping_zones`:**
     - `United States (Domestic)` (`["US"]`): `Standard Shipping` (`flat`, `600` = `$6.00`), `Express Shipping` (`flat`, `1800` = `$18.00`).
     - `International` (`["*"]`): `Standard International` (`flat`, `1800` = `$18.00`).
   - **`commerce.discounts`:**
     - `WELCOME10`: `kind: "percentage"`, `value_minor: 1000` (`10.00%` off in bps — fixing the old `10` bps bug), `min_subtotal_minor: 5000` (`$50.00`).
     - `FREESHIP75`: `kind: "free_shipping"`, `value_minor: 0`, `min_subtotal_minor: 7500` (`$75.00`).
   - **`terms`:** `product_cat` (`apparel`, `accessories`, `workspace`, `digital-kits`) and `product_tag` (`bestseller`, `new-arrival`, `featured`).
   - **`media` (8 generated studio product photos):** Generate 8 product images via `image-generator`, convert/resize to `640×640` WebP (`~25–60 KB` each, `< 600 KB` total decoded) embedded via `data_base64` (`content_type: "image/webp"`), well under `MAX_BLUEPRINT_DECODED_BYTES` (`16 MiB`).
   - **`commerce.products` (8 English products):**
     1. `opendash-heavyweight-tee` — **OpenDash Heavyweight Tee** (`variable`: Size `S`/`M`/`L` × Color `Obsidian`/`Sand`, `$34.00`–`$36.00`, compare `$42.00`)
     2. `opendash-field-hoodie` — **OpenDash Field Hoodie** (`variable`: Size `M`/`L`/`XL` × Color `Slate`/`Charcoal`, `$68.00`, compare `$84.00`)
     3. `opendash-twill-cap` — **OpenDash Twill Cap** (`simple`, `$26.00`, compare `$32.00`)
     4. `opendash-canvas-tote` — **OpenDash Everyday Tote** (`simple`, `$38.00`)
     5. `opendash-insulated-tumbler` — **OpenDash Insulated Tumbler** (`simple`, `$29.00`, compare `$35.00`)
     6. `opendash-merino-desk-mat` — **OpenDash Merino Desk Mat** (`variable`: Size `Medium`/`Large` × Color `Charcoal`/`Stone`, `$49.00`–`$59.00`)
     7. `opendash-aluminum-stand` — **OpenDash Aluminum Laptop Stand** (`simple`, `$64.00`, compare `$78.00`)
     8. `opendash-commerce-starter-kit` — **OpenDash Commerce Architecture Kit** (`simple`, `requires_shipping: false`, `$19.00`)
   - **`entries`, `contact_forms`, `menus`:**
     - `store-home` (Builder home page keeping `"Welcome to OpenDash Store"` hero heading so `phase3_storefront_and_upgrade.rs:373` stays valid, plus `core/feature-list`, `core/product-categories`, `core/product-list` `slider` & `grid`, `core/testimonial`).
     - `about` ("About OpenDash Store") & `contact` ("Contact Support" with `core/contact-form` using `"form_id": "$form:store-contact"`).
     - Updated `primary` (`/`, `/shop`, `/about`, `/contact`, `/orders/lookup`, `/account`) and `footer` (`/shop`, `/about`, `/contact`, `/account/orders`) menus.
   - **Test Update:** Update `cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs:374-375` to assert `/shop` contains `"OpenDash Heavyweight Tee"` and `/products/opendash-heavyweight-tee` contains `"data-od-review-form"`.

### Part C — Safe Local Demo Site Migration (Outer-Workspace `sites/*`)

Migrate outer-workspace `<workspace>/sites/opendash-starter` (`18767`) and `<workspace>/sites/opendash-storefront` (`18768`) cleanly using engine-native locale switching + Admin APIs (skipping disk backups per Owner directive `"bỏ bản cũ đi thôi"`):

1. **Clean Shutdown:** Stop running demo servers on `18767` / `18768` so `runtime/site.lock` is released and SQLite WAL checkpoints (`PRAGMA wal_checkpoint(TRUNCATE)`).
2. **Pre-API SQLite Hygiene & Theme Sync:**
   - Clear un-cascaded sitemap cache tables (`DELETE FROM sitemap_index_dependencies; DELETE FROM sitemap_index_rows; DELETE FROM sitemap_index_parts; DELETE FROM sitemap_dirty; DELETE FROM sitemap_source_versions; UPDATE sitemap_index_state SET phase = 'unbuilt' WHERE id = 1;`) and update any residual `'vi'` rows in `term_field_media_refs` / `commerce_orders` (so `0072` `ON DELETE CASCADE` / `0082` have zero stale `vi` references when switching locale).
   - Sync updated `opendash-starter-theme` (deleting retired `blocks/` and unused parts) into `sites/opendash-starter/themes/opendash-starter-theme/`, and updated `opendash-storefront` into `sites/opendash-storefront/themes/opendash-storefront/`.
   - Start both servers on `18767` and `18768` using the freshly built debug binary.
3. **`sites/opendash-starter` (`18767`) English Migration via Admin APIs:**
   - Authenticate using `<workspace>/sites/opendash-starter/seed-meta.json` (or `<workspace>/ops/demo-access.py`).
   - Switch single-locale language `vi` → `en` via `PUT /api/admin/settings/public` (`content_language: "en"`), which executes `cms/crates/opendash-engine/src/storage/settings/public_site.rs:124` (`apply_single_locale_content_language_in_conn`) atomically (`rename_in_progress = 1`, `ON UPDATE CASCADE` across `0047` + `0081` `seo_profiles`, `sync_claims_in_tx`).
   - Update General Settings (`site_title: "OpenDash"`, `tagline: "Minimal in design. Deep in content."`, `cms_locale: "en"`, `date_format: "mdy_slash"`).
   - Reset stale template overrides: call `POST /api/admin/themes/opendash-starter-theme/overrides/reset` with `{"target_keys": ["part:header", "page_layout:full_width"]}` and confirm `GET /api/admin/template-overrides` is empty (if any legacy row has `base_theme_scope = ''`, reset by ID or remove offline before start).
   - Translate all 6 categories, 10 tags, 12 media `title`/`alt_text` records, 24 published posts, 2 drafts, 3 Builder pages (`chu-de` → `topics`, `gioi-thieu` → `about`, `lien-he` → `contact` using pure `core/*` blocks), `starter_primary`/`starter_footer` menus, contact form (`starter-contact` → `"Contact OpenDash"` with `"Name"`, `"Email"`, `"Message"`), and `opendash-starter-theme` options via Admin API.
   - Remove stale Vietnamese redirect rows in `entry_redirects` / `permalink_route_redirects` left by slug renames (if desired cleanly for a native English demo), rebuild/verify `GET /api/admin/tools/search/status` reports `in_sync: true`, verify `seed-meta.json` login + `/auth/logout`.
4. **`sites/opendash-storefront` (`18768`) English Migration & Review Seeding:**
   - Trash **and Purge** the 3 legacy Vietnamese products (`ao-thun-opendash`, `mu-luoi-trai-opendash`, `bo-huong-dan-opendash`) and clear obsolete terms/menus via Admin API.
   - Apply `cms/fixtures/storefront-demo/blueprint.json` via `POST /api/admin/blueprint/apply` (passing `site.content_language: "en"` so `apply_single_locale_content_language_in_conn` cascades `vi -> en`), and set General Settings `date_format: "mdy_slash"`, `cms_locale: "en"`.
   - **Sample Reviews:** Because `POST /api/public/commerce/products/{id}/reviews` rate-limits at `5` requests per `600s` per peer IP and `2` per 24h per email, and `/api/admin/commerce/reviews` has no `POST` endpoint, insert `6–8` realistic approved English product reviews directly into `commerce_product_reviews` (`status = 'approved'`) during an offline checkpoint (after `blueprint apply`), then restart and add store owner replies via `PATCH /api/admin/commerce/reviews/{id}` (with `If-Match: "v1"` + CSRF). Verify `GET /api/admin/tools/search/status` (`in_sync: true`) and register/verify credentials via `<workspace>/ops/demo-access.py` if configured.

---

## Alternatives Considered

1. **Patching only outer-workspace `sites/` without updating `opendash-cms`:** Rejected per Owner choice (`A1`) — leaves 19 custom blocks and Vietnamese fixtures in the repository.
2. **Keeping custom blocks in `opendash-starter-theme`:** Rejected per user request ("theme sử dụng các block mặc định của cms").
3. **Seeding Storefront reviews exclusively through `POST /api/public/.../reviews`:** Rejected because `PUBLIC_REVIEW_RATE_MAX = 5 / 600s` blocks `6–8` reviews in one setup pass unless restarted repeatedly; offline DB insert + Admin `PATCH` reply is deterministic and fast.

---

## Non-Functional Requirements

- **Zero SQL Migrations & Zero New Dependencies:** Schema remains at `0084`; no new Cargo or npm packages.
- **Zero External Runtime Assets:** All fonts (`.woff2`), CSS, JS, and product WebP images are self-hosted; `opendash check theme` and CSP checks pass with zero external network requests.
- **Responsive & Accessibility Parity:** Zero horizontal overflow (`scrollWidth <= innerWidth`) on `1440×900`, `768×1024`, `390×844`, and `320×568` across both demo sites, verified in a real browser.
- **Reversibility:** Repository changes live on an isolated feature branch (`feat/english-core-block-demos`); local demo site migration skips disk backups per Owner directive (`"bỏ bản cũ đi thôi"`).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File / Directory | Action | Purpose |
| --- | --- | --- |
| `cms/examples/themes/opendash-starter-theme/theme.json` | Modify | Version `1.3.0`; 11 retained options with English link defaults, 13 dead options removed; 23 active parts |
| `cms/examples/themes/opendash-starter-theme/{index,archive,archive-post,taxonomy,single,single-post,page,search,404}.html` | Modify | Rewrite to 100% `core/*` blocks; `date_format: "site_default"`; preserve Wave 3 E2E anchors & `.ods-article-layout` |
| `cms/examples/themes/opendash-starter-theme/template-part/*.html` | Modify / Delete 4 | Rewrite 23 retained parts to 100% `core/*` blocks (`core/site-brand`, `core/menu`, `core/button`, `core/toc`, `core/social-share`, `core/entry-nav`, `core/list`, `core/card`); delete unused `post-card.html`, `featured-post.html`, `pagination.html`, `topic-directory.html` |
| `cms/examples/themes/opendash-starter-theme/blocks/` | Delete | Remove all 19 legacy custom blocks |
| `cms/examples/themes/opendash-starter-theme/patterns/*.json` | Modify | Translate all 5 patterns (`blog-hero`, `feature-grid`, `showcase-grid`, `tools-grid`, `contact-intro`) to English |
| `cms/examples/themes/opendash-starter-theme/assets/{style.css,starter.mjs,preferences.mjs,reader-tools.mjs}` | Modify | Add `.od-toc` rules + `.ods-featured` support; translate `.mjs` strings to English while keeping `test_starter_theme_browser.mjs` exports |
| `cms/examples/themes/opendash-starter-theme/languages/*` | Modify | Regenerate `.pot`, update `-vi.po`, compile `-vi.mo` |
| `cms/admin/scripts/test-studio-components.mjs` | Modify | Inline legacy schema fixture for `expandCardLayout`; assert `core/archive-loop` + `core/loop-item` and 0 custom blocks in `index.html` |
| `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` | Modify (if needed) | Recompile via `npm --prefix cms/admin run build:public-tailwind` if new utility classes are added to Starter |
| `cms/examples/themes/opendash-storefront-theme/{theme.json,*.html,template-part/*.html,patterns/*.json,assets/style.css,languages/*}` | Modify | Remove custom block usage from `product_showcase.json` (`100%` `core/*` across templates/parts/patterns), retain `blocks/featured-drop/` msgids in `languages/*`, polish layout/CSS |
| `cms/fixtures/storefront-demo/{blueprint.json,README.md}` | Modify | Upgrade to English USD storefront (`$`, US + International shipping, `WELCOME10` = `1000` bps, `FREESHIP75`, 4 categories, 8 products with generated WebP photos, `about` & `contact` pages) |
| `cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs` | Modify | Update `/shop` & `/products/*` assertions (`OpenDash Heavyweight Tee`, `/products/opendash-heavyweight-tee`) |
| `<workspace>/sites/opendash-starter/` & `<workspace>/sites/opendash-storefront/` (outside Git) | Migrate (no backup per Owner) | Atomic `vi -> en` migration, theme sync, Starter English content + overrides reset, Storefront 8 USD products + reviews, servers restarted on `18767` & `18768` |

### Slice S01: Migrate `opendash-starter-theme` to 100% Core Blocks & English Assets

* **Dependencies:** None.
* **File Ownership:** `cms/examples/themes/opendash-starter-theme/**`, `cms/admin/scripts/test-studio-components.mjs`, `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` (if utility classes change).
* **Acceptance Criteria:**
  1. Zero `od:opendash-starter-theme/` occurrences remain in any template, template part, or pattern; `blocks/` directory and unused `post-card.html`, `featured-post.html`, `pagination.html`, `topic-directory.html` are deleted.
  2. `theme.json` bumps to `1.3.0`, retains the 11 active/E2E-bound options with English defaults, and passes `opendash check theme`.
  3. All 6 `core/entry-meta` blocks use `"date_format":"site_default"`, `patterns/*.json` and `assets/*.mjs` are 100% English, and Wave 3 anchors (`single-post.html`, `template-part/article-related.html`, `archive-post.html`, `index.html`, `taxonomy.html`) + `.ods-related` / `.ods-post-card` / `.ods-article-layout` are preserved.
  4. `npm --prefix cms/admin run test:studio-components` and `node --test cms/scripts/test_starter_theme_browser.mjs` pass.
  5. `python3 cms/scripts/run-tests.py --check` passes (Tier 0).
* **Rollback:** `git checkout -- cms/examples/themes/opendash-starter-theme cms/admin/scripts/test-studio-components.mjs`.

### Slice S02: Generate Product WebP Assets & Upgrade `opendash-storefront-theme` + `storefront-demo` Fixture

* **Dependencies:** None (can run immediately after S01).
* **File Ownership:** `cms/examples/themes/opendash-storefront-theme/**`, `cms/fixtures/storefront-demo/**`, `cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs`.
* **Acceptance Criteria:**
  1. `opendash-storefront-theme` templates, `template-part/*.html`, and `patterns/*.json` use 100% `core/*` blocks (`blocks/featured-drop/` stays intact on disk only for `block_field_sets_wave1_e2e.py`, and its 6 `block.json` msgids remain in `languages/opendash-storefront.{pot,-vi.po}`).
  2. `cms/fixtures/storefront-demo/blueprint.json` validates cleanly with `USD`, English COD/Bank Transfer (`bank_bin: ""`), US + International shipping, `WELCOME10` (`1000` bps = `10%`), `FREESHIP75`, 4 categories, 3 tags, 8 English products, 8 optimized WebP product images, `store-home`, `about`, `contact` (`"form_id": "$form:store-contact"`), and `store-contact` form.
  3. `phase3_storefront_and_upgrade.rs:373-375` matches updated titles/slugs (`OpenDash Heavyweight Tee`, `/products/opendash-heavyweight-tee`).
  4. `python3 cms/scripts/run-tests.py --check` passes (Tier 0).
* **Rollback:** `git checkout -- cms/examples/themes/opendash-storefront-theme cms/fixtures/storefront-demo cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs`.

### Slice S03: Tier 1 Build, L10n Catalogs, Theme Quality, Rust & E2E Verification on Worktree

* **Dependencies:** S01, S02.
* **File Ownership:** `cms/examples/themes/*/languages/*` (l10n extract/compile sync) + any targeted fixups revealed by verification.
* **Acceptance Criteria:**
  1. `git fetch origin main && git merge origin/main` completes cleanly; `npm --prefix cms/admin run build` and `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server` succeed.
  2. `opendash --l10n-extract` + `--l10n-compile` sync `.pot`, `-vi.po`, and `-vi.mo` for both themes; `node cms/scripts/check-i18n.mjs --strict` passes with 0 failures.
  3. `python3 cms/scripts/check-tier1-fast.py`, `cargo fmt --all --check`, `check_theme_quality.py` on both themes, and `python3 cms/scripts/run-tests.py --changed` pass.
  4. Playwright E2E scripts (`block_field_sets_wave3_e2e.py`, `studio_template_components_e2e.py`, `studio_editable_parts_e2e.py`, `block_field_sets_wave1_e2e.py`, `commerce_core_e2e.py`) pass against the built worktree binary `$BIN`.
* **Rollback:** Fix failing checks on `feat/english-core-block-demos` and re-run affected suites.

### Slice S04: Migrate Live Local Demo Sites (`sites/opendash-starter` & `sites/opendash-storefront`) & Restart Servers

* **Dependencies:** S03.
* **File Ownership:** Outer-workspace `<workspace>/sites/opendash-starter/` (`18767`) and `<workspace>/sites/opendash-storefront/` (`18768`).
* **Acceptance Criteria:**
  1. Running servers on `18767`/`18768` stop cleanly (skipping backup per Owner directive); sitemap cache tables (`sitemap_index_*`, `sitemap_dirty`, `sitemap_source_versions`) and `term_field_media_refs` / `commerce_orders` are pre-cleaned, theme folders synced, and servers restarted on `18767` and `18768`.
  2. `opendash-starter` (`18767`): `PUT /api/admin/settings/public` switches `vi -> en`; `mdy_slash` & English title/tagline applied; stale overrides (`part:header`, `page_layout:full_width`) reset & verified empty; all 24 published posts, 2 drafts, 3 pages (`topics`, `about`, `contact`), 6 categories, 10 tags, 12 media records, menus, contact form, and theme options translated to English; stale Vietnamese redirects cleaned; `search/status` `in_sync: true`; `seed-meta.json` login verified.
  3. `opendash-storefront` (`18768`): 3 old Vietnamese products trashed & purged; updated `blueprint.json` applied (`vi -> en`, `USD`, 8 products + WebP images, `about`, `contact`); `mdy_slash` applied; `6–8` approved English reviews inserted cleanly and store replies added via Admin `PATCH`; `search/status` `in_sync: true`.
* **Rollback:** Reset via `opendash init` / `blueprint apply` or revert site database/theme manually if needed.

### Slice S05: Browser Visual QA on Both Live Demos & EGM Drift Check

* **Dependencies:** S04.
* **File Ownership:** `docs/designs/english-core-block-demos.md` (drift notes if any), `/egm-drift-report`.
* **Acceptance Criteria:**
  1. Browser subagent audit across Desktop (`1440×900`), Tablet (`768×1024`), Mobile (`390×844`), and `320px` confirms zero horizontal overflow, zero broken images, zero console/network errors, 100% English copy, working search/filters/cart/checkout/reviews on `18767` and `18768`.
  2. `/egm-drift-report` confirms 0 unaddressed drift before opening 1 Feature PR and presenting Step 6 report to Owner.
* **Rollback:** Adjust template/CSS or content via Admin API and re-verify in browser.

### Verification Plan

```bash
# Tier 0 (after S01, S02):
python3 cms/scripts/run-tests.py --check
npm --prefix cms/admin run typecheck

# Tier 1, Build, L10n, Theme Quality & E2E (S03, after syncing origin/main once):
npm --prefix cms/admin run build
cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server
BIN="${CARGO_TARGET_DIR:-cms/target}/debug/opendash"
"$BIN" --l10n-extract cms/examples/themes/opendash-starter-theme --out cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme.pot --domain opendash-starter-theme
"$BIN" --l10n-compile cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme-vi.po --out cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme-vi.mo --pot cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme.pot
"$BIN" --l10n-extract cms/examples/themes/opendash-storefront-theme --out cms/examples/themes/opendash-storefront-theme/languages/opendash-storefront.pot --domain opendash-storefront
"$BIN" --l10n-compile cms/examples/themes/opendash-storefront-theme/languages/opendash-storefront-vi.po --out cms/examples/themes/opendash-storefront-theme/languages/opendash-storefront-vi.mo --pot cms/examples/themes/opendash-storefront-theme/languages/opendash-storefront.pot
python3 cms/scripts/check-tier1-fast.py
node cms/scripts/check-i18n.mjs --strict
npm --prefix cms/admin run test:studio-components
node --test cms/scripts/test_starter_theme_browser.mjs
cargo fmt --all --check
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-starter-theme --opendash-bin "$BIN"
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-storefront-theme --opendash-bin "$BIN"
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/block_field_sets_wave3_e2e.py --binary "$BIN"
python3 cms/scripts/studio_template_components_e2e.py --binary "$BIN" --artifacts /tmp/od-studio-components-e2e
python3 cms/scripts/studio_editable_parts_e2e.py --binary "$BIN" --theme opendash-starter-theme --artifacts /tmp/od-studio-parts-e2e
python3 cms/scripts/block_field_sets_wave1_e2e.py --binary "$BIN"
python3 cms/scripts/commerce_core_e2e.py --binary "$BIN"
```
