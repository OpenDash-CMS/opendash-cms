# Studio Theme Authoring Polish: Storefront Chrome Parity, Blueprint Mode-Switch Guard, Variant Pricing & Core Tabs (`theme-feedback-studio-polish`)

- **Document ID:** `theme-feedback-studio-polish`
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-18: "duyệt")
- **Author:** Orion
- **Date:** 2026-12-18
- **Baseline:** `origin/main` @ `3f7f2bc4`
- **Migration:** None (`0` SQL migrations · `0` new dependencies)
- **Feature branch:** `feat/theme-feedback-studio-polish`
- **Goldfish Review:** Round 1 (`egm-structural` + `egm-codebase-details` · 2026-12-18 · baseline `3f7f2bc4`) — `2` Blockers, `5` Majors, `5` Minors, `3` Nits resolved in spec (removed `justify-center`/`justify-end` utility collision in `core/tabs` so `@layer components` `safe center`/`safe flex-end` applies cleanly, guarded `builder_preflight` `prev` helper with `contains_blocks(old)` extracted into `entries.rs` for `< 600` LOC budget, corrected `render_public_builder.rs`, `upsert_product_commerce_in_tx`, `quick_update_variant` & `url_policy` citations, unified `resolve_theme_root_menus_by_key_for_path` through `inspect_theme_root_in_tx`, removed `L286` literal `check-plans` placeholder tokens, preserved flash-sale `discount_percent`, and added non-overwrite guard on `editor` mode startup cleanup).
- **Predecessors:** [Theme Feedback Master Plan](theme-feedback-master-plan.md), [Theme Feedback Wave 1](theme-feedback-wave1.md), [Theme Feedback Wave 2](theme-feedback-wave2.md), [Theme Feedback Wave 3](theme-feedback-wave3.md)

---

## Overview

Auditing all 31 projects in the external Theme Studio workspace against `origin/main` (`3f7f2bc4`) isolated **four concrete platform bugs and authoring gaps** that remain open after Waves 1–3, `theme-feedback-fixes`, `theme-feedback-post-wave1`, and `commerce-readable-media-urls`:

1. **Storefront `/shop` drops `site_logo`, `date_format`/`time_format`, and Commerce/Extension root templates drop `menus_by_key` (`S01`):** Public `/shop` (`archive-product.html` / builder shop root) renders without `<span class="od-brand-logo">` because `render_public_commerce_shop_root` hardcodes `site_logo: None`, ignores `state.date_format` / `state.time_format`, and passes an empty `menus_by_key` map. Likewise, non-shop Commerce transaction routes (`/cart`, `/checkout`, `/account`, `/orders/lookup`) and plugin extension routes pass `empty_menus` for `menus_by_key`, leaving Footer/part `core/menu` blocks configured with `source_mode: "menu"` (`menu_key`) empty.
2. **Switching an entry from `builder_blocks` to `fields.body` via `blueprint/apply` can lose RichText content on restart (`S02`):** Non-`pattern` entries store unified comment-serialized blocks in `content_entries.values_json["body"]` and leave `entry_builder_documents` empty. However, `storage/blueprint/entries.rs` writes `entry_builder_documents` rows for non-`pattern` `builder_blocks` entries and omits `DELETE FROM entry_builder_documents` when a later `upsert` switches to `fields.body`. On the next restart, `migrate_demo_entry_builder_docs_on_startup` overwrites `values_json["body"]` with the stale Builder comment block while leaving `content_mode = "editor"`.
3. **Multi-variant distinct prices cross-pair `compare_at_minor` & inflate `discount_percent` (`S02`):** `products.rs`, `product_ops.rs`, `flash_sale_hydrate.rs`, `storefront.rs`, and `storefront_enrich.rs` compute `price_min_minor = MIN(price_minor)` and `compare_at_min_minor = MIN(compare_at_minor)` independently across variants, then compute `discount_percent` from those unrelated minimums and print a single `<del>` price beside a `min – max` price range on catalog/related/wishlist/batch product cards.
4. **`core/tabs` CSS specificity, active pill radius, inactive `[role="tabpanel"]` box leakage, and tablist alignment/wrapping (`S03`):** `tailwind-public.css` places `.od-tabs-*` rules unlayered after `@layer components`, merges `.od-tabs-pills` active radius with `.od-tabs-boxed` (`0.5rem`), leaves inactive `[role="tabpanel"][hidden="until-found"]` layout boxes visible via `content-visibility: hidden` alone, and lacks `tab_align` / `tab_wrap` schema options on `core/tabs`, clipping centered mobile pill bars.

All four fixes require **zero** SQLite schema migrations, **zero** new dependencies, and **zero** `.pot`/`.po` string additions.

---

## The Problem

Inspecting `origin/main` (`3f7f2bc4`) directly:

1. **Storefront Chrome omissions (`commerce_shop_template.rs`, `storefront_render.rs`, `theme_layout.rs`, `surface_inspection.rs`):**
   - [`commerce_shop_template.rs#L338-L381`](../../cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs#L338-L381) (`render_public_commerce_shop_root`) receives `site_opts: &BTreeMap<String, Value>` (`L188`) and loads `state` (`L224`, carrying `state.date_format` and `state.time_format`), yet hardcodes `menus_by_key = BTreeMap::new()` (`L358`), `site_logo: None` (`L361`), and leaves `date_format`/`time_format` defaulted in `RenderFormattingConfig` (`L338-L344`). Consequently, [`render_site_brand`](../../cms/crates/opendash-engine/src/page/blocks_chrome_menu.rs#L84) receives `td.site_logo == None` on `/shop` and falls back to `<span class="od-brand-title">`.
   - [`storefront_render.rs#L34-L44`](../../cms/crates/opendash-server/src/routes/commerce/storefront_render.rs#L34-L44) and [`theme_layout.rs#L213,L264`](../../cms/crates/opendash-server/src/routes/extensions/theme_layout.rs#L213) already pass `site_logo`, but pass `empty_menus` for `menus_by_key`. Meanwhile [`TemplateRenderData`](../../cms/crates/opendash-engine/src/content_render/template_types.rs) only resolves `core/menu` with `source_mode == "menu"` via `td.menus_by_key` ([`blocks_chrome_menu.rs#L221-L223`](../../cms/crates/opendash-engine/src/page/blocks_chrome_menu.rs#L221-L223)), populated elsewhere by `SurfaceScanAcc.requested_menu_keys` ([`surface_inspection.rs#L155-L180`](../../cms/crates/opendash-engine/src/storage/overrides/surface_inspection.rs#L155-L180)).
   - Note also [`render_public_builder.rs#L489-L493`](../../cms/crates/opendash-engine/src/storage/overrides/resolve_2axis/render_public_builder.rs#L489-L493) already populates `date_format` / `time_format` from `state` inside `RenderFormattingConfig`, whereas `/shop` does not forward `state.date_format` / `state.time_format` (`default_shop` `core/text` or dynamic parts formatting dates fall back to defaults).

2. **Blueprint mode-switch orphan rows (`blueprint/entries.rs`, `blueprint/builder_preflight.rs`, `builder/mutations_and_save.rs`):**
   - [`mutate_entry_builder.rs#L225-L326`](../../cms/crates/opendash-engine/src/storage/builder/read_and_preview/mutate_entry_builder.rs#L225-L326) and [`entry_builder_snapshot.rs#L66-L102`](../../cms/crates/opendash-engine/src/storage/builder/read_and_preview/entry_builder_snapshot.rs#L66-L102) keep `entry_builder_documents` strictly for `content_type_key == "pattern"`; non-`pattern` entries persist unified block comments inside `content_entries.values_json["body"]` and keep `entry_builder_documents` empty (`cpt_builder_capabilities.rs#L319-L321`).
   - [`storage/blueprint/entries.rs#L177-L255`](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs#L177-L255) instead inserts `entry_builder_documents` for every entry (`L243-L251`), skips `version = version + 1` and `updated_at` when updating existing rows (`L178-L183`), and performs zero cleanup when a later `upsert` omits `builder_blocks` (`resolved_doc == None`). On restart, [`migrate_demo_entry_builder_docs_on_startup`](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs#L344-L407) sees `!existing_has_blocks` (`L365`) and overwrites `values_json["body"]` with the obsolete `entry_builder_documents` payload even when `content_mode == "editor"`.
   - Meanwhile [`builder_preflight.rs#L433-L435`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs#L433-L435) executes an extra `SELECT b.document_json` query when building `prev`, ignoring the live `old` comment body already loaded in `prior.0` (`L332-L339`). Note `builder_preflight.rs` is `599` LOC (`1` line below the `600`-LOC cap enforced by [`check-standards.py`](../../cms/scripts/check-standards.py)).

3. **Multi-variant `compare_at_minor` & `discount_percent` distortion (`products.rs`, `product_ops.rs`, `storefront.rs`, `storefront_enrich.rs`, `flash_sale_hydrate.rs`):**
   - [`products.rs#L408-L425`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs#L408-L425) and [`product_ops.rs#L483-L503`](../../cms/crates/opendash-engine/src/storage/commerce/product_ops.rs#L483-L503) set `compare_at_min_minor = MIN(compare_at_minor)` independently of `price_min_minor = MIN(price_minor)`.
   - [`storefront_enrich.rs#L99-L122,L209-L212,L302`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs#L99-L122) and [`flash_sale_hydrate.rs#L136-L178,L277-L323`](../../cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs#L136-L178) reuse `eff_min` and `cmp_eff = MIN(compare_at)` across unrelated variants, and call `compute_discount_percent(eff_min, cmp_eff)`. When Variant A costs `100,000` (no `compare_at`) and Variant B costs `200,000` (discounted from `250,000`), CMS emits `compare_at_formatted = "250.000 đ"` (`<del>`) next to `"100.000 đ – 200.000 đ"` and computes `(250_000 - 100_000) / 250_000 = 60%` instead of Variant B's true `20%` discount; worse, if Variant B costs `150,000` (`compare_at = 180,000`) while Variant A is undiscounted at `100,000` (`"100.000 đ – 150.000 đ"` vs `<del>180.000 đ</del>`) or `compare_at_minor < price_max_minor` (e.g., Variant A `100k -> 120k`, Variant B `200k` no compare_at), `<del>120k</del>` sits below `max_price 200k`.

4. **`core/tabs` styling & responsive alignment (`tailwind-public.css`, `blocks_interactive.rs`, `tabs/block.json`, `core-catalog.json`):**
   - [`tailwind-public.css#L223-L253`](../../cms/admin/src/tailwind-public.css#L223-L253) sits outside `@layer components` (`L180`), merges `.od-tabs-pills .od-tab[aria-selected="true"]` with `.od-tabs-boxed` (`border-radius: 0.5rem`), and styles `.od-tab-panel[hidden="until-found"]` with `content-visibility: hidden` only (leaving box padding/border/grid height from theme CSS visible on inactive panels).
   - [`tabs/block.json#L64-L105`](../../cms/crates/opendash-server/src/builtin_blocks/tabs/block.json#L64-L105) and [`render_tabs`](../../cms/crates/opendash-engine/src/page/blocks_interactive.rs#L225-L251) lack `tab_align` (`left` / `center` / `right`) and `tab_wrap` (`boolean`) options, forcing theme stylesheets to override `flex-nowrap` and `justify-content: center` (which overflows left edge without `safe center`).

---

## Goals

- **G1 (`S01` — Storefront Chrome & Menu Parity):** `/shop` (`render_public_commerce_shop_root`) passes hydrated `site_logo`, `menus_by_key`, and `state.date_format`/`state.time_format`; Commerce transaction routes (`/cart`, `/checkout`, `/account`, `/orders/lookup`, `/order-received`, `/wishlist`, etc.) and extension theme-layout routes populate `menus_by_key` for every `core/menu` (`source_mode: "menu"`) in active template/override/part surfaces without putting SQL in `routes/`.
- **G2 (`S02` — Safe Blueprint Mode Switching):** Blueprint `entries` upserts store non-`pattern` builder blocks strictly in `values_json["body"]`, clean up any `entry_builder_documents` rows when upserting `entries` (always for non-`pattern` entries and whenever switching any entry to `fields.body`), bump entry `version` and `updated_at` on updates, derive `prev` cleanly without an extra SQL query, and keep `migrate_demo_entry_builder_docs_on_startup` non-destructive when `content_mode == "editor"`.
- **G3 (`S02` — Accurate Multi-Variant Pricing & Discount Summaries):** Whenever a product has distinct variant effective prices (`price_min_minor < price_max_minor`), summary card projections (`ProductSummaryView`, `commerce_product_meta.compare_at_min_minor`, and `ProductView` summary fields) omit the ambiguous scalar `compare_at_min_minor` / `compare_at_formatted` while keeping each individual `ProductVariantView`'s `compare_at_minor` / `compare_at_formatted` intact on PDP/Quick View, and compute `discount_percent` strictly as the maximum per-variant valid discount (`compare_at > price > 0`) rather than cross-pairing `MIN(price)` and `MIN(compare_at)`.
- **G4 (`S03` — Clean `core/tabs` Defaults & Controls):** Move `.od-tabs-*` defaults inside `@layer components` via zero-specificity `:where(...)`, separate `:where(.od-tabs-pills) :where(.od-tab)` (`border-radius: 9999px`) from `:where(.od-tabs-boxed)` (`0.5rem`), collapse inactive `.od-tab-panel[hidden]` / `[hidden="until-found"]` layout boxes cleanly, add `tab_align` + `tab_wrap` to `core/tabs` using existing `cms/l10n` keys, and regenerate `opendash-tailwind.css`, `opendash-tailwind-runtime.js`, `core-catalog.json`, and `studio-block-consumers.json`.
- **G5 (Contracts & Hygiene):** Zero SQL migrations, zero new dependencies, zero `.pot`/`.po` edits, all SQL strictly in `storage/`, all non-baseline `.rs`/`.ts`/`.tsx` files `<= 600` LOC, and `check-studio-blocks.py --check` green (`100` core blocks).

---

## Non-Goals

- **No `core/post-comments` block or comment table:** Remains excluded per [Theme Feedback Master Plan](theme-feedback-master-plan.md).
- **No database schema changes or migrations:** Existing stored `entry_builder_documents` and `commerce_product_meta` rows reconcile safely on read/startup/upsert without altering tables.
- **No removal of per-variant `compare_at_minor` / `compare_at_formatted` on PDP or Quick View:** Only the ambiguous single summary `compare_at` next to a `min – max` price range is suppressed when variants have unequal prices; equal-price multi-variant products (`price_min_minor == price_max_minor`) retain `compare_at_min_minor` and `compare_at_formatted`.
- **No `tabs.js` markup behavior break or CSS class removal:** `hidden="until-found"` and `data-od-tabs-root` / `[role="tab"]` / `[role="tabpanel"]` attributes stay identical; `tab_align: "left"` + `tab_wrap: false` preserve exact default `render_tabs` HTML classes.

---

## Critical User Journeys (CUJs)

### CUJ-1: Storefront Logo, Date Formatting & Custom Footer Menus Across Commerce Routes (`S01`)
- **Given** a site enables Commerce, configures a global `site_logo`, sets a custom `date_format`, and binds a Footer `core/menu` (`source_mode: "menu"`, `menu_key: "footer-links"`).
- **When** a customer visits `/shop`, `/cart`, `/checkout`, `/orders/lookup`, or `/account`.
- **Then** every page renders `<span class="od-brand-logo">` on `core/site-brand` and renders all `footer-links` menu items inside `core/menu`.

### CUJ-2: Blueprint Switches Entry From `builder_blocks` to `fields.body` Without Loss After Restart (`S02`)
- **Given** an entry (`post` or `page`) is first seeded via `blueprint/apply` with `builder_blocks` (or has an obsolete row in `entry_builder_documents`), and is later updated via `blueprint/apply` (`upsert`) to plain RichText `fields.body` (`content_mode = "editor"`).
- **When** the server runs `migrate_demo_entry_builder_docs_on_startup` on restart and serves the public entry route.
- **Then** `entry_builder_documents` contains no stale row for that entry, `values_json["body"]` retains the updated RichText content across restarts, and legacy `content_mode = "editor"` entries with stale `entry_builder_documents` rows never get overwritten.

### CUJ-3: Variable Product With Distinct Variant Prices Shows Accurate Discount Badge & Clean Card Price (`S02`)
- **Given** a variable product has Variant A priced at `100,000` (undiscounted) and Variant B priced at `200,000` with `compare_at_minor = 250,000` (a `20%` discount).
- **When** rendered in `core/product-list` (`/shop`, search, wishlist, related, Flash Sale, and `/api/public/commerce/products/{id}`).
- **Then** the card renders the range `"100.000 ₫ – 200.000 ₫"`, suppresses the ambiguous scalar `<del>` (`compare_at_min_minor == None`, `compare_at_formatted == None`), reports `discount_percent == 20` (not `60%`), and PDP/Quick View (`ProductView.variants`) continues showing `compare_at_formatted = "250.000 ₫"` when Variant B is selected.

### CUJ-4: Centered Wrapping Pill Tabs Without Hidden Box Leakage (`S03`)
- **Given** a page embeds `core/tabs` with `style: "pills"`, `tab_align: "center"`, `tab_wrap: true`, and theme CSS adding padding/border/grid styling to `[role="tabpanel"]`.
- **When** rendered on desktop and `390px` mobile.
- **Then** the active pill preserves `9999px` rounded pill geometry (or theme overrides apply cleanly without `!important`), tabs wrap symmetrically without left-edge overflow (`justify-content: safe center`), and inactive `[role="tabpanel"]` panels occupy `0px` height with zero border/padding ghosts while keeping `hidden="until-found"` find-in-page support.

---

## Technical Plan (Architecture)

### 1. Storefront Chrome & `menus_by_key` Parity (`S01`)

1. **Shared root-surface `menus_by_key` lookup in [`surface_inspection.rs`](../../cms/crates/opendash-engine/src/storage/overrides/surface_inspection.rs):**
   - Extract `inspect_theme_root_parts_in_tx(tx, target_key, shell_source, active, url_policy, schemas, acc)` (wrapping lines `L246-L265` of `surface_inspection.rs`) and add:
     - `pub(in crate::storage) async fn resolve_scanned_menu_keys_in_tx(conn: &mut SqliteConnection, acc: &SurfaceScanAcc, route_path: Option<&str>, locale: &str, existing_slot_count: usize) -> ApiResult<BTreeMap<String, crate::storage::menu::MenuViewModel>>`
     - `pub async fn resolve_theme_root_menus_by_key_for_path(db: &SqlitePool, target_key: &str, source: &str, active: Option<&ActiveTheme>, route_path: Option<&str>, locale: Option<&str>, existing_slot_count: usize) -> ApiResult<BTreeMap<String, crate::storage::menu::MenuViewModel>>`
   - `resolve_theme_root_menus_by_key_for_path` accepts the full root template `source` (`page`/`index` from `active.templates`), runs `inspect_theme_root_in_tx` inside a DB transaction (using `active_theme_url_policy_in_conn`, `load_unified_block_catalog_in_conn`, and `overlay_preview_theme_catalog`, so both active DB `template_overrides` on the root region, `<!-- od:layout -->` blocks, and nested `core/template-part` / `od_part(...)` chains are inspected), and returns an empty `BTreeMap` immediately if `active` is `None` or `acc.requested_menu_keys` is empty without hitting `site_menus`.
2. **Fix [`commerce_shop_template.rs#L324-L382`](../../cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs#L324-L382):**
   - Populate `date_format: state.date_format.clone()` and `time_format: state.time_format.clone()` on `fmt_cfg`.
   - After loading `url_policy` (`L324-L326`) and before `tx.commit()` (`L382`), inspect `doc_ref` (via `inspect_db_document_surfaces_in_tx`) and `shell_source` parts (via `inspect_theme_root_parts_in_tx`), then resolve `menus_by_key = resolve_scanned_menu_keys_in_tx(&mut tx, &scan_acc, Some(shop_path), &effective_locale, menus.len()).await?`.
   - Hydrate `let site_logo = site_opts.get("site_logo").and_then(crate::content_render::HydratedMedia::from_value);` and pass `site_logo: site_logo.as_ref()` + `menus_by_key: &menus_by_key` to `TemplateRenderData` (matching `public_content/template_data.rs` + `TemplateQueryBridge` merged menu map if needed).
3. **Wire `menus_by_key` into Commerce & Extension root wrappers:**
   - [`storefront_render.rs#L34-L60`](../../cms/crates/opendash-server/src/routes/commerce/storefront_render.rs#L34-L60): call `overrides::resolve_theme_root_menus_by_key_for_path(db, root_key, page_src, Some(act), Some(canonical_path), Some(resolved_locale), menus.len()).await?` and pass `&menus_by_key` instead of `&empty_menus`.
   - [`theme_layout.rs#L211-L265`](../../cms/crates/opendash-server/src/routes/extensions/theme_layout.rs#L211-L265): call `overrides::resolve_theme_root_menus_by_key_for_path(db, "page", source, Some(active), None, Some(&resolved_locale), menus.len()).await.unwrap_or_default()` and pass `&menus_by_key` instead of `&empty_menus`.

### 2. Blueprint Mode-Switch Guard & Variant Pricing Accuracy (`S02`)

1. **Blueprint & startup migration consistency:**
   - [`storage/blueprint/entries.rs#L176-L255`](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs#L176-L255):
     - On `UPDATE content_entries` (`L178-L183`), add `version = version + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')` so cached ETags, template snapshots, and optimistic CAS callers observe updated versions.
     - After hydrating `fields` (`L225-L240`), retain `let allow_builder_refs = effective.as_ref().is_some_and(crate::storage::builder::body_allows_public_refs);`.
     - Replace `L242-L255` with clean ownership semantics:
       - Always remove stale `entry_builder_documents` when `entry.content_type != "pattern"` OR `resolved_doc.is_none()` (`DELETE FROM entry_builder_documents WHERE entry_id = ?`).
       - Only upsert `entry_builder_documents` when `entry.content_type == "pattern"` and `resolved_doc` is `Some((doc, doc_json))`.
       - Call `replace_entry_builder_refs(tx, entry_id, ref_doc)` where `ref_doc` is `Some(&doc)` only if `resolved_doc` is `Some((ref doc, _))` AND (`entry.content_type == "pattern" || allow_builder_refs`), otherwise `None`.
     - Export a compact helper `pub(super) fn previous_builder_doc_from_prior(content_type: &str, prior: Option<&(Option<String>, Option<String>)>) -> Option<BuilderDocument>` in `entries.rs`: for `"pattern"`, deserialize `prior.1` (`b.document_json`); for non-`"pattern"`, check `old` (`prior.0`) with `opendash_core::builder_blocks::contains_blocks(old)` first (because `parse_blocks_to_builder_document` returns `Ok` with `had_freeform_wrap: true` even on plain RichText HTML without markers) and call `parse_blocks_to_builder_document(old).ok().map(|p| p.document)`, falling back to `prior.1` only when `!contains_blocks(old)`.
   - [`storage/blueprint/builder_preflight.rs#L433-L435`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs#L433-L435): replace the 3-line `sqlx::query_scalar` lookup with a 1-line call `let prev = entries::previous_builder_doc_from_prior(&e.content_type, prior.as_ref());` (reusing `prior` already loaded at `L332-L339`, saving 2 lines so `builder_preflight.rs` drops from `599` to `<= 597` LOC `< 600` cap).
   - [`storage/builder/mutations_and_save.rs#L344-L407`](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs#L344-L407): extend `migrate_demo_entry_builder_docs_on_startup` query to select `e.content_mode`. When `!existing_has_blocks`, `content_mode == "editor"`, and `values["body"]` is present as a string (non-empty HTML/markdown or intentionally cleared `""`), treat the entry as intentionally in RichText/Editor mode (skip overwriting `values_json["body"]`, keep `synced_doc = None`, delete the orphaned `entry_builder_documents` row, clear `replace_entry_builder_refs(..., None)`, and sync FTS). Legacy rows without a `body` key (e.g. `values_json = "{}"`) or with `content_mode != "editor"` still backfill from `entry_builder_documents`.

2. **Accurate per-variant discount & `compare_at` aggregation:**
   - Add pure helper in [`storefront_enrich.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs):
     - `pub(super) struct VariantPriceAggregate { pub price_min_minor: i64, pub price_max_minor: i64, pub compare_at_min_minor: Option<i64>, pub discount_percent: Option<i64> }`
     - `pub(super) fn summarize_variant_pricing<I>(variants: I) -> VariantPriceAggregate where I: IntoIterator<Item = (i64, Option<i64>)>`
     - Logic:
       - Scan `(price_minor, compare_at_minor)` once: `price_min`, `price_max`, `uniform_cmp_min` = min valid `cmp` (`cmp > price && price > 0`), `max_discount` = max of `compute_discount_percent(price, cmp)`.
       - If empty: `(0, 0, None, None)`.
       - If `price_min == price_max`: `compare_at_min_minor = uniform_cmp_min`, `discount_percent = compute_discount_percent(price_min, uniform_cmp_min)`.
       - If `price_min < price_max`: `compare_at_min_minor = None`, `discount_percent = max_discount`.
   - Call sites & LOC discipline:
     - [`products.rs#L408-L425`](../../cms/crates/opendash-engine/src/storage/commerce/products.rs#L408-L425) (`upsert_product_commerce_in_tx`): `compare_at_min_minor` stored in `commerce_product_meta` is `None` when `price_min_minor < price_max_minor`, else `clean.variants.iter().filter_map(|v| v.compare_at_minor.filter(|&c| c > v.price_minor && v.price_minor > 0)).min()`.
     - [`product_ops.rs#L483-L503`](../../cms/crates/opendash-engine/src/storage/commerce/product_ops.rs#L483-L503) (`quick_update_variant`): select aggregate with `CASE WHEN MIN(price_minor) = MAX(price_minor) THEN MIN(CASE WHEN compare_at_minor IS NOT NULL AND compare_at_minor > price_minor AND price_minor > 0 THEN compare_at_minor END) ELSE NULL END AS cmin`.
     - [`storefront_enrich.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs):
       - `map_product_summary_row` (`L99-L122`): compute `valid_cmp = cmp.filter(|_| pmin == pmax).filter(|&c| c > pmin && pmin > 0)` and derive `compare_at_min_minor`, `compare_at_formatted`, and `discount_percent` (`L119-L121`) strictly from `valid_cmp`.
       - `enrich_product_summaries_in_conn` (`L200-L213`): run Flash Sale enrichment first and **remove** the unconditional post-loop overwrite at `L209-L212` (`compute_discount_percent(item.price_min_minor, item.compare_at_min_minor)`), which would erase multi-price Flash Sale `discount_percent`. For remaining summaries where `summary.active_flash_sale.is_none()` and (`summary.variant_count > 1 || summary.price_min_minor != summary.price_max_minor`), batch-fetch `(entry_id, price_minor, compare_at_minor)` from `commerce_variants` in a single `json_each` query and, whenever `variants_by_entry.get(&summary.entry_id)` is non-empty, update `price_min_minor`, `price_max_minor`, `price_formatted`, `compare_at_min_minor`, `compare_at_formatted`, and `discount_percent` via `summarize_variant_pricing` (zero extra queries when `variant_count <= 1`, and safe fallback if `commerce_variants` is empty).
       - `enrich_product_view_reviews_in_conn` (`L302`): replace naive `compute_discount_percent(pv.price_min_minor, pv.compare_at_min_minor)` with `summarize_variant_pricing(pv.variants.iter().map(|v| (v.price_minor, v.compare_at_minor))).discount_percent` when `!pv.variants.is_empty()`.
     - [`storefront.rs#L377-L428`](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs#L377-L428) (`get_product_view_for_entry_in_conn`): compute `(pmin, pmax, cmp_opt, discount_pct)` from `variants` using `summarize_variant_pricing` (falling back to row columns only if `variants` is empty). Note `storefront.rs` is `485` LOC (safe below `600`).
     - [`flash_sale_hydrate.rs`](../../cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs) (`508` LOC): both `roll_up_product_flash_sale` (`L136-L178`) and `apply_flash_sales_to_summaries_in_conn` (`L284-L323`) compute variant-level `(eff_price, effective_cmp)` pairs per variant (where a variant discounted by Flash Sale keeps `v_cmp = cmp.map(|c| c.max(price)).or(Some(price))`, or `None` if `eff == price` and `cmp` invalid), pass those pairs through `summarize_variant_pricing`, and set `compare_at_min_minor`, `compare_at_formatted`, and `discount_percent` consistently. Zero negative `compare_at < price_min` or `60%` false-discounts on mixed Flash Sale / multi-price products.

### 3. `core/tabs` CSS Layering, Hidden Panel Collapse & Schema Controls (`S03`)

1. **Schema additions in [`builtin_blocks/tabs/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/tabs/block.json):**
   - Append two top-level Style controls after `style`:
     - `tab_align`: `{"type":"radio_buttons","key":"tab_align","label":"Alignment","options":[{"value":"left","label":"Left"},{"value":"center","label":"Center"},{"value":"right","label":"Right"}],"default":"left"}`
     - `tab_wrap`: `{"type":"boolean","key":"tab_wrap","label":"Wrap","default":false}`
   - Reuses existing `Alignment`, `Left`, `Center`, `Right`, `Wrap` msgids already present in `cms/l10n/opendash.pot` and `cms/l10n/vi.po` (`0` `.pot`/`.po` edits).
2. **Renderer update in [`blocks_interactive.rs#L225-L251`](../../cms/crates/opendash-engine/src/page/blocks_interactive.rs#L225-L251):**
   - Read `tab_align = match str_prop(&node.props, "tab_align", "left") { s @ ("center" | "right") => s, _ => "left" }` and `tab_wrap = bool_prop(&node.props, "tab_wrap", false)`.
   - Construct `.od-tablist` classes in exact token order (`flex` -> `wrap` -> `style gap/chrome` -> `align`) so default `tab_align == "left"` + `!tab_wrap` produces byte-identical strings to `origin/main`:
     - `wrap_cls` = `if tab_wrap { "flex-wrap" } else { "flex-nowrap" }`
     - `overflow_cls` = `if tab_wrap { "" } else { " overflow-x-auto" }`
     - `"pills"` => `format!("od-tablist flex {wrap_cls} gap-2{overflow_cls} pb-2{align_suffix}")` (default: `"od-tablist flex flex-nowrap gap-2 overflow-x-auto pb-2"`)
     - `"boxed"` => `format!("od-tablist flex {wrap_cls} gap-1{overflow_cls} rounded-xl border border-od-border bg-od-surface-alt p-1{align_suffix}")` (default: `"od-tablist flex flex-nowrap gap-1 overflow-x-auto rounded-xl border border-od-border bg-od-surface-alt p-1"`)
     - `_` => `format!("od-tablist flex {wrap_cls}{overflow_cls} border-b border-od-border{align_suffix}")` (default: `"od-tablist flex flex-nowrap overflow-x-auto border-b border-od-border"`)
   - Alignment suffix: emit **only** `" od-tablist-center"` (`"center"`) or `" od-tablist-end"` (`"right"`), never Tailwind utility `justify-center` / `justify-end` (which live in `@layer utilities` and would override `@layer components` `safe center` / `safe flex-end`).
3. **Layered low-specificity CSS & collapsed hidden panels in [`tailwind-public.css`](../../cms/admin/src/tailwind-public.css):**
   - Move `.od-tab*` rules (`L223-L252`) inside `@layer components` using zero-specificity `:where(...)` wrappers for defaults so theme CSS wins cleanly at `(0,1,0)`:
     - `:where(.od-tablist-center) { justify-content: center; justify-content: safe center; }`
     - `:where(.od-tablist-end) { justify-content: flex-end; justify-content: safe flex-end; }`
     - `:where(.od-tab[aria-selected="true"]) { color: var(--od-token-color-primary); }`
     - `:where(.od-tabs-underline) :where(.od-tab[aria-selected="true"])::after { content: ""; position: absolute; inset-inline: 0; inset-block-end: -1px; border-block-end: 2px solid var(--od-token-color-primary); }`
     - `:where(.od-tabs-pills) :where(.od-tab) { border-radius: 9999px; }`
     - `:where(.od-tabs-boxed) :where(.od-tab) { border-radius: 0.5rem; }`
     - `:where(.od-tabs-pills) :where(.od-tab[aria-selected="true"]), :where(.od-tabs-boxed) :where(.od-tab[aria-selected="true"]) { background-color: var(--od-token-color-primary); color: var(--od-token-color-primary-text, #ffffff); }`
     - `:where(.od-tab):focus-visible { outline: 2px solid var(--od-token-color-primary); outline-offset: 2px; }`
     - `:where(.od-tab-panel) { padding: 0; border: 0; margin: 0; background: transparent; }`
   - Keep inactive panel collapse rules explicit so theme `[role="tabpanel"] { display: grid; padding: 24px; border: 1px solid ...; }` cannot leave phantom empty boxes on inactive tabs:
     - `.od-tab-panel[hidden]:not([hidden="until-found"]) { display: none !important; }`
     - `.od-tab-panel[hidden="until-found"] { content-visibility: hidden; display: block !important; height: 0 !important; min-height: 0 !important; overflow: hidden !important; padding: 0 !important; border: 0 !important; margin: 0 !important; }`
4. **Asset & Contract Regeneration:**
   - Run `cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --write` to update [`cms/contracts/core-catalog.json`](../../cms/contracts/core-catalog.json).
   - Update [`cms/scripts/fixtures/studio-block-consumers.json`](../../cms/scripts/fixtures/studio-block-consumers.json) (`catalog_sha256` and `core/tabs.field_consumers` for `"tab_align"` and `"tab_wrap"` pointing to `blocks_interactive.rs` -> `render_tabs`).
   - Run `npm --prefix cms/admin run build:public-tailwind` and `npm --prefix cms/admin run build:public-tailwind-runtime` to sync [`opendash-tailwind.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css) and [`opendash-tailwind-runtime.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js).

---

## Alternatives Considered

1. **Concatenating compare-at price ranges (`"<del>120k – 180k</del>"`) on multi-variant cards vs suppressing scalar `<del>` when `price_min_minor < price_max_minor`:**
   - *Rejected:* When only one variant is discounted (or when discount ratios differ by size/capacity), printing two ranges (`100k – 200k` alongside `120k – 250k`) clutters compact e-commerce cards and breaks fixed `compare_at_formatted` string contracts expecting a single formatted money value or `null`. Suppressing the card-level scalar `<del>` when `price_min_minor < price_max_minor` while preserving `discount_percent` (`max` valid variant discount) and per-variant `compare_at_formatted` on PDP/Quick View is clean, honest, and 100% backward-compatible with `ProductSummaryView` types.
2. **Changing `core/tabs` JS (`tabs.js`) from `hidden="until-found"` to boolean `hidden` (`display: none`) vs CSS collapsing `hidden="until-found"`:**
   - *Rejected:* `hidden="until-found"` is intentionally used by [`tabs.js`](../../cms/admin/src/public-blocks/tabs.js) so browser Ctrl+F (`beforematch`) can reveal matching text inside inactive tabs and hash links work cleanly. Collapsing dimensions (`content-visibility: hidden; display: block !important; height: 0 !important; min-height: 0 !important; overflow: hidden !important; padding: 0 !important; border: 0 !important; margin: 0 !important;`) in CSS fixes visual leakage from theme padding/border/grid rules without sacrificing `beforematch` accessibility.
3. **Resolving all theme menus globally in every Commerce/Extension request vs scanning referenced parts/documents first:**
   - *Rejected:* Loading and hydrating every navigation menu in `site_menus` with entry/term permalink lookups on every storefront request adds unnecessary queries when only `menus_by_slot` is used. Scanning the active root/part template via `inspect_theme_root_parts_in_tx` / `resolve_theme_root_menus_by_key_for_path` reuses the exact `SurfaceScanAcc.requested_menu_keys` mechanism used by public pages (`public_content/template_data.rs#L139-L157`) with zero extra DB queries when no `core/menu` (`source_mode: "menu"`) exists.

---

## Non-Functional Requirements

- **NFR-1 (Security & Layering):** All SQL queries in `S01` and `S02` remain strictly inside `cms/crates/opendash-engine/src/storage/`; `opendash-server/src/routes/` (`storefront_render.rs`, `theme_layout.rs`) only calls `overrides::resolve_theme_root_menus_by_key_for_path`.
- **NFR-2 (Backward Compatibility):**
  - Default `core/tabs` props (`style`, omitting `tab_align`/`tab_wrap`) produce identical CSS class strings while inheriting clean `:where(...)` pill radius (`9999px`) and zero-height collapsed inactive panels.
  - Equal-price products (`price_min_minor == price_max_minor`), Flash Sale single-variant products, and existing tests asserting `discount_percent` keep their exact numbers.
- **NFR-3 (Schema & Size Budgets):** `0` SQLite migrations; every modified Rust file in `storage/`, `page/`, `routes/` stays `<= 600` LOC (check `builder_preflight.rs` `<= 599`, `flash_sale_hydrate.rs` `<= 560`, `product_ops.rs` `<= 560`, `storefront.rs` `<= 520`, `storefront_enrich.rs` `<= 450`, `commerce_shop_template.rs` `<= 530`).

---

## Detailed Implementation Plan

### Slice S01: Storefront `/shop` Logo, Locale Date Formats & Root-Template `menus_by_key` Parity

- **Dependencies:** None (clean `origin/main` @ `3f7f2bc4`).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/overrides/surface_inspection.rs` (`inspect_theme_root_parts_in_tx`, `resolve_scanned_menu_keys_in_tx`, `resolve_theme_root_menus_by_key_for_path`)
  - `cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs` (`site_logo`, `menus_by_key`, `date_format`/`time_format`)
  - `cms/crates/opendash-server/src/routes/commerce/storefront_render.rs` (`menus_by_key` hydration via `resolve_theme_root_menus_by_key_for_path`)
  - `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` (`menus_by_key` hydration via `resolve_theme_root_menus_by_key_for_path`)
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs` (integration tests for `/shop` `core/site-brand` logo SVG/picture and `/cart` + `/shop` footer `core/menu` with `source_mode: "menu"`)
- **Acceptance Criteria:**
  - Public `/shop` with configured `site_logo` and `core/site-brand` in header/footer parts renders `<span class="od-brand-logo">` with the configured logo image instead of falling back to `<span class="od-brand-title">` only.
  - Both `/shop` and `/cart` (as well as other `render_commerce_root_template` and extension theme-layout routes) populate `menus_by_key` for `core/menu` (`source_mode: "menu"`, `menu_key`) declared in the root template or header/footer parts.
  - `/shop` sets `fmt_cfg.date_format` and `fmt_cfg.time_format` from `state` matching `render_public_builder.rs`.
  - Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert Slice `S01` commit(s) on `feat/theme-feedback-studio-polish`; zero DB state or migrations affected.

### Slice S02: Blueprint Mode-Switch Cleanup (`entry_builder_documents`) & Multi-Variant Pricing Summary Fix

- **Dependencies:** `Slice S01` (same feature branch).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/blueprint/entries.rs` (`version` + `updated_at` bump on update, `previous_builder_doc_from_prior` helper with `contains_blocks`, cleanup of `entry_builder_documents` for non-`pattern` or non-builder entries)
  - `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs` (call `entries::previous_builder_doc_from_prior` reusing `prior.0`/`prior.1`; `<= 598` LOC)
  - `cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs` (`migrate_demo_entry_builder_docs_on_startup` guards `content_mode == "editor"` against overwriting `values_json["body"]`)
  - `cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs` (`summarize_variant_pricing`, `map_product_summary_row`, `enrich_product_summaries_in_conn`, `enrich_product_view_reviews_in_conn`)
  - `cms/crates/opendash-engine/src/storage/commerce/products.rs` (`compare_at_min_minor` rollup guard)
  - `cms/crates/opendash-engine/src/storage/commerce/product_ops.rs` (`quick_update_variant` `cmin` SQL guard)
  - `cms/crates/opendash-engine/src/storage/commerce/storefront.rs` (`get_product_view_for_entry_in_conn` summary rollup via `summarize_variant_pricing`)
  - `cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs` (`roll_up_product_flash_sale` and `apply_flash_sales_to_summaries_in_conn` via `summarize_variant_pricing`)
  - `cms/crates/opendash-server/tests/ops/blueprint_apply.rs` and `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs` (mode-switch + startup migration persistence test; multi-variant distinct-price `compare_at` / `discount_percent` tests across normal + Flash Sale flows)
- **Acceptance Criteria:**
  - Upserting a `post`/`page` from `builder_blocks` to `fields.body` via `blueprint/apply` leaves zero rows in `entry_builder_documents`, increments `version`, and preserves `fields.body` after running `migrate_demo_entry_builder_docs_on_startup`.
  - Calling `migrate_demo_entry_builder_docs_on_startup` when an orphan `entry_builder_documents` row exists for a `content_mode = "editor"` entry deletes the orphan row without overwriting `values.body`.
  - Multi-variant products with distinct effective prices suppress `compare_at_min_minor` / `compare_at_formatted` (`None`) on summaries and product header while preserving per-variant `compare_at_minor` / `compare_at_formatted` and computing `discount_percent` as the exact max single-variant discount; equal-price products retain `compare_at_formatted` and `discount_percent`.
  - Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes and every touched file stays `<= 600` LOC.
- **Rollback:** Revert Slice `S02` commit(s) on `feat/theme-feedback-studio-polish`; no SQL migrations were introduced.

### Slice S03: `core/tabs` CSS Layering, Hidden Panel Collapse, Alignment/Wrap Controls & Asset/Contract Sync

- **Dependencies:** `Slice S02` (clean separation at end of feature before Tier 1 batch verification).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/tabs/block.json` (`tab_align`, `tab_wrap`)
  - `cms/crates/opendash-engine/src/page/blocks_interactive.rs` (`render_tabs` reading `tab_align` + `tab_wrap` and unit test module)
  - `cms/admin/src/tailwind-public.css` (`@layer components` `:where(.od-tabs-*)`, `9999px` pill radius, `:where(.od-tablist-center/end)` with `safe`, collapsed `[role="tabpanel"][hidden]` / `[hidden="until-found"]`)
  - `cms/contracts/core-catalog.json` (regenerated via `theme_catalog -- --write`)
  - `cms/scripts/fixtures/studio-block-consumers.json` (`catalog_sha256` + `core/tabs.field_consumers`)
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` (regenerated via `build:public-tailwind`)
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js` (regenerated via `build:public-tailwind-runtime`)
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs` (unit tests for `core/tabs` default output, `tab_align` / `tab_wrap`, and Tailwind bundle CSS assertions)
- **Acceptance Criteria:**
  - `render_tabs` emits unchanged class strings for default `tab_align: "left"`, `tab_wrap: false`, and emits `flex-wrap`, `od-tablist-center`, `od-tablist-end` cleanly for configured variants (with zero `justify-center`/`justify-end` `@layer utilities` override).
  - Regenerated `opendash-tailwind.css` and `opendash-tailwind-runtime.js` place `.od-tabs-pills` (`9999px`) and `.od-tabs-boxed` (`0.5rem`) inside `@layer components` `:where(...)` and collapse inactive `[role="tabpanel"][hidden]` / `[hidden="until-found"]` layout boxes.
  - `check-studio-blocks.py --check`, `check-tier1-fast.py`, `cargo fmt --all --check`, `node cms/scripts/check-i18n.mjs --strict`, `npm --prefix cms/admin test`, and `run-tests.py --changed` pass across all modified targets.
- **Rollback:** Revert Slice `S03` commit(s) (including regenerated `core-catalog.json`, `studio-block-consumers.json`, and Tailwind bundle outputs).

### Target Files to Create / Modify

| File | Slice | Planned Change |
| --- | --- | --- |
| `cms/crates/opendash-engine/src/storage/overrides/surface_inspection.rs` | S01 | Extract `inspect_theme_root_parts_in_tx`, add `resolve_scanned_menu_keys_in_tx` and `resolve_theme_root_menus_by_key_for_path`. |
| `cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs` | S01 | Hydrate `site_logo`, resolve `menus_by_key`, forward `date_format` / `time_format` into `fmt_cfg`. |
| `cms/crates/opendash-server/src/routes/commerce/storefront_render.rs` | S01 | Hydrate `menus_by_key` via `resolve_theme_root_menus_by_key_for_path`. |
| `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` | S01 | Hydrate `menus_by_key` via `resolve_theme_root_menus_by_key_for_path`. |
| `cms/crates/opendash-engine/src/storage/blueprint/entries.rs` | S02 | Bump `version`/`updated_at` on update, add `previous_builder_doc_from_prior`, delete stale `entry_builder_documents`. |
| `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs` | S02 | Reuse loaded `prior` via `entries::previous_builder_doc_from_prior` (`<= 598` LOC). |
| `cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs` | S02 | Preserve `values.body` when `content_mode == "editor"` in startup orphan cleanup. |
| `cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs` | S02 | Add `summarize_variant_pricing`, guard unequal-price `compare_at` & batch-compute multi-variant discounts. |
| `cms/crates/opendash-engine/src/storage/commerce/products.rs` | S02 | Guard `commerce_product_meta.compare_at_min_minor` in `upsert_product_commerce_in_tx`. |
| `cms/crates/opendash-engine/src/storage/commerce/product_ops.rs` | S02 | Guard `quick_update_variant` `cmin` aggregate on unequal variant prices. |
| `cms/crates/opendash-engine/src/storage/commerce/storefront.rs` | S02 | Use `summarize_variant_pricing` in `get_product_view_for_entry_in_conn`. |
| `cms/crates/opendash-engine/src/storage/commerce/flash_sale_hydrate.rs` | S02 | Use per-variant effective `(price, compare_at)` + `summarize_variant_pricing` across Flash Sale rollups. |
| `cms/crates/opendash-server/src/builtin_blocks/tabs/block.json` | S03 | Add `tab_align` and `tab_wrap` schema fields reusing existing i18n keys. |
| `cms/crates/opendash-engine/src/page/blocks_interactive.rs` | S03 | Apply `tab_align` and `tab_wrap` classes in `render_tabs`. |
| `cms/admin/src/tailwind-public.css` | S03 | Layer `:where(.od-tabs-*)`, fix pill `9999px` radius, add `safe` alignment, collapse `[role="tabpanel"][hidden]` boxes. |
| `cms/contracts/core-catalog.json` | S03 | Regenerated Core Block schema catalog. |
| `cms/scripts/fixtures/studio-block-consumers.json` | S03 | Register `tab_align` + `tab_wrap` consumers and updated `catalog_sha256`. |
| `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` | S03 | Rebuilt public Tailwind CSS bundle. |
| `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js` | S03 | Rebuilt Studio/runtime Tailwind JS compiler bundle. |
| `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs` | S03 | Unit tests for `core/tabs` alignment, wrap, and built Tailwind CSS rules. |
| `cms/crates/opendash-engine/src/storage/builder/tests/tests.rs` | S02 | Unit test for `migrate_demo_entry_builder_docs_on_startup` preserving `editor` mode & dropping orphan rows. |
| `cms/crates/opendash-engine/src/storage/commerce/storefront_enrich/url_tests.rs` | S02 | Unit test for `summarize_variant_pricing` across unequal, equal, invalid, and empty variants. |
| `cms/crates/opendash-server/tests/ops/blueprint_apply.rs` | S02 | Integration test for `builder_blocks -> fields.body` mode switch. |
| `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs` | S01, S02 | Integration tests for `/shop` logo + `menus_by_key`, and multi-variant `compare_at` / `discount_percent`. |

### Verification Plan

| Stage | Verification Commands | Required Pass Criteria |
| --- | --- | --- |
| Design Docs | `python3 cms/scripts/check-plans.py && git diff --check` | Zero broken links, valid Slice contracts, zero unresolved placeholders or open questions. |
| Tier 0 (between intermediate Slices) | `python3 cms/scripts/run-tests.py --check` | Workspace check-compiles cleanly before moving from `S01` -> `S02` -> `S03`. |
| Asset & Catalog Generation (`S03`) | `cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --write && npm --prefix cms/admin run build:public-tailwind && npm --prefix cms/admin run build:public-tailwind-runtime && python3 cms/scripts/check-studio-blocks.py --check` | `core-catalog.json`, `studio-block-consumers.json`, `opendash-tailwind.css`, and `opendash-tailwind-runtime.js` stay in sync and under budget. |
| Tier 1 (once after `S03` & syncing `origin/main`) | `python3 cms/scripts/check-tier1-fast.py && python3 cms/scripts/run-tests.py --changed` | All Tier 1 checks (`check-standards`, `check-plans`, `check-agent-artifacts`, `check-studio-blocks`, `check-i18n --strict`, `rustfmt --check`, self-tests) and affected Rust + Admin unit/integration tests pass with 0 failures. |

---

## Reference Links

- [EGM Design Document Sitemap](SITEMAP.md)
- [Core Foundation Contract](../contracts/CORE_FOUNDATION.md)
- [Unified Field Schema Contract](../contracts/UNIFIED_FIELD_SCHEMA.md)
- [Theme Feedback Master Plan](theme-feedback-master-plan.md)
