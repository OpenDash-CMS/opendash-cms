# Theme Authoring Ergonomics Follow-up: Query Keyword Safety, Explicit Column Span, Default List Rendering & Functional RGB Colors (`theme-feedback-fixes`)

- **Document ID:** `theme-feedback-fixes`
- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat (2026-12-17)
- **Date:** 2026-12-17
- **Author:** Orion
- **Baseline:** `main` @ `77e0ab4b` (post-PR `#803`)
- **Migrations:** `0` SQL migrations · **New Dependencies:** `0`
- **Goldfish Review:** Round 1 (`egm-structural` + `egm-codebase-details` · 2026-12-17 · baseline `77e0ab4b`) — 2 Blockers, 2 Majors, 1 Minor, 2 Nits resolved in spec (`colorFormat.ts` tested in `test-field-engine.mjs`, all 9 `ALLOWED_COLOR_TOKENS`, `color_media.tsx` & `allowAlpha={Boolean(field.allow_alpha)}`, strict CSS `rgb`/`rgba` whitespace + `wave2_field_sets_test.rs` assertion, empty `published_at`/locale fallback, per-file test table).

---

## Overview

Real-world theme builds surfaced four self-contained platform defects and friction points that are **not covered** by [the Theme Feedback Master Plan](theme-feedback-master-plan.md) or [Wave 1](theme-feedback-wave1.md) and touch **zero code files owned by Wave 1**:

1. **Template query keyword-only panic (`S01`):** Calling `od_products(...)` or `od_terms(...)` with keyword arguments only (e.g., `od_products(limit=8)` or `od_terms(taxonomy="category", hide_empty=true)`) panics with `index out of bounds` because `.then_some(&pos[0])` eagerly evaluates `&pos[0]` when `pos` is empty.
2. **`core/column` explicit `span: 6` stripped on save (`S01`):** Because `core/column` declares `"default": 6`, Builder normalization strips `"span": 6` when saving. When `core/row` renders a `grid_12` row with multiple columns (such as a `2×2` grid of 4 columns with `span: 6`), `column_span_classes` recomputes `def_span = 12 / active_child_count` (`3`), collapsing `2×2` into a `4`-column single row—or dropping `layout_mode` inference when `layout_mode` was omitted.
3. **`core/list` raw ISO date, English CTA & grid-cell stretched link (`S02`):** `core/list` default card rendering prints raw UTC ISO strings inside `<time>` without a `datetime` attribute or site date formatting, leaves `"Read more"` untranslated on Vietnamese (`vi`) sites, and emits `core/loop-item` `.od-loop-stretched-link` with `after:absolute after:inset-0` instead of `absolute inset-0`, causing the empty anchor to occupy cell `(1, 1)` of CSS Grid card layouts.
4. **`rgb(...)` / `rgba(...)` rejected by `FieldType::Color` (`S03`):** Theme blueprints and Studio color controls reject functional CSS colors such as `rgba(31, 31, 31, 0.25)` on `allow_alpha` color fields (like `bg_overlay` or `bg_color`), forcing theme authors to abandon block fields for custom CSS classes.

---

## The Problem

Inspecting `main` (`77e0ab4b`) directly:

1. **Eager indexing in `template_queries`:**
   - [`commerce_queries.rs#L25`](../../cms/crates/opendash-engine/src/storage/template_queries/commerce_queries.rs#L25) (`handle_od_products`) and [`args.rs#L338`](../../cms/crates/opendash-engine/src/storage/template_queries/args.rs#L338) (`parse_terms_query_spec`) write `(pos.len() == 1 && pos[0].kind() == ValueKind::Map).then_some(&pos[0])`. In Rust, `.then_some(...)` evaluates its argument eagerly before checking the boolean receiver, causing an immediate slice-bounds panic when `pos.is_empty()` (`od_products(limit=8)` or `od_terms(taxonomy="category", limit=4)`). Note `args.rs#L48` and `args.rs#L268` already use lazy `.then(|| &pos[0])`.
2. **`core/column` `span: 6` stripping vs dynamic `12 / child_count` fallback:**
   - [`column/block.json#L18-L26`](../../cms/crates/opendash-server/src/builtin_blocks/column/block.json#L18-L26) sets `"default": 6` on `span`.
   - [`document.rs#L214-L223`](../../cms/crates/opendash-core/src/builder/document.rs#L214-L223) (`BuilderDocument::strip_default_props`) and [`mutations_and_save.rs#L145-L184`](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs#L145-L184) (`strip_node_defaults`) strip any top-level prop equal to `field.default` (`6`). While `strip_node_defaults` already preserves `columns`/`gap` on `core/product-list` / `core/related-products` / `core/product-categories` (`L164-L177`), it strips `span: 6` on `core/column`.
   - At render time, [`blocks_layout_grid.rs#L318-L322`](../../cms/crates/opendash-engine/src/page/blocks_layout_grid.rs#L318-L322) derives `def_span = 12 / active_child_count` when `span` is omitted, and [`blocks_layout_grid.rs#L131-L136`](../../cms/crates/opendash-engine/src/page/blocks_layout_grid.rs#L131-L136) (`resolve_row_layout_mode`) infers `"grid_12"` from `child.props.contains_key("span")` when `layout_mode` and `columns` are absent. Stripping `span: 6` silently converts `4 × span: 6` (`2×2`) into `4 × span: 3` (`4×1`) or flips legacy inferred `grid_12` rows into `"equal"` 2-column rows.
3. **`core/list` default card formatting & `core/loop-item` stretched-link positioning:**
   - [`loop_list_renderer.rs`](../../cms/crates/opendash-engine/src/page/loop_list_renderer.rs) (`590` LOC — near the `600`-LOC cap) currently formats `<time>` at `L226` as raw `escape_html(dt)` without consulting [`format_date_with_preset`](../../cms/crates/opendash-engine/src/content_render/date_format.rs#L189) or `SiteContext`/`RenderFormattingConfig`, and defaults `readmore_label` (`L160`) to literal `"Read more"` even when `budget.locale` is Vietnamese (`vi`).
   - [`loop_engine.rs#L324`](../../cms/crates/opendash-engine/src/page/loop_engine.rs#L324) emits `<a class="od-loop-stretched-link after:absolute after:inset-0 after:z-10" ...>`. Because `after:*` only positions the `::after` pseudo-element, the `<a>` element itself stays in normal flow inside `<article>` and steals cell `(1, 1)` whenever `<article>` uses CSS Grid (including `.od-loop-item-horizontal` and custom 2-column theme cards).
4. **Functional `rgb(...)` / `rgba(...)` rejection:**
   - [`primitives.rs#L73-L81`](../../cms/crates/opendash-core/src/field_schema/primitives.rs#L73-L81) (`valid_color_value`) accepts `transparent`, `currentColor`, all `9` `ALLOWED_COLOR_TOKENS` (`var(--od-token-*)` in [`limits.rs#L57-L67`](../../cms/crates/opendash-core/src/field_schema/spec/limits.rs#L57-L67)), and `#RGB` / `#RRGGBB` / `#RRGGBBAA`, rejecting `rgb(...)` / `rgba(...)`. Notice even [`wave2_field_sets_test.rs#L296`](../../cms/crates/opendash-engine/src/page/tests/m6_s05_tests/wave2_field_sets_test.rs#L296) passes `"bg_overlay": "rgba(0,0,0,0.45)"` on `core/slide`, which silently failed `--od-slide-overlay` CSS emission.
   - [`color_media.tsx#L55-L57,L131`](../../cms/admin/src/fields/widgets/color_media.tsx#L55-L57) and [`VisualControls.tsx#L11-L78`](../../cms/admin/src/fields/controls/VisualControls.tsx#L11-L78) (`splitHexAlpha`) similarly restrict text input, swatch preview (`hexValue`), and opacity sliders (`alpha`) to hex strings only, while `VisualControls.tsx#L46` forwards `field.allow_alpha` (`undefined` when omitted) into `ColorSwatchControl`'s `allowAlpha = true` default.

---

## Goals

- **G1 (`S01` — Keyword Query Safety):** Keyword-only calls to `od_products(...)` and `od_terms(...)` never panic and return identical results to positional-map calls.
- **G2 (`S01` — `grid_12` Round-Trip Fidelity):** Saving a `core/column` with explicit `"span": 6` in Studio or Blueprint preserves `"span": 6` across normalization (`strip_default_props` / `strip_node_defaults`) without modifying `column/block.json` or `core-catalog.json`, while omitting `"span"` on equal-mode columns continues to omit it.
- **G3 (`S02` — `core/list` Card Formatting & Safe Stretched Link):** `core/list` default cards format `published_at` via site `date_format` / `timezone` / `locale` inside `<time datetime="...">formatted</time>`, localize the unmodified default `"Read more"` CTA to `"Đọc thêm"` for `vi` locales (keeping `""` and custom labels intact), stay under `600` LOC by extracting `loop_list_card.rs`, and render `.od-loop-stretched-link` with `absolute inset-0 z-10` so CSS Grid cards never shift columns.
- **G4 (`S03` — Bounded Functional `rgb`/`rgba` Colors):** `valid_color_value`, [the Unified Field Schema contract](../contracts/UNIFIED_FIELD_SCHEMA.md), and Studio color controls safely validate and edit `rgb(r, g, b)` and `rgba(r, g, b, a)` alongside hex, `transparent`, `currentColor`, and `--od-token-*` without introducing CSS injection risk or modifying `.pot`/`.po` catalogs.
- **G5 (Zero Wave-1 Collision):** All modified source files remain strictly disjoint from [Wave 1 File Ownership](theme-feedback-wave1.md#L184-L364) so both lanes develop and merge independently with zero SQLite migrations.

## Non-Goals

- **No overlap with Wave 1 (`S01`–`S06`):** Do NOT touch `media.rs`, `l10n.rs`, `vi.po`, `opendash.pot`, `core-catalog.json`, `tailwind-public.css`, `opendash-tailwind.css`, `opendash-blocks.js`, `publictemplatecontext.rs`, `enqueued_for_route.rs`, `taxonomy_render.rs`, or `storage/blueprint/*`.
- **Deferred items awaiting post-Wave-1 follow-up:** Numeric-leading or `> 64`-char slug handling in `publictemplatecontext.rs` (collides with Wave 1 `S06`), `"Products"` search-facet localization in `l10n.rs` (collides with Wave 1 `S02`), `posts_page_id` archive title & `posts_per_page` setting in `enqueued_for_route.rs`, `.od-prose a` specificity adjustment in `tailwind-public.css`, and `BlueprintEntrySpec` / `builder_preflight.rs` diagnostics remain out of scope here.
- **No `hsla(...)` / `oklch(...)` or arbitrary CSS color keywords:** Only `#hex`, `transparent`, `currentColor`, the `9` existing `--od-token-*` vars in `ALLOWED_COLOR_TOKENS`, and bounded `rgb(...)` / `rgba(...)` are added; CSS `color-mix()` or arbitrary named colors are excluded.
- **No `TokenColorField` (Design Tokens) refactor:** `TokenColorField` (`studioDesignTokenControls.tsx`) belongs to global theme design tokens (whose backend validator `valid_token_css_value` already permits `rgb`/`rgba`); its hex-only `<input type="color">` preview is outside `FieldType::Color`.
- **No pre-existing `resolve_row_layout_mode` rewrite:** Switching a `grid_12` row back to `"equal"` with default `columns: 2` without clearing children's `span` props remains governed by existing `resolve_row_layout_mode` logic (`blocks_layout_grid.rs#L118-L138`) rather than altering row/column schemas.
- **No database migrations or dependency additions.**

---

## Critical User Journeys (CUJs)

### CUJ-1: Theme Template Calls `od_products` / `od_terms` with Keyword Arguments
- **Given** a theme template renders `{% for p in od_products(limit=8, sort="price_asc") %}` or `{% for t in od_terms(taxonomy="category", hide_empty=true) %}`.
- **When** a visitor loads the page in public SSR or Studio preview.
- **Then** the server returns `HTTP 200` with the matching items instead of panicking on `pos[0]`.

### CUJ-2: Author Saves a `2×2` `grid_12` Row (`4 × span: 6`) in Studio
- **Given** a page contains a `core/row` (`layout_mode: "grid_12"`, or inferred `grid_12` without `columns`) with `4` `core/column` children each having `"span": 6`.
- **When** the author edits any sibling heading and saves via Builder (`PATCH` / `PUT`) and reloads or opens the public page.
- **Then** `"span": 6` remains stored on each `core/column`, and the public HTML renders `md:col-span-6` (`2×2`) rather than `md:col-span-3` (`4×1`).

### CUJ-3: Visitor Views `core/list` Cards and Horizontal/Grid `core/loop-item` on a Vietnamese Site
- **Given** a Vietnamese (`locale: "vi"`, `date_format: "dmy_slash"`) site renders a `core/list` default grid and a `core/loop-item` card with `card_link_to_entry: true` styled as a 2-column CSS Grid.
- **When** the page renders publicly.
- **Then** `<time datetime="2026-12-16T08:00:00Z">16/12/2026</time>` displays the localized formatted date, the default link reads `"Đọc thêm"`, and `.od-loop-stretched-link` has `absolute inset-0 z-10` without displacing grid column 1.

### CUJ-4: Author Configures `rgba(...)` Overlay Color in Blueprint and Studio
- **Given** a `core/banner` or custom `color` field with `allow_alpha: true` receives `"bg_overlay": "rgba(31, 31, 31, 0.25)"`.
- **When** Blueprint preflight, Studio Inspector, and public CSS variable emission run.
- **Then** validation succeeds, Studio displays the color swatch and opacity slider (`25%`), and public SSR emits `--od-banner-overlay:rgba(31, 31, 31, 0.25);` safely.

---

## Technical Plan (Architecture)

### 1. Keyword-Only Template Queries & Column Span Preservation (`S01`)

1. **Lazy `pos_map` evaluation (`commerce_queries.rs`, `args.rs`):**
   - Replace `(pos.len() == 1 && pos[0].kind() == ValueKind::Map).then_some(&pos[0])` with `(pos.len() == 1 && pos[0].kind() == ValueKind::Map).then(|| &pos[0])` in both [`commerce_queries.rs#L25`](../../cms/crates/opendash-engine/src/storage/template_queries/commerce_queries.rs#L25) and [`args.rs#L338`](../../cms/crates/opendash-engine/src/storage/template_queries/args.rs#L338). Both files already handle `pos.len() > 1` or non-map single positional args right after `pos_map`.
2. **Explicit `span` preservation on `core/column` (`document.rs`, `mutations_and_save.rs`):**
   - [`blocks_layout_grid.rs#L318-L322`](../../cms/crates/opendash-engine/src/page/blocks_layout_grid.rs#L318-L322) makes omitted `span` mean `12 / active_child_count` (context-dependent), whereas `column/block.json` declares a static `"default": 6` so newly added Inspector controls show a valid numeric default (`6`). Therefore `"span": 6` is NOT semantically redundant whenever `active_child_count != 2` or whenever `layout_mode` is inferred from `child.props.contains_key("span")`.
   - In [`BuilderDocument::strip_default_props`](../../cms/crates/opendash-core/src/builder/document.rs#L214-L223) and [`strip_node_defaults`](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs#L145-L184), temporarily detach `node.props.remove_entry("span")` when `node.block_id == "core/column"` before calling `schema.strip_default_props(&mut node.props)`, then restore it unconditionally (matching the existing `core/product-list` `columns`/`gap` pattern in `mutations_and_save.rs#L164-L177`).
   - Result: explicit `"span": 6` survives every save/normalize path (`BuilderDocument::strip_default_props`, `strip_document_default_props`, `PATCH /builder/nodes`, `PUT /builder`, Cloud Library commit, pattern save, template override save), while `"equal"` columns that never set `"span"` continue to omit `"span"`.

### 2. `core/list` Card Formatting & `core/loop-item` Stretched-Link Layout (`S02`)

1. **Module split for `< 600` LOC compliance:**
   - [`loop_list_renderer.rs`](../../cms/crates/opendash-engine/src/page/loop_list_renderer.rs) is currently `590` lines (`check-standards.py` blocks new/modified files exceeding `600` LOC unless already in `loc-baseline.json`).
   - Extract the default card struct/config/render helpers (`DefaultCardConfig`, `DefaultCardItem`, `default_card_display_config`, `render_default_card`, `entry_to_card_item`, `summary_to_card_item`) from `loop_list_renderer.rs` into a sibling module `cms/crates/opendash-engine/src/page/loop_list_card.rs`, loaded directly via `#[path = "loop_list_card.rs"] mod loop_list_card;` inside `loop_list_renderer.rs` (zero changes to `page/mod.rs`).
2. **Site-aware `<time>` formatting (`loop_list_card.rs`):**
   - Skip empty dates cleanly by filtering `item.published_at.map(str::trim).filter(|s| !s.is_empty())` so `Some("")` emits no `<time>` tag (matching [`blocks_entry.rs#L276`](../../cms/crates/opendash-engine/src/page/blocks_entry.rs#L276)).
   - Resolve `site_date_format` and `timezone` independently: take `fmt_cfg.date_format` (when `!s.trim().is_empty()`) falling back to `state.date_format` (and `"dmy_slash"` if empty), and take `fmt_cfg.timezone` (when `!s.trim().is_empty()`) falling back to `state.timezone` (and `"UTC"` if empty).
   - Call `DateFormatPreset::parse(Some(site_date_format))` and `crate::content_render::format_date_with_preset(dt, preset, timezone, &budget.locale)` (reusing the exact `jiff` formatter used by `core/entry-meta` in `blocks_entry.rs`).
   - Emit `<time datetime="{}">{}</time>` with `escape_html(dt)` in `datetime` and `escape_html(formatted_or_dt)` as visible text.
3. **Default `"Read more"` localization (`loop_list_card.rs`):**
   - In `default_card_display_config(props, locale)`: read `props.get("readmore_label").and_then(Value::as_str).map(str::trim)`.
   - When `None` or `Some("Read more")` (the schema default in [`core_content_sets.rs#L353`](../../cms/crates/opendash-core/src/block_schema/field_sets/core_content_sets.rs#L353)), emit `"Đọc thêm"` if `locale.trim().eq_ignore_ascii_case("vi") || locale.trim().to_ascii_lowercase().starts_with("vi-")`, else `"Read more"` (matching `core_l10n` by treating empty `locale` as `"en"`; note `date_format.rs` treats empty `locale` as `vi`, so unit tests must set explicit `"en"` or `"vi"` `budget.locale`).
   - When `Some("")`, omit the link; for any other custom non-empty value, emit that custom value verbatim.
4. **In-flow vs absolute `.od-loop-stretched-link` (`loop_engine.rs`):**
   - Update [`loop_engine.rs#L324`](../../cms/crates/opendash-engine/src/page/loop_engine.rs#L324) to emit class `"od-loop-stretched-link absolute inset-0 z-10"` instead of `"od-loop-stretched-link after:absolute after:inset-0 after:z-10"`.
   - Parent `<article>` already receives `relative od-loop-card-linked` (`L321-L322`), `.absolute`/`.inset-0`/`.z-10` already exist in `opendash-tailwind.css`, and inner interactive controls inside `.od-loop-card-linked` already have `position: relative; z-index: 20` (`tailwind-public.css#L189-L192`). Removing the empty anchor from Grid/Flex flow keeps `.od-loop-item-horizontal` and custom theme grid cards aligned cleanly.

### 3. Bounded Functional `rgb(...)` / `rgba(...)` Colors (`S03`)

1. **Pure Rust parser & validator (`primitives.rs`):**
   - Extend `valid_color_value(raw: &str) -> bool` in [`cms/crates/opendash-core/src/field_schema/primitives.rs`](../../cms/crates/opendash-core/src/field_schema/primitives.rs) alongside `#RGB`/`#RRGGBB`/`#RRGGBBAA`, `transparent`, `currentColor`, and the `9` `ALLOWED_COLOR_TOKENS`:
     - Require `raw.len() <= 48` and exact start-to-end match (rejecting any leading/trailing whitespace outside `rgb(...)`/`rgba(...)`, `\t`/`\n`, `;`, `:`, `{`, `}`, quotes, slashes, or escapes — consistent with `scoped_css.rs#L328` not calling `.trim()`).
     - Match ASCII case-insensitive `rgb(` (3 channels) or `rgba(` (4 channels) immediately followed by `(` with **no space between `rgb`/`rgba` and `(`**, ending with `)`.
     - Allow optional ASCII spaces (`' '`, `0x20` only) *inside* `(` and `)` and around `,`.
     - Channels `r`, `g`, `b`: 1–3 ASCII digits parsing to `u16 <= 255` (no `+`/`-` signs).
     - Channel `a` (`rgba` only): finite decimal within `0.0..=1.0`, accepting `"0"`, `"1"`, `"0.<1..4 digits>"`, `"1.<1..4 '0's>"`, or `".<1..4 digits>"` (no signs or scientific notation).
   - Keep `valid_color_value` uniform across all Rust consumers (`validate_non_responsive.rs`, `validate_single_spec.rs`, `scoped_css.rs`, `blocks_section.rs`, `blocks_leaf_content.rs`, `blocks_entry_field.rs`). Consistent with existing `#RRGGBBAA` behavior, backend `validate_non_responsive.rs` does **not** gate `#RRGGBBAA` or `rgba(...)` on `spec.allow_alpha` (`allowAlpha` gating is UI-only). Update [`UNIFIED_FIELD_SCHEMA.md#L55`](../contracts/UNIFIED_FIELD_SCHEMA.md#L55) to document all `9` `--od-token-*` tokens plus `rgb(...)` / `rgba(...)`.
2. **Admin/Studio color helper & UI controls (`colorFormat.ts`, `VisualControls.tsx`, `color_media.tsx`):**
   - Create `cms/admin/src/fields/colorFormat.ts` (dependency-free pure TypeScript, ready for `test-field-engine.mjs` transpilation) exporting:
     - `parseColorHexAlpha(raw: string): { rgbHex: string; alpha: number } | null`: converts `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(r, g, b)`, and `rgba(r, g, b, a)` (same strict whitespace rules: spaces inside parens/commas only, none before `(` or outer) into normalized `#rrggbb` + integer `alpha` (`0..=255`, rounding `Math.round(a * 255)`).
     - `isValidColorInput(raw: string, allowAlpha: boolean): boolean`: mirrors `valid_color_value` (exact `9` `ALLOWED_COLOR_TOKENS` from `limits.rs`, case-sensitive `'transparent'` and `'currentColor'`, `#RGB`/`#RRGGBB`/`#RRGGBBAA`, `rgb(...)`, `rgba(...)`, plus `""` for clear), rejecting `#RRGGBBAA` and `rgba(...)` when `allowAlpha === false` while accepting `rgb(...)` regardless of `allowAlpha`.
   - In [`VisualControls.tsx`](../../cms/admin/src/fields/controls/VisualControls.tsx#L11-L78), replace `splitHexAlpha` with `parseColorHexAlpha`, and pass `allowAlpha={Boolean(field.allow_alpha)}` to `ColorSwatchControl` (`L46`) so fields omitting `allow_alpha` do not fall back to `ColorSwatchControl`'s `allowAlpha = true` default while hiding the opacity slider.
   - In [`color_media.tsx`](../../cms/admin/src/fields/widgets/color_media.tsx#L55-L134), derive **both** `hexValue` (`parsed?.rgbHex` fallback to theme hex / `#000000`) and `alpha` (`allowAlpha && parsed && parsed.alpha < 255 ? ... : ''`) via `parseColorHexAlpha(value)` so color swatches and `<input type="color">` preserve `rgb`/`rgba` preview color and opacity, and replace the inline text regex at `L131` with `isValidColorInput(next, allowAlpha)`. Keep all existing `__("...")` / `_x("...")` strings untouched so `check-i18n.mjs --strict` and `.pot`/`.po` catalogs stay unchanged.
   - Transpile and test `colorFormat.ts` inside [`cms/admin/scripts/test-field-engine.mjs`](../../cms/admin/scripts/test-field-engine.mjs) (`transpileTsFile`) so `check-tier1-fast.py` and `npm test` execute it automatically.

---

## Alternatives Considered

1. **Removing `"default": 6` from `core/column` in `block.json` instead of preserving `"span"` during stripping:**
   - *Rejected:* Changing `column/block.json` requires regenerating/modifying `cms/contracts/core-catalog.json`, which collides directly with Wave 1 (`S03`/`S04`), and removes the sensible `6` default shown to Studio Inspector controls when `span` is unset. Preserving `"span"` on `core/column` in `strip_default_props`/`strip_node_defaults` mirrors the existing `core/product-list` `columns`/`gap` mechanism and keeps `core-catalog.json` untouched.
2. **Adding `"Read more"` -> `"Đọc thêm"` to `cms/l10n/vi.po` and `CoreL10n`:**
   - *Rejected for this parallel lane:* `l10n.rs`, `opendash.pot`, and `vi.po` are actively owned by Wave 1 (`S02`/`S04`). Resolving the unmodified `"Read more"` default directly in `loop_list_card.rs` matches existing `vi` locale helpers cleanly and can optionally move into `CoreL10n` after Wave 1 merges if desired.
3. **Fixing `.od-loop-stretched-link` via `tailwind-public.css` instead of `loop_engine.rs`:**
   - *Rejected:* `tailwind-public.css` and `opendash-tailwind.css` are owned by Wave 1 (`S05`) and Wave 2. Emitting `absolute inset-0 z-10` directly in `loop_engine.rs` reuses utility classes already compiled into `opendash-tailwind.css` with zero CSS bundle churn.
4. **Adding CSS `hsla(...)` or arbitrary color strings alongside `rgba(...)`:**
   - *Rejected:* `rgb(...)`/`rgba(...)` convert deterministically to `#rrggbb` + `0..255` alpha for HTML `<input type="color">` and the existing Studio opacity slider, while strict ASCII bounds prevent CSS injection without bloating parser complexity.

---

## Non-Functional Requirements

- **Backward Compatibility:**
  - Positional calls `od_products({...})` and `od_terms("tax", {...})` continue working identically.
  - Existing `equal` `core/row` documents without `span` keep omitting `span` on `core/column`.
  - Custom `readmore_label` values (including `""` to hide the link) on `core/list` are preserved verbatim.
  - Existing hex, `transparent`, `currentColor`, and `--od-token-*` values keep identical validation and serialization behavior.
- **Security:** `valid_color_value` enforces strict ASCII bounds (`<= 48` bytes, digits/commas/dots/parens/spaces only) so no style attribute or `--od-*` CSS variable breakout is possible across `scoped_css.rs`, `blocks_section.rs`, or `blocks_entry_field.rs`.
- **Code Size & Standards:** All modified and newly created `.rs` and `.ts` files stay strictly under `600` LOC (`loop_list_renderer.rs` drops well below `500` LOC after extracting `loop_list_card.rs`). Zero changes to SQLite schema (`0` migrations) and zero new Cargo/npm dependencies.

---

## Detailed Implementation Plan

### Slice S01: Keyword-Only Template Queries & `core/column` Span Preservation

- **Dependencies:** None (clean `main` @ `77e0ab4b`).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/template_queries/commerce_queries.rs`
  - `cms/crates/opendash-engine/src/storage/template_queries/args.rs`
  - `cms/crates/opendash-core/src/builder/document.rs`
  - `cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs`
  - `cms/crates/opendash-core/src/builder/tests/tests/suite_03.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/row_grid12_responsive_test.rs`
  - `cms/crates/opendash-server/tests/builder/field_sets_integration.rs`
- **Acceptance Criteria:**
  - Keyword-only `od_products(limit=8)` and `od_terms(taxonomy="...", hide_empty=true)` execute without panic and match positional map query behavior in `field_sets_integration.rs`.
  - `BuilderDocument::strip_default_props` and `strip_document_default_props` preserve explicit `"span": 6` on `core/column` (across `2×2` `4 × span: 6`, `6/3/3`, `1 × span: 6`, and omitted-`layout_mode` rows) while continuing to keep omitted `"span"` omitted in `"equal"` rows.
  - `python3 cms/scripts/run-tests.py --check` passes cleanly.
- **Rollback:** Revert the `S01` changes in the 4 source files and 3 test files; zero stored data format or schema changes.

### Slice S02: `core/list` Date/CTA Localization & `core/loop-item` Stretched-Link Layout

- **Dependencies:** None (can follow `S01` sequentially on the same branch).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/page/loop_list_card.rs` *(new)*
  - `cms/crates/opendash-engine/src/page/loop_list_renderer.rs`
  - `cms/crates/opendash-engine/src/page/loop_engine.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs`
- **Acceptance Criteria:**
  - `loop_list_card.rs` and `loop_list_renderer.rs` are both `< 600` LOC.
  - `core/list` default cards render `<time datetime="<raw>"><formatted></time>` using `context.fmt_cfg` falling back to `state.date_format`/`state.timezone` and `format_date_with_preset`, and render `"Đọc thêm"` for `vi` locales when `readmore_label` is omitted or `"Read more"` (while preserving `""` and custom strings).
  - `core/loop-item` with `card_link_to_entry: true` in public SSR emits `<a class="od-loop-stretched-link absolute inset-0 z-10" ...>`, and omits `.od-loop-stretched-link` in Studio preview.
- **Rollback:** Remove `loop_list_card.rs` and revert `loop_list_renderer.rs` / `loop_engine.rs`; zero CSS/JS bundle rebuilds required.

### Slice S03: Bounded `rgb(...)` / `rgba(...)` Color Support

- **Dependencies:** None (independent from `S01`/`S02`; executed sequentially on the same worktree).
- **File Ownership:**
  - `cms/crates/opendash-core/src/field_schema/primitives.rs`
  - `cms/crates/opendash-core/src/field_schema/tests/tests/suite_02.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/wave2_field_sets_test.rs`
  - `cms/admin/src/fields/colorFormat.ts` *(new)*
  - `cms/admin/src/fields/controls/VisualControls.tsx`
  - `cms/admin/src/fields/widgets/color_media.tsx`
  - `cms/admin/scripts/test-field-engine.mjs`
  - `docs/contracts/UNIFIED_FIELD_SCHEMA.md`
- **Acceptance Criteria:**
  - `valid_color_value` accepts `rgb(0, 128, 255)` and `rgba(31, 31, 31, 0.25)` (including `.5`, `0`, `1`, uppercase `RGBA(...)`) and rejects out-of-range channels (`256`, `-1`), out-of-range alpha (`1.5`, `-0.1`), space before `(` (`rgb (0, 0, 0)`), trailing semicolons/whitespace/tabs/newlines, and `> 48`-byte inputs; `wave2_field_sets_test.rs` verifies `--od-slide-overlay:rgba(0,0,0,0.45)` emission.
  - `parseColorHexAlpha` and `isValidColorInput` handle `#hex`, `transparent`, `currentColor`, all `9` `ALLOWED_COLOR_TOKENS`, and `rgb`/`rgba` cleanly, gate `#RRGGBBAA` and `rgba(...)` behind `allowAlpha`, pass `allowAlpha={Boolean(field.allow_alpha)}` in `VisualControls.tsx`, drive the swatch preview (`hexValue`), `alpha` preservation, and opacity slider in Studio, and introduce zero new i18n keys.
  - `node cms/admin/scripts/test-field-engine.mjs`, `npm --prefix cms/admin run typecheck`, `npm --prefix cms/admin run build`, and Rust field schema / CSS tests pass.
- **Rollback:** Remove `colorFormat.ts` and revert `primitives.rs`, `suite_02.rs`, `wave2_field_sets_test.rs`, `VisualControls.tsx`, `color_media.tsx`, `test-field-engine.mjs`, and `UNIFIED_FIELD_SCHEMA.md`.

---

### Target Files to Create/Modify

1. **Create:**
   - `cms/crates/opendash-engine/src/page/loop_list_card.rs` — Extracted `core/list` default card config/rendering with site date formatting (`<time datetime>`) and locale-aware default CTA (`"Đọc thêm"` / `"Read more"`), keeping `loop_list_renderer.rs` under `600` LOC.
   - `cms/admin/src/fields/colorFormat.ts` — Dependency-free `parseColorHexAlpha` and `isValidColorInput` helpers for `#hex`, `transparent`, `currentColor`, all `9` `--od-token-*` vars, `rgb(...)`, and `rgba(...)`.
2. **Modify:**
   - [`cms/crates/opendash-engine/src/storage/template_queries/commerce_queries.rs`](../../cms/crates/opendash-engine/src/storage/template_queries/commerce_queries.rs) — Lazy `.then(|| &pos[0])` in `handle_od_products`.
   - [`cms/crates/opendash-engine/src/storage/template_queries/args.rs`](../../cms/crates/opendash-engine/src/storage/template_queries/args.rs) — Lazy `.then(|| &pos[0])` in `parse_terms_query_spec`.
   - [`cms/crates/opendash-core/src/builder/document.rs`](../../cms/crates/opendash-core/src/builder/document.rs) — Preserve explicit `span` on `core/column` in `BuilderDocument::strip_default_props`.
   - [`cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs`](../../cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs) — Preserve explicit `span` on `core/column` in `strip_node_defaults`.
   - [`cms/crates/opendash-engine/src/page/loop_list_renderer.rs`](../../cms/crates/opendash-engine/src/page/loop_list_renderer.rs) — Delegate default card rendering to `loop_list_card`, passing `context` / `state` / `budget.locale`.
   - [`cms/crates/opendash-engine/src/page/loop_engine.rs`](../../cms/crates/opendash-engine/src/page/loop_engine.rs) — Replace `after:absolute after:inset-0 after:z-10` with `absolute inset-0 z-10` on `.od-loop-stretched-link`.
   - [`cms/crates/opendash-core/src/field_schema/primitives.rs`](../../cms/crates/opendash-core/src/field_schema/primitives.rs) — Bounded `rgb(...)` / `rgba(...)` parsing inside `valid_color_value`.
   - [`cms/admin/src/fields/controls/VisualControls.tsx`](../../cms/admin/src/fields/controls/VisualControls.tsx) — Use `parseColorHexAlpha` and `allowAlpha={Boolean(field.allow_alpha)}` in `ColorControl`.
   - [`cms/admin/src/fields/widgets/color_media.tsx`](../../cms/admin/src/fields/widgets/color_media.tsx) — Use `parseColorHexAlpha` (for `hexValue`, `alpha`, and opacity preservation) & `isValidColorInput` in `ColorSwatchControl`.
   - [`docs/contracts/UNIFIED_FIELD_SCHEMA.md`](../contracts/UNIFIED_FIELD_SCHEMA.md) — Document all `9` `--od-token-*` tokens and `rgb(...)` / `rgba(...)` under `FieldType::Color`.
   - [`cms/crates/opendash-core/src/builder/tests/tests/suite_03.rs`](../../cms/crates/opendash-core/src/builder/tests/tests/suite_03.rs) — Verify `BuilderDocument::strip_default_props` preserves `core/column` `span: 6`.
   - [`cms/crates/opendash-engine/src/page/tests/m6_s05_tests/row_grid12_responsive_test.rs`](../../cms/crates/opendash-engine/src/page/tests/m6_s05_tests/row_grid12_responsive_test.rs) — Verify `2×2` (`4 × span: 6`), `6/3/3`, `1 × span: 6`, and omitted-`layout_mode` rows survive `strip_document_default_props`.
   - [`cms/crates/opendash-server/tests/builder/field_sets_integration.rs`](../../cms/crates/opendash-server/tests/builder/field_sets_integration.rs) — Verify keyword-only `od_products(...)` and `od_terms(...)` render without panic.
   - [`cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs`](../../cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs) — Verify `core/list` `<time datetime>` formatting, empty date omission, `"Đọc thêm"` / `"Read more"` CTA defaults, and `.od-loop-stretched-link` `absolute inset-0 z-10`.
   - [`cms/crates/opendash-core/src/field_schema/tests/tests/suite_02.rs`](../../cms/crates/opendash-core/src/field_schema/tests/tests/suite_02.rs) — Verify `valid_color_value` positive/negative `rgb`/`rgba` bounds and rejection of space-before-`(` / injection chars.
   - [`cms/crates/opendash-engine/src/page/tests/m6_s05_tests/wave2_field_sets_test.rs`](../../cms/crates/opendash-engine/src/page/tests/m6_s05_tests/wave2_field_sets_test.rs) — Assert `--od-slide-overlay:rgba(0,0,0,0.45)` CSS output on `core/slide`.
   - [`cms/admin/scripts/test-field-engine.mjs`](../../cms/admin/scripts/test-field-engine.mjs) — Transpile `colorFormat.ts` and test `parseColorHexAlpha` and `isValidColorInput` (including all `9` tokens and `allowAlpha` gating).

---

### Verification Plan

- **Tier 0 (between `S01` and `S02`, `S02` and `S03`):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` *(after `S03`)*
- **Tier 1 (once after `S03` and after `git fetch origin main && git merge origin/main`):**
  - `python3 cms/scripts/check-tier1-fast.py` *(covers `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `admin-unit-tests` including `test-field-engine.mjs`, `git diff --check`)*
  - `node cms/admin/scripts/test-field-engine.mjs`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  - `python3 cms/scripts/run-tests.py --changed`
  - Targeted regression tests covering all 4 fixes (`suite_03`, `row_grid12_responsive_test`, `field_sets_integration`, `v3_blocks_test`, `suite_02`, `wave2_field_sets_test`).
- **Drift Check:** Run `/egm-drift-report` on `feat/theme-feedback-fixes` before Step 6 report.
