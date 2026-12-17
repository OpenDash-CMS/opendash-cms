# Theme Authoring Follow-up Post Wave 1: Candidate Slugs, Product Facet Labels, Reading Settings & Blueprint Diagnostics (`theme-feedback-post-wave1`)

- **Document ID:** `theme-feedback-post-wave1`
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-17)
- **Date:** 2026-12-17
- **Author:** Orion
- **Baseline:** `main` @ `55de8908` (post-PR `#805` Wave 1)
- **Migrations:** `0` SQL migrations · **New Dependencies:** `0`
- **Goldfish Review:** Round 1 (`egm-structural` + `egm-codebase-details` · 2026-12-17 · baseline `55de8908`) — `2` Blockers, `7` Majors, `1` Minor, `2` Nits resolved in spec (`starter.rs` / `portability.rs` / `schemas.rs`, `reading_page_templates.rs#L282`, `preview_placeholders.rs` all 4 sites, `Lookup::resolve` slug guard, `not_found_render.rs` + `render_entry_response_with_cache.rs` + `routes/settings.rs` `< 600` LOC extraction, `content_types.version` CAS bump, `readingSettingsDraft.ts` + `tokenColorUtils.ts` pure helpers, `&#X` entity support, exact citations).

---

## Overview

Now that Wave 1 (`PR #805`, `55de8908`) landed—and already resolved `.od-prose a` specificity via `:where(.od-prose) :where(a...)` inside `@layer components` ([`tailwind-public.css#L168-L169`](../../cms/admin/src/tailwind-public.css#L168-L169))—five remaining OpenDash CMS authoring friction points surfaced during theme production can be completed cleanly without database schema migrations or overlap with Wave 2 files:

1. **Digit-leading / `> 64`-char slug template candidate panic (`S01`):** Accessing a published post, CPT entry, or taxonomy term whose slug starts with a digit or exceeds `64` bytes throws `HTTP 400 Invalid template candidate identifier` because `build_candidates` emits a slug-scoped `TemplateCandidate` that fails `TemplateCandidate::canonical_key()` despite no theme being able to declare or auto-discover such a slug template.
2. **Untranslated `"Products"` core label in search facets & preview placeholders (`S01`):** While [`localized_core_content_type_label`](../../cms/crates/opendash-engine/src/content_render/l10n.rs#L385-L408) already translates built-in `"Posts"`/`"Pages"` labels by locale, `"Products"` falls through literally to search facets and preview contexts (`Single`, `Archive`, breadcrumbs) on Vietnamese (`vi`) storefronts.
3. **Assigned `posts_page_id` archive title & `posts_per_page` (`1..=100`) wiring (`S02`):** When a site assigns a published Page (`posts_page_id`) as its blog archive, `render_canonical_archive` and single-post breadcrumbs still pass `"Bài viết"` / `"Posts"` instead of the assigned Page's title (`"Tin tức"`); additionally, Reading Settings, Starter templates, and Blueprint `reading` lack a first-class `posts_per_page` control backed by `post`'s existing `archive_per_page` setting (`20` default).
4. **Blueprint entry unknown-key diagnostics & benign `&` preflight (`S03`):** `BlueprintEntrySpec` silently drops unknown top-level keys (`content`, `body`, `featured_image`, `taxonomy_terms`) without validation errors, and `builder_preflight` rejects benign bare `&` characters in `core/text` HTML with an opaque elevated-permissions error.
5. **Studio Design Tokens `TokenColorField` RGB/RGBA swatch parity (`S03`):** Although PR `#804` added `rgb(...)`/`rgba(...)` support to `FieldType::Color` and block controls, `TokenColorField` and `StudioDesignTokensPanel` still call hex-only `normalizeHexColor`, falling back to `#0F172A` whenever a theme token uses functional `rgb`/`rgba`.

---

## The Problem

Inspecting `main` (`55de8908`) directly:

1. **Unmatchable `selector_slug` causes `HTTP 400` (`publictemplatecontext.rs`):**
   - [`declarations.rs#L84-L86`](../../cms/crates/opendash-core/src/theme/declarations.rs#L84-L86) and [`auto_discover.rs#L138,L160,L170`](../../cms/crates/opendash-core/src/theme/auto_discover.rs#L138-L170) require every `selector_slug` on a theme template declaration to satisfy `valid_kebab_segment_with_limit(slug, 64)` (`[a-z][a-z0-9-]*`, `1..=64` bytes).
   - However, entry and term slugs legitimately start with digits (e.g., `5-tips-...`) or exceed `64` characters. [`build_candidates`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs#L95-L98) (`L95-L98`, `L121-L124`, plus [`build_reset_candidate_chain_for_locale_in_conn`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs#L190-L195) `L190-L195`, `L228-L233`) unconditionally pushes a `selector_slug` candidate and immediately validates all candidates with `item.canonical_key().map_err(ApiError::bad_request)?` (`L148`), failing the entire page render with `HTTP 400`.
2. **`"Products"` facet & preview label (`content_render/l10n.rs`, `preview_placeholders.rs`):**
   - [`storage/commerce/provisioning.rs#L23`](../../cms/crates/opendash-engine/src/storage/commerce/provisioning.rs#L23) seeds built-in `product` with `"label": "Products"`, which [`storage/search/query.rs#L157,L399`](../../cms/crates/opendash-engine/src/storage/search/query.rs#L157-L162) passes through `localized_core_content_type_label("product", &raw, locale)`. Currently `localized_core_content_type_label` only matches `"post"` and `"page"`.
   - Meanwhile [`preview_placeholders.rs#L53-L60,L97-L106,L135-L145`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs#L53-L145) hardcodes `"Posts"` on `Single`/`Index` `ct_value` (`L53`) and `Single` `breadcrumbs` (`L136-L140`), and omits `localized_core_content_type_label` altogether on `Archive` `ct_value` (`L58-L59`), leaving `"product"` untranslated across Studio placeholders.
3. **`posts_page_id` title & `posts_per_page` (`enqueued_for_route.rs`, `render_entry_response_with_cache.rs`, `reading.rs`, `ReadingSettingsPanel.tsx`):**
   - [`enqueued_for_route.rs#L376-L378`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs#L376-L378) and single-post breadcrumbs in [`render_entry_response_with_cache.rs#L147-L148`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L147-L148) resolve `display_type_label` strictly from `schema.label` (`"Posts"` / `"Bài viết"`), ignoring any assigned published `posts_page_id` Page title. Note `enqueued_for_route.rs` is `597` LOC (just under the `600`-LOC cap).
   - [`reading_page_templates.rs#L282`](../../cms/crates/opendash-server/tests/theme/reading_page_templates.rs#L282) previously asserted `!blog_html.contains("Blog Not Displayed")` when `core/archive-title` rendered `"Posts"` instead of the assigned `posts_page_id` title.
   - [`ReadingSettings`](../../cms/crates/opendash-engine/src/storage/settings/reading.rs#L20-L35), [`BlueprintReadingSpec`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L211-L217), [`starter.rs#L84-L86,L143-L150`](../../cms/crates/opendash-engine/src/storage/blueprint/starter.rs#L84-L150), [`schemas.rs#L379-L385`](../../cms/crates/opendash-core/src/schemas.rs#L379-L385), and [`ReadingSettingsPanel.tsx#L393-L396`](../../cms/admin/src/features/settings/ReadingSettingsPanel.tsx#L393-L396) only configure `homepage_page_id` and `posts_page_id`; admins, starter themes, and blueprints have no unified place to view or set `post`'s `archive_per_page` (`20` default per [`types.rs#L234`](../../cms/crates/opendash-core/src/content/editor_projection/types.rs#L234)) alongside Reading Settings.
4. **Blueprint entry silent drops & bare `&` false positives (`blueprint/mod.rs`, `validate.rs`, `builder_preflight.rs`):**
   - [`BlueprintEntrySpec`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L161-L180) lacks `#[serde(deny_unknown_fields)]` and unknown-field capture, so top-level typos like `content`, `featured_image`, or `taxonomy_terms` deserialize silently into nothing. Meanwhile [`validate.rs`](../../cms/crates/opendash-core/src/blueprint/validate.rs) sits at `595` LOC (5 lines below the `600`-LOC cap).
   - [`builder_preflight.rs#L141-L148`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs#L141-L148) checks strict string equality `clean == raw` (ignoring `rel="noopener noreferrer"`). Because HTML sanitization escapes bare `&` (e.g. `A & B` or `?a=1&b=2`) to `&amp;`, safe rich text containing unescaped `&` is rejected with `"Builder HTML requires elevated permissions"`.
5. **Studio `TokenColorField` swatch parsing (`studioDesignTokenControls.tsx`):**
   - [`studioDesignTokenControls.tsx#L158-L167`](../../cms/admin/src/studio/studioDesignTokenControls.tsx#L158-L167) (`normalizeHexColor`) uses `#rgb`/`#rrggbb` regexes only, even though `parseColorHexAlpha` already exists in [`cms/admin/src/fields/colorFormat.ts`](../../cms/admin/src/fields/colorFormat.ts).

---

## Goals

- **G1 (`S01` — Safe Slug Candidate Routing):** Published entries and taxonomy terms with digit-leading or `> 64`-char slugs resolve `HTTP 200` via `id` / `type` / generic fallback templates without altering template-file naming rules, and Admin template reset chains skip unvalidatable `selector_slug` keys cleanly.
- **G2 (`S01` — `"Products"` Localization without L10n Churn):** `"product"` search facets, search badges, and preview placeholders (`Single`, `Archive`, breadcrumbs) localize `"Products"` <-> `"Sản phẩm"` when the descriptor still holds a default core seed label, without modifying `cms/l10n/*.po` or `*.pot`.
- **G3 (`S02` — Assigned `posts_page_id` Title & `posts_per_page`):** Assigned published `posts_page_id` titles drive post archive titles, breadcrumbs (`archive` and single-post routes), `core/archive-title`, SEO titles, and sitemap diagnostics; Reading Settings (Admin UI, `/api/admin/settings/reading`, `/api/v1/settings/reading`, MCP `update_reading_settings`) expose `posts_per_page` (`1..=100`, persisted in `post`'s `settings.archive_per_page` with `content_types.version` bump and `content_registry` reload, **zero** SQL migrations).
- **G4 (`S03` — Actionable Blueprint/Starter Diagnostics & Clean `TokenColorField` Swatches):** Blueprints and Starter templates support `reading.posts_per_page` (`1..=100`), `schemas.rs` documents it, unknown keys on `entries[]` fail with field-level guidance paths, `builder_preflight` accepts benign bare `&` normalization without relaxing disallowed tags/attributes, and `TokenColorField` / `StudioDesignTokensPanel` render accurate swatches and contrast checks for `rgb(...)`/`rgba(...)` tokens.
- **G5 (Zero Wave-2 Overlap & Strict Tier-1 Hygiene):** Modified files stay strictly disjoint from Wave 2 (`builtin_blocks/`, `public-blocks/`, `tailwind-public.css`, `opendash-tailwind.css`, `core-catalog.json`, `cms/l10n/`), every `.rs`/`.ts`/`.tsx` source file remains `< 600` LOC, and zero new Rust/npm crates or migrations are added.

## Non-Goals

- **No Wave 1 regressions / `.od-prose a` changes:** `.od-prose a` specificity was already lowered to `:where(.od-prose) :where(a...)` in PR `#805` (`55de8908`).
- **No Wave 2 features (`core/product-categories`, `slider`, `tabs`, `accordion`, `marquee`, `countdown`, `modal`):** Remain scoped to `theme-feedback-wave2`.
- **No background HTML sitemap dependency or Studio placeholder `posts_page_id` rewrite:** `sitemap_index_dependencies.rs` and `preview_context.rs` continue using the localized descriptor label for background/preview summaries.
- **No SQLite migration for `posts_per_page`:** Backing `posts_per_page` via `content_types(key='post').definition_json -> settings.archive_per_page` avoids redundant state drift between Reading Settings and Content Type General Settings while keeping `0` migrations (`posts_per_page` applies globally across locales to the `post` content type).
- **No relaxation of `builder_preflight` tag/attribute allowlist or unknown `&entity;` syntax:** `<script>`, `class=`, `style=`, `<svg>`, inline event handlers (`onload=`), and malformed entities continue failing closed.
- **No global change to `valid_kebab_segment_with_limit` or theme manifest filenames:** Theme root templates (`page-<slug>.html`, `single-<type>--<slug>.html`) keep their stricter `[a-z][a-z0-9-]*` (`<= 64`) contract; entries/terms outside that subset simply use `id` / typed / generic templates.

---

## Critical User Journeys (CUJs)

### CUJ-1: Entry or Term with Digit-Leading Slug Loads Publicly (`S01`)
- **Given** a published post has slug `5-guide-steps` (or a `70`-character kebab slug) and the site renders a Vietnamese storefront search or archive page.
- **When** a visitor opens `/5-guide-steps` or views search facet tabs including core products on a `vi` site.
- **Then** the post renders `HTTP 200` using `single-post` / `single` / `singular`, and search facets display `"Sản phẩm"` for `"Products"`.

### CUJ-2: Site Assigns `posts_page_id` and Sets `posts_per_page` in Reading Settings (`S02`)
- **Given** a `vi` site publishes Page `"Tin tức"` (`posts_page_id`) and sets `"Items per archive page"` (`posts_per_page`) to `9` in **Settings -> Reading** (or via `/api/v1/settings/reading` / MCP `update_reading_settings`).
- **When** a visitor visits `/tin-tuc` containing `core/archive-title` and paginated post cards, or opens a single post under `/tin-tuc`.
- **Then** `core/archive-title`, archive & single-post breadcrumbs (`Trang chủ > Tin tức`), and `<title>` show `"Tin tức"`, pagination slices `9` posts per page, and `content_registry` reflects the updated setting immediately without server restart.

### CUJ-3: Theme Author Validates Blueprints & Edits `rgba(...)` Design Tokens (`S03`)
- **Given** a blueprint passes `posts_per_page: 8` under `reading`, a benign `&` inside `core/text` (`<p>Vitamin C & E</p>`), or an accidental `featured_image` key at `entries[0]` root; and a Studio designer configures `rgba(17, 24, 39, 0.85)` in **Design Tokens**.
- **When** `blueprint/apply` runs dry-run/apply and Studio renders the token picker.
- **Then** unknown entry keys fail cleanly with an explicit `entries[0].featured_image` error pointing to `fields.featured_image`, benign `&` passes preflight without elevated permissions, `reading.posts_per_page` updates `post`'s pagination limit, and `TokenColorField` renders `#111827` on its color swatch.

---

## Technical Plan (Architecture)

### 1. Candidate Slug Filtering & `"Products"` L10n (`S01`)

1. **`selector_slug` filter in `publictemplatecontext.rs`:**
   - Guard both `build_candidates` (`Single` `L95-L98`, `Taxonomy` `L121-L124`) and `build_reset_candidate_chain_for_locale_in_conn` (`Single` `L190-L195`, `Taxonomy` `L228-L233`) with `if opendash_core::id::valid_kebab_segment_with_limit(slug, 64) { ... }`.
   - Update unit tests in [`storage/theme_tests/suite_01.rs`](../../cms/crates/opendash-engine/src/storage/theme_tests/suite_01.rs) covering digit-leading (`5-tips`) and `65`-char entry/term slugs in `build_candidates` (returning valid `single:type:*` / `taxonomy:key:*` chains without `selector_slug` error) alongside `canonical_key` preservation.
2. **Built-in `"product"` localization in `content_render/l10n.rs` & `preview_placeholders.rs`:**
   - Add `"product" if matches!(raw_label, "Sản phẩm" | "Products") => if is_vi { "Sản phẩm" } else { "Products" }` inside `localized_core_content_type_label` ([`l10n.rs#L385-L408`](../../cms/crates/opendash-engine/src/content_render/l10n.rs#L385-L408)).
   - Extract a local helper `default_core_type_label(ct_key: &str) -> &str` (`"page" => "Pages"`, `"post" => "Posts"`, `"product" => "Products"`, `other => other`) inside [`preview_placeholders.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs) and apply it consistently across **all four** placeholder label sites: `Single`/`Page`/`Index` `ct_value` (`L53-L56`), `Archive` `ct_value` (`L58-L60`, passing through `localized_core_content_type_label`), `Archive` `breadcrumbs` (`L97-L106`), and `Single` `breadcrumbs` (`L135-L145`).

### 2. Assigned `posts_page_id` Title & `posts_per_page` (`S02`)

1. **Module split for `enqueued_for_route.rs` (`597` LOC -> `~430` LOC) & `posts_page_id` archive title resolver:**
   - Extract `render_not_found_response_for_locale` (`L27-L191`) from [`enqueued_for_route.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs) into a sibling module `` `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/not_found_render.rs` ``, declared and re-exported in [`assets_and_sitemap/mod.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/mod.rs), keeping both files comfortably under `600` LOC even after `rustfmt`.
   - Add `pub async fn resolve_archive_display_label(db: &SqlitePool, type_key: &str, raw_label: &str, locale: &str) -> ApiResult<String>` (plus `resolve_archive_display_label_in_conn`) in [`storage/settings/reading.rs`](../../cms/crates/opendash-engine/src/storage/settings/reading.rs):
     - Only when `type_key == "post"`, query `site_reading_settings` joined with `content_entries` & active `content_types(key='page')` (`e.id = r.posts_page_id AND e.locale = r.locale AND e.content_type_key = 'page' AND e.trashed_at IS NULL AND e.publication_status = 'published' AND t.provider_status = 'active' AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1`) for `r.locale = ?`.
     - If a non-empty `e.title.trim()` exists, return it; otherwise return `crate::content_render::localized_core_content_type_label(type_key, raw_label, locale).to_owned()`.
   - Wire `settings::resolve_archive_display_label` into:
     - [`enqueued_for_route.rs#L377-L378`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs#L377-L378) (`render_canonical_archive`), updating `core/archive-title` (`ct_value`), `archive_type`, fallback HTML, breadcrumbs, `page_title`, SEO title, and admin-bar label.
     - [`render_entry_response_with_cache.rs#L147-L148`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L147-L148) so single-post breadcrumbs linking to `/tin-tuc` render the same resolved label (`Trang chủ > Tin tức > Post Title`).
     - [`target_diagnostics.rs#L53-L60`](../../cms/crates/opendash-engine/src/storage/seo/target_diagnostics.rs#L53-L60) for `PublicRouteTarget::Archive`.
   - In [`reading_page_templates.rs#L282`](../../cms/crates/opendash-server/tests/theme/reading_page_templates.rs#L282), update the expectation to verify that the assigned published `posts_page_id` title (`"Blog Not Displayed"`) **does** appear as the post archive title (`core/archive-title` / `<title>`), while keeping assertions that the Page's body (`"Blog Secret Body"`) and Page SEO title (`"SEO Blog Not Displayed"`) never render.
2. **`posts_per_page` (`1..=100`) backed by `post.settings.archive_per_page` (`reading.rs`, routes, Admin):**
   - In `storage/settings/reading.rs`:
     - Add `pub posts_per_page: u16` to `ReadingSettings` and `#[serde(default)] pub posts_per_page: Option<u16>` to `ReadingSettingsInput` (`#[derive(Debug, Clone, Default, Deserialize)]`; update `ReadingSettingsInput` literals in `storage/entry_lifecycle/tests/tests/suite_02.rs` and `storage/permalinks/tests/tests/suite_01.rs` with `..Default::default()`).
     - Expose `pub(crate) async fn read_post_archive_per_page_in_conn(conn: &mut SqliteConnection) -> ApiResult<u16>` and `pub(crate) async fn update_post_archive_per_page_in_conn(conn: &mut SqliteConnection, per_page: u16) -> ApiResult<()>` (deserializing and re-serializing `ContentTypeDefinition` via `serde_json` so `archive_per_page == 12`—which skips JSON serialization because `default_archive_per_page_12`—still round-trips accurately as `12`, while defaulting to `20` only when the `post` row is absent).
     - Crucial CAS & starter TOCTOU invariant: `update_post_archive_per_page_in_conn` MUST execute `UPDATE content_types SET definition_json = ?, version = version + 1, updated_at = datetime('now') WHERE key = 'post'` (matching [`contenttypeapiitem.rs#L451-L453`](../../cms/crates/opendash-engine/src/storage/content/builtins/contenttypeapiitem.rs#L451-L453)), preserving `412` conflict detection for `/api/admin/content-types/post` and `starter::Guard::check`.
     - In `save_reading_for_locale`, if `let Some(per_page) = input.posts_per_page`, enforce `(1..=100).contains(&per_page)` returning `Err(ApiError::bad_request("archive_per_page must be within 1..=100."))` (reusing the exact entry in `cms/l10n/error_codes.json` so `check-i18n.mjs --strict` passes with zero catalog edits) and call `update_post_archive_per_page_in_conn` inside the same `BEGIN IMMEDIATE` transaction.
   - Route/MCP registry refresh when `posts_per_page.is_some()`:
     - [`routes/settings.rs#L459-L472`](../../cms/crates/opendash-server/src/routes/settings.rs#L459-L472): keep `reading_put` directly in `routes/settings.rs` for `check-standards.py` CSRF resolution, replacing `State(db): State<SqlitePool>` with `State(state): State<crate::app::AppState>` (saving verbose generic `Arc<RwLock<...>>` imports so `settings.rs` stays `~592` LOC `< 600`) and reloading `*state.content_registry.write().await` from `load_content_type_catalog(&state.db)` when `input.posts_per_page.is_some()`.
     - [`routes/api_v1/design.rs#L324-L345`](../../cms/crates/opendash-server/src/routes/api_v1/design.rs#L324-L345) & [`routes/mcp_http/tools_design.rs#L289-L319`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs#L289-L319): parse/validate optional integer `posts_per_page` (`0` or non-integer rejected explicitly), refresh `*state.content_registry.write().await`, and add `"posts_per_page": { "type": "integer" }` in [`tool_catalog.rs#L194-L195`](../../cms/crates/opendash-server/src/routes/mcp_http/tool_catalog.rs#L194-L195) on the existing lines (clarifying full locale assignment vs optional global `posts_per_page`, keeping `tool_catalog.rs == 594` LOC).
   - Admin Reading Settings UI ([`settings.ts`](../../cms/admin/src/api/settings.ts#L152-L162), `` `cms/admin/src/features/settings/readingSettingsDraft.ts` ``, [`ReadingSettingsPanel.tsx`](../../cms/admin/src/features/settings/ReadingSettingsPanel.tsx)):
     - Add `posts_per_page: number` to `ReadingSettings` and optional `posts_per_page?: number` to `ReadingSettingsDraft` (preserving Studio Mode 1 call sites).
     - Narrow `renderPicker(field: 'homepage_page_id' | 'posts_page_id', ...)` in `ReadingSettingsPanel.tsx`, move pure snapshot/equality/range helpers (`readingSettingsSnapshot`, `sameReadingSettingsDraft`, `isValidPostsPerPage`) into pure `` `cms/admin/src/features/settings/readingSettingsDraft.ts` ``, add a `1..=100` number field reusing existing `__("Items per archive page")` & `__("Items per archive page must be between 1 and 100.")` (noting in UI hint text using existing i18n-compliant copy that it applies across blog listings), and gate `submitSave`, `useAdminSaveShortcut`, and submit `disabled` on valid `posts_per_page`.

### 3. Blueprint/Starter Ergonomics & `TokenColorField` Swatch Parity (`S03`)

1. **`reading.posts_per_page` in Blueprints & Starter (`blueprint/mod.rs`, `validate.rs`, `schemas.rs`, `storage/blueprint/{reading.rs,starter.rs}`, `routes/{operations/blueprint.rs,api_v1/portability.rs}`):**
   - Add `#[serde(default, alias = "archive_per_page", skip_serializing_if = "Option::is_none")] pub posts_per_page: Option<u16>` on `BlueprintReadingSpec`. Validate `!(1..=100).contains(&n)` in `validate.rs` (`reading.posts_per_page`), and document `reading.posts_per_page` in [`schemas.rs#L379-L385,L427-L428`](../../cms/crates/opendash-core/src/schemas.rs#L379-L385).
   - In `storage/blueprint/reading.rs`, separate `has_page_slugs(r)` (`r.home_page_slug.is_some() || r.posts_page_slug.is_some()`) from `r.posts_per_page.is_some()`:
     - Only invoke `Lookup::resolve` and read/write `site_reading_settings` when `has_page_slugs(r)` is `true` (avoiding `Lookup::resolve`'s `home == posts` / `None == None` trap at `L131` when only `posts_per_page` is supplied).
     - When `let Some(per_page) = r.posts_per_page`: in `starter` mode (`check_starter` and `apply_reading_settings_in_tx`), fail with `starter_conflict` if existing `post` `archive_per_page != 20`; otherwise call `crate::storage::settings::update_post_archive_per_page_in_conn`.
   - In [`starter.rs#L84-L86,L143-L150`](../../cms/crates/opendash-engine/src/storage/blueprint/starter.rs#L84-L150): permit `posts_per_page` and `archive_per_page` in `only(v, "home_page_slug posts_page_slug posts_per_page archive_per_page", "reading")` and include `"reading.posts_per_page"` in `creations()` when `r.posts_per_page.is_some()`.
   - Refresh `*state.content_registry.write().await` from `load_content_type_catalog(&state.db)` inside both `finalize_blueprint_http_apply` ([`routes/operations/blueprint.rs`](../../cms/crates/opendash-server/src/routes/operations/blueprint.rs)) when `posts_per_page.is_some()`, and [`routes/api_v1/portability.rs#L55-L64`](../../cms/crates/opendash-server/src/routes/api_v1/portability.rs#L55-L64) (plus `SiteCacheEpoch::global().bump()`) when `result["applied"] == true`.
2. **Blueprint entry unknown-key diagnostics (`blueprint/mod.rs`, `validate.rs`, `validate_menus.rs`):**
   - Extract menu validation (`validate_menus`, `validate_menu_items`) from `blueprint/validate.rs` (`595` LOC) into a sibling module `` `cms/crates/opendash-core/src/blueprint/validate_menus.rs` `` (`#[path = "validate_menus.rs"] mod validate_menus;`).
   - Add `#[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")] pub unknown_fields: BTreeMap<String, Value>` on `BlueprintEntrySpec` (`blueprint/mod.rs`), updating the two internal struct literals in `storage/blueprint/commerce.rs#L328` and `references.rs#L25`.
   - In `validate_entries` (`validate.rs`), reject every key in `entry.unknown_fields` with `path: format!("entries[{i}].{key}")` and targeted hints (`content`/`body` -> `fields.body` or `builder_blocks`, `featured_image` -> `fields.featured_image`, `taxonomy_terms`/`categories`/`tags` -> `terms`, generic keys -> `fields.{key}`).
3. **Benign `&` normalization in Builder Preflight (`builder_preflight.rs`):**
   - Add `escape_bare_ampersands(raw: &str) -> String` inside [`builder_preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs): replace `&` with `&amp;` only when not already starting a syntactically valid HTML entity reference (`&<ascii_alnum+>;`, `&#<digits>;`, or case-insensitive `&#x<hex+>;` / `&#X<hex+>;` matching [`richtext/entities.rs#L92`](../../cms/crates/opendash-core/src/richtext/entities.rs#L92)), leaving unknown entities and malicious attributes/tags blocked. Compare `clean_without_rel == raw || clean_without_rel == escape_bare_ampersands(raw)`, returning a clear message starting with `"Builder HTML requires elevated permissions"` when disallowed tags/attributes are present.
4. **Studio `TokenColorField` RGB/RGBA Swatch Parity (`` `tokenColorUtils.ts` ``, `studioDesignTokenControls.tsx`, `test-studio-ux.mjs`):**
   - Extract `normalizeHexColor` into a pure dependency-free module `` `cms/admin/src/studio/tokenColorUtils.ts` `` calling `parseColorHexAlpha(value.trim())?.rgbHex.toUpperCase() ?? null` from `../fields/colorFormat.ts`, and re-export it from [`studioDesignTokenControls.tsx#L158-L167`](../../cms/admin/src/studio/studioDesignTokenControls.tsx#L158-L167) (updating `TokenColorField` swatches and `StudioDesignTokensPanel` contrast/palette previews with zero changes to `StudioDesignTokensPanel.tsx`).
   - Bundle and test both `tokenColorUtils.ts` (`rgb(...)`, `rgba(...)`, `#RGB`, invalid inputs) and `` `readingSettingsDraft.ts` `` (`readingSettingsSnapshot`, `sameReadingSettingsDraft`, `isValidPostsPerPage`) directly via `esbuild` in [`cms/admin/scripts/test-studio-ux.mjs`](../../cms/admin/scripts/test-studio-ux.mjs).

---

## Alternatives Considered

1. **Allowing digit-leading or `> 64`-char `selector_slug` inside `valid_kebab_segment_with_limit` / `declarations.rs`:**
   - *Rejected:* Loosens theme manifest validation (`theme.json`, template filenames, part keys) across `opendash-core`. Skipping unmatchable `selector_slug` candidates inside `publictemplatecontext.rs` fixes runtime `HTTP 400` cleanly while keeping theme contracts strict.
2. **Editing `cms/l10n/opendash.pot` / `vi.po` and `error_codes.json` for `"Products"` or Reading Settings:**
   - *Rejected:* Touching `cms/l10n/` invites merge churn with Wave 2 (`theme-feedback-master-plan.md`). Reusing `localized_core_content_type_label` in Rust and existing `opendash.pot` / `error_codes.json` entries (`"Items per archive page"`, `"archive_per_page must be within 1..=100."`) keeps `check-i18n.mjs --strict` green with zero catalog diffs.
3. **Adding a new `posts_per_page` SQL column in `site_reading_settings` via SQLite migration:**
   - *Rejected:* Creates two conflicting sources of truth with `content_types(key='post').settings.archive_per_page` and adds unnecessary migration cost. Delegating directly to `post`'s existing `archive_per_page` keeps `Content Types -> Posts` and `Settings -> Reading` unified with `0` SQL migrations.
4. **Adding `#[serde(deny_unknown_fields)]` directly to `BlueprintEntrySpec`:**
   - *Rejected:* Serde's default error message fails at JSON parse time on the first unknown key without telling theme authors *which* nested `fields.*` / `terms` field they should move `featured_image` or `content` into. Capturing `#[serde(flatten)] unknown_fields` surfaces all typos in `validate_entries()` with field paths and migration hints.

---

## Non-Functional Requirements

- **Security:** `builder_preflight` preserves fail-closed protection against `<script>`, `style=`, `class=`, `<svg>`, `javascript:` URLs, and arbitrary/semicolon-less entities; `& -> &amp;` equivalence applies strictly to bare ampersands and never widens allowed HTML tags/attributes. `routes/settings.rs` retains CSRF + `AdmittedMutation`, `api_v1/design.rs` retains `ApiScope::DesignWrite`, and `tools_design.rs` retains `SiteCoordinator::admit_mutation()`.
- **Backward Compatibility:** Existing blueprints/starters without `reading.posts_per_page` and existing Reading Settings PUT payloads omitting `posts_per_page` leave `post.settings.archive_per_page` untouched (`20` by default). Existing `"post"` / `"page"` / custom CPT labels continue behaving identically.
- **LOC & Tier-1 Compliance:** All modified and newly created `.rs`/`.ts`/`.tsx` files remain `< 600` LOC (enforced via `not_found_render.rs` extraction from `enqueued_for_route.rs`, `validate_menus.rs` extraction from `validate.rs`, `AppState` compactness in `settings.rs <= 595` LOC, and `tool_catalog.rs == 594` LOC).

---

## Detailed Implementation Plan

### Target Files to Create / Modify

All new and modified files across the workspace are partitioned with strict zero-overlap across `S01`–`S03` below (`**File Ownership:**`). New modules extracted solely for `< 600`-LOC hygiene and pure TypeScript unit testing (`not_found_render.rs`, `readingSettingsDraft.ts`, `validate_menus.rs`, `tokenColorUtils.ts`) are named explicitly inside their owning slice.

### Slice S01 — Template Candidate Slug Resilience & Core `"Products"` Localization

- **Dependencies:** None (baseline `main` @ `55de8908`).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs`
  - `cms/crates/opendash-engine/src/content_render/l10n.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs`
  - `cms/crates/opendash-engine/src/storage/theme_tests/suite_01.rs`
- **Acceptance Criteria:**
  - `build_candidates` and `build_reset_candidate_chain_for_locale_in_conn` omit `selector_slug` whenever `!opendash_core::id::valid_kebab_segment_with_limit(slug, 64)`, preventing `HTTP 400 Invalid template candidate identifier` for digit-leading or `> 64`-char slugs.
  - `localized_core_content_type_label("product", "Products", "vi")` returns `"Sản phẩm"` (and `"en"` returns `"Products"`, custom labels untouched); `preview_placeholders.rs` maps `"product" => "Products"` consistently across `Single`/`Index` `ct_value`, `Archive` `ct_value`, `Archive` `breadcrumbs`, and `Single` `breadcrumbs`.
  - Unit tests in `suite_01.rs` and `content_render/l10n.rs` pass under `run-tests.py`.
- **Rollback:** Revert S01 commit; zero schema, catalog, or frontend changes.

### Slice S02 — Assigned `posts_page_id` Archive Title & `posts_per_page` across Reading Settings, Routes & Admin UI

- **Dependencies:** `Slice S01` (sequential worktree execution, disjoint files).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/settings/reading.rs`
  - `cms/crates/opendash-engine/src/storage/seo/target_diagnostics.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/mod.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/not_found_render.rs` (new extracted sibling module)
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs`
  - `cms/crates/opendash-server/src/routes/settings.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/design.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tool_catalog.rs`
  - `cms/admin/src/api/settings.ts`
  - `cms/admin/src/features/settings/readingSettingsDraft.ts` (new pure helper module)
  - `cms/admin/src/features/settings/ReadingSettingsPanel.tsx`
  - `cms/crates/opendash-engine/src/storage/entry_lifecycle/tests/tests/suite_02.rs` (`ReadingSettingsInput` `..Default::default()`)
  - `cms/crates/opendash-engine/src/storage/permalinks/tests/tests/suite_01.rs` (`ReadingSettingsInput` `..Default::default()`)
  - `cms/crates/opendash-server/tests/theme/reading_page_templates.rs`
- **Acceptance Criteria:**
  - When a published `page` is assigned as `posts_page_id`, `render_canonical_archive` (`enqueued_for_route.rs`), single-post breadcrumbs (`render_entry_response_with_cache.rs`), and `explain_public_sitemap_target` (`target_diagnostics.rs`) resolve its title for `core/archive-title`, breadcrumbs, `page_title`, and SEO titles; unconfigured/draft/trashed states fall back to localized `"Posts"`/`"Bài viết"`.
  - `GET`/`PUT` `/api/admin/settings/reading`, `/api/v1/settings/reading`, and MCP `update_reading_settings` read and update optional `posts_per_page` (`1..=100`, persisted in `post`'s `settings.archive_per_page` while bumping `content_types.version` and reloading `content_registry`), and `ReadingSettingsPanel.tsx` exposes `"Items per archive page"` using existing i18n keys.
  - `enqueued_for_route.rs`, `not_found_render.rs`, `settings.rs`, and `tool_catalog.rs` stay `< 600` LOC; `reading_page_templates.rs` (updated at `L282` to verify rendered archive heading vs hidden Page body & Page SEO) and Reading Settings unit/integration tests pass.
- **Rollback:** Revert S02 commit; `content_types` JSON continues holding valid `ContentTypeDefinition` with zero schema changes.

### Slice S03 — Blueprint/Starter Ergonomics (`reading.posts_per_page`, Unknown Entry Keys, Benign `&`) & Studio `TokenColorField` RGB Parity

- **Dependencies:** `Slice S02` (reuses `update_post_archive_per_page_in_conn` & `read_post_archive_per_page_in_conn` from `storage/settings/reading.rs`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/blueprint/mod.rs`
  - `cms/crates/opendash-core/src/blueprint/validate_menus.rs` (new extracted sibling module)
  - `cms/crates/opendash-core/src/blueprint/validate.rs`
  - `cms/crates/opendash-core/src/schemas.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/reading.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/starter.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/commerce.rs` (`BlueprintEntrySpec` literal update)
  - `cms/crates/opendash-engine/src/storage/blueprint/references.rs` (`BlueprintEntrySpec` literal update)
  - `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs`
  - `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/portability.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_reading.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_v1_2.rs`
  - `cms/admin/src/studio/tokenColorUtils.ts` (new pure helper module)
  - `cms/admin/src/studio/studioDesignTokenControls.tsx`
  - `cms/admin/scripts/test-studio-ux.mjs`
- **Acceptance Criteria:**
  - `blueprint/validate.rs` drops well below `500` LOC after extracting `validate_menus.rs`.
  - Unknown keys on `entries[]` return descriptive `BlueprintFieldError`s with exact field paths (`entries[i].featured_image`, etc.); `reading.posts_per_page` (`1..=100`) is documented in `schemas.rs`, permitted in `starter.rs` (respecting `starter_conflict` when `archive_per_page != 20`), updates `post`'s pagination limit, and refreshes `content_registry` in both `blueprint.rs` and `portability.rs`.
  - `builder_preflight` accepts `core/text` with benign bare `&` (`<p>Vitamin C & E</p>`) while still blocking `class=`, `style=`, `<svg>`, `<script>`, and invalid/semicolon-less entities.
  - `tokenColorUtils.ts` (`normalizeHexColor` re-exported from `studioDesignTokenControls.tsx`) parses `rgb(...)` / `rgba(...)` via `parseColorHexAlpha`; unit & integration tests in `opendash-core`, `blueprint_reading.rs`, `blueprint_v1_2.rs`, and `test-studio-ux.mjs` pass.
- **Rollback:** Revert S03 commit; zero DB migrations or catalog changes.

---

### Verification Plan

| Gate | Command | Required Pass Criteria |
| --- | --- | --- |
| Tier 0 (between `S01`–`S02`) | `python3 cms/scripts/run-tests.py --check` ; `npm --prefix cms/admin run typecheck` | Clean Rust & TypeScript typecheck between slices, no warnings/errors. |
| Tier 1 Static & Admin (after `S03`) | `python3 cms/scripts/check-tier1-fast.py` ; `npm --prefix cms/admin run build` | All `17` static checks (`standards`, `plans`, `cargo-fmt`, `i18n-strict`, `admin-unit-tests` incl. `test-studio-ux.mjs`, `git-diff-check`), `< 600` LOC on all source files, and Vite build PASS. |
| Tier 1 Workspace & Targeted Tests (after `S03`) | `python3 cms/scripts/run-tests.py --changed` | All selected workspace lib & integration tests (incl. `theme`, `reading_page_templates`, `blueprint_reading`, `blueprint_v1_2`) pass with `0` failures. |
| Drift Check (`/egm-drift-report`) | `git diff --name-only origin/main...HEAD` | Exact match against Slice `File Ownership`, zero Wave-2 collisions, zero private project names/slugs/URLs. |

---

## Reference Links

- [Theme Feedback Master Plan (`theme-feedback-master-plan`)](theme-feedback-master-plan.md)
- [Wave 1 Specification (`theme-feedback-wave1`)](theme-feedback-wave1.md)
- [Prior Independent Fixes (`theme-feedback-fixes`)](theme-feedback-fixes.md)
- [Core Foundation Contract](../contracts/CORE_FOUNDATION.md)
- [EGM Design Sitemap](SITEMAP.md)
