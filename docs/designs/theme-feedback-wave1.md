# Wave 1 — Platform Foundation, CSS Cascade, Blueprint Portability & Core DX

- **Document ID:** theme-feedback-wave1
- **Parent Plan:** [Theme Authoring Ergonomics, Storefront Polish & Commerce Capabilities Master Plan](theme-feedback-master-plan.md)
- **Date:** 2026-12-17
- **Author:** Nova
- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-17)
- **Scope:** Core, Engine, Server, Template Sec, Public JS/CSS, Admin Builder Validation, Contracts, L10n
- **Goldfish Review:** Round 1 (`egm-structural`, `egm-codebase-details`, `egm-design`, `egm-implementation-readiness`) · 2026-12-17 · baseline `31812ecc` · resolved `app.rs` limit precedence, `resolve_effective_manifest` DB/policy sync keeping `manifest_json` raw, both `render_commerce_root_template` call sites & all 8 `StorefrontRoute` trails, capture-phase `<dialog>` `Escape`, `form_slug` precedence/validation, `tokens_style` + `COMMERCE_CSS_MARKER`, `taxonomy-product_cat` runtime & Studio preview hydration, Blueprint V1.2 `SchemaWrite` permalinks, 2-stage cycle upsert & narrowed `MutationLease`.

---

## 1. Problem Statement & Goals

Real-world theme builds across diverse storefronts surfaced six systemic Wave 1 friction points where theme authors had to write brittle workarounds (chunked external script uploads, manual `theme.json` asset arrays, redundant `!important` CSS overrides, inline HTML forms instead of `core/contact-form`, manual search/menu HTML instead of core blocks, duplicate blog archives instead of `taxonomy-product_cat`, and manual post-import URL/menu patching after `blueprint_import`):

1. **Media Upload Body Limits & Incomplete `assets/` Auto-Discovery (`S01`):** `router_without_telemetry` in `app.rs` wraps all REST routes—including `POST /api/v1/media`—in `.layer(DefaultBodyLimit::max(MAX_ZIP_BYTES))` (`64 KiB`), causing standard base64 media JSON uploads (`1–10 MiB`) to fail with `HTTP 413`. Simultaneously, `MCP` caps `/mcp` requests at `4 MiB`, rejecting larger media uploads while registration/activation/block-policy DB paths read raw `manifest_json` instead of resolving `assets/*` via `resolve_effective_manifest`.
2. **Untranslated Breadcrumbs & Missing Storefront Route Trails (`S02`):** `DEFAULT_BREADCRUMB_HOME_LABEL` hardcodes `"Home"`, both `render_commerce_root_template` call sites in `public_storefront.rs` pass `&[]` breadcrumbs across special commerce pages, `BreadcrumbList` JSON-LD diverges on non-English locales, and Studio placeholder previews hardcode English text.
3. **Submenu Runtime Gaps in Vertical/Popup Menus & `core/search-form` Chrome Constraints (`S03`):** `blocks_chrome_menu.rs` returns early when `is_vertical` is true before checking `items_html.contains("od-menu-sub")`, omitting `opendash-blocks.js` on vertical and popup-hosted menus. Meanwhile `menu.js` does not handle dialog-safe `Escape` layering, and `core/search-form` disallows placement inside shared header/footer `template-part` chrome.
4. **`core/contact-form` Numeric-Only `form_id` Coupling (`S04`):** Themes and blueprints cannot bind `core/contact-form` cleanly by portable `form_slug`; builder validation, SSR context, preflight, revision refs/sanitizer, audit checks, and agent ops assume numeric `form_id`.
5. **Non-Deterministic CSS Cascade & `.od-prose` Reset Collisions (`S05`):** `#od-theme-tokens` is appended at the END of `result.head_styles`, overriding theme styles loaded from `styles[]`, while Commerce CSS injection happens implicitly without a documented insertion slot relative to Tailwind and theme stylesheets. Additionally, `.od-prose` lacks clean vertical rhythm defaults inside rich editorial bodies.
6. **Commerce `taxonomy-product_cat` Builder Isolation & Blueprint V1.2 Portability Gaps (`S06`):** Custom product-taxonomy templates exit `taxonomy_render.rs` without `MainCatalogRuntimeContext`, paginate back to `/shop`, expose a redundant category dropdown in `core/product-facets`, and lack Studio preview catalog hydration. Simultaneously, `blueprint_import` holds `MutationLease` during dry-runs and 128-file media decoding, lacks a transactional `permalinks` section, and cannot resolve mutually recursive `$entry:`/`$post:`/`$term:` cycles across entries and products.

**Wave 1 Goals:** Resolve all six tracks (`S01`–`S06`) cleanly with **zero SQLite schema migrations** and full backward compatibility for existing themes and Blueprint V1.0/V1.1 payloads.

---

## 2. Non-Goals

- **No `core/comments` block** (dropped per Owner decision).
- **No Wave 2 interactive blocks** (`core/product-categories` grid/slider, `core/slider`, `core/tabs`, `core/accordion`, `core/marquee`, `core/countdown`, `core/modal`) — deferred to Wave 2.
- **No Wave 3 stateful commerce** (Hybrid Wishlist, Compare, Quick View, Flash Sale, `sold_count`) — deferred to Wave 3.
- **No database schema migrations** in Wave 1.
- **No silent mutation of stored raw `theme.json` or raw DB `manifest_json`:** byte-equality checks (`captured_theme`) remain strictly intact.

---

## 3. Architecture & Technical Plan

### 3.1 S01 — Media Body Limits & Unified `assets/` Auto-Discovery

1. **HTTP & MCP Body Limit Scoping:**
   - Define `pub const MAX_API_V1_MEDIA_JSON_BYTES: usize = 12 * 1024 * 1024;` (`12 MiB`) and `pub const MAX_MCP_STANDARD_BODY_BYTES: usize = 4 * 1024 * 1024;` (`4 MiB`).
   - In [`media.rs`](../../cms/crates/opendash-server/src/routes/api_v1/media.rs), split `/api/v1/media` so `.route("/api/v1/media", get(media_list))` retains standard JSON limits while `post(media_upload).layer(DefaultBodyLimit::max(MAX_API_V1_MEDIA_JSON_BYTES))` sits **inside** `.merge(api_v1::router())` inside `router_without_telemetry` in [`app.rs`](../../cms/crates/opendash-server/src/app.rs), guaranteeing route-level Axum `DefaultBodyLimit` precedence over the outer `DefaultBodyLimit::max(MAX_ZIP_BYTES)` (`64 KiB`) layer (with an explicit HTTP integration test uploading `> 64 KiB` and `< 12 MiB` JSON payloads plus rejecting `> 12 MiB`).
   - In [`mcp_http/mod.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/mod.rs), set the outer `/mcp` body limit to `12 MiB` (`MAX_MCP_MEDIA_BODY_BYTES`) and enforce an early JSON-RPC dispatcher guard capping any `tools/call` method other than `upload_media` and `blueprint_apply` at `<= MAX_MCP_STANDARD_BODY_BYTES` (`4 MiB`) before heavy handler allocation.
2. **Unified `assets/` Auto-Discovery Without Raw Manifest Mutation:**
   - Extend `resolve_effective_manifest` in [`auto_discover.rs`](../../cms/crates/opendash-core/src/theme/auto_discover.rs) as the single canonical resolver for theme files on disk + raw `manifest`:
     1. Run `manifest.validate_structural()?` BEFORE mutating assets so any non-empty explicitly declared `assets.styles`/`assets.scripts` entry that points to a missing file still fails loudly with `missing_declared_asset`.
     2. Discover files under `assets/` (deterministic lexicographical sort: `.css` into `assets.styles`, `.js` into `assets.scripts`), plus templates, template parts, page layouts, and patterns, deduplicating normalized relative paths against already-declared entries.
     3. Run `resolved.validate_resolved()?` on the merged result.
   - Keep stored `manifest_json` in SQLite strictly equal to raw `theme.json` on disk so `captured_theme` hash/byte checks in [`storage/theme/types.rs`](../../cms/crates/opendash-engine/src/storage/theme/types.rs#L377-L383) remain green, and resolve files with `resolve_effective_manifest` even when `raw_manifest.validate().is_ok()` (so partial `assets` declarations still discover sibling `assets/*`).
   - Introduce a shared Engine helper resolving an effective `ThemeManifest` from `(raw_manifest, file_paths, rev_dir)` and wire it into **all** DB-manifest readers and `build_theme_block_url_policy` callers:
     - [`lifecycle.rs`](../../cms/crates/opendash-engine/src/storage/package_installations/lifecycle.rs) (`sync_registered_package_metadata_in_tx`: pass **resolved** `&effective_manifest.assets` into `build_theme_block_url_policy`, validate effective manifest),
     - [`activate_revision.rs`](../../cms/crates/opendash-engine/src/storage/theme/read/activate_revision.rs),
     - [`folder.rs`](../../cms/crates/opendash-engine/src/storage/theme/read/folder.rs),
     - [`list.rs`](../../cms/crates/opendash-engine/src/storage/theme/read/list.rs),
     - [`editor_sync.rs`](../../cms/crates/opendash-engine/src/storage/theme/editor_sync.rs),
     - [`live_bundle_builder.rs`](../../cms/crates/opendash-engine/src/storage/theme/live_bundle_builder.rs), [`write.rs`](../../cms/crates/opendash-engine/src/storage/theme/write.rs),
     - [`preview_theme.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_theme.rs), [`theme_policy.rs`](../../cms/crates/opendash-engine/src/storage/overrides/theme_policy.rs),
     - [`validate_filter_in_tx.rs`](../../cms/crates/opendash-engine/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs),
     - [`live_cache.rs`](../../cms/crates/opendash-engine/src/storage/theme/live_cache.rs),
     - [`builder_preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs), and
     - [`menu/resolve_and_write.rs`](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs).

### 3.2 S02 — Localized Breadcrumbs & Complete Storefront Route Trails

1. **Localized Root Label (`CoreL10n`):**
   - Replace hardcoded `DEFAULT_BREADCRUMB_HOME_LABEL = "Home"` usages in [`l10n.rs`](../../cms/crates/opendash-engine/src/content_render/l10n.rs), [`render_entry_response_with_cache.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs), [`taxonomy_render.rs`](../../cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs), and [`public_content/types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs) with `core_l10n_for_locale(resolved_locale).home_label` (adding the localized key cleanly to [`opendash.pot`](../../cms/l10n/opendash.pot) and [`vi.po`](../../cms/l10n/vi.po)).
   - Localize the Studio preview breadcrumb placeholder in [`preview_placeholders.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs#L133-L135) using `resolved_locale`.
   - Ensure both visible `.od-breadcrumbs` HTML and `BreadcrumbList` structured JSON-LD emitted by [`enqueued_for_route.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs#L378-L383) consume the same localized `resolved_locale` trail.
2. **All 8 `StorefrontRoute` Breadcrumb Trails:**
   - Update [`storefront_labels.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs) to build deterministic per-route `BreadcrumbItem` lists across **all 8** `StorefrontRoute` variants:
     - `StorefrontRoute::Shop` -> `[Home, Shop]`
     - `StorefrontRoute::AccountOrders` -> `[Home, Account, My Orders]` (linking intermediate `Account` to localized `/account` permalink)
     - `StorefrontRoute::Cart | Checkout | OrderReceived | OrderLookup | Account | DownloadClaim` -> `[Home, <localized route title>]`
   - Update **both** `storefront_render::render_commerce_root_template` call sites in [`public_storefront.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L230) and [`public_storefront.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L328) (plus [`storefront_render.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_render.rs) / [`storefront_document.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_document.rs)) so root-template and fallback-document renders both receive non-empty localized breadcrumbs & matching `BreadcrumbList` JSON-LD.

### 3.3 S03 — `core/menu` Submenu Runtime & `core/search-form` in Chrome Parts

1. **`core/menu` Runtime JS Flag Ordering:**
   - In [`blocks_chrome_menu.rs`](../../cms/crates/opendash-engine/src/page/blocks_chrome_menu.rs), compute `let has_submenus = items_html.contains("od-menu-sub");` **before** the `if is_vertical` early return (`~L257`) and set `budget.needs_blocks_js = true` whenever `!is_preview && has_submenus`, ensuring vertical drawer menus, mobile accordion navs, and popup-hosted menus always load `opendash-blocks.js` on public pages.
   - Update [`blocks_runtime.rs`](../../cms/crates/opendash-engine/src/page/blocks_runtime.rs) / [`blocks_chrome.rs`](../../cms/crates/opendash-engine/src/page/blocks_chrome.rs) if any chrome propagation drops flags from popup/template-part scopes.
2. **Modular Menu Submenu Controller & Dialog-Safe `Escape` (`menu.js`):**
   - Extract submenu interaction into modular vanilla JS `cms/admin/src/public-blocks/menu.js` imported by [`opendash-blocks.js`](../../cms/admin/src/public-blocks/opendash-blocks.js), rebuilt into [`opendash-blocks.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-blocks.js).
   - Register the global `keydown` `Escape` handler in **capture phase** (`document.addEventListener("keydown", onEscape, true)`):
     - Check whether an active modal dialog exists (`const openDialog = document.querySelector("dialog[open]")` or closest `<dialog[open]>` containing active element/target).
     - If an active `<dialog open>` exists: close open `details.od-menu-sub[open]` inside that dialog first (and ONLY call `e.preventDefault()` / `e.stopPropagation()` when at least one open submenu inside that dialog was closed; otherwise allow `Escape` to bubble normally so native `<dialog>` closes lightboxes/popups).
     - If no `<dialog open>` is open: close all open `details.od-menu-sub[open]` in `document`, returning focus cleanly to the first closed submenu's `<summary>` if focus was inside it, and stop propagation when a submenu closed.
   - Expand [`test-public-blocks-js.mjs`](../../cms/admin/scripts/test-public-blocks-js.mjs) mock harness to support `addEventListener(..., true)` capture listeners, `event.stopPropagation()`, `MockEl.matches()` for `details.od-menu-sub` / `[open]`, and test cases covering horizontal hover/click, vertical drawer click toggle, and `<dialog open>` vs document `Escape` precedence.
3. **`core/search-form` Inside Chrome `template-part`s:**
   - Update [`search-form/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/search-form/block.json) (`supports` / `contexts`) and [`core-catalog.json`](../../cms/contracts/core-catalog.json) so `core/search-form` is permitted inside header/footer/shared `template-part` chrome as well as page/template contexts, and align [`blocks_chrome.rs`](../../cms/crates/opendash-engine/src/page/blocks_chrome.rs) / [`validation.ts`](../../cms/admin/src/builder/document/validation.ts) if any validator restricts search forms inside parts.

### 3.4 S04 — `core/contact-form` Portable `form_slug` Binding

1. **Block Schema & Contract:**
   - Add optional string attribute `form_slug` alongside optional integer `form_id` in [`contact-form/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json) and synchronize [`core-catalog.json`](../../cms/contracts/core-catalog.json) (`core-catalog` parity check).
   - Update [`opendash.pot`](../../cms/l10n/opendash.pot) and [`vi.po`](../../cms/l10n/vi.po) with Inspector labels/help text for `form_slug`.
2. **Lookup Precedence & Disabled Handling:**
   - Add `pub fn get_form_by_slug_in_conn(conn: &Connection, slug: &str) -> Result<Option<ContactFormRecord>, EngineError>` in [`storage/contact.rs`](../../cms/crates/opendash-engine/src/storage/contact.rs).
   - **Precedence rule:**
     1. If `form_id` (`> 0`) is provided and `get_form_in_conn(conn, form_id)` returns `Some(record)`, use `record` (even if `disabled` — so a disabled numeric binding continues to render `.builder-contact-unavailable` rather than unexpectedly switching to a fallback slug).
     2. Only when `form_id` is absent (`None` or `<= 0`) OR `get_form_in_conn` returns `None`, trim `form_slug`; if non-empty, look up via `get_form_by_slug_in_conn(conn, slug)`.
     3. If resolved record is disabled (or not found), render `.builder-contact-unavailable`.
3. **Complete Validation, Revision, Audit, Builder & Blueprint Propagation:**
   - [`checks.rs`](../../cms/crates/opendash-core/src/builder/validation/checks.rs), [`core/builder/tests/tests/mod.rs`](../../cms/crates/opendash-core/src/builder/tests/tests/mod.rs#L103), [`agent_ops.rs`](../../cms/crates/opendash-core/src/builder/agent_ops.rs): accept `form_slug` (non-empty ASCII/slug check) OR positive `form_id`.
   - [`storage/fields/types.rs`](../../cms/crates/opendash-engine/src/storage/fields/types.rs#L203-L227) & [`validation.ts`](../../cms/admin/src/builder/document/validation.ts#L443-L557): update `pluginValuesReadyForFreshNode` and Engine structural block checks so `core/contact-form` validates cleanly when either `form_id > 0` OR non-empty `form_slug` is present.
   - [`builderrendercontext.rs`](../../cms/crates/opendash-engine/src/storage/builder/context_and_lists/builderrendercontext.rs): resolve `form_slug` cleanly during SSR & Studio render context construction.
   - [`builder_preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs), [`forms.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/forms.rs), [`builder_refs.rs`](../../cms/crates/opendash-engine/src/storage/revisions/builder_refs.rs#L262-L278), [`sanitize.rs`](../../cms/crates/opendash-engine/src/storage/revisions/sanitize.rs#L516-L521), [`audit_checks.rs`](../../cms/crates/opendash-engine/src/storage/theme/audit_checks.rs): recognize and verify `form_slug` references alongside `form_id` during revision ref tracking, sanitization, blueprint preflight (checking `bp.forms` in the same import batch), and theme audits.

### 3.5 S05 — Deterministic CSS Cascade & `.od-prose` Cleanup

1. **Split `#od-theme-tokens` Out of `head_styles` (`enqueue.rs` & `design_tokens.rs`):**
   - Add `pub tokens_style: Option<String>` to `ResolvedEnqueuedAssets` in [`enqueue.rs`](../../cms/crates/opendash-core/src/theme/enqueue.rs) and update `ResolvedEnqueuedAssets::apply_design_tokens_override` in [`design_tokens.rs`](../../cms/crates/opendash-core/src/theme/design_tokens.rs) so `#od-theme-tokens` populates `tokens_style` instead of being appended at the tail of `head_styles`.
   - Also keep [`public_content/types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs) and [`enqueued_for_route.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs) propagating `tokens_style`.
2. **Explicit `COMMERCE_CSS_MARKER` Slot & Document Head Order:**
   - Define `pub const COMMERCE_CSS_MARKER: &str = "<!--OD_COMMERCE_CSS_SLOT-->";` next to `HEAD_END_MARKER` in [`page_render.rs`](../../cms/crates/opendash-engine/src/content_render/page_render.rs#L267) and re-export it from [`content_render/mod.rs`](../../cms/crates/opendash-engine/src/content_render/mod.rs).
   - Update `full_document_head` / [`document_compose.rs`](../../cms/crates/opendash-engine/src/content_render/document_compose.rs) & [`document_integrations.rs`](../../cms/crates/opendash-engine/src/content_render/document_integrations.rs) to emit exact deterministic `<head>` order:
     1. Meta & SEO tags
     2. `tokens_style` (`<style id="od-theme-tokens">...</style>`)
     3. Builtin `opendash-tailwind.css` (and block stylesheet when applicable)
     4. `COMMERCE_CSS_MARKER`
     5. Theme `styles[]` (`head_styles` in manifest/auto-discovery order)
     6. `head_scripts`
     7. `HEAD_END_MARKER`
   - Update `finalize_document_commerce_shell` & `inject_commerce_css_if_enabled` in [`document_compose.rs`](../../cms/crates/opendash-engine/src/content_render/document_compose.rs) (invoked from [`storefront_document.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_document.rs), [`storefront_context.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs), and [`public_storefront.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs)):
     - Replace **only** the first `COMMERCE_CSS_MARKER` via `.replacen(COMMERCE_CSS_MARKER, commerce_css_tag, 1)` and strip any duplicate/remaining occurrences across **every** branch (including early returns when commerce is disabled or Commerce CSS was already injected, falling back to `</head>` or fragment prepend only if the marker is absent). Do NOT strip `COMMERCE_CSS_MARKER` in earlier passes (`finalize_document_icons` / `images` / `richtext` / `blocks_js`) that execute before `finalize_document_commerce_shell`.
   - Add `COMMERCE_CSS_MARKER` to `contains_forbidden_internal_marker` in [`css_trust.rs`](../../cms/crates/opendash-template-sec/src/template_sec/css_trust.rs#L252-L262) so untrusted templates/partials cannot spoof the injection slot, and strip `COMMERCE_CSS_MARKER` alongside `HEAD_END_MARKER` via a shared internal-marker cleanup helper inside [`routes/content.rs`](../../cms/crates/opendash-server/src/routes/content.rs#L237), [`routes/extensions/theme_layout.rs`](../../cms/crates/opendash-server/src/routes/extensions/theme_layout.rs#L73), and non-commerce finalizers.
3. **`.od-prose` Editorial Defaults:**
   - Refine `.od-prose` in [`tailwind-public.css`](../../cms/admin/src/tailwind-public.css#L130-L190) and rebuild [`opendash-tailwind.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css) to restore clean vertical margins between headings, paragraphs, blockquotes, lists, tables, and embedded images (`:where(.od-prose) > * + *`) with low specificity (`:where(...)`) so theme utilities still win cleanly.

### 3.6 S06 — Commerce `taxonomy-product_cat` Runtime & Blueprint V1.2 Portability

#### Part A: `taxonomy-product_cat` & `taxonomy-product_tag` Builder Hydration & Studio Preview (`S06A`)

1. **`MainCatalogRuntimeContext` & `BuilderCommerceHydration` Extensions:**
   - Extend `MainCatalogRuntimeContext` ([`storefront.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs)) and `BuilderCommerceHydration` ([`main_catalog_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs), [`storefront_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs)) with:
     - `pub locked_taxonomy: Option<(String, String)>` (`("product_cat" | "product_tag", term_slug)`)
     - `pub catalog_base_url: Option<String>` (canonical permalink of the archive route, e.g. `/product-category/<slug>` — replaces any assumption of non-existent `state.route_path`).
2. **Route, Pagination, Filter Chips & Block Integration:**
   - In [`taxonomy_render.rs`](../../cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs#L259-L352), when an explicit Commerce taxonomy builder target (`taxonomy-product_cat` / `taxonomy-product_tag` / `archive-product`) handles the route, check `is_commerce_tax_key` and attach populated `MainCatalogRuntimeContext` (filtering by `locked_taxonomy`, preserving `sort`, `min_price`, `max_price`, `in_stock`, `on_sale`, `q`, `page` query parameters, setting `catalog_base_url`, and routing through the Commerce CSS/JS shell helper in [`storefront_taxonomy.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs)).
   - In [`product_list.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs#L296-L313), generate pagination links relative to `catalog_base_url` (falling back to `/shop` only when `catalog_base_url` is `None`).
   - In [`main_catalog_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs#L120-L136,L166-L253): exclude `locked_taxonomy` from `has_active_filters()`, `active_chip_links()`, and `?category=` / `?tag=` query serialization so users cannot clear the archive route's own locked category.
   - In [`facets.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/facets.rs#L71-L90): omit `<select name="category">` when `locked_taxonomy == Some(("product_cat", _))` (and omit redundant tag selector if `product_tag` is locked); keep `core/product-search` ([`categories_search.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs)) submitting to the `/shop` route so keyword searches span the catalog cleanly.
3. **Studio Target List & Live Preview Hydration:**
   - In [`list_studio_targets.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs#L236-L275), gate `taxonomy:key:product_cat` and `taxonomy:key:product_tag` Studio builder targets on `commerce_enabled` so non-commerce sites do not expose dead commerce template targets.
   - Wire `MainCatalogRuntimeContext` sample/locked hydration into [`preview_studio_with_cache_and_locale.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs), [`preview_context.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_context.rs), [`publictemplatecontext.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs), [`commerce_shop_template.rs`](../../cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs), [`shop_builder_render.rs`](../../cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs), and [`storefront_catalog.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_catalog.rs) so Studio Preview renders realistic populated product grids for `taxonomy-product_cat` templates.

#### Part B: Blueprint V1.2 Portability (`permalinks`, Schema-Typed Cycle Upsert & Narrowed `MutationLease`) (`S06B`)

1. **`blueprint.permalinks` Section (`SchemaWrite` + Non-Starter + Conflict Semantics):**
   - Extend optional Blueprint V1.2 schema (`schema_version`: accepts `1` / `1.0` / `1.1` / `1.2`, maintaining V1.0/V1.1 full compatibility) in [`core/blueprint/mod.rs`](../../cms/crates/opendash-core/src/blueprint/mod.rs) and [`core/blueprint/validate.rs`](../../cms/crates/opendash-core/src/blueprint/validate.rs) with `pub permalinks: Option<BlueprintPermalinksConfig>` (`post_permalink_structure`, `page_prefix`, `content_type_prefixes`, `taxonomy_prefixes`, `commerce_shop_slug`, `commerce_category_prefix`, `commerce_tag_prefix`, `commerce_product_prefix` — matching existing `site_permalink_settings` fields in [`routes/settings.rs`](../../cms/crates/opendash-server/src/routes/settings.rs)).
   - **Authorization & Guardrails:**
     - `blueprint.permalinks` is **not** blocked by `forbid_commerce_admin` (`starter` check still rejects `starter == true` when `permalinks.is_some()`!).
     - Update `required_blueprint_scopes()` in [`api_auth.rs`](../../cms/crates/opendash-core/src/api_auth.rs) / [`blueprint/mod.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs) so whenever `bp.permalinks.is_some()` (just like schema writes), execution requires `ApiScope::SchemaWrite` in addition to baseline `DesignWrite` and an Admin role check.
   - **Preflight & `CreateOnly` Conflict Detection:**
     - Validate `bp.permalinks` inside [`preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs) (`prepare_blueprint_preflight_in_conn`) against the **projected** set of content types and taxonomies (`db_types ∪ bp.content_types`, `db_tax ∪ bp.taxonomies`) so `dry_run=true` fails fast on malformed templates, collisions with [`path_builders.rs`](../../cms/crates/opendash-engine/src/storage/permalinks/path_builders.rs) / [`public_resolve.rs`](../../cms/crates/opendash-engine/src/storage/permalinks/public_resolve.rs) / [`max_claims.rs`](../../cms/crates/opendash-engine/src/storage/permalinks/types/max_claims.rs), or reserved slugs.
     - Under `ConflictMode::CreateOnly`, fail preflight if `bp.permalinks` is present and existing `site_permalink_settings` already holds non-default customized values.
   - **Transaction Write Order & Writer Inventory:**
     - Inside `apply_blueprint_tx` ([`storage/blueprint/mod.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs)), update `site_permalink_settings` immediately after `apply_schema_in_tx` and **before** `entries`/`commerce`/`sync_claims_in_tx` so permalink claim generation uses the newly applied URL prefixes.
     - Update [`docs/contracts/M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md) to document `apply_blueprint_tx` as a sanctioned transactional writer of `site_permalink_settings`.
2. **Schema-Typed Intra-Blueprint References & 2-Stage Cycle Resolution:**
   - **Strict Reference Typing ([`core/blueprint/references.rs`](../../cms/crates/opendash-core/src/blueprint/references.rs#L1)):** Preserve typed placeholder parsing strictly for `FieldType::EntryRef`, `FieldType::TermRef`, `Menus` link targets, and explicit reference properties (`$entry:<type>:<slug>`, alias **`$post:<slug>`** -> `("$entry", "post", slug)`, `$term:<tax>:<slug>`, `$menu:<slug>`). Never perform blind string replacement inside arbitrary `Text` or `Url` fields. Verify [`core/blueprint/demo.rs`](../../cms/crates/opendash-core/src/blueprint/demo.rs#L64) media/schema helpers stay aligned.
   - **2-Stage Cycle Resolution Across `bp.entries` & `bp.commerce.products`:**
     - [`ordered_writes.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/ordered_writes.rs) preview mode assigns deterministic provisional IDs so `dry_run=true` validates cyclic `EntryRef` and product/cross-link references completely.
     - Execution mode splits mutually dependent / cyclic items in **both** [`entries.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs) and [`commerce.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/commerce.rs):
       - **Stage 1 (Identity Stubs / Existing Reuse):** For an already-existing slug under `ConflictMode::Upsert`, look up and register its existing numeric ID **without** clobbering fields prematurely; under `ConflictMode::CreateOnly`, fail loudly on any conflict in either `entries.rs` or `commerce.rs`; for brand-new rows participating in a cycle, insert minimal uncommitted `'draft'` identity stubs to materialize database IDs inside the same SQLite transaction.
       - **Stage 2 (Reference Materialization & Final Validation):** Populate full reference maps (`$entry`, `$post`, `$term`, `$menu`), run [`forms.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/forms.rs) placeholder substitution and [`references.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/references.rs) resolution, run `builder_preflight::validate(..., final_check = true)` ([`builder_preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs)), and execute full upsert/status materialization (`published` / target status) cleanly before commit.
3. **Narrow `MutationLease` Boundary (`dry_run` Zero-Lock + Out-of-Lease Media Decode):**
   - Refactor [`api_v1/blueprint.rs`](../../cms/crates/opendash-server/src/routes/api_v1/blueprint.rs#L43), [`operations/blueprint.rs`](../../cms/crates/opendash-server/src/routes/operations/blueprint.rs#L69), and [`tools_design.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs#L396):
     - **`dry_run == true`:** acquires **zero** `MutationLease` (`admit_mutation` is never called).
     - **`dry_run == false`:** runs blueprint schema validation, preflight read checks, and up-to-128 base64 media file ingestion/decoding ([`blueprint/media.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/media.rs)) **outside** `MutationLease`, then acquires `AdmittedMutation` tightly around `apply_with_ingested` / `apply_blueprint_tx` with an RAII/async cleanup guard so transient media files are removed on failure without serializing server writes during slow JSON/image decoding.
   - Document practical inline base64 blueprint media limits (`~11.8 MiB` REST / `~8.8 MiB` MCP) and recommend pre-uploading bulk media via `POST /api/v1/media` (now `12 MiB`/request in `S01`).

---

## Detailed Implementation Plan

### Slice S01: Media Upload Body Limits & Unified `assets/` Auto-Discovery

- **Goal:** Raise `POST /api/v1/media` (`12 MiB`) and `/mcp` (`12 MiB` with `<= 4 MiB` guard for non-media/non-blueprint MCP tools) body limits cleanly while unifying `assets/*` discovery across validation, DB registration, activation, and block URL policy without mutating raw `theme.json`.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-core/src/theme/auto_discover.rs`
  - `cms/crates/opendash-core/src/theme/enqueue.rs`
  - `cms/crates/opendash-engine/src/theme/types.rs`
  - `cms/crates/opendash-engine/src/storage/package_installations/lifecycle.rs`
  - `cms/crates/opendash-engine/src/storage/theme/read/activate_revision.rs`
  - `cms/crates/opendash-engine/src/storage/theme/read/folder.rs`
  - `cms/crates/opendash-engine/src/storage/theme/read/list.rs`
  - `cms/crates/opendash-engine/src/storage/theme/editor_sync.rs`
  - `cms/crates/opendash-engine/src/storage/theme/live_cache.rs`
  - `cms/crates/opendash-engine/src/storage/theme/live_bundle_builder.rs`
  - `cms/crates/opendash-engine/src/storage/theme/write.rs`
  - `cms/crates/opendash-engine/src/storage/theme/types.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/preview_theme.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/theme_policy.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs`
  - `cms/crates/opendash-engine/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs`
  - `cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs`
  - `cms/crates/opendash-server/src/app.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/media.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/mod.rs`
  - `cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs`
  - `cms/crates/opendash-server/tests/ops.rs`
  - `cms/crates/opendash-server/tests/theme.rs`
  - `cms/crates/opendash-server/tests/site_media_seo.rs`
- **Acceptance Criteria:**
  - `POST /api/v1/media` accepts `> 64 KiB` up to `12 MiB` JSON payloads (while non-media REST routes remain capped at `64 KiB`) and rejects `> 12 MiB` with `413`.
  - `/mcp` accepts `upload_media` and `blueprint_apply` up to `12 MiB` while rejecting other MCP tools `> 4 MiB` before heavy decoding.
  - Themes with `.css`/`.js` under `assets/` and omitted or partial `"assets"` in `theme.json` pass validation, activate, pass `sync-check` / `captured_theme` raw byte equality, and allow referenced asset URLs in block policy; missing explicitly declared files in raw `manifest.assets` fail validation (`missing_declared_asset`).
- **Rollback:** Revert S01 commit; zero DB migrations involved.

### Slice S02: Localized Breadcrumbs & All-Route Commerce Trails

- **Goal:** Eliminate hardcoded `"Home"` breadcrumbs across public routes and Studio placeholders, and generate accurate multi-level `.od-breadcrumbs` & `BreadcrumbList` JSON-LD across all 8 `StorefrontRoute` variants.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/content_render/l10n.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/preview_context.rs`
  - `cms/crates/opendash-server/src/routes/public_content/types.rs`
  - `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs`
  - `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/entry_metadata_patch.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_render.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_document.rs`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs`
- **Acceptance Criteria:**
  - Vietnamese (`vi`) and English (`en`) sites emit localized `home_label` (`"Trang chủ"` / `"Home"`) in HTML breadcrumbs, Studio preview placeholders, and `BreadcrumbList` JSON-LD.
  - Both `render_commerce_root_template` call sites (`public_storefront.rs`) populate deterministic trails for all 8 `StorefrontRoute` values (`Shop`, `Cart`, `Checkout`, `OrderReceived`, `OrderLookup`, `Account`, `AccountOrders`, `DownloadClaim`).
- **Rollback:** Revert S02 commit cleanly with zero schema changes.

### Slice S03: `core/menu` Submenu Runtime & `core/search-form` in Chrome Parts

- **Goal:** Load `opendash-blocks.js` reliably for vertical & popup-hosted submenus, handle `Escape` cleanly in capture phase without prematurely blocking parent `<dialog>` close events when no inner submenu is open, and allow `core/search-form` in shared header/footer parts.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/page/blocks_chrome_menu.rs`
  - `cms/crates/opendash-engine/src/page/blocks_chrome.rs`
  - `cms/crates/opendash-engine/src/page/blocks_runtime.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/search-form/block.json`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-blocks.js`
  - `cms/admin/src/public-blocks/menu.js`
  - `cms/admin/src/public-blocks/opendash-blocks.js`
  - `cms/admin/scripts/test-public-blocks-js.mjs`
  - `cms/admin/src/builder/document/validation.ts`
  - `cms/contracts/core-catalog.json`
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs`
- **Acceptance Criteria:**
  - Rendering a vertical or popup-hosted `core/menu` containing `.od-menu-sub` on public frontend (`!is_preview`) sets `budget.needs_blocks_js = true` and injects `opendash-blocks.js`.
  - Capture-phase `Escape` closes inner `details.od-menu-sub[open]` first inside `<dialog open>` without intercepting `Escape` when no inner submenu is open; `node cms/admin/scripts/test-public-blocks-js.mjs` passes all submenu & dialog assertions.
  - `core/search-form` validates and renders inside header/footer `template-part` chrome without builder errors.
- **Rollback:** Revert S03 commit and rebuild `opendash-blocks.js`.

### Slice S04: `core/contact-form` Portable `form_slug` Binding

- **Goal:** Allow `core/contact-form` to bind contact forms portably by `form_slug` alongside existing `form_id`, preserving numeric priority and disabled-form semantics across SSR, Studio validation, revisions, audits, and blueprints.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json`
  - `cms/contracts/core-catalog.json`
  - `cms/crates/opendash-core/src/builder/validation/checks.rs`
  - `cms/crates/opendash-core/src/builder/agent_ops.rs`
  - `cms/crates/opendash-core/src/builder/tests/tests/mod.rs`
  - `cms/crates/opendash-engine/src/storage/contact.rs`
  - `cms/crates/opendash-engine/src/storage/fields/types.rs`
  - `cms/crates/opendash-engine/src/storage/builder/context_and_lists/builderrendercontext.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/forms.rs`
  - `cms/crates/opendash-engine/src/storage/revisions/builder_refs.rs`
  - `cms/crates/opendash-engine/src/storage/revisions/sanitize.rs`
  - `cms/crates/opendash-engine/src/storage/theme/audit_checks.rs`
  - `cms/admin/src/builder/document/validation.ts`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/crates/opendash-server/tests/site_media_seo.rs`
- **Acceptance Criteria:**
  - `core/contact-form` with valid `form_slug` (no `form_id`) passes Studio client validation (`pluginValuesReadyForFreshNode`), Core builder validation, theme audit checks, blueprint preflight, and renders live form HTML.
  - When `form_id` resolves to a disabled `ContactFormRecord`, `.builder-contact-unavailable` renders instead of falling back to `form_slug`; `form_slug` fallback runs only when `form_id` is unset/`<= 0` or not found.
- **Rollback:** Revert S04 commit; existing `form_id` forms continue working untouched.

### Slice S05: Deterministic CSS Cascade, `COMMERCE_CSS_MARKER` Slot & `.od-prose` Cleanup

- **Goal:** Guarantee exact head stylesheet layering (`#od-theme-tokens` -> `opendash-tailwind.css` -> Commerce CSS -> theme `styles[]`), sanitize `COMMERCE_CSS_MARKER` against template spoofing, and polish `.od-prose` defaults.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-core/src/theme/enqueue.rs`
  - `cms/crates/opendash-core/src/theme/design_tokens.rs`
  - `cms/crates/opendash-core/src/theme/design_tokens/commerce.rs`
  - `cms/crates/opendash-core/src/theme/tests/tests/suite_01.rs`
  - `cms/crates/opendash-engine/src/content_render/mod.rs`
  - `cms/crates/opendash-engine/src/content_render/page_render.rs`
  - `cms/crates/opendash-engine/src/content_render/document_compose.rs`
  - `cms/crates/opendash-engine/src/content_render/document_integrations.rs`
  - `cms/crates/opendash-template-sec/src/template_sec/css_trust.rs`
  - `cms/crates/opendash-server/src/routes/public_content/types.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_context.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_document.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs`
  - `cms/crates/opendash-server/src/routes/content.rs`
  - `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs`
  - `cms/admin/src/tailwind-public.css`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`
  - `cms/crates/opendash-server/tests/theme.rs`
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs`
- **Acceptance Criteria:**
  - Rendered HTML `<head>` places `<style id="od-theme-tokens">` strictly before `opendash-tailwind.css`, Commerce CSS, and theme `styles[]`.
  - `.replacen(COMMERCE_CSS_MARKER, ..., 1)` plus duplicate/early-return stripping leaves zero leftover `<!--OD_COMMERCE_CSS_SLOT-->` markers across commerce-enabled, commerce-disabled, content preview, and theme layout routes; injected markers inside untrusted templates are rejected by `css_trust.rs`.
  - `.od-prose` renders clean vertical spacing without breaking theme typography overrides.
- **Rollback:** Revert S05 commit and regenerate `opendash-tailwind.css`.

### Slice S06: Commerce `taxonomy-product_cat` Runtime/Studio Parity & Blueprint V1.2 Portability

- **Goal:** Give custom `taxonomy-product_cat`/`product_tag` templates complete main-catalog hydration & Studio preview parity (`S06A`), and upgrade `blueprint_import` with `SchemaWrite`-gated `permalinks`, schema-typed 2-stage cyclic reference resolution, and non-blocking `dry_run`/media-decode `MutationLease` boundaries (`S06B`).
- **Dependencies:** `Slice S01`, `Slice S02`, `Slice S04`, `Slice S05` (shares route hydration, Commerce CSS shell, and blueprint preflight/media paths).
- **File Ownership:**
  - `cms/crates/opendash-core/src/api_auth.rs`
  - `cms/crates/opendash-core/src/blueprint/mod.rs`
  - `cms/crates/opendash-core/src/blueprint/validate.rs`
  - `cms/crates/opendash-core/src/blueprint/references.rs`
  - `cms/crates/opendash-core/src/blueprint/demo.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/facets.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/storefront.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/preview_context.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/mod.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/preflight.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/ordered_writes.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/entries.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/commerce.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/references.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/media.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/starter.rs`
  - `cms/crates/opendash-engine/src/storage/permalinks/path_builders.rs`
  - `cms/crates/opendash-engine/src/storage/permalinks/public_resolve.rs`
  - `cms/crates/opendash-engine/src/storage/permalinks/types/max_claims.rs`
  - `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs`
  - `cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_catalog.rs`
  - `cms/crates/opendash-server/src/routes/settings.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/blueprint.rs`
  - `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`
  - `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/entry_metadata_patch.rs`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs`
  - `cms/crates/opendash-server/tests/ops.rs`
- **Acceptance Criteria:**
  - `taxonomy-product_cat` custom builder routes hydrate filtered products, paginate on `catalog_base_url` (e.g., `/product-category/<slug>?page=2&sort=...`), hide redundant `<select name="category">`, keep `locked_taxonomy` excluded from `active_chip_links()`, keep `core/product-search` aimed at `/shop`, and hydrate cleanly inside Studio Preview when commerce is enabled (while hidden in Studio targets when `!commerce_enabled`).
  - `blueprint.permalinks` requires `SchemaWrite` + Admin role (not `forbid_commerce_admin`), rejects `starter == true`, checks `CreateOnly` vs non-default settings during preflight, and writes `site_permalink_settings` transactionally before `entries`/`sync_claims_in_tx`.
  - Schema-typed `$entry:` / `$post:` / `$term:` / `$menu:` references resolve mutually cyclic entries and products via 2-stage stub/materialize upsert without mutating `Text`/`Url` fields, reusing existing IDs on `Upsert` and failing cleanly on `CreateOnly` conflicts.
  - Blueprint apply with `dry_run == true` takes zero `MutationLease`, and `dry_run == false` decodes base64 media before acquiring `AdmittedMutation`.
- **Rollback:** Revert S06 commit cleanly; no database schema migrations are modified.

---

### Target Files to Create / Modify

### 5.1 New Files
- `cms/admin/src/public-blocks/menu.js` — Standalone ES module handling hover/click/focus/capture-phase `<dialog>`-aware `Escape` interactions for horizontal, vertical drawer, and popup-hosted `core/menu` `.od-menu-sub` items; bundled into `opendash-blocks.js`.

### 5.2 Modified Core, Template Security & Contract Files
- [`api_auth.rs`](../../cms/crates/opendash-core/src/api_auth.rs) — Require `ApiScope::SchemaWrite` + baseline `DesignWrite` when `blueprint.permalinks` is present (`required_blueprint_scopes()`).
- [`auto_discover.rs`](../../cms/crates/opendash-core/src/theme/auto_discover.rs) — Run `validate_structural()?` before auto-discovery merge (`assets/` CSS/JS, parts, templates, layouts, patterns) then `validate_resolved()?`.
- [`enqueue.rs`](../../cms/crates/opendash-core/src/theme/enqueue.rs), [`design_tokens.rs`](../../cms/crates/opendash-core/src/theme/design_tokens.rs), [`commerce.rs`](../../cms/crates/opendash-core/src/theme/design_tokens/commerce.rs), [`suite_01.rs`](../../cms/crates/opendash-core/src/theme/tests/tests/suite_01.rs) — Split `pub tokens_style: Option<String>` out of `head_styles` on `ResolvedEnqueuedAssets` and update `apply_design_tokens_override` + unit tests.
- [`checks.rs`](../../cms/crates/opendash-core/src/builder/validation/checks.rs), [`agent_ops.rs`](../../cms/crates/opendash-core/src/builder/agent_ops.rs), [`tests/mod.rs`](../../cms/crates/opendash-core/src/builder/tests/tests/mod.rs) — Accept `form_slug` alongside `form_id` on `core/contact-form` and extend unit test coverage.
- [`blueprint/mod.rs`](../../cms/crates/opendash-core/src/blueprint/mod.rs), [`validate.rs`](../../cms/crates/opendash-core/src/blueprint/validate.rs), [`references.rs`](../../cms/crates/opendash-core/src/blueprint/references.rs), [`demo.rs`](../../cms/crates/opendash-core/src/blueprint/demo.rs) — Add V1.2 `permalinks: Option<BlueprintPermalinksConfig>`, `$post:<slug>` typed reference alias, cyclic validation support, and starter/demo schema parity.
- [`css_trust.rs`](../../cms/crates/opendash-template-sec/src/template_sec/css_trust.rs) — Register `COMMERCE_CSS_MARKER` inside `contains_forbidden_internal_marker`.
- [`core-catalog.json`](../../cms/contracts/core-catalog.json) — Synchronize `core/contact-form` `form_slug` attribute and `core/search-form` shared `template-part` context allowance (atomic contract + test sync).
- [`opendash.pot`](../../cms/l10n/opendash.pot), [`vi.po`](../../cms/l10n/vi.po) — Add localized breadcrumb home label and `form_slug` inspector strings.
- [`M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md) — Record `apply_blueprint_tx` as a sanctioned transactional writer of `site_permalink_settings`.

### 5.3 Modified Engine Files
- [`theme/types.rs`](../../cms/crates/opendash-engine/src/theme/types.rs) — Keep validation consistent with `resolve_effective_manifest` on raw vs discovered files.
- [`lifecycle.rs`](../../cms/crates/opendash-engine/src/storage/package_installations/lifecycle.rs), [`activate_revision.rs`](../../cms/crates/opendash-engine/src/storage/theme/read/activate_revision.rs), [`folder.rs`](../../cms/crates/opendash-engine/src/storage/theme/read/folder.rs), [`list.rs`](../../cms/crates/opendash-engine/src/storage/theme/read/list.rs), [`editor_sync.rs`](../../cms/crates/opendash-engine/src/storage/theme/editor_sync.rs), [`live_cache.rs`](../../cms/crates/opendash-engine/src/storage/theme/live_cache.rs), [`live_bundle_builder.rs`](../../cms/crates/opendash-engine/src/storage/theme/live_bundle_builder.rs), [`write.rs`](../../cms/crates/opendash-engine/src/storage/theme/write.rs), [`storage/theme/types.rs`](../../cms/crates/opendash-engine/src/storage/theme/types.rs), [`preview_theme.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_theme.rs), [`theme_policy.rs`](../../cms/crates/opendash-engine/src/storage/overrides/theme_policy.rs), [`validate_filter_in_tx.rs`](../../cms/crates/opendash-engine/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs), [`resolve_and_write.rs`](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs) — Resolve effective manifest dynamically from theme folder/files while keeping DB `manifest_json` raw; feed resolved `assets` to `build_theme_block_url_policy`.
- [`l10n.rs`](../../cms/crates/opendash-engine/src/content_render/l10n.rs), [`preview_placeholders.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs), [`preview_context.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_context.rs) — Provide locale-aware `home_label` across public routes and Studio previews.
- [`blocks_chrome_menu.rs`](../../cms/crates/opendash-engine/src/page/blocks_chrome_menu.rs), [`blocks_chrome.rs`](../../cms/crates/opendash-engine/src/page/blocks_chrome.rs), [`blocks_runtime.rs`](../../cms/crates/opendash-engine/src/page/blocks_runtime.rs) — Move `od-menu-sub` runtime flag detection ahead of `is_vertical` early return and support `core/search-form` in parts.
- [`contact.rs`](../../cms/crates/opendash-engine/src/storage/contact.rs), [`fields/types.rs`](../../cms/crates/opendash-engine/src/storage/fields/types.rs), [`builderrendercontext.rs`](../../cms/crates/opendash-engine/src/storage/builder/context_and_lists/builderrendercontext.rs), [`builder_refs.rs`](../../cms/crates/opendash-engine/src/storage/revisions/builder_refs.rs), [`sanitize.rs`](../../cms/crates/opendash-engine/src/storage/revisions/sanitize.rs), [`audit_checks.rs`](../../cms/crates/opendash-engine/src/storage/theme/audit_checks.rs) — Implement `get_form_by_slug_in_conn`, `form_id`-first lookup precedence, and full reference/sanitization/audit awareness for `form_slug`.
- [`content_render/mod.rs`](../../cms/crates/opendash-engine/src/content_render/mod.rs), [`page_render.rs`](../../cms/crates/opendash-engine/src/content_render/page_render.rs), [`document_compose.rs`](../../cms/crates/opendash-engine/src/content_render/document_compose.rs), [`document_integrations.rs`](../../cms/crates/opendash-engine/src/content_render/document_integrations.rs) — Export `COMMERCE_CSS_MARKER`, render `tokens_style` first, place Commerce slot before theme `styles[]`, and expose shared internal marker cleanup helper.
- [`product_list.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_list.rs), [`facets.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/facets.rs), [`categories_search.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs), [`storefront.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs), [`storefront_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs), [`main_catalog_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/main_catalog_hydration.rs), [`commerce_shop_template.rs`](../../cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs), [`preview_context.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_context.rs), [`list_studio_targets.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs), [`publictemplatecontext.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs), [`preview_studio_with_cache_and_locale.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs) — Support `locked_taxonomy`, `catalog_base_url`, facet hiding, `/shop` search routing, commerce target gating, and Studio preview hydration.
- [`storage/blueprint/mod.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs), [`preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs), [`forms.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/forms.rs), [`ordered_writes.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/ordered_writes.rs), [`entries.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs), [`commerce.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/commerce.rs), [`storage/blueprint/references.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/references.rs), [`builder_preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs), [`media.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/media.rs), [`starter.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/starter.rs), [`path_builders.rs`](../../cms/crates/opendash-engine/src/storage/permalinks/path_builders.rs), [`public_resolve.rs`](../../cms/crates/opendash-engine/src/storage/permalinks/public_resolve.rs), [`max_claims.rs`](../../cms/crates/opendash-engine/src/storage/permalinks/types/max_claims.rs) — Wire `permalinks` preflight & tx writes, `forms` `form_slug` check, 2-stage cycle upsert across entries & commerce products, and outside-lease media decode APIs.

### 5.4 Modified Server, Public JS/CSS, Admin & Test Files
- [`app.rs`](../../cms/crates/opendash-server/src/app.rs), [`media.rs`](../../cms/crates/opendash-server/src/routes/api_v1/media.rs), [`mcp_http/mod.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/mod.rs) — Route-level `12 MiB` media upload override above `64 KiB` outer layer and `/mcp` `12 MiB` limit with `4 MiB` early non-media guard.
- [`render_entry_response_with_cache.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs), [`enqueued_for_route.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs), [`public_content/types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs), [`taxonomy_render.rs`](../../cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs), [`storefront_labels.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_labels.rs), [`public_storefront.rs`](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs), [`storefront_render.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_render.rs), [`storefront_taxonomy.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs), [`storefront_context.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_context.rs), [`storefront_document.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_document.rs), [`shop_builder_render.rs`](../../cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs), [`storefront_catalog.rs`](../../cms/crates/opendash-server/src/routes/commerce/storefront_catalog.rs) — Localized breadcrumbs across routes & all 8 `StorefrontRoute` trails, `COMMERCE_CSS_MARKER` replacement/cleanup, and `taxonomy-product_cat` hydration.
- [`routes/content.rs`](../../cms/crates/opendash-server/src/routes/content.rs), [`theme_layout.rs`](../../cms/crates/opendash-server/src/routes/extensions/theme_layout.rs), [`routes/settings.rs`](../../cms/crates/opendash-server/src/routes/settings.rs), [`api_v1/blueprint.rs`](../../cms/crates/opendash-server/src/routes/api_v1/blueprint.rs), [`operations/blueprint.rs`](../../cms/crates/opendash-server/src/routes/operations/blueprint.rs), [`tools_design.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs), [`entry_metadata_patch.rs`](../../cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/entry_metadata_patch.rs) — Strip `COMMERCE_CSS_MARKER`, align permalink validation helpers, and narrow `MutationLease` outside `dry_run` & media decoding.
- [`search-form/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/search-form/block.json), [`contact-form/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json) — Built-in block schema definitions.
- [`opendash-blocks.js`](../../cms/admin/src/public-blocks/opendash-blocks.js), [`tailwind-public.css`](../../cms/admin/src/tailwind-public.css), [`validation.ts`](../../cms/admin/src/builder/document/validation.ts), [`test-public-blocks-js.mjs`](../../cms/admin/scripts/test-public-blocks-js.mjs), and rebuilt [`opendash-blocks.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-blocks.js) & [`opendash-tailwind.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css) — Public runtime module, `.od-prose` defaults, client builder validation (`form_slug`), and unit tests.
- [`suite_02.rs`](../../cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs), [`ops.rs`](../../cms/crates/opendash-server/tests/ops.rs), [`theme.rs`](../../cms/crates/opendash-server/tests/theme.rs), [`site_media_seo.rs`](../../cms/crates/opendash-server/tests/site_media_seo.rs), [`storefront_and_blocks.rs`](../../cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs) — Automated tests covering S01–S06 acceptance criteria (running sequentially where modifying shared contracts/fixtures).

---

### Verification Plan

| Verification Check | Coverage | When Run |
| --- | --- | --- |
| `python cms/scripts/check-plans.py` ; `git diff --check` | Design links, SITEMAP registration, EGM slice formatting, whitespace | Before Draft commit & before PR |
| `npm --prefix cms/admin run build:public-css` ; `npm --prefix cms/admin run build:public-js` ; `node cms/admin/scripts/test-public-blocks-js.mjs` | `.od-prose` CSS rebuild, `menu.js` bundle & `<dialog>` `Escape` tests | After S03 & S05 changes |
| `npm --prefix cms/admin run typecheck` | Admin builder `validation.ts` (`form_slug` & part contexts) | After S04 & S03 changes |
| `cargo test --workspace` (plus targeted HTTP limit, cascade, `taxonomy-product_cat`, blueprint cycle/lease & `SchemaWrite` scope tests) | Full workspace Rust correctness, zero DB schema regressions | After every slice and final integration |

### Key Risks & Mitigations
- **Axum layer precedence risk:** Wrapping the entire router in `DefaultBodyLimit::max(MAX_ZIP_BYTES)` could silently shadow inner route limits depending on Axum router/layer nesting order; mitigated by separating `get` vs `post` on `/api/v1/media` with explicit HTTP `> 64 KiB` / `<= 12 MiB` / `> 12 MiB` integration tests in `site_media_seo.rs`.
- **Blueprint cyclic transaction invariants:** Two-stage stubbing inside `apply_blueprint_tx` could leave `'draft'` rows or fail uniqueness checks if aborted or if `Upsert` overwrites partial state; mitigated by SQLite transaction atomicity, existing-row ID lookup without mutation in Stage 1, and running `builder_preflight::validate(..., final_check = true)` in Stage 2 before commit.
- **`COMMERCE_CSS_MARKER` leakage risk:** Any new HTML response path bypassing `finalize_document_commerce_shell` could leak `<!--OD_COMMERCE_CSS_SLOT-->` or allow user template spoofing; mitigated by `css_trust.rs` rejection + shared internal-marker cleanup across public, preview, content, and theme-layout routes.
