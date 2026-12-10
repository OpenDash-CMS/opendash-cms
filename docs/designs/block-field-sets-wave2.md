# Block Field Sets & Core Blocks V4 Restructuring — Wave 2 (Layout, Media, Interactive, Social & Site Chrome + `core/icon`)

* **Status:** Approved
* **Approved By:** Owner
* **Approval Evidence:** Owner chat approval ("duyệt") on 2026-12-10
* **Date:** 2026-12-10
* **Author:** Orion / Elephant
* **Feature Branch:** `feat/block-field-sets-wave2` (`0` migrations; base `origin/main` `2791cb56`)
* **Reserved Migrations:** None (`0` SQL migrations; stays at `0084`, `468/1,024` compiled schema objects = `45.7%`)
* **New Dependencies:** None (`0` Cargo/npm dependencies added)
* **Predecessor Spec:** [Block Field Sets Engine, 20 Core Field Sets & Core Blocks V4 Restructuring (Wave 1)](block-field-sets-wave1.md)
* **Architecture Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md), [ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md)
* **Goldfish Review:** [Goldfish Rounds 1–2](reviews/block-field-sets-wave2/goldfish_review_report.md) (`4`-agent swarm: `egm-structural` [`flash`], `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`; `0` Blocker / `0` Major remaining).

---

## Overview & Scope Clarification

Wave 1 ([block-field-sets-wave1.md](block-field-sets-wave1.md)) delivered the `block_field_sets` resolution engine, 20 canonical `core/*` Field Sets, legacy prop normalizers (`legacy_props.{rs,ts}`), and restructured all **11** Commerce & Query/Loop blocks. This **Wave 2** specification executes the second phase of the 3-Wave roadmap defined in Wave 1 §1:

1. **Engine Ergonomics & Reveal Runtime Refinements (`opendash-core` + Page Runtime):**
   - Add per-field CSS variable override support (`field_css_vars: BTreeMap<String, String>`) to `BlockFieldSetDirective` (valid in flattened, non-repeater directives only; forbidden in `Scoped` mode) so blocks like `core/section`, `core/row`, `core/column`, `core/card`, `core/slider`, `core/slide`, and `core/popup` retain their exact `--od-{sec,row,col,card,slider,slide,popup}-*` contracts when sharing `core/background_media`, `core/grid_layout`, `core/box_surface`, and `core/carousel_controls`.
   - Widen `core/box_spacing` (`padding: 0..=256px`, `margin: -128..=256px`) to match `FieldType::Spacing` bounds (`validate_non_responsive.rs`), align `core/background_media` `bg_focal_x` / `bg_focal_y` to `step: 1, unit: "%"` (`CssUnit::Percent`), and complete `core/motion_reveal` runtime support (`zoom_in` + `reveal_delay` `100/200/300ms` across `blocks_layout_surface.rs`, `blocks_section.rs`, `card/render.html`, `tailwind-public.css`, rebuilt `opendash-tailwind.css`, and rebuilt `opendash-tailwind-runtime.js`).
2. **Restructure 28 Existing Core Blocks Across 4 Domains:**
   - **Layout & Structure (7):** `core/section`, `core/row`, `core/column`, `core/stack`, `core/card`, `core/divider`, `core/spacer`.
   - **Media (4):** `core/image`, `core/video`, `core/gallery`, `core/embed`.
   - **Interactive & Social (9):** `core/tabs`, `core/tab-panel`, `core/accordion`, `core/accordion-item`, `core/slider`, `core/slide` *(gains `core/background_media`)*, `core/popup`, `core/social-follow`, `core/social-share`.
   - **Site Chrome, Forms & Utility (8):** `core/site-brand`, `core/menu`, `core/language-switcher`, `core/search-form`, `core/contact-form`, `core/template-part`, `core/toc`, `core/breadcrumbs`.
   - Blocks whose domains already use minimal, non-duplicative fields (`core/spacer`, `core/accordion`, `core/accordion-item`, `core/site-brand`, `core/menu`, `core/language-switcher`, `core/search-form`, `core/contact-form`, `core/template-part`, `core/breadcrumbs`) explicitly retain `0` Field Sets to prevent over-abstraction.
3. **Introduce Block `#69`: `core/icon` (`68 -> 69` Core Blocks) & Fix End-to-End Custom Theme Icon Pipeline:**
   - Native block (`58 NativeRust + 11 CompiledTemplate = 69`), reusing the existing **50** built-in icons in `CORE_ICONS` ([icons.rs](../../cms/crates/opendash-core/src/icons.rs)) plus theme-scoped custom `icons/*.svg` assets via `IconNonceTable` ([nonces.rs](../../cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs)), with graceful rendering when a theme-specific custom icon disappears on theme switch and inclusion in `LOOP_ITEM_CORE_ALLOWLIST`.
   - Repairs latent custom-icon gaps discovered during Wave 2 audit across MiniJinja `LocalIconBatch`, `field_hydrate`, public/Studio entry budgets, native icon filters (`tab-panel`, `entry-field`, `button`, `badge`), `/api/admin/builder/icons`, and `IconPickerControl`.
4. **Clarification on `core/post-comments`:**
   - An earlier chat footer note casually wrote `mở core/post-comments`, whereas the committed Wave 2 roadmap in [block-field-sets-wave1.md](block-field-sets-wave1.md#L27-L31) specifies opening **`core/icon` (`68 -> 69`)**. Repository-wide checks confirm `post-comments` does not exist in `cms/` or `docs/` and requires its own database migration, moderation API, and spam policy. Wave 2 delivers **`core/icon` (`#69`)** with `0` SQL migrations and `0` new dependencies.

---

## Problem & Current Baselines

### Schema, CSS-Var, Preset & Icon Pipeline Drift Across Wave 2

1. **Custom CSS variable suffixes (`css_var`) differ per container block:**
   - `core/box_surface` declares `bg_color` with `css_var: "--od-box-bg"`, `core/grid_layout` declares `gap` with `css_var: "--od-grid-gap"`, and `core/background_media` omits `css_var`. Meanwhile, `core/section` requires `--od-sec-bg`, `--od-sec-bg-img`, `--od-sec-overlay`, `--od-sec-fx`, `--od-sec-fy` (`m6_s05_tests/suite_03.rs`), `core/row` requires `--od-row-gap`, `core/column` requires `--od-col-bg`, `core/card` requires `--od-card-bg` (`card/render.html`), `core/slider` requires `--od-slider-gap` (`tailwind-public.css`), and `core/popup` requires `--od-popup-bg`.
   - Without `field_css_vars` on `BlockFieldSetDirective`, blocks would break existing CSS tokens/tests or have to omit shared Field Sets.
2. **Wave 2 prop types, presets, `legacy_props` & renderer parity gaps:**
   - `core/slider` (`slides_per_view`: `"1".."6"`, including `slider/block.json:57-102` presets using string `"1"`, `"2"`, `"3"`, `"5"` and responsive `{"desktop":"5","mobile":"2"}`) and `core/gallery` (`columns`: `"1".."6"` responsive strings; `gap`: `"8"|"16"|"24"` strings) store string numbers, whereas `core/carousel_controls` and `core/grid_layout` define integer `Range` fields (`1..=6` and `0..=64`). Converting `core/slider` without updating `slider/block.json` presets fails `validate_block_schema` (`validate.rs:270`), and existing `legacy_props.{rs,ts}` `normalize_numeric_prop` handles only scalar strings (`"3" -> 3`), not responsive objects.
   - Wave 1 `normalize_aspect_ratio_value` (`legacy_props.rs:58-63`, `legacy_props.ts:61-65`) maps `"landscape" -> "4_3"` for `product-list`, `product-gallery`, and `related-products`, whereas Wave 2 `core/image`, `core/video`, `core/gallery`, and `core/card` treat `"landscape"` as `"16_9"` — requiring separate Wave-2-scoped mapping so Wave 1 stays unchanged.
   - `core/card` uses `surface_style`, `media_ratio`, and legacy `tone: "outline"|"ghost"` (where `tone_cls` always overrides `surface_cls` in old `card/render.html:2-3`). Under `core/box_surface` + `core/media_frame`, `card/render.html` also needs `"none"` / `"subtle"` surface alignment with `box_surface_classes` (`blocks_layout_surface.rs:164-196`), `"glow"` hover, `"sm"`/`"full"` radii, `"3_2"`/`"21_9"`/`"3_4"`/`"4_5"` ratios, and `zoom_in`/`reveal_delay`. Meanwhile, `card/render.html:18` keeps `{{ icon.name }}` (required by `block_stmt_walker.rs:60-70` `OdIconNameArg::FieldNamePath`), fed by `field_hydrate/mod.rs:274-284`.
   - `blocks_interactive.rs:375` clamps `autoplay_seconds` to `12` (`carousel_controls` allows `15`); `blocks_layout.rs:247-280` & `blocks_popup.rs:76-79` lack `"theme"`/`"sm"`/`"full"` radii; `blocks_leaf.rs:190` hardcodes `<video class="w-full rounded-lg">` without `aspect_ratio`/`radius` reading; `blocks_media_share.rs:90-131` hardcodes `"8"|"16"|"24"` gallery gaps and lacks `"3_2"`, `"21_9"`, `"4_5"`, `"theme"`, `"2xl"`, `"full"`.
3. **Engine gaps on `box_spacing`, `background_media`, `motion_reveal` & `i18n` skip lists:**
   - `core/box_spacing` caps `padding` at `0..=128` and `margin` at `-64..=128`, whereas Wave 2 blocks allow `-128..=256`.
   - `core/background_media` sets `bg_focal_x`/`bg_focal_y` to `step: 5, unit: None`, whereas `core/section` requires `step: 1, unit: "%"` (`CssUnit::Percent`).
   - `blocks_layout_surface.rs` (`reveal_attr_and_mark_js` at `:324-344` AND `mark_declarative_reveal_js` at `:346-361`) ignores `"zoom_in"` and `reveal_delay`, and `tailwind-public.css` (`600` LOC) + `opendash-tailwind-runtime.js` lack `zoom_in`/`reveal_delay` CSS rules.
   - `i18n-inventory.mjs:45` (`authored` skip list) currently contains only `default`, `defaults`, `default_children`, `presets`, `props`, `values`, `data`, `rows`, `entries`, `sample`, so directive fields (`use_field_set`, `pick`, `omit`, `flatten`, `field_conditions`, `field_css_vars`) must be skipped explicitly across `i18n-inventory.mjs`, `extract.rs`, `metadata_sources.rs`, and `cms/admin/src/i18n/metadata.ts`.
4. **Module LOC headroom & broken custom theme icon pipeline:**
   - [node_renderer.rs](../../cms/crates/opendash-engine/src/page/node_renderer.rs) (`585` LOC) sits `15` lines below the `600` LOC ceiling (`check-standards.py`), and `blocks_interactive.rs` (`476` LOC) risks growth unless shared slide/carousel helpers are cleanly placed.
   - Custom theme `icons/*.svg` assets currently fail silently inside declarative blocks (`install_icon_function` in `policy/nonces.rs:291-336` initializes `LocalIconBatch::default()` with empty `custom_icons`), inside `field_hydrate/mod.rs:279` and `blocks_interactive.rs:55,263` (`lookup_core_icon_paths` only), inside public/Studio entry renders (`entry_lookup.rs`, `render_entry_builder_preview.rs`, `entry_builder_snapshot.rs` never call `set_custom_icons`), and in Studio UI (`routes/builder.rs:44-47` returns `{ core_icons, theme_icons }` while `api/builder.ts:39` expects `{ icons }`, and `VisualControls.tsx` `IconPickerControl` lists only static `CORE_ICONS`).

### Goals & Non-Goals

**Goals:**
- Standardize all applicable Wave 2 blocks onto shared `core/*` Field Sets while preserving backward compatibility for all stored JSON props, presets, CSS custom properties, and unit/E2E tests.
- Deliver `field_css_vars` on `BlockFieldSetDirective` cleanly in Flatten mode (forbidden in Scoped mode and inside `Repeater` fields) and upgrade dual-shape numeric normalization in Rust and TypeScript.
- Deliver `core/icon` (Block `#69`) with built-in (`50`) + custom SVG icon support across the entire hydration/template/entry/Admin pipeline, graceful missing-icon handling (without breaking strict `'Bad_Icon!'` validation), and full `68 -> 69` parity (`LOOP_ITEM_CORE_ALLOWLIST`, tests, skills, `cms/l10n/`).
- Keep all edited source files under `600` LOC (`<= 480` LOC for new modules) by splitting `declarative_renderer.rs` from `node_renderer.rs` and placing reusable HTML/cascade helpers cleanly in `html_helpers.rs`.

**Non-Goals:**
- Implementing `core/post-comments` or any SQL migration, comments moderation, or DB schema changes.
- Restructuring Wave 3 blocks (`heading`, `text`, `button`, `badge`, `stats`, `feature-list`, `logo-strip`, `testimonial`, `countdown`, `banner`, `html`, `search-results`, `entry-*`, `archive-*`, `pattern-ref`) — reserved for Wave 3.
- Modifying `theme.json` `MAX_THEME_FIELD_SETS = 64` or `MAX_EXPANDED_SPECS_PER_SET = 48`.
- Forcing minimal 1–4 field or domain-specific Chrome blocks onto Field Sets via artificial `omit` lists.

---

## Critical User Journeys (CUJs)

- **CUJ-W2-1 (Zero-Loss Legacy Layout Rendering & Re-Save):** An existing site has saved `core/section`, `core/card`, `core/slider`, and `core/gallery` pages using `surface_style: "glass"`, `media_ratio: "16_9"`, `tone: "outline"`, responsive string `slides_per_view: {"desktop":"5","mobile":"2"}`, and `gap: "16"`. Opening the page in Studio or rendering it publicly normalizes values automatically (`surface: "glass"`, `aspect_ratio: "16_9"`, `tone: "default", surface: "bordered", bg_color: "transparent"`, `slides_per_view: {"desktop":5,"mobile":2}`, `gap: 16`) with exact CSS vars (`--od-sec-*`, `--od-card-bg`, `--od-slider-gap`, `--od-grid-gap`) and zero data loss.
- **CUJ-W2-2 (Hero `core/slide` with `background_media` & Motion Reveal):** A Studio author adds `core/slider` with `core/slide` children, configures a slide background image + focal point + dark overlay + `text_scheme: "light"` using `core/background_media` (matching `core/section`), and sets a card to `reveal: "zoom_in"` with `reveal_delay: "200"`. Public HTML and Studio Preview render slide background/overlay layers (`--od-slide-*`) cleanly clipped inside `.od-slide`, accessible contrast text, and delayed zoom reveal (`data-od-reveal="zoom_in" data-od-reveal-delay="200"`).
- **CUJ-W2-3 (Composable `core/icon` & Theme Custom SVGs Across Sections & Loops):** An author drops `core/icon` inside a `core/column` or inside a `core/loop-item` card, picks either one of the `50` `CORE_ICONS` or a theme custom `icons/*.svg` directly in `IconPickerControl`, picks `style: "soft"`, `size: "lg"`, and optional accessible label/link. If the site switches to another theme that lacks that custom icon, the public page renders cleanly (omitting both missing SVG and any empty anchor link) while Studio preview displays a non-breaking dashed placeholder naming the missing icon key.
- **CUJ-W2-4 (Theme Developer Reusing Field Sets + `field_css_vars`):** A theme author creates `blocks/hero-tile/block.json` referencing `"use_field_set": "core/box_surface"` with `"flatten": true` and `"field_css_vars": { "bg_color": "--od-tile-bg" }`. Schema parsing succeeds, emits `--od-tile-bg` on the `Color` spec, validates CSS var syntax (`^--od-[a-z0-9-]{1,48}$`) + uniqueness across the block, and skips directive metadata keys in `i18n-inventory.mjs`.

---

## Technical Design

### Field Sets Engine, Directive Schema & Reveal Runtime

#### `field_css_vars` on `BlockFieldSetDirective`
- **Files:** `cms/crates/opendash-core/src/block_schema/field_sets/{mod.rs, directive_rules.rs, expand.rs, tests.rs}`, `cms/scripts/i18n-inventory.mjs`, `cms/crates/opendash-engine/src/l10n/{extract.rs, metadata_sources.rs}`, `cms/admin/src/i18n/metadata.ts`, `cms/l10n/{error_codes.json, opendash.pot, vi.po}`.
- **Struct Change (`mod.rs`):** Add to `BlockFieldSetDirective` (`#[serde(deny_unknown_fields)]`, matched via `"use_field_set"`):
  ```rust
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub field_css_vars: BTreeMap<String, String>,
  ```
- **Validation Rules (`directive_rules.rs` + `expand.rs`):**
  1. Reject non-empty `field_css_vars` in `Scoped` mode (`!directive.flatten && !directive.field_css_vars.is_empty()`) and when nested inside a `Repeater` field (`in_repeater`), returning explicit `Err("...")` diagnostics registered in `cms/l10n/error_codes.json` + `.pot`/`.po`.
  2. For every `(field_key, css_var)` in `directive.field_css_vars`:
     - Verify `field_key` exists in the directive's **retained leaf data fields** after `omit`/`pick` filtering (`Group` containers, omitted keys, and unknown keys fail loudly).
     - If `css_var.is_empty()` (`""`), explicitly clear `spec.css_var = None`. Note ordering: because Scoped rejection happens on `!directive.flatten`, a flattened theme-level `block_field_sets` entry can clear `css_var: ""` so downstream `Scoped` callers inherit a clean `css_var: None` field.
     - Otherwise verify BOTH `valid_css_var_name(&css_var)` (`^--od-[a-z0-9-]{1,48}$`, `primitives.rs:83-92`) AND `field_supports_css_var(&spec)` matching `validate_context_capabilities` (`validate_context_caps.rs:76-88`: `Number | Range | RadioButtons | Color | Spacing`, non-`multiple` non-`options_source` `Select`, and `MediaFieldKind::Image` `Media`; rejects `Text`, `Boolean`, `Url`, `Link`, `Icon`, `Media(Video)`, `Gallery`, `Repeater`), then set `spec.css_var = Some(css_var)`.
  3. Downstream `validate_field_specs` enforces per-block `css_var` uniqueness across all expanded fields.
- **`i18n` Non-Translatable Skip Parity:** Preserve `label` extraction (so flattened accordion titles like `"Background & Overlay"` and `"Gap"` translate cleanly), while adding `"use_field_set"`, `"pick"`, `"omit"`, `"flatten"`, `"field_conditions"`, and `"field_css_vars"` to `authored` / skip sets in `i18n-inventory.mjs:45`, `extract.rs:427-438`, `metadata_sources.rs:170-186`, and `cms/admin/src/i18n/metadata.ts:11`.

#### `core/box_spacing`, `core/background_media`, and `core/motion_reveal`
1. **`core/box_spacing` (`core_layout_sets.rs`):** Widen bounds to `padding`: `min: 0.0, max: 256.0` and `margin`: `min: -128.0, max: 256.0` (matching `FieldType::Spacing` platform caps).
2. **`core/background_media` (`core_layout_sets.rs`):** Update `bg_focal_x` and `bg_focal_y` to `step: Some(1.0)` and `unit: Some(CssUnit::Percent)` (`%`, default `50`). Note for `core/section`: merging `text_scheme` into `core/background_media` aligns options to `auto|light|dark` (`"Text Color Scheme"`), adds `allow_alpha: true` on `bg_color`, conditions `bg_focal_x/y` on `bg_image != ""`, and keeps `reveal`/`reveal_delay` cleanly after `"Background & Overlay"`.
3. **`core/motion_reveal` Runtime (`blocks_layout_surface.rs`, `blocks_section.rs`, `card/render.html`, `cms/admin/src/tailwind-public.css`, `opendash-tailwind.css`, `opendash-tailwind-runtime.js`):**
   - Update **both** `reveal_attr_and_mark_js` (`blocks_layout_surface.rs:324-344`) **and** `mark_declarative_reveal_js` (`blocks_layout_surface.rs:346-361`) via one shared helper accepting optional `reveal_delay`:
     - Active `reveal` values: `"fade_up" | "fade_in" | "zoom_in"` (`"none"` / other -> no attribute).
     - Active `reveal_delay` values (emitted only when `reveal` is active): `"100" | "200" | "300"` -> emits ` data-od-reveal-delay="{ms}"`.
     - Sets `budget.needs_blocks_js = true` whenever `reveal` is active and `!is_preview`.
   - Wire both `reveal` and `reveal_delay` in `blocks_section.rs`, `blocks_layout_surface.rs`, and `card/render.html`.
   - In `cms/admin/src/tailwind-public.css` (`600` LOC currently; keep single-line rules matching `:453-457` for compactness): add `[data-od-reveal="zoom_in"][data-od-reveal-pending="1"]{transform:scale(.95)}`, `[data-od-reveal-delay="100"]{transition-delay:100ms}`, `[data-od-reveal-delay="200"]{transition-delay:200ms}`, `[data-od-reveal-delay="300"]{transition-delay:300ms}`, plus `[data-od-popup-radius="sm"]` / `[data-od-popup-radius="full"]` / `[data-od-popup-radius="theme"]`. Rebuild **both** `opendash-tailwind.css` AND `opendash-tailwind-runtime.js`.

#### Shared Container Style & Media Helpers (`slide`, `card`, `column`, `popup`, `gallery`, `video`)
To eliminate duplicated helpers and avoid pushing `blocks_interactive.rs` (`476` LOC) past `550` LOC:
- **Background Media Layers (`blocks_section.rs` + `blocks_interactive.rs` + `blocks_layout.rs`):** Extract `pub(super) fn build_background_media_layers(...)` in `blocks_section.rs` parameterized by CSS var prefix (`--od-sec-*` vs `--od-slide-*`) and video/preview flags. Update `blocks_interactive::render_slide` (and its caller in `blocks_layout.rs:431-437`) to receive `hydration_media`, `is_preview`, and `&mut budget`, render `.od-slide` with `relative overflow-hidden` and inline CSS *consumers* (`background-color:var(--od-slide-bg,transparent)`, `background-image:var(--od-slide-bg-img,none)`, `min-height:var(--od-slide-min-h,0px)` matching `blocks_section.rs:174-188` — not inline `--od-*` declarations, so responsive `@media` rules from `scoped_css.rs` win cleanly), emit background image/video/overlay/scheme layers (`budget.needs_blocks_js = true` on `bg_video` when `!is_preview`), and wrap slide padding + `{children_html}` inside `<div class="od-slide-inner relative z-10 ...">`.
- **`core/card/render.html` Alignment:** Keep existing `box_surface_classes` (`blocks_layout_surface.rs:164-237`) unchanged so Wave 1 `loop-item`/`product-buy-box`/`mini-cart` are unaffected; align `card/render.html` directly to match `box_surface_classes`:
  - `surface == "none"` -> `'bg-transparent border-0 shadow-none'` (and skip `tone_cls` background/border so `"none"` truly stays unstyled).
  - `surface == "subtle"` -> `'bg-od-surface-alt border border-od-border text-od-text'`.
  - `radius`: add `'sm' -> 'rounded-sm'` and `'full' -> 'rounded-full'`.
  - `hover_effect`: add `'glow' -> 'hover:border-od-primary hover:shadow-md'` (exact match to `blocks_layout_surface.rs:252-257`).
  - `aspect_ratio` (with `media_ratio` fallback): add `3_2 -> aspect-[3/2]`, `21_9 -> aspect-[21/9]`, `3_4 -> aspect-[3/4]`, `4_5 -> aspect-[4/5]`.
  - `reveal` & `reveal_delay`: render `data-od-reveal` (`fade_up|fade_in|zoom_in`) and `data-od-reveal-delay` (`100|200|300`).
  - Keep `{{ icon.name }}` in `card/render.html:18` (required by `block_stmt_walker.rs:60-70`).
- **Media Frame & Responsive Numeric Helpers (`blocks_media_share.rs`, `blocks_leaf.rs`, `html_helpers.rs`):**
  - Extract `pub(super) fn media_frame_classes(aspect_ratio: &str, object_fit: Option<&str>, radius: &str) -> Vec<String>` in `blocks_media_share.rs` (handling all `8` ratios including `3_2`, `21_9`, `4_5` and all `8` radii including `theme -> rounded-od-card`, `2xl -> rounded-2xl`, `full -> rounded-full`, while omitting `object-*` when `object_fit` is `None` for `<video>` in `blocks_leaf.rs:190`). Keep `core/video` default `radius: "lg"` to preserve existing video styling.
  - Extract `pub(super) fn responsive_positive_int_or_str_cascade(...)` in `html_helpers.rs` (`31` LOC) preserving desktop->tablet fallback (`tablet = desktop` when omitted, keeping `v2_blocks_test.rs:180,236` `"od-slider-cols-2 md:od-slider-cols-5"` exact) for both `render_slider` and `render_gallery`. Raise `render_slider` `autoplay_seconds` clamp (`blocks_interactive.rs:375`) from `12` to `15`, emit `style="gap:var(--od-slider-gap,{desktop_gap}px)"` on `<div class="od-slider-track ...">` (matching `tailwind-public.css:230` & `render_row`), and render `render_gallery` gaps using resolved desktop `gap` in `--od-grid-gap` (`style="gap:var(--od-grid-gap,{desktop_gap}px)"` for grid; `column-gap:var(--od-grid-gap,{desktop_gap}px)` + item `margin-bottom:var(--od-grid-gap,{desktop_gap}px)` for masonry).
- **`core/column` & `core/popup` Radius Parity (`blocks_layout.rs`, `blocks_layout_surface.rs`, `blocks_popup.rs`):** Support `"theme"` (`rounded-od-card`) and `"full"` (`rounded-full`) on `render_column` (including when `surface != "none"`) and `"theme"`, `"sm"`, `"full"` on `render_popup` (`data-od-popup-radius`).

---

### New Core Block `#69`: `core/icon` & End-to-End Custom Icon Pipeline

#### `core/icon` Contract (`builtin_blocks/icon/block.json`)
- **`schema_version`:** `1`, **`id`:** `"core/icon"`, **`title`:** `"Icon"`, **`category`:** `"content"`, **`render`:** `"native"`, **`supports_children`:** `false`, **`allowed_contexts`:** `["*"]`.
- **Fields (`9` Top / `9` Leaf / `9` Specs):**
  1. `icon` (`FieldType::Icon`, `default: "star"`) — built-in (`50` `CORE_ICONS`) or active theme custom SVG (`icons/*.svg`).
  2. `style` (`FieldType::Select`, `options: ["plain", "soft", "solid", "bordered"]`, `default: "plain"`).
  3. `size` (`FieldType::RadioButtons`, `options: ["xs", "sm", "md", "lg", "xl"]`, `default: "md"`).
  4. `color` (`FieldType::Color`, `default: null`, `css_var: "--od-icon-color"`).
  5. `bg_color` (`FieldType::Color`, `default: null`, `css_var: "--od-icon-bg"`, `condition: style != "plain"`).
  6. `align` (`FieldType::RadioButtons`, `options: ["left", "center", "right"]`, `default: "left"`, `responsive: true`).
  7. `label` (`FieldType::Text`, `default: ""`).
  8. `link` (`FieldType::Link`, `default: null`).
  9. `"use_field_set": "core/box_spacing"` (`"flatten": true`, `"omit": ["padding"]`) -> `margin` (`-128..=256px`).

#### Complete Custom Theme Icon Pipeline Fix (`IconNonceTable`, `field_hydrate`, Entry/Preview Budgets & Admin UI)
1. **`IconNonceTable::has_icon` & MiniJinja `LocalIconBatch` Propagation (`template_sec/nonces.rs`, `policy/nonces.rs`):**
   - Add `pub fn has_icon(&self, name: &str) -> bool` returning `self.custom_icons.contains_key(name) || lookup_core_icon_paths(name).is_some()`.
   - Fix `policy/nonces.rs::install_icon_function` (`L291-336`): forward `existing.custom_icons.clone()` into the `LocalIconBatch`'s table (or check `&existing.custom_icons` during registration) so custom SVG icons resolve inside all declarative `render.html` templates (`core/card`, custom theme blocks).
   - Scoped graceful fallback in `install_icon_function` (preserving strict validation tests): pass `allow_missing_custom_icons: bool` (`true` for `block_render.rs` declarative blocks; `false` for strict theme templates in `composition_tests/suite_01.rs:162-169`). Even when `allow_missing_custom_icons == true`, ALWAYS return `Err` if `!valid_custom_icon_name(name)` (so `'Bad_Icon!'` stays `Err`), CSS class invalid, or quota/HTML caps overflow (`> 64` unique icons / `> 256` uses / `> 512 KiB`); ONLY return `Ok(String::new())` when `valid_custom_icon_name(name)` passes and neither `CORE_ICONS` nor `custom_icons` contains that key (theme switch case). Static `od_icon('literal')` calls in `theme_validator.rs` (`parse_od_icon_call_ext`, `L24-32`) intentionally remain core-only in Wave 2 (avoiding AST-walker churn), while dynamic `od_icon(icon.name)` via `FieldNamePath` (`L34-41`) handles all custom theme SVGs across native and declarative blocks.
2. **Entry & Studio Preview Budget Seeding (`entry_lookup.rs` / `entry_builder_body.rs`, `render_entry_builder_preview.rs`):** Call `budget.icon_nonces.set_custom_icons(...)` from `active` cleanly in public entry rendering (`entry_lookup.rs:299-307` in `<= 3` lines or inside `entry_builder_body.rs` so `entry_lookup.rs` stays well below `600` LOC from its current `593` LOC) and inside `render_entry_builder_preview_with_theme_and_budget` (`render_entry_builder_preview.rs:269-279`, which automatically covers `entry_builder_snapshot.rs:392-398`), so custom icons work inside normal posts/pages/patterns as well as template overrides.
3. **Hydration & Native Block Icon Guards (`field_hydrate/mod.rs`, `html_helpers.rs`, `blocks_leaf_content.rs`, `blocks_leaf_actions.rs`, `blocks_interactive.rs`, `blocks_entry_field.rs`):**
   - Update `field_hydrate/mod.rs:274-284` to accept string OR legacy `{"name": s}` object AND permit `lookup_core_icon_paths(n).is_some() || valid_custom_icon_name(n)` (still hydrating to `json!({ "name": n })` so `od_icon(icon.name)` works).
   - Add one shared helper in `cms/crates/opendash-engine/src/page/html_helpers.rs`: `render_icon_nonce_or_placeholder(budget: &mut RenderBudget, name: &str, class: Option<&str>, is_preview: bool) -> ApiResult<Option<String>>`. It returns `Ok(None)` immediately when `name.trim().is_empty()`, checks `budget.icon_nonces.has_icon(name)` before calling `register_icon_against`, and on a missing valid non-empty icon returns `Ok(None)` in public mode or `Ok(Some("[? {name}]"))` preview badge when `is_preview` (so optional-icon callers `button`, `badge`, `tab-panel`, and `entry-field` NEVER render `[empty icon]` when blank!). Emit the `[empty icon]` preview indicator solely in `core/icon::render_icon` when the user explicitly clears `icon` to `""`.
4. **`core/icon` Rendering & Accessibility Details (`blocks_leaf_content.rs`):**
   - Distinguish omitted `"icon"` key (default `"star"` after `strip_default_props`) from explicit `""` (cleared icon). If resolved icon is empty or missing in public mode (`None`), **suppress the entire `<a>` link wrapper too (`return Ok(String::new())`)** so no empty clickable link is emitted.
   - Styling: `xs=w-4 h-4`, `sm=w-5 h-5`, `md=w-6 h-6`, `lg=w-8 h-8`, `xl=w-10 h-10`; base wrapper classes per `style`: `plain -> "inline-flex items-center justify-center text-od-primary"`, `soft -> "inline-flex items-center justify-center rounded-lg p-2 bg-od-primary/10 text-od-primary"`, `solid -> "inline-flex items-center justify-center rounded-lg p-2 bg-od-primary text-od-primary-text"`, `bordered -> "inline-flex items-center justify-center rounded-lg p-2 border border-od-border text-od-primary"`, with inline `color:var(--od-icon-color)` / `background-color:var(--od-icon-bg)` when set.
   - Accessibility: SVG keeps `aria-hidden="true"`. When `link` is present, set `aria-label` on `<a>` (`link.label` falling back to `icon.label`); when unlinked and `icon.label` is non-empty, set `role="img" aria-label="..."` on the wrapper `<span>`.
5. **Admin API & UI Picker (`routes/builder.rs`, `cms/admin/src/api/builder.ts`, `cms/admin/src/fields/controls/VisualControls.tsx`, `loop_validation.ts`):**
   - `routes/builder.rs:44-47` returns `{ core_icons, theme_icons, icons }` where `icons: BuilderIconItem[]` (`{ name, svg, source }`) contains full standalone `<svg viewBox="...">...</svg>` strings for all `50` `CORE_ICONS` + active theme `custom_icons` (so existing caller `StudioBlockCatalog.tsx` consumes `res.icons` cleanly with zero changes needed to `StudioBlockCatalog.tsx`). `IconPickerControl` (`VisualControls.tsx`) fetches `getBuilderIcons()`, renders `item.svg` directly (preserving custom theme `viewBox` dimensions instead of nesting inside `viewBox="0 0 24 24"`), and updates stale `"Search 48 core icons…"` copy at `L149`. Sync `'core/badge'` and `'core/icon'` in `cms/admin/src/builder/document/loop_validation.ts`.

#### `68 -> 69` Registry & Ecosystem Parity Checklist
Update every test, doc, allowlist, and l10n file asserting `68` core blocks:
- **Core / Embedded:** `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs` (`58 NativeRust + 11 CompiledTemplate = 69`), `cms/crates/opendash-core/src/builder/types.rs` (`LOOP_ITEM_CORE_ALLOWLIST` + `"core/icon"`), `cms/crates/opendash-core/src/builder/agent_ops.rs` (`extract_node_summary` `"core/icon"` arm), `cms/crates/opendash-core/src/revisions/block_diff.rs` (`default_label_for_node` `"core/icon"` arm), `cms/crates/opendash-core/src/schemas.rs` (`ai_docs_markdown` `68 -> 69` + `core/icon`).
- **Engine / Server / Tests:** `cms/crates/opendash-engine/src/storage/page/types.rs` (`68 -> 69`), `cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs` (`68 -> 69`), `cms/crates/opendash-engine/src/l10n/metadata_benchmark_tests.rs:58-62` (`68 -> 69`), `cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs:296` (`68 -> 69`), `cms/crates/opendash-server/tests/builder/interactive_blocks_test.rs:26` (`68 -> 69`), `cms/crates/opendash-server/tests/builder/studio_template_blocks.rs:36` (`68 -> 69`).
- **Admin / Skills / Theme Kit / L10n:** `cms/admin/src/builder/document/loop_validation.ts`, `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py` (`BUILTIN_CORE_BLOCKS`), `.agents/skills/opendash-theme-authoring/{SKILL.md, references/remote-site-assembly.md, references/studio-blocks-catalog.md}`, `.agents/skills/opendash-stitch-to-theme/SKILL.md`, `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`, `cms/l10n/{opendash.pot, vi.po, error_codes.json}`.

---

## Backward Compatibility & Legacy Prop Normalization

- **Files:** `cms/crates/opendash-core/src/block_schema/legacy_props.rs`, `cms/admin/src/builder/document/legacy_props.ts`, `cms/admin/scripts/test-builder-legacy-props.mjs`.
- **Dual-Shape Numeric Helper (Rust + TypeScript):**
  - Upgrade `normalize_numeric_prop(props, key)` so that scalar strings (`"3"`) AND responsive objects (`{ "desktop": "5", "mobile": "2" }`) parse integer leaves idempotently into JSON numbers (`{ "desktop": 5, "mobile": 2 }`).
- **Wave 2 Per-Block Legacy Rules (preserving Wave 1 `normalize_aspect_ratio_value` `"landscape" -> "4_3"` untouched):**
  1. **`core/slider`:** `normalize_numeric_prop` on `"slides_per_view"`, `"gap"`, `"autoplay_seconds"` (plus updating `slider/block.json:57-102` `presets` directly to integer `1, 2, 3, 5`).
  2. **`core/gallery`:** `normalize_numeric_prop` on `"columns"`, `"gap"` + Wave-2 media helper `normalize_media_aspect_ratio_value` on `"aspect_ratio"` (`"landscape" -> "16_9"`, `"classic" -> "4_3"`, `"square" -> "1_1"`, `"portrait" -> "3_4"`).
  3. **`core/image` & `core/video`:** `normalize_media_aspect_ratio_value` on `"aspect_ratio"` (`"landscape" -> "16_9"`).
  4. **`core/card`:**
     - Evaluate `tone` overrides **first** (matching old `card/render.html:2-3` where `tone_cls` always wins over `surface_cls`):
       - `tone == "outline"`: set `tone = "default"`, set `surface = "bordered"`, set `bg_color = "transparent"` (if `bg_color` absent).
       - `tone == "ghost"`: set `tone = "default"`, set `surface = "none"`.
     - Then migrate `surface_style -> surface` (removing `surface_style`; `"unstyled" -> "none"`; only inserting into `surface` if `surface` is still unset after `tone` override!).
     - Migrate `media_ratio -> aspect_ratio` (removing `media_ratio`, applying `normalize_media_aspect_ratio_value`).
     - Unwrap legacy `icon: { "name": s } -> s` (if `icon` is an object with string `name`).
- **Direct Render Tree Normalization (`node_renderer.rs`, `loop_engine.rs`):**
  - In `render_node` (`node_renderer.rs`) and `render_loop_subtree_node` (`loop_engine.rs`), construct a local normalized `Cow<BlockNode>` (normalizing cloned props via `normalized_block_props` before calling `apply_field_defaults`, `compute_child_native_parent`, `resolve_row_layout_mode`, `render_native_container`, `render_declarative_node`, `render_native_leaf`, and `render_loop_declarative_node`), ensuring identical behavior across SQLite, preview API, and direct unit tests without mutating caller inputs.

---

## Complete 29-Block Wave 2 Field Set Mapping

Counts below report **`Top-level Data / Leaf Data / Total Specs`** (`flatten: true` with non-empty `label` adds `od_fs_acc_{n}` + `od_fs_end_{n}` to Total Specs only, matching Wave 1). Every block stays within the Wave 1 budget (`Top <= 21 / Leaf <= 21 / Specs <= 29`):

| # | Block (`render`) | Before (`T/L/S`) | After (`T/L/S`) | `use_field_set` Directives (`flatten: true`), `omit` / `defaults` / `field_css_vars` / `field_conditions` & Own Fields |
|---|---|---|---|---|
| 1 | `core/section` (`native`) | `20/20/22` | `21/21/25` | `core/background_media` (`flatten: true`, `label: "Background & Overlay"`, `defaults: { "bg_overlay": "transparent" }`, `field_css_vars: { "bg_color": "--od-sec-bg", "bg_image": "--od-sec-bg-img", "bg_overlay": "--od-sec-overlay", "bg_focal_x": "--od-sec-fx", "bg_focal_y": "--od-sec-fy" }`), `core/motion_reveal` (`flatten: true`), `core/box_spacing` (`flatten: true`, `label: "Gap"`); owns `tag`, `content_width`, `bleed`, `full_screen`, `surface`, `spacing_y`, `border`, `sticky`, `min_height` (`--od-sec-min-h`). *(Previous `text_scheme` moves into `core/background_media`.)* |
| 2 | `core/row` (`native`) | `10/10/10` | `10/10/10` | `core/grid_layout` (`flatten: true`, `defaults: { "columns": 2 }`, `field_css_vars: { "gap": "--od-row-gap" }`, `field_conditions: { "columns": [[{ "field": "layout_mode", "op": "eq", "value": "equal" }]] }`), `core/box_spacing` (`flatten: true`); owns `layout_mode`, `v_align`, `h_align`, `reverse_mobile`, `stack_below`, `equal_rows`. |
| 3 | `core/column` (`native`) | `13/13/13` | `13/13/13` | `core/box_surface` (`flatten: true`, `omit: ["tone", "hover_effect"]`, `defaults: { "surface": "none", "radius": "none" }`, `field_css_vars: { "bg_color": "--od-col-bg" }`), `core/box_spacing` (`flatten: true`); owns `span`, `row_span`, `order`, `text_align`, `v_align`, `z_index`, `sticky`, `sticky_offset`. |
| 4 | `core/stack` (`native`) | `12/12/12` | `12/12/12` | `core/flex_alignment` (`flatten: true`, `defaults: { "wrap": true }`), `core/box_surface` (`flatten: true`, `omit: ["tone", "bg_color", "hover_effect"]`, `defaults: { "surface": "none", "radius": "theme" }`, `field_conditions: { "radius": [[{ "field": "surface", "op": "neq", "value": "none" }]] }`), `core/box_spacing` (`flatten: true`); owns `z_index`, `max_width`, `center_box`. |
| 5 | `core/card` (`render.html`) | `15/15/15` | `16/16/16` | `core/media_frame` (`flatten: true`, `omit: ["object_fit", "radius"]`, `defaults: { "aspect_ratio": "16_9" }`), `core/box_surface` (`flatten: true`, `defaults: { "surface": "bordered", "radius": "theme" }`, `field_css_vars: { "bg_color": "--od-card-bg" }`), `core/motion_reveal` (`flatten: true`), `core/box_spacing` (`flatten: true`, `omit: ["margin"]`, `defaults: { "padding": { "top": 20, "right": 20, "bottom": 20, "left": 20 } }`); owns `image`, `media_position`, `icon`, `icon_style`, `align`, `featured`, `card_link`. |
| 6 | `core/divider` (`native`) | `6/6/6` | `6/6/6` | `core/box_spacing` (`flatten: true`, `omit: ["padding"]`); owns `line_style`, `thickness`, `width_pct`, `align`, `color`. |
| 7 | `core/spacer` (`native`) | `1/1/1` | `1/1/1` | `0` sets (YAGNI — single field `height` `--od-spacer-h`). |
| 8 | `core/image` (`native`) | `7/7/7` | `7/7/7` | `core/media_frame` (`flatten: true`, `defaults: { "aspect_ratio": "auto", "object_fit": "cover", "radius": "lg" }`); owns `image`, `alt`, `caption`, `link`. |
| 9 | `core/video` (`native`) | `5/5/5` | `7/7/7` | `core/media_frame` (`flatten: true`, `omit: ["object_fit"]`, `defaults: { "aspect_ratio": "auto", "radius": "lg" }`); owns `video`, `poster`, `controls`, `muted`, `loop`. |
| 10 | `core/gallery` (`native`) | `11/11/11` | `11/11/11` | `core/grid_layout` (`flatten: true`, `defaults: { "columns": 3, "gap": 16 }`), `core/media_frame` (`flatten: true`, `omit: ["object_fit"]`, `defaults: { "aspect_ratio": "4_3", "radius": "lg" }`), `core/box_spacing` (`flatten: true`); owns `images`, `captions`, `layout`, `lightbox`, `show_captions`. |
| 11 | `core/embed` (`native`) | `8/8/8` | `8/8/8` | `core/box_spacing` (`flatten: true`, `omit: ["padding"]`); owns `url`, `title`, `aspect_ratio` (includes `"fixed"`), `height`, `poster`, `caption`, `radius`. |
| 12 | `core/tabs` (`native`) | `5/5/5` | `5/5/5` | `core/box_spacing` (`flatten: true`); owns `style`, `default_tab`, `aria_label`. |
| 13 | `core/tab-panel` (`native`) | `3/3/3` | `3/3/3` | `core/box_spacing` (`flatten: true`, `omit: ["margin"]`, `defaults: { "padding": { "top": 16, "right": 0, "bottom": 0, "left": 0 } }`); owns `title`, `icon`. |
| 14 | `core/accordion` (`render.html`) | `3/3/3` | `3/3/3` | `0` sets (intentional minimalism — `style`, `allow_multiple`, `open_first`). |
| 15 | `core/accordion-item` (`render.html`) | `2/2/2` | `2/2/2` | `0` sets (minimal item fields `title`, `open_by_default`). |
| 16 | `core/slider` (`native`) | `8/8/8` | `8/8/8` | `core/carousel_controls` (`flatten: true`, `defaults: { "slides_per_view": 1, "loop": true }`, `field_css_vars: { "gap": "--od-slider-gap" }`), `core/box_spacing` (`flatten: true`, `omit: ["padding"]`); owns `aria_label` (presets updated to integer `slides_per_view`). |
| 17 | `core/slide` (`native`) | `2/2/2` | `10/10/12` | `core/background_media` (`flatten: true`, `label: "Background"`, `defaults: { "bg_overlay": "transparent" }`, `field_css_vars: { "bg_color": "--od-slide-bg", "bg_image": "--od-slide-bg-img", "bg_overlay": "--od-slide-overlay", "bg_focal_x": "--od-slide-fx", "bg_focal_y": "--od-slide-fy" }`), `core/box_spacing` (`flatten: true`, `omit: ["margin"]`); owns `min_height` (`--od-slide-min-h`). |
| 18 | `core/popup` (`native`) | `12/12/14` | `12/12/14` | `core/box_surface` (`flatten: true`, `omit: ["surface", "tone", "hover_effect"]`, `defaults: { "radius": "xl" }`, `field_css_vars: { "bg_color": "--od-popup-bg" }`), `core/box_spacing` (`flatten: true`, `omit: ["margin"]`, `defaults: { "padding": { "top": 24, "right": 24, "bottom": 24, "left": 24 } }`); owns `config_section`, `popup_id`, `aria_label`, `close_on_backdrop`, `show_close_button`, `open_on_hash`, `style_section`, `position`, `width` (`--od-popup-w`), `full_height`, `backdrop_style`. |
| 19 | `core/social-follow` (`render.html`) | `13/13/15` | `13/13/15` | `core/box_spacing` (`flatten: true`, `omit: ["margin"]`, `defaults: { "padding": { "top": 8, "right": 0, "bottom": 8, "left": 0 } }`); owns `heading`, `channels_section` + 7 channel toggles, `style_section` + `display_style`, `button_size`, `align`, `open_new_tab`. |
| 20 | `core/social-share` (`native`) | `12/12/12` | `12/12/12` | `core/box_spacing` (`flatten: true`); owns `heading`, 6 share toggles, `custom_url`, `display_style`, `align`. |
| 21 | `core/site-brand` (`native`) | `9/9/9` | `9/9/9` | `0` sets (brand-specific logo/inverse/tagline controls). |
| 22 | `core/menu` (`native`) | `11/11/11` | `11/11/11` | `0` sets (nav slot/drawer/depth controls). |
| 23 | `core/language-switcher` (`native`) | `3/3/3` | `3/3/3` | `0` sets (`style`, `label_mode`, `align`). |
| 24 | `core/search-form` (`native`) | `6/6/6` | `6/6/6` | `0` sets (`placeholder`, `submit_label`, type filter & label source). |
| 25 | `core/contact-form` (`native`) | `4/4/4` | `4/4/4` | `0` sets (`form_id`, `submit_label`, `select_placeholder`, `style`). |
| 26 | `core/template-part` (`native`) | `1/1/1` | `1/1/1` | `0` sets (`part_key`). |
| 27 | `core/toc` (`native`) | `5/5/5` | `5/5/5` | `core/box_spacing` (`flatten: true`, `omit: ["padding"]`); owns `title`, `max_level`, `style`, `collapsible_mobile`. |
| 28 | `core/breadcrumbs` (`native`) | `5/5/5` | `5/5/5` | `0` sets (`separator`, `show_home_icon`, `hide_on_home`, `align`, `color` `--od-bc-color`). |
| 29 | **`core/icon` (`native`, NEW `#69`)** | `—` | `9/9/9` | `core/box_spacing` (`flatten: true`, `omit: ["padding"]`); owns `icon`, `style`, `size`, `color` (`--od-icon-color`), `bg_color` (`--od-icon-bg`), `align` (`responsive: true`), `label`, `link`. |

---

## Feature-First Module Split Plan (`< 600` LOC Compliance)

Checked on branch `feat/block-field-sets-wave2`:
- `cms/crates/opendash-engine/src/page/node_renderer.rs`: **`585` LOC**.
  - **Split:** Move `render_declarative_node` and `push_unavailable_placeholder*` (`lines 102-239`, ~138 lines) into new module **`cms/crates/opendash-engine/src/page/declarative_renderer.rs`** (`<= 220` LOC), expose `pub(super) struct RenderEnv`, `node_preview_kind`, `root_attrs_for`, and `push_unavailable_placeholder*` on `node_renderer.rs`, and wire `mod declarative_renderer;` in `page/mod.rs`. `node_renderer.rs` drops to `~455` LOC even after S03 normalization.
- `cms/crates/opendash-engine/src/page/html_helpers.rs` (**`31` LOC** currently): Commit shared `render_icon_nonce_or_placeholder` (`S02`) and `responsive_positive_int_or_str_cascade` (`S04`) to `html_helpers.rs` (`~90` LOC total) rather than inflating `blocks_interactive.rs` (`476` LOC) or `blocks_leaf_content.rs` (`300` LOC).
- Remaining files keep headroom: `entry_lookup.rs` (`593` LOC — keep `set_custom_icons` strictly `<= 3` lines or inside `entry_builder_body.rs` so `entry_lookup.rs` stays well below `600` LOC), `blocks_section.rs` (`194`), `blocks_layout.rs` (`488`), `blocks_layout_surface.rs` (`361`), `blocks_media_share.rs` (`464`), `blocks_leaf.rs` (`324`), `blocks_leaf_actions.rs` (`332`), `blocks_popup.rs` (`129`), `legacy_props.rs` (`216`), `legacy_props.ts` (`204`), `policy/nonces.rs` (`399`), `nonces.rs` (`358`), `agent_ops.rs` (`530` + small icon summary arm), `schemas.rs` (`496`).

---

## Alternatives Considered & Tradeoffs

| Decision | Chosen Option | Rejected Alternative & Why |
|---|---|---|
| Per-block CSS var names on shared sets | Add `field_css_vars` on `BlockFieldSetDirective` (Flatten only) | Replacing `--od-sec-*`/`--od-row-gap`/`--od-col-bg`/`--od-card-bg`/`--od-slider-gap`/`--od-popup-bg` breaks existing themes & tests; separate copies of `background_media`/`box_surface` duplicate schemas. |
| Wave 2 new block | `core/icon` (`68 -> 69`) | `core/post-comments` requires comments SQL migration & moderation API; [block-field-sets-wave1.md](block-field-sets-wave1.md#L27-L31) allocates `core/icon` to Wave 2. |
| Small/chrome blocks (`spacer`, `accordion`, `menu`, `site-brand`, `embed`) | Keep `0` sets (or spacing-only on `embed`/`divider`/`toc`) | Wrapping `menu` in `core/flex_alignment` (omitting 4 fields) or forcing `media_frame` on `embed` (unique `aspect_ratio: "fixed"` + `height`) is over-abstraction. |
| Aspect ratio `"landscape"` alias | Wave-2 media helper (`"landscape" -> "16_9"`) separate from Wave 1 (`"4_3"`) | Changing global `normalize_aspect_ratio_value` breaks existing Wave 1 Commerce/list card presets and tests. |

---

## Non-Functional Requirements (NFRs)

- **Security & Sanitization:** `field_css_vars` enforces `valid_css_var_name` (`^--od-[a-z0-9-]{1,48}$`, `primitives.rs:83-92`) and `field_supports_css_var` (`validate_context_caps.rs:76-88`). `core/icon` `link` reuses `sanitize_link_props`, `IconNonceTable` strips `<script>`/`on*` in SVGs, and `od_icon` continues rejecting invalid icon names (`'Bad_Icon!'`) and quota/byte overflows with `Err`.
- **Zero Page Failure on Theme Switch:** Missing custom SVG icons never fail public HTML rendering (`""` returned cleanly on public site, with empty `<a>` link suppressed; `[? name]` indicator in Studio preview only).
- **LOC & Tier-1 Determinism:** All `.rs`/`.ts`/`.tsx` files strictly `< 600` LOC (`<= 480` LOC for new modules); `0` SQL migrations; `0` new Cargo/npm crates; all `69` core blocks, `tailwind` bundles, and `cms/l10n/` catalogs stay synchronized.

---

## Detailed Implementation Plan

### Slice S01: Field Set Engine (`field_css_vars`, `box_spacing`, `background_media`), Motion Reveal Runtime & L10n Parity

- **Dependencies:** None
- **File Ownership:**
  - `cms/crates/opendash-core/src/block_schema/field_sets/mod.rs`
  - `cms/crates/opendash-core/src/block_schema/field_sets/directive_rules.rs`
  - `cms/crates/opendash-core/src/block_schema/field_sets/expand.rs`
  - `cms/crates/opendash-core/src/block_schema/field_sets/core_layout_sets.rs`
  - `cms/crates/opendash-core/src/block_schema/field_sets/tests.rs`
  - `cms/scripts/i18n-inventory.mjs`
  - `cms/crates/opendash-engine/src/l10n/{extract.rs, metadata_sources.rs}`
  - `cms/admin/src/i18n/metadata.ts`
  - `cms/l10n/{error_codes.json, opendash.pot, vi.po}`
  - `cms/crates/opendash-engine/src/page/blocks_layout_surface.rs`
  - `cms/crates/opendash-engine/src/page/blocks_section.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/card/render.html`
  - `cms/admin/src/tailwind-public.css`
  - `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css, opendash-tailwind-runtime.js}`
- **Acceptance Criteria:**
  - [x] `BlockFieldSetDirective` parses `field_css_vars: BTreeMap<String, String>`, rejects non-empty `field_css_vars` in `Scoped` mode or inside `Repeater` fields, validates keys against retained leaf fields, clears `css_var` on `""`, validates non-empty values via `valid_css_var_name` (`^--od-[a-z0-9-]{1,48}$`) + `field_supports_css_var`, and registers all new `Err(...)` literals in `cms/l10n/{error_codes.json, opendash.pot, vi.po}`.
  - [x] `core/box_spacing` bounds widened (`padding: 0..=256`, `margin: -128..=256`); `core/background_media` focal points use `step: 1, unit: Some(CssUnit::Percent)`.
  - [x] Both `reveal_attr_and_mark_js` and `mark_declarative_reveal_js` (`blocks_layout_surface.rs`), `blocks_section.rs`, `card/render.html`, `tailwind-public.css`, rebuilt `opendash-tailwind.css`, and rebuilt `opendash-tailwind-runtime.js` support `data-od-reveal="zoom_in"` and `data-od-reveal-delay="100|200|300"`.
  - [x] Directive metadata keys (`use_field_set`, `pick`, `omit`, `flatten`, `field_conditions`, `field_css_vars`) are skipped cleanly across `i18n-inventory.mjs`, `extract.rs`, `metadata_sources.rs`, and `cms/admin/src/i18n/metadata.ts` while `label` stays translatable.
- **Rollback:** Revert S01 commit; zero schema or stored-data format changes.

### Slice S02: New Block `#69` (`core/icon`), End-to-End Custom Icon Pipeline, `declarative_renderer.rs` Split, Registry & L10n Parity

- **Dependencies:** `S01`
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/icon/block.json` *(new)*
  - `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`
  - `cms/crates/opendash-template-sec/src/template_sec/{nonces.rs, policy/{nonces.rs, block_render.rs, composition_cache.rs, preview.rs, trusted_loader.rs}}`
  - `cms/crates/opendash-engine/src/field_hydrate/mod.rs`
  - `cms/crates/opendash-engine/src/storage/public_content/entry_builder_body.rs` *(kept `entry_lookup.rs` untouched `< 600` LOC)*
  - `cms/crates/opendash-engine/src/storage/builder/context_and_lists/render_entry_builder_preview.rs`
  - `cms/crates/opendash-core/src/builder/{types.rs, agent_ops.rs}`
  - `cms/crates/opendash-core/src/revisions/block_diff.rs`
  - `cms/crates/opendash-core/src/schemas.rs`
  - `cms/crates/opendash-engine/src/storage/page/types.rs`
  - `cms/crates/opendash-engine/src/page/{mod.rs, html_helpers.rs, node_renderer.rs, blocks_leaf_content.rs, blocks_leaf_actions.rs, blocks_interactive.rs, blocks_entry_field.rs}`
  - `cms/crates/opendash-engine/src/page/declarative_renderer.rs` *(new)*
  - `cms/crates/opendash-server/src/routes/builder.rs`
  - `cms/admin/src/{api/builder.ts, fields/controls/VisualControls.tsx, builder/document/loop_validation.ts}`
  - `cms/l10n/{error_codes.json, opendash.pot, vi.po}`
- **Acceptance Criteria:**
  - [x] `core/icon` embeds cleanly (`58 NativeRust + 11 CompiledTemplate = 69 Core Blocks`), enters `LOOP_ITEM_CORE_ALLOWLIST` in Rust (`types.rs`) + TS (`loop_validation.ts`, alongside `'core/badge'`), updates `agent_ops.rs` & `block_diff.rs` summary/label helpers, and renders built-in (`50`) & custom theme SVGs with accessible wrapper/link semantics and empty-link suppression when missing on public routes.
  - [x] `IconNonceTable::has_icon` + `LocalIconBatch` `custom_icons` propagation + `set_custom_icons` in entry (`entry_builder_body.rs`, keeping `entry_lookup.rs < 600` LOC) & preview (`render_entry_builder_preview_with_theme_and_budget`) budgets + `field_hydrate` custom icon allowance + scoped `allow_missing_custom_icons` fallback work end-to-end while keeping invalid-syntax `od_icon('Bad_Icon!')` returning `Err` (`suite_01.rs:169`) and keeping static `od_icon('literal')` checks core-only.
  - [x] `routes/builder.rs`, `api/builder.ts`, and `IconPickerControl` (`VisualControls.tsx`) align cleanly on `{ core_icons, theme_icons, icons }` (keeping untouched caller `StudioBlockCatalog.tsx` compatible with `icons: BuilderIconItem[]`, rendering full `item.svg` for custom `viewBox` support, and fixing stale `"Search 48 core icons…"` copy).
  - [x] `render_declarative_node` + `push_unavailable_placeholder*` extracted into `declarative_renderer.rs` (`node_renderer.rs < 500` LOC); `node cms/scripts/check-i18n.mjs --strict` passes.
- **Rollback:** Remove `builtin_blocks/icon/` and `declarative_renderer.rs`; revert registry/icon/l10n edits.

### Slice S03: Wave 2 `legacy_props.{rs,ts}` Dual-Shape Normalizers & Direct Render Normalization

- **Dependencies:** `S01`, `S02`
- **File Ownership:**
  - `cms/crates/opendash-core/src/block_schema/legacy_props.rs`
  - `cms/crates/opendash-core/src/block_schema/field_sets/tests.rs`
  - `cms/admin/src/builder/document/legacy_props.ts`
  - `cms/admin/scripts/test-builder-legacy-props.mjs`
  - `cms/crates/opendash-engine/src/page/node_renderer.rs`
  - `cms/crates/opendash-engine/src/page/loop_engine.rs`
- **Acceptance Criteria:**
  - [x] `normalize_numeric_prop` in Rust and TS normalizes both scalar numeric strings and `{ desktop, tablet, mobile }` responsive string maps idempotently.
  - [x] Legacy Wave 2 migrations cover `core/slider`, `core/gallery`, `core/image`/`core/video` (using separate `"landscape" -> "16_9"` Wave-2 media mapping, leaving Wave 1 `"4_3"` untouched), and `core/card` (`tone: outline|ghost` taking precedence over `surface_style`, `media_ratio -> aspect_ratio`, `icon: {name} -> name`) with schema target-field guards.
  - [x] `render_node` (`node_renderer.rs`) and `render_loop_subtree_node` (`loop_engine.rs`) bind cloned normalized `BlockNode` props before `apply_field_defaults`, `compute_child_native_parent`, `resolve_row_layout_mode`, and sub-dispatchers (`node_renderer.rs < 600` LOC).
- **Rollback:** Revert S03 normalizer additions.

### Slice S04: Convert Restructured Wave 2 `block.json` Schemas, Presets & Upgrade Renderers (`slide`, `card`, `video`, `gallery`, `slider`, `column`, `popup`)

- **Dependencies:** `S01`, `S02`, `S03`
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/{section,row,column,stack,card,divider,image,video,gallery,embed,tabs,tab-panel,slider,slide,popup,social-follow,social-share,toc}/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/card/render.html`
  - `cms/crates/opendash-engine/src/page/{html_helpers.rs, blocks_section.rs, blocks_layout.rs, blocks_layout_surface.rs, blocks_interactive.rs, blocks_media_share.rs, blocks_leaf.rs, blocks_popup.rs}`
  - `cms/admin/src/{tailwind-public.css, public-blocks/dom.js}`
  - `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css, opendash-tailwind-runtime.js, opendash-blocks.js}`
- **Acceptance Criteria:**
  - [x] All 18 Wave 2 blocks assigned Field Sets in §4.4 declare `"use_field_set"` (`"flatten": true`, exact `label`, `omit`, `defaults`, `field_css_vars`, `field_conditions`), `slider/block.json` `presets` use integers `[1, 2, 3, 5]`, and the 10 minimal/domain-specific blocks retain `0` sets cleanly.
  - [x] `blocks_section::build_background_media_layers` is shared by `blocks_interactive::render_slide` (`blocks_layout.rs:431-437` updated cleanly; `.od-slide` outer `relative overflow-hidden` + `.od-slide` CSS `isolation: isolate` + `.od-slider-controls`/`.od-slider-autoplay-toggle` `z-index: 20` + `.od-slide-inner.relative.z-10` + `--od-slide-*` CSS vars + `bg_video` `needs_blocks_js`).
  - [x] `blocks_media_share::media_frame_classes` serves `image`, `video` (`blocks_leaf.rs`, keeping `radius: "lg"` default and omitting `object-*` on `<video>`), and `gallery` (resolved desktop `gap` in `--od-grid-gap`); `blocks_interactive::render_slider` clamps `autoplay_seconds` to `15`, preserves desktop->tablet cascade in `html_helpers::responsive_positive_int_or_str_cascade`, `dom.js` `MEDIA_RE` accepts canonical readable `/uploads/YYYY/MM/...` lightbox paths, and `blocks_interactive.rs` stays under `540` LOC.
  - [x] `card/render.html`, `render_column`, and `render_popup` + compacted `tailwind-public.css` (plus rebuilt `opendash-tailwind.css` & `opendash-tailwind-runtime.js`) support all `core/box_surface` surfaces (`none`/`subtle`), radii (`theme`/`sm`/`full`), `glow` hover, media ratios, and reveal attributes.
- **Rollback:** Revert S04 `block.json`, template, and renderer edits (no SQL changes).

### Slice S05: Parity Tests, Skills/Docs Sync & Wave 2 E2E Verification

- **Dependencies:** `S02`, `S03`, `S04`
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs`
  - `cms/crates/opendash-engine/src/l10n/metadata_benchmark_tests.rs`
  - `cms/crates/opendash-engine/src/page/blocks_layout.rs` *(deserialize `BlockSchema` in `responsive_gap_tests`)*
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/{mod.rs, wave2_field_sets_test.rs}` *(new submodule keeping `v2_blocks_test.rs < 600` LOC)*
  - `cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs`
  - `cms/crates/opendash-server/tests/builder/{interactive_blocks_test.rs, studio_template_blocks.rs, studio_unified_ast.rs}`
  - `cms/admin/scripts/test-public-blocks-js.mjs`
  - `cms/scripts/{block_field_sets_wave2_e2e.py, studio_interactive_blocks_e2e.py}`
  - `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py`
  - `.agents/skills/opendash-theme-authoring/{SKILL.md, references/remote-site-assembly.md, references/studio-blocks-catalog.md}`
  - `.agents/skills/opendash-stitch-to-theme/SKILL.md`
  - `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`
- **Acceptance Criteria:**
  - [x] All hardcoded `68` assertions across engine, server, MCP (`block_digest.rs`), l10n (`metadata_benchmark_tests.rs`), active core catalog count (`studio_unified_ast.rs` `59 -> 60` without commerce), skills (`studio-blocks-catalog.md` synced including `video`, `gallery`, `slider`, `slide`, `card`, `icon`), `check_theme_quality.py`, and `opendash-theme-kit` updated cleanly to `69`.
  - [x] New Rust/Node unit tests (`wave2_field_sets_test.rs`, `field_sets/tests.rs`, `test-builder-legacy-props.mjs`, `test-public-blocks-js.mjs`) verify `field_css_vars`, custom SVG icon propagation across entries/declarative templates & theme-switch missing-icon safety (`suite_01.rs` `'Bad_Icon!'` still `Err`), `core/icon` render & accessibility, `core/slide` background media, `zoom_in` + `reveal_delay`, responsive `slider`/`gallery` (`/uploads/` lightbox), and Wave 2 `legacy_props` (`slider`, `gallery`, `card`, `video`).
  - [x] Chrome Playwright smoke suites (`block_field_sets_wave2_e2e.py` `5/5`, `studio_interactive_blocks_e2e.py` `12/12`, `block_field_sets_wave1_e2e.py` `5/5`) pass against isolated disposable site roots verifying `core/icon`, `core/slide` background media, `zoom_in` + `reveal_delay`, responsive `slider`/`gallery`, and lightbox/popup/tabs regressions.
- **Rollback:** Revert S05 test, skill, and E2E script changes.

### Verification Plan

- **Tier 0 (Between Intermediate Slices `S01..S04`, no binary builds or full suites):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` (whenever Admin `.ts`/`.tsx` files change)
- **Tier 1 (Single Consolidated Verification Batch at End of Wave 2 after `git fetch origin main && git merge origin/main`):**
  - `python3 cms/scripts/check-tier1-fast.py` *(covers `check-standards.py`, `check-plans.py`, `check-i18n.mjs --strict`, `cargo fmt --check`, and `git diff --check` in parallel)*
  - `python3 cms/scripts/check-plans.py --self-test && python3 cms/scripts/check-standards.py --self-test`
  - `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test && python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && npm --prefix cms/admin run build:public-tailwind && npm --prefix cms/admin run build:public-tailwind-runtime`
  - `node cms/admin/scripts/test-builder-legacy-props.mjs && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:public-blocks && npm --prefix cms/admin run test:studio-ux && npm --prefix cms/admin run test:studio-components`
  - `python3 cms/scripts/run-tests.py --changed`
  - Chrome Playwright E2E (`python3 cms/scripts/block_field_sets_wave2_e2e.py` + `studio_interactive_blocks_e2e.py` with isolated `--site` / dynamic port)
- **Tier 2:** Deferred to batch release gate across Waves (no extra Cargo release sweep inside individual Feature PR).

---

## Open Questions

- None. All Wave 2 block scopes (`core/icon` `#69`, 28 existing blocks, custom icon pipeline fixes, `0` SQL migrations) and technical contracts are resolved.
