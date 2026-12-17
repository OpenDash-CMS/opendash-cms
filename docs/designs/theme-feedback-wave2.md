# Wave 2 — `core/product-categories` Media & Carousel Parity and Blueprint Term Portability

- **Document ID:** theme-feedback-wave2
- **Parent Plan:** [Theme Authoring Ergonomics, Storefront Polish & Commerce Capabilities Master Plan](theme-feedback-master-plan.md)
- **Date:** 2026-12-17
- **Author:** Nova
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-17)
- **Scope:** Core, Engine, Server, Public JS/CSS, Blueprint, Contracts, L10n
- **Goldfish Review:** Round 1 (`egm-structural`, `egm-codebase-details`, `egm-design`, `egm-implementation-readiness`) · 2026-12-17 · baseline `55de8908` · resolved EGM heading/`DetailedRange` nesting, `taxonomy_terms.description NOT NULL` insert coalescing, `CreateOnly` term conflict enforcement, `dry_run` image-kind preflight & whitespace normalization, `validate_terms.rs` & `preflight_terms.rs` 600-LOC splits, `.od-cat-card`/`circle`/mixed-card DOM & Tailwind classes, `.od-cat-pills` responsive gap inheritance, `.od-slider-dot` hit-target preservation, `opendash-commerce.js` `activeIdx`/loop/motion fixes, and `test-public-commerce-js.mjs`.

---

## 1. Problem Statement & Codebase Audit Findings

Following Wave 1 (`S01`–`S06`, merged on `main`), a read-only audit of all 99 registered blocks in `cms/crates/opendash-server/src/builtin_blocks/`, `cms/admin/src/public-blocks/`, and `cms/crates/opendash-engine/src/page/` established two key findings:

### 1.1 Already-Implemented Core Blocks (No Duplication in Wave 2)

Seven interactive and utility block capabilities originally anticipated in Master Plan `FR-5` already exist in OpenDash Core under the 99-block catalog (`cms/scripts/check-studio-blocks.py`). Per the Owner's directive to avoid recreating already-present core blocks, **none of these are re-implemented in Wave 2**:

| Master Plan Item | Existing Core Block(s) | Existing Source Paths | Notes |
| --- | --- | --- | --- |
| Carousel / Hero Slider | `core/slider` + `core/slide` | [`slider/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/slider/block.json), [`blocks_interactive.rs`](../../cms/crates/opendash-engine/src/page/blocks_interactive.rs), [`slider.js`](../../cms/admin/src/public-blocks/slider.js) | Provides `hero_single`, `card_carousel_3`, and `carousel_5` presets, arrows, dots, loop, and autoplay. |
| Switchable Tabs | `core/tabs` + `core/tab-panel` | [`tabs/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/tabs/block.json), [`blocks_interactive.rs`](../../cms/crates/opendash-engine/src/page/blocks_interactive.rs), [`tabs.js`](../../cms/admin/src/public-blocks/tabs.js) | Provides `underline`, `pills`, and `boxed` tab styles. |
| Accordion / FAQ | `core/accordion` + `core/accordion-item` | [`accordion/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/accordion/block.json), [`blocks_accordion.rs`](../../cms/crates/opendash-engine/src/page/blocks_accordion.rs) | Supports both `manual` items and `term_repeater` FAQ binding. |
| Marquee Strip | `core/logo-strip` (`layout: "marquee"`) | [`logo-strip/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/logo-strip/block.json), [`logo-strip/render.html`](../../cms/crates/opendash-server/src/builtin_blocks/logo-strip/render.html) | Supports `row`, `grid`, and `marquee` (`slow`/`normal`/`fast`) with optional images or text pills. |
| Countdown Timer | `core/countdown` | [`countdown/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/countdown/block.json), [`blocks_embed_toc.rs`](../../cms/crates/opendash-engine/src/page/blocks_embed_toc.rs), [`countdown.js`](../../cms/admin/src/public-blocks/countdown.js) | Renders days/hours/minutes/seconds countdown cards, inline, and pill badges. |
| Modal / Drawer Overlay | `core/popup` | [`popup/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/popup/block.json), [`blocks_popup.rs`](../../cms/crates/opendash-engine/src/page/blocks_popup.rs), [`popup.js`](../../cms/admin/src/public-blocks/popup.js) | Provides `center_modal`, `left_drawer`, and `right_drawer` `<dialog>` presets with trigger links. |
| Spec List / Menu / Price Table | `core/spec-list` | [`spec-list/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/spec-list/block.json), [`spec-list/render.html`](../../cms/crates/opendash-server/src/builtin_blocks/spec-list/render.html) | Provides `specs`, `menu`, `cards`, and `table` variants with responsive columns and highlights. |

### 1.2 Verified Wave 2 Gaps

With zero block duplication, the audit identified three concrete gaps centered on category merchandising and portable Blueprint term seeding:

1. **`core/product-categories` Ignores Term Thumbnails & Clamps Limit Below Schema (`S01`):**
   - Although SQLite `taxonomy_terms` already stores `featured_image_media_id` and `storage/media_refs.rs` + `storage/public_content/taxonomy_queries/media_is_referenced.rs` already protect and authorize public media serving for `taxonomy_terms.featured_image_media_id`, [`ProductCategoryCardView`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L175-L182) and `query_public_product_categories_filtered_in_conn` do not query or hydrate category thumbnails (`featured_image_media_id`, URL, or media alt text).
   - [`storefront_block_collectors.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs#L251-L255) uses `Value::as_i64` (ignoring JSON floats like `12.0`) and clamps `limit` to `24` (matching [`storefront_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L193)), even though `core/term_query` (`core_query_sets.rs`) exposes `limit` up to `48`.
2. **`core/product-categories` Lacks Layout & Carousel Parity with `core/product-list` (`S02`):**
   - [`product-categories/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/product-categories/block.json) only exposes `layout: "cards" | "pills"` without `grid`, `row`, or `slider`, lacks `core/carousel_controls` (`show_arrows`, `show_dots`, `loop`, `autoplay_seconds`), restricts `columns` only to `layout == "cards"`, lacks Inspector controls for `title`, `show_thumbnail`, `thumbnail_aspect`, `show_description`, `card_surface`, `card_align`, and `core/empty_fallback`, and has stale consumer entries in `studio-block-consumers.json`.
   - [`categories_search.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs) reads `title` even though it is undeclared in `block.json`, does not render thumbnails, slider headers/dots, single-row tracks, or empty messages, hardcodes `gap-2.5` on `.od-cat-pills`, and [`opendash-commerce.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css#L136-L189) / [`opendash-commerce.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L749-L846) only wire `.od-product-card` sizing and `.od-product-list` slider initialization—while `.od-slider-dot` in `opendash-commerce.css` overrides Tailwind's accessible `24×24px` dot hit-target and `syncDots()`/`scrollDir()` fail to activate final dots when `maxScroll < clientWidth`.
3. **Blueprint V1.2 `terms[]` Cannot Seed Category `description` or `featured_image` (`S03`):**
   - [`BlueprintTermSpec`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L152-L159) only accepts `{ taxonomy, slug, name, locale }`, and [`schema.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/schema.rs#L140-L157) only inserts `(kind, locale, translation_group_id, name, slug)`. In addition, `check_create_only_conflicts_in_conn` in `preflight.rs` does not check `blueprint.terms` for `CreateOnly` conflicts.

**Wave 2 Goals:** Close all three gaps cleanly across `S01`–`S04` with **zero SQLite schema migrations**, **zero duplicate core blocks** (`EXPECTED_CORE_COUNT = 99`), strict `<= 600` LOC adherence across modified source modules, and full backward compatibility for existing `layout: "cards"` blocks and Blueprint V1.0/V1.1/V1.2 payloads.

---

## 2. Non-Goals

- **No duplicate core blocks:** Do not add redundant `core/*` blocks for sliders, tabs, accordions, marquees, countdowns, modals, drawers, or spec tables; `EXPECTED_CORE_COUNT` remains `99`.
- **No `core/comments` block** (excluded per Owner decision).
- **No SQLite schema migrations** (`taxonomy_terms.featured_image_media_id` and `description` already exist in `0001_v1_baseline.sql`).
- **No Wave 3 stateful retail capabilities** (Hybrid Wishlist, Client Compare, Quick View overlays, Flash Sale campaigns, or order-driven `sold_count`) — deferred to Wave 3.
- **No relaxation of V1/V2 Theme Demo Package `terms.json` strict sidecar rules:** [`demo.rs`](../../cms/crates/opendash-core/src/blueprint/demo.rs) and [`starter.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/starter.rs) keep their existing explicit `"taxonomy slug name locale"` allowlists; Wave 2 `terms[].description` and `terms[].featured_image` target standard `blueprint_import` (`apply_blueprint*`, dry-run preflight, REST/MCP/CLI blueprint imports).

---

## 3. Architecture & Technical Plan

### 3.1 S01 — `core/product-categories` Term Thumbnail Hydration & Query Alignment

1. **Extend `ProductCategoryCardView` & SQL Queries (`storefront_hydration.rs`):**
   - Add additive optional fields with `#[serde(default, skip_serializing_if = "Option::is_none")]` to `ProductCategoryCardView`:
     - `pub featured_image_media_id: Option<String>`
     - `pub thumbnail_url: Option<String>`
     - `pub thumbnail_alt: Option<String>`
   - Update both the `manual` and `dynamic` queries inside [`query_public_product_categories_filtered_in_conn`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L184-L308) to `LEFT JOIN media_assets m ON m.id = tt.featured_image_media_id AND m.kind = 'image' AND m.lifecycle_state = 'active'` and select `m.id AS active_media_id, COALESCE(m.alt_text, '') AS active_media_alt`:
     - Zero N+1 queries (single batched lookup per unique `CategoryBlockQueryKey`).
     - Trashed, purged, or non-image `media_assets` records never leak because the `LEFT JOIN` predicate enforces `m.kind = 'image' AND m.lifecycle_state = 'active'`.
     - Map `featured_image_media_id` to non-empty `active_media_id`, `thumbnail_url` via `super::media_url_for_id(featured_image_media_id.as_deref())` (`/media/<id>/file`), and `thumbnail_alt` to `Some(trimmed)` when non-empty else `None`.
2. **Align `limit` Parsing & Clamp (`1..=48`):**
   - In [`storefront_block_collectors.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs#L251-L255), parse `limit` via `as_i64().or_else(|| val.as_f64()...)` (matching `core/product-list` `num_prop` semantics) and raise `.clamp(1, 24)` to `.clamp(1, 48)` in both `storefront_block_collectors.rs` and [`storefront_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs#L193) to align with `core/term_query`. Keep dynamic-only query keys consistent while keeping `manual` mode deterministic on `include_ids` order.
   - Keep [`storefront_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs) strictly `<= 600` LOC (currently 536 LOC; concise query/mapping additions remain well under 600 LOC).
3. **Existing Security & Deletion Protection:**
   - [`media_is_referenced.rs`](../../cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs#L152-L161) authorizes `/media/<id>/file` public reads for `taxonomy_terms.featured_image_media_id` on active, declared, public taxonomies (`product_cat` when active and on enabled locales).
   - [`media_refs.rs`](../../cms/crates/opendash-engine/src/storage/media_refs.rs#L363) blocks unguarded media deletion while `taxonomy_terms.featured_image_media_id` references the asset.

### 3.2 S02 — `core/product-categories` Layout Parity, Card Controls, CSS/JS & Contract Sync

1. **Upgrade Block Schema ([`product-categories/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/product-categories/block.json)):**
   - **`tab_content` ("Content"):**
     - Add `title` (`type: "text"`, `"label": "Heading"`, `"max_chars": 160`, `"default": ""`).
     - Retain `core/term_query` (`flatten: true`, `omit: ["taxonomy_key", "include_ids"]`, `defaults: { "hide_empty": true, "limit": 6 }`) and `include_ids` (`type: "term_ref"`, `taxonomy: "product_cat"`, `multiple: true`, `max_items: 24`, conditioned on `query_mode == "manual"`).
     - Retain `show_count` (`type: "boolean"`, `"default": true`).
     - Add `show_thumbnail` (`type: "boolean"`, `"label": "Show Category Image"`, `"default": true`, `conditions: [[{"field": "layout", "op": "neq", "value": "pills"}]]`) — intentional Owner-aligned default: renders category images automatically when categories have active thumbnails, while stores with zero thumbnails (`any_thumb == false`) emit zero media containers and authors can disable thumbnails per block.
     - Add `show_description` (`type: "boolean"`, `"label": "Show Description"`, `"default": true`, `conditions: [[{"field": "layout", "op": "neq", "value": "pills"}]]`) — preserves exact pre-Wave 2 rendering where category descriptions always rendered when non-empty.
     - Add `core/empty_fallback` (`flatten: true`, `defaults: { "hide_if_empty": true }`).
   - **`tab_style` ("Style"):**
     - Replace `layout` options with:
       - `grid` ("Grid") — `"default": "grid"`
       - `row` ("Single Row")
       - `slider` ("Slider Carousel")
       - `pills` ("Compact Pills")
       - `cards` ("Category Cards (Legacy Grid)") — retained in `options` so existing saved themes/pages/fixtures (`opendash-storefront`, `storefront-demo`, integration tests) pass `FieldType::Select` validation cleanly and render identically to `grid`; existing blocks whose omitted `"cards"` default was previously stripped (`""`) also evaluate to `CategoryLayout::Grid` at SSR time.
     - Update `core/grid_layout` (`flatten: true`, `defaults: { "columns": 3, "gap": 16 }`) with `field_conditions`: `"columns": [[{"field": "layout", "op": "neq", "value": "pills"}]]` (`gap` stays active across all layouts including `pills`).
     - Add `core/carousel_controls` (`flatten: true`, `omit: ["slides_per_view", "gap"]`, `"label": "Carousel Controls"`, `conditions: [[{"field": "layout", "op": "eq", "value": "slider"}]]`) — mirrors [`product-list/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/product-list/block.json#L60-L65).
     - Add `thumbnail_aspect` (`type: "select"`, `"label": "Image Aspect Ratio"`, `"default": "1_1"`, options: `1_1` "1:1 Square", `4_3` "4:3 Classic", `16_9` "16:9 Wide", `3_4` "3:4 Portrait", `circle` "1:1 Circle", `conditions: [[{"field": "layout", "op": "neq", "value": "pills"}, {"field": "show_thumbnail", "op": "eq", "value": true}]]`).
     - Add `card_surface` (`type: "select"`, `"label": "Card Surface"`, `"default": "bordered"`, options: `bordered` "Bordered", `flat` "Flat", `elevated` "Elevated", `conditions: [[{"field": "layout", "op": "neq", "value": "pills"}]]`).
     - Add `card_align` (`type: "radio_buttons"`, `"label": "Content Alignment"`, `"default": "start"`, options: `start` "Left", `center` "Center", `conditions: [[{"field": "layout", "op": "neq", "value": "pills"}]]`).
     - Keep `core/box_spacing` (`flatten: true`).
   - Verify [`mutations_and_save.rs`](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs#L164-L167): `columns` and `gap` are preserved for `core/product-categories`; all SSR defaults in `categories_search.rs` MUST match `block.json` defaults (`hide_if_empty: true`, `show_thumbnail: true`, `show_description: true`, `show_count: true`, `show_arrows: true`, `show_dots: true`, `loop: false`, `autoplay_seconds: 0`, `thumbnail_aspect: "1_1"`, `card_surface: "bordered"`, `card_align: "start"`, `layout: "" -> Grid`).
2. **Upgrade Renderer ([`categories_search.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs)):**
   - Parse `enum CategoryLayout { Grid, Row, Slider, Pills }` (`"row" => Row`, `"slider" => Slider`, `"pills" => Pills`, `"grid" | "cards" | _ => Grid`).
   - **Empty Preview & Empty State Parity:**
     - **Studio Preview invariant:** When `cats.is_empty() && is_preview`, ALWAYS return `<div class="od-product-categories border border-dashed p-6 text-center opacity-70">{msg}</div>` (`"Xem trước danh mục sản phẩm"` / `"Product Categories Preview"`) regardless of `hide_if_empty` so empty-catalog sites never collapse a placed block to `0px` in Studio.
     - When `cats.is_empty() && !is_preview && hide_if_empty`, return `String::new()`.
     - When `cats.is_empty() && !is_preview && !hide_if_empty`, suppress slider prev/next arrows (`!cats.is_empty()`), keep heading wrapper if `heading` is non-empty, and render `<p class="opacity-70">{empty_msg}</p>` using custom `empty_message` else localized fallback (`"Chưa có danh mục nào."` / `"No categories found."`).
   - **Heading & Slider Arrows Wrapper Parity (`product_list.rs` alignment):**
     - Build `controls_html`: when `layout == Slider && !cats.is_empty() && show_arrows`, emit `<div class="flex items-center gap-2"><button type="button" class="od-slider-btn" data-od-slider-prev aria-label="{prev_lbl}">&lsaquo;</button><button type="button" class="od-slider-btn" data-od-slider-next aria-label="{next_lbl}">&rsaquo;</button></div>` with EN/VI `aria-label` (`"Previous"`/`"Next"` vs `"Trước"`/`"Sau"`).
     - Build `header_html`: if `heading.is_empty() && controls_html.is_empty()` -> `""`; if `heading.is_empty()` -> `<div class="flex items-center justify-end gap-2 mb-3">{controls_html}</div>`; else `<div class="flex flex-wrap items-center justify-between gap-4 mb-6"><h2 class="text-2xl font-bold">{}</h2>{controls_html}</div>`.
   - **Card Markup, Mixed-Catalog Thumbnails & Hover Clipping:**
     - Card anchor classes: `<a href="{url}" class="od-cat-card group {surface_cls} rounded-lg p-4 transition-colors flex flex-col justify-between no-underline{align_cls}{slide_cls}">` where `surface_cls` is `"bg-od-surface"` (`"flat"`), `"border border-od-border bg-od-surface shadow-sm"` (`"elevated"`), or `"border border-od-border bg-od-surface hover:bg-od-surface-alt"` (`"bordered"`), `align_cls` is `" items-center text-center"` (`"center"`) or `""` (`"start"`), and `slide_cls` is `" od-product-slide shrink-0"` (`Slider`) or `""`. Keep `p-4` inside `.od-cat-card` so `"circle"` and rectangular media share clean card insets.
     - Mixed-catalog thumbnail logic: `let any_thumb = show_thumbnail && cats.iter().any(|c| c.thumbnail_url.is_some());`. When `any_thumb == true`, place a full-width top wrapper inside `<div class="w-full">`:
       `<div class="od-cat-media relative w-full overflow-hidden bg-od-surface-alt mb-3 {media_aspect_cls}">{media_inner}</div>`
       where for `"circle"`, `media_aspect_cls` is literally `"max-w-[160px] aspect-square rounded-full mx-auto"` (retaining `w-full` on the outer `od-cat-media` rule so center-aligned flex children never collapse to intrinsic `PRODUCT_PLACEHOLDER_SVG` `48px` width!), and for `"1_1" | "4_3" | "16_9" | "3_4"`, `media_aspect_cls` is `format!("{} rounded-md", super::aspect_ratio_class(thumbnail_aspect))`. Render `<img>` with `class="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105" loading="lazy" decoding="async"` (`alt` = `thumbnail_alt` else `c.name`), or `PRODUCT_PLACEHOLDER_SVG` when an item lacks an image.
     - Guard optional description cleanly with `show_description`: only emit escaped `<p class="text-xs text-od-muted line-clamp-2 mt-1">` when `show_description` is true and description trimmed is non-empty.
   - **Layout Track & Pills Gap Inheritance:**
     - Pass `style="{style_vars}"` from `super::grid_style(cols_d, cols_t, cols_m, gap_px)` onto all 4 layout wrappers (`od-cols-grid`, `od-product-row`, `od-product-slider`, and `od-cat-pills`):
       - `Slider`: `<div class="od-product-slider" data-od-product-slider data-cols="{cols_d}" data-loop="{slider_loop}" data-autoplay="{autoplay}" data-show-dots="{show_dots}" style="{style_vars}">{cards}</div>{dots}`
       - `Row`: `<div class="od-product-row" data-cols="{cols_d}" data-cols-tablet="{cols_t}" style="{style_vars}">{cards}</div>`
       - `Pills`: `<div class="od-cat-pills flex flex-wrap" style="{style_vars}">{links}</div>` (removing hardcoded `gap-2.5` so responsive `--od-grid-gap-{m,t,d}` works across breakpoints instead of being overridden).
       - `Grid` (`grid` / `cards`): `<div class="od-cols-grid {cols_cls}" style="{style_vars}">{cards}</div>`.
     - **Tailwind utility literal scan note:** Because `cms/admin/scripts/build-public-tailwind.mjs` scans literal tokens in `cms/crates/opendash-engine/src/page/*.rs`, every emitted utility (`max-w-[160px]`, `rounded-full`, `rounded-md`, `aspect-square`, `aspect-[4/3]`, `aspect-video`, `aspect-[3/4]`, `shadow-sm`, `mb-6`, `group-hover:scale-105`, etc.) MUST appear as a complete literal token before rebuilding `opendash-tailwind.css`.
3. **Generalize CSS Track Sizing, Dot Targets & JS Slider Runtime:**
   - [`opendash-commerce.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css#L105-L189):
     - Include `.od-cat-pills` alongside `.od-cols-grid, .od-product-slider, .od-product-row` in the base and tablet/desktop `--od-track-gap` rules (`L105`, `L151`, `L163`) with `gap: var(--od-track-gap)`.
     - Extend `L136-141` flex-basis and scroll-snap sizing to `.od-cat-card`: `.od-product-slider > .od-product-card, .od-product-row > .od-product-card, .od-product-slider > .od-cat-card, .od-product-row > .od-cat-card`.
     - Update `.od-slider-dot` (`L175-189`) in `opendash-commerce.css` to preserve Tailwind's accessible `24×24px` (`min-width: 24px; min-height: 24px; padding: 6px; background: transparent; display: inline-flex; align-items: center; justify-content: center;`) touch target with an inner `::before` visual pill (`width: 8px; height: 8px;` -> `16px` pill on `[aria-current="true"]`) so loading `opendash-commerce.css` after `opendash-tailwind.css` never shrinks `core/slider`, `core/product-list`, or `core/product-categories` dots back to `8×8px`.
   - [`opendash-commerce.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js#L749-L846):
     - Generalize `initProductSliders()` selector to `".od-product-list, .od-product-categories"`, adding idempotency guard `if (track.dataset.odSliderInit === "1") return; track.dataset.odSliderInit = "1";`.
     - Fix `activeIdx` & pagination stop calculation when `maxScroll < clientWidth` (e.g., 4 cards in a 3-column slider where `maxScroll = scrollWidth - clientWidth` is smaller than `clientWidth`): compute evenly distributed scroll stops `pages > 1 ? Math.round((idx / (pages - 1)) * maxScroll) : 0` and compute `activeIdx` via `Math.round((track.scrollLeft / maxScroll) * (pages - 1))` when `maxScroll > 0` so every pagination dot (including dot 2+) highlights and navigates accurately.
     - Honor `reducedMotion` (`behavior: reducedMotion ? "auto" : "smooth"`), honor `loop` during autoplay intervals (stop timer at end when `!loop`), and localize dot `aria-label` prefix cleanly from `#od-commerce-config` / `<html lang>`.
   - **Public vs Studio Preview Scope Note:** [`document_compose.rs`](../../cms/crates/opendash-engine/src/content_render/document_compose.rs#L126-L204) injects `/assets/opendash-commerce.css` and `/assets/opendash-commerce.js` onto all public routes when `commerce_enabled` is true; [`preview_finalize.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_finalize.rs#L38-L39) intentionally injects `inject_commerce_css_if_enabled` only (CSS-only Studio iframes), so Studio Preview verifies category SSR HTML/layout/thumbnails/arrow styling while `test-public-commerce-js.mjs` verifies live `opendash-commerce.js` slider initialization and dot navigation.
4. **Sync Contracts, Studio Consumers & L10n:**
   - Run `cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --write` to update [`core-catalog.json`](../../cms/contracts/core-catalog.json) (keeping `EXPECTED_CORE_COUNT = 99`).
   - Update [`studio-block-consumers.json`](../../cms/scripts/fixtures/studio-block-consumers.json) `catalog_sha256` and map all 23 fields of `core/product-categories` (`query_mode`, `parent_only`, `hide_empty`, `limit`, `include_ids`, `title`, `show_count`, `show_thumbnail`, `show_description`, `hide_if_empty`, `empty_message`, `layout`, `columns`, `gap`, `show_arrows`, `show_dots`, `loop`, `autoplay_seconds`, `thumbnail_aspect`, `card_surface`, `card_align`, `padding`, `margin`) exclusively to existing production symbols in `storefront_block_collectors.rs`, `categories_search.rs`, `blocks_commerce/mod.rs`, or `scoped_css.rs` (no `#[cfg(test)]` symbols).
   - Add the 5 new inspector strings to [`opendash.pot`](../../cms/l10n/opendash.pot) and [`vi.po`](../../cms/l10n/vi.po) (`"Show Category Image"`, `"Show Description"`, `"Category Cards (Legacy Grid)"`, `"1:1 Circle"`, `"Content Alignment"`) and pass `node cms/scripts/check-i18n.mjs --strict`.

### 3.3 S03 — Blueprint Term Description & Featured Image Portability

1. **Extend Core Schema & Split Validation Helper (`opendash-core`):**
   - [`BlueprintTermSpec`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L152-L159): add two optional fields with `#[serde(default, skip_serializing_if = "Option::is_none")]`:
     - `pub description: Option<String>`
     - `pub featured_image: Option<String>`
   - Create `cms/crates/opendash-core/src/blueprint/validate_terms.rs` (keeping [`validate.rs`](../../cms/crates/opendash-core/src/blueprint/validate.rs) — currently `595` LOC — strictly `<= 600` LOC under `check-standards.py`) called from `validate_schema_items`:
     - Validate `term.taxonomy` (`valid_snake_key`), `term.slug` via `crate::id::valid_kebab_segment_with_limit(&term.slug, 64)` matching `0001_v1_baseline.sql:1083-1087` CHECK constraint (rejecting non-kebab slugs cleanly at `422` before SQL insert), and bounded `translation_group_id` length helper (`bp-{tax}-{slug}` `<= 80` chars via deterministic SHA-256 suffix truncation if `tax.len() + slug.len() + 4 > 80`).
     - Validate optional `term.description`: `.trim().chars().count() <= 500` and no control chars except `'\n'` (`taxonomy/types/host_write.rs` parity).
     - Validate optional `term.featured_image`: trim with `let raw = raw.trim();`; require either `raw.strip_prefix("$media:")` where `valid_blueprint_ref_key(k)` holds, or `crate::field_schema::valid_sha256_media_id(raw)`. Empty strings or malformed refs fail with `BlueprintFieldError` at `terms[{i}].featured_image`.
2. **Preflight Scopes, Conflicts, Taxonomy Existence & `dry_run` Image Parity (`blueprint/preflight_terms.rs`):**
   - Create `cms/crates/opendash-engine/src/storage/blueprint/preflight_terms.rs` wired into [`preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs) (currently `563` LOC, keeping `preflight.rs <= 600` LOC):
     - **`required_blueprint_scopes`:** if any `term.featured_image` trimmed value lacks `$media:` prefix (literal existing `media_id`), require `ApiScope::ContentRead` alongside `ContentWrite` (since binding an existing `media_id` exposes it publicly on public declared taxonomies via `media_is_referenced.rs:152-161`).
     - **`check_create_only_conflicts_in_conn`:** check `blueprint.terms` in `CreateOnly` mode (`SELECT COUNT(*) FROM taxonomy_terms WHERE kind = ? AND slug = ? AND locale = ?`), returning `BlueprintApplyError::Conflict` instead of silently mutating existing terms.
     - **Taxonomy existence preflight:** verify every `term.taxonomy` exists either in `taxonomy_definitions` (declared/active) or in `blueprint.taxonomies`, returning `422 BlueprintFieldError` at `terms[{i}].taxonomy` instead of a 500 SQLite FK error.
     - **Dry-run & preflight image-kind check:** in both `prepare_blueprint_preflight_in_conn` (for literal SHA-256 IDs) AND a DB-backed placeholder check inside `ordered_writes::preview` (where `conn` + `media.media_map` + `media.planned_images` are all in scope), verify trimmed `terms[{i}].featured_image` resolves cleanly and—unless present in `media.planned_images`—queries `SELECT 1 FROM media_assets WHERE id = ? AND kind = 'image' AND lifecycle_state = 'active'`. This guarantees `dry_run: true` rejects `"$media:<video_key>"`, unknown `$media:`, and trashed/non-image literal IDs identically to `dry_run: false`.
3. **Resolve & Persist Inside `apply_schema_in_tx` (`schema.rs` & Callers):**
   - Update [`apply_schema_in_tx`](../../cms/crates/opendash-engine/src/storage/blueprint/schema.rs#L7-L159) signature to accept `mode: BlueprintApplyMode` and `media_map: &BTreeMap<String, String>`, updating callers in [`blueprint/mod.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs#L340) and [`demo_content.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/demo_content.rs#L75) (`BlueprintApplyMode::CreateOnly`, `&media.media_map`).
   - For each `term` in `blueprint.terms`:
     - Normalize `desc: Option<String>` via `.as_deref().map(str::trim).map(str::to_owned)` and `values_desc = desc.as_deref().unwrap_or("")` so SQLite `taxonomy_terms.description TEXT NOT NULL DEFAULT ''` NEVER receives `NULL` on insert.
     - Resolve trimmed `featured_image` against `media_map` (extracting `$media:<key>`) and validate via `crate::storage::taxonomy::validate_featured_image_in_tx(tx, &resolved)`, mapping client 4xx `ApiError` to `BlueprintFieldError` at `terms[{i}].featured_image` and preserving 5xx `ApiError` as `BlueprintApplyError::Internal`.
     - Execute conflict-safe write SQL by mode:
       - If `starter || mode == BlueprintApplyMode::CreateOnly`: `INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug, featured_image_media_id, description) VALUES (?, ?, ?, ?, ?, ?, ?)` (fail-closed in `CreateOnly` after `check_create_only_conflicts_in_conn`).
       - If `!starter && mode == BlueprintApplyMode::Upsert`: `INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug, featured_image_media_id, description) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(kind, locale, slug) DO UPDATE SET name = excluded.name, description = COALESCE(?, taxonomy_terms.description), featured_image_media_id = COALESCE(?, taxonomy_terms.featured_image_media_id), version = taxonomy_terms.version + 1`, binding `values_desc` (`&str`, `?7`) in `VALUES` and `desc.as_deref()` (`Option<&str>`, `?8`) + `featured_image_id.as_deref()` (`Option<&str>`, `?9`) inside `COALESCE(...)` so omitted optional keys preserve existing DB metadata while provided keys update cleanly.
4. **Demo Strict-Parser Compatibility Note:**
   - [`demo.rs`](../../cms/crates/opendash-core/src/blueprint/demo.rs#L75) and [`starter.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/starter.rs#L55) preserve their strict `"terms": "taxonomy slug name locale"` contract for offline demo `terms.json` & starter packages, verified by existing strict tests.

---

## Detailed Implementation Plan

### Slice S01: Term Thumbnail Hydration & Query Alignment

- **Goal:** Hydrate active `featured_image_media_id`, `/media/<id>/file` URL, and `alt_text` inside `ProductCategoryCardView` across manual and dynamic category queries with zero N+1 queries, float-safe `limit` parsing, and `1..=48` alignment.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs`
  - `cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs`
- **Acceptance Criteria:**
  - `ProductCategoryCardView` serializes optional `featured_image_media_id`, `thumbnail_url`, and `thumbnail_alt` without breaking existing JSON consumers when absent.
  - Both `manual` and `dynamic` branches of `query_public_product_categories_filtered_in_conn` return active image thumbnails for active image `media_assets`, return `None` when a referenced asset is trashed/deleted/non-image, parse float/integer `limit` cleanly, and accept limits up to `48` while keeping `storefront_hydration.rs <= 600` LOC.
- **Rollback:** Revert `S01` commit; SQLite schema is untouched.

### Slice S02: `core/product-categories` Layouts, Card Controls, CSS/JS & Contract Sync

- **Goal:** Bring `core/product-categories` to full schema, visual, slider JS/CSS, mixed-catalog thumbnail, and Studio consumer parity with `core/product-list` while keeping legacy `layout: "cards"` intact and fixing slider dot hit-targets and pagination stop highlighting.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/product-categories/block.json`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs`
  - `cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`
  - `cms/contracts/core-catalog.json`
  - `cms/scripts/fixtures/studio-block-consumers.json`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - `core/product-categories` renders `grid`, `cards` (backward-compatible grid), `row`, `slider` (matching `product_list.rs` header controls, pagination dots, loop, autoplay), and `pills` with responsive columns/gaps (including `--od-grid-gap` inheritance on `.od-cat-pills`), Studio-safe empty state (always visible in preview), mixed-catalog aligned thumbnails/placeholders (including full-width centered `circle` wrapper), `show_description`, `thumbnail_aspect`, `card_surface`, and `card_align`.
  - `.od-product-slider > .od-cat-card` and `.od-product-row > .od-cat-card` lay out cleanly in CSS, `.od-slider-dot` maintains `24×24px` accessible hit targets, `initProductSliders()` initializes `.od-product-categories` sliders once and highlights multi-column terminal dots accurately at `maxScroll`, `theme_catalog -- --check`, `python cms/scripts/check-studio-blocks.py`, and `node cms/scripts/check-i18n.mjs --strict` pass, and rebuilt `opendash-tailwind.css` captures every literal utility token.
- **Rollback:** Revert `S02` commit and regenerate `core-catalog.json`, `studio-block-consumers.json`, and `opendash-tailwind.css`.

### Slice S03: Blueprint Term Description & Featured Image Portability

- **Goal:** Support optional `description` and `featured_image` (`$media:<key>` or raw SHA-256 ID) on `blueprint.terms[]` across Core validation, Engine preflight (`dry_run` image-kind parity + `CreateOnly` conflicts + `ContentRead` scopes), and transactional DB upsert (`VALUES` coalesced `description`) without breaking 600-LOC gates or demo strict parsers.
- **Dependencies:** None (can be tested immediately alongside `Slice S01`–`S02` demo setups).
- **File Ownership:**
  - `cms/crates/opendash-core/src/blueprint/mod.rs`
  - `cms/crates/opendash-core/src/blueprint/validate.rs`
  - `cms/crates/opendash-core/src/blueprint/validate_terms.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/mod.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/preflight.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/preflight_terms.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/ordered_writes.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/schema.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/demo_content.rs`
- **Acceptance Criteria:**
  - `blueprint_apply` (`dry_run: true` and `dry_run: false`) validates and persists `terms[].description` and `$media:<key>` -> `taxonomy_terms.featured_image_media_id`, enforces `ApiScope::ContentRead` for raw existing media IDs, rejects existing conflicting terms in `CreateOnly` with `409 Conflict`, rejects unknown `$media:` keys, unknown taxonomies, or non-image/trashed media during BOTH `dry_run` and `apply` with `422`, safely inserts omitted `description` as `''`, preserves existing `description`/`featured_image_media_id` on `Upsert` when omitted, and passes `check-standards.py` (`validate.rs` and `preflight.rs <= 600` LOC).
- **Rollback:** Revert `S03` commit; Blueprint V1.0/V1.1/V1.2 files omitting `terms[].description` and `terms[].featured_image` continue working untouched.

### Slice S04: Integration Tests, JS Slider Tests & Governance Verification

- **Goal:** Add full unit, HTTP integration, Studio CSS preview parity, and dedicated vanilla JS commerce slider tests proving `S01`–`S03` behavior and pass full governance verification sequentially.
- **Dependencies:** `Slice S01`, `Slice S02`, `Slice S03`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs` (unit tests)
  - `cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_v1_2.rs`
  - `cms/admin/scripts/test-public-commerce-js.mjs` (new standalone JS test script auto-discovered by `check-tier1-fast.py`)
- **Acceptance Criteria:**
  - `storefront_and_blocks.rs` verifies `core/product-categories` in `grid`, `cards`, `row`, `slider` (`data-od-product-slider`, arrows, dots, loop, autoplay), `pills`, active term thumbnails vs trashed-media suppression, `show_thumbnail: false`, mixed-thumbnail placeholder alignment, `"circle"` aspect rendering, empty state (`hide_if_empty`), and Studio CSS preview parity.
  - `blueprint_v1_2.rs` verifies `terms[].description` + `$media:<key>` seeding, omitted `description` insert (`''`), omit-preserves-upsert, `CreateOnly` `409 Conflict`, `dry_run` non-image `$media:` `422` rejection, and `ContentRead` scope check for literal `media_id`.
  - `node cms/admin/scripts/test-public-commerce-js.mjs` verifies `opendash-commerce.js` idempotent slider initialization on `.od-product-categories`, multi-column `activeIdx` dot highlight at `maxScroll`, loop wrapping, and `reducedMotion` support.
  - Sequential `cargo test` (`opendash-core`, `opendash-engine`, `--test commerce storefront_and_blocks`, `--test ops blueprint_v1_2`), `python cms/scripts/run-tests.py --changed`, `python cms/scripts/check-studio-blocks.py`, `cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --check`, `npm --prefix cms/admin run typecheck`, and `python cms/scripts/check-tier1-fast.py` pass cleanly.
- **Rollback:** Revert `S04` commit alongside `S01`–`S03`.

### Target Files to Create / Modify

#### New Files
- `cms/crates/opendash-core/src/blueprint/validate_terms.rs` — Validation helper for `BlueprintTermSpec` (`slug`, `translation_group_id` bound, `description`, trimmed `featured_image` `$media:` / hex ID) keeping `validate.rs <= 600` LOC.
- `cms/crates/opendash-engine/src/storage/blueprint/preflight_terms.rs` — Preflight helpers for `CreateOnly` term conflicts, taxonomy existence, `dry_run` image-kind checks, and `ContentRead` scope detection keeping `preflight.rs <= 600` LOC.
- `cms/admin/scripts/test-public-commerce-js.mjs` — Dedicated Node DOM test suite for `opendash-commerce.js` slider initialization on `.od-product-list` and `.od-product-categories` (auto-discovered by `check-tier1-fast.py`).

#### Modified Core, Contracts & L10n Files
- [`blueprint/mod.rs`](../../cms/crates/opendash-core/src/blueprint/mod.rs) — Add optional `description` and `featured_image` fields to `BlueprintTermSpec`.
- [`blueprint/validate.rs`](../../cms/crates/opendash-core/src/blueprint/validate.rs) — Delegate term item validation to `validate_terms.rs`.
- [`core-catalog.json`](../../cms/contracts/core-catalog.json) — Regenerated atomic contract catalog for updated `core/product-categories` schema.
- [`studio-block-consumers.json`](../../cms/scripts/fixtures/studio-block-consumers.json) — Updated `catalog_sha256` and verified production-only field consumer map for `core/product-categories`.
- [`opendash.pot`](../../cms/l10n/opendash.pot), [`vi.po`](../../cms/l10n/vi.po) — 5 new inspector field labels and options for `core/product-categories`.

#### Modified Engine Files
- [`storefront_hydration.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_hydration.rs) — Extend `ProductCategoryCardView` with thumbnail fields, left-join active image `media_assets`, and raise `limit` clamp to `48`.
- [`storefront_block_collectors.rs`](../../cms/crates/opendash-engine/src/storage/commerce/storefront_block_collectors.rs) — Parse float/int `limit` and raise clamp on `core/product-categories` target collection to `48`.
- [`categories_search.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/categories_search.rs) — Implement `Grid` (`grid`/`cards`), `Row`, `Slider`, `Pills`, `product_list.rs`-aligned headers, Studio-safe empty state, mixed-catalog thumbnails/placeholders, `show_description`, card surface/alignment, responsive pills gap, and unit tests.
- [`blocks_commerce/mod.rs`](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs) — Reuse shared commerce helpers cleanly across `product_list.rs` and `categories_search.rs`.
- [`storage/blueprint/mod.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs), [`preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs), [`ordered_writes.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/ordered_writes.rs), [`schema.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/schema.rs), [`demo_content.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/demo_content.rs) — Wire `preflight_terms`, pass `mode` + `media_map` into `apply_schema_in_tx`, coalesce `description` on insert, preserve omitted metadata on `Upsert`, and validate `featured_image` as active image.

#### Modified Server, Public JS/CSS & Test Files
- [`product-categories/block.json`](../../cms/crates/opendash-server/src/builtin_blocks/product-categories/block.json) — Add `title`, `show_thumbnail`, `show_description`, `core/empty_fallback`, `layout` (`grid`/`row`/`slider`/`pills`/`cards`), `core/carousel_controls`, `thumbnail_aspect`, `card_surface`, and `card_align`.
- [`opendash-commerce.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css) — Add `.od-cat-pills` `--od-track-gap` rules, `.od-cat-card` slider/row sizing, and `24×24px` `.od-slider-dot` hit-target parity.
- [`opendash-commerce.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js) — Generalize `initProductSliders()` to `.od-product-list, .od-product-categories`, add init guard, fix `activeIdx` at `maxScroll`, honor `reducedMotion`, and obey `loop` during autoplay.
- [`opendash-tailwind.css`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css) — Rebuilt public Tailwind stylesheet capturing all literal category/circle utility classes (`max-w-[160px]`, etc.).
- [`storefront_and_blocks.rs`](../../cms/crates/opendash-server/tests/commerce/storefront_and_blocks.rs), [`blueprint_v1_2.rs`](../../cms/crates/opendash-server/tests/ops/blueprint_v1_2.rs) — Integration tests covering `S01`–`S03`.

### Verification Plan

| Verification Check | Coverage | When Run (Sequential Cargo) |
| --- | --- | --- |
| `python cms/scripts/check-plans.py` ; `git diff --check` | Design links, SITEMAP entry, EGM slice formatting, whitespace | Before Draft approval & before PR |
| `cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --check` ; `python cms/scripts/check-studio-blocks.py` | Core catalog parity, 99-block count lock, `studio-block-consumers.json` SHA & production symbols | After `S02` schema & fixture updates |
| `npm --prefix cms/admin run build:public-tailwind` ; `npm --prefix cms/admin run typecheck` ; `node cms/scripts/check-i18n.mjs --strict` | Public CSS utilities (`max-w-[160px]`), Admin types, complete EN/VI `.po` strings | After `S02` & `S04` changes |
| `node cms/admin/scripts/test-public-commerce-js.mjs` ; `node cms/admin/scripts/test-public-blocks-js.mjs` | Commerce category slider JS + core block JS runtime regressions | After `S02` & `S04` changes |
| `cargo test --locked --manifest-path cms/Cargo.toml -p opendash-server --test commerce storefront_and_blocks` ; `--test ops blueprint_v1_2` ; `python cms/scripts/run-tests.py --changed` ; `python cms/scripts/check-tier1-fast.py` | Category SSR/preview/thumbnails/layouts, blueprint term media/`CreateOnly`/`dry_run`, changed workspace tests, static standards & LOC gates (never run `cargo` in parallel) | After `S04` implementation |

---

## Risks & Mitigations

| Risk | Likelihood | Mitigation |
| --- | --- | --- |
| Existing `layout: "cards"` pages or Studio schemas fail `FieldType::Select` validation or change appearance | Low | Keep `"cards"` in `product-categories/block.json` `layout.options` mapping identically to `CategoryLayout::Grid`, and omit media markup completely when `any_thumb == false`. |
| New utility classes emitted by `categories_search.rs` (e.g., `max-w-[160px]`) missing from compiled `opendash-tailwind.css` | Medium | Emit complete literal tokens in `categories_search.rs`, rebuild via `npm --prefix cms/admin run build:public-tailwind`, and verify output CSS size (`< 120 KiB`). |
| `validate.rs` (`595` LOC) or `preflight.rs` (`563` LOC) exceeds 600-LOC gate | High | Extract `validate_terms.rs` and `preflight_terms.rs` cleanly up front; verify with `python cms/scripts/check-standards.py`. |
| `studio-block-consumers.json` fails `check-studio-blocks.py` due to `#[cfg(test)]` or moved symbols | Medium | Map all 23 `core/product-categories` fields strictly to production symbols verified after `strip_rust_cfg_tests`, then run `check-studio-blocks.py`. |
| Mixed categories (some with thumbnails, some without) or centered `"circle"` thumbnails create ragged or collapsed heights | Medium | Detect `any_thumb` per block, render matching aspect placeholder SVG when missing, and keep `w-full` on `.od-cat-media` around `"max-w-[160px] aspect-square rounded-full mx-auto"`. |

---

## Reference Links

- [Theme Authoring Ergonomics, Storefront Polish & Commerce Capabilities Master Plan](theme-feedback-master-plan.md)
- [Wave 1 Detailed Design Specification (`theme-feedback-wave1`)](theme-feedback-wave1.md)
- [EGM Design Document Sitemap](SITEMAP.md)
