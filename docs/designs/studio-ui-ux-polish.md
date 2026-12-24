# OpenDash Customize Studio — Comprehensive UI/UX Polish (`studio-ui-ux-polish`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "duyệtt" in chat on 2026-12-02
**Goldfish Review:** egm-codebase-details + egm-implementation-readiness · 2026-12-02 · 0 Blocker / 0 Major (baseline 6c6dbbc94)
**Date:** 2026-12-02
**Author:** Orion / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

This specification covers a comprehensive 3-phase UI/UX polish of **Customize Studio** (`#/studio/*`) across the OpenDash React Admin (`cms/admin/src/`) and one targeted static-font CORS header fix in `opendash-server` (`cms/crates/opendash-server/src/routes/themes/`). Every issue addressed here was directly observed during a live browser audit of all 7 Customize Studio screen groups on `1440×900`.

## The Problem

1. **P0 — Broken Typography & Overlapping/Overflowing Studio Workspace:**
   - The Studio preview `<iframe sandbox="allow-scripts" srcdoc=...>` runs with an opaque `null` origin. Because `opendash-server` does not return `Access-Control-Allow-Origin` on theme font assets (`.woff2`), all 3 theme fonts (`space-grotesk`, `inter`, `jetbrains-mono`) are blocked by CORS, causing the preview to fall back to system fonts.
   - `Block Inspector` (`SpacingBoxControl` and preset pills) overflows the `320px` sidebar horizontally, producing dual vertical + horizontal scrollbars.
   - `.od-canvas-gear` (`Container actions`) is always rendered at `top: 4px; right: 4px` inside containers, overlapping the right-side Header avatar (`OpenDash Team`).
   - `RepeaterControl` in `Theme options` renders all 5 `Curated topics` rows expanded by default with full radio lists, creating a cramped, overly tall form in a `320px` column.
   - Switching templates while `Add block` is open keeps `Add block` open instead of resetting to `Page structure`.
   - Dragging `StudioSidebarResize` across the iframe boundary can lose pointer events if the iframe captures pointer movement.
2. **P1 — Mixed Language, Dev Jargon, Cramped Sidebar & Picker/Modal Glitches:**
   - Mixed English/Vietnamese labels and raw developer identifiers (`site_title`, `px-*`, `db_override`, `#27`, `v2`, block slugs, raw 64-hex SHA256 media IDs) appear in end-user Studio forms.
   - A persistent `"Ready to customize the website and build templates."` banner and `studio-shared-scope` placed above `StudioSidebarHeader` push navigation down and squeeze `Page structure` to ~130px.
   - `ColorSwatchControl` custom color input is clipped/misaligned; `IconPickerControl` clips the bottom icon row; `PatternLibraryModal` tabs lack active styling and card `Insert a copy` buttons misalign; `MediaPicker` places `Sort` inside the 4-column image grid.
   - `Interaction` preview mode still shows the blue selection outline; `StudioSamplePickerBar` mixes `[Draft]` before `[Published]`.
3. **P2 — Polish & Consistency:**
   - Inconsistent Studio header/back labels; `AdminShellMenu` omits `Homepage and reading`; weak disabled contrast on `Save changes` and `Undo`/`Redo`; `StudioMenuManager` clusters `↑ ↓ ← → ×` together and shows raw menu slugs.

## Goals

- Render real theme webfonts in Studio preview (`0` CORS console errors) without weakening `sandbox="allow-scripts"`.
- Eliminate horizontal overflow in Block Inspector, ensure smooth sidebar resizing, and prevent `.od-canvas-gear` from obscuring Header content.
- Make `Theme options` scannable by default (collapsed repeater rows with summaries, compact term/icon/color pickers) and fix `PatternLibraryModal` & `MediaPicker` layouts.
- Remove developer jargon from end-user Studio UI, unify navigation/labels, and sync `cms/l10n/{opendash.pot,vi.po}`.

## Non-Goals

- No SQLite migrations (`0` migrations).
- No new Rust or npm dependencies.
- No `allow-same-origin` on the Studio preview iframe (opaque origin security boundary is preserved).
- No changes to public site HTML semantics, route URLs, or C-SEC/CSP policies.

## Critical User Journeys (CUJs)

1. **CUJ-1 (Typography & Clean Preview):**
   - *Given* an active theme declaring `.woff2` fonts, *When* the user opens `#/studio` or `#/studio/templates/part%3Aheader`, *Then* the preview renders the theme's real fonts with `0` CORS errors, `.od-canvas-gear` does not overlap the Header avatar at rest, and switching to `Interaction` mode hides all selection/hover outlines.
2. **CUJ-2 (Zero-Overflow Inspector & Smooth Resize):**
   - *Given* the user edits a `Row` block in `#/studio/templates/part%3Aheader`, *When* they inspect Padding/Margin controls or drag `StudioSidebarResize`, *Then* the sidebar has `0` horizontal scrollbars, `Page structure` sits cleanly below `StudioSidebarHeader`, and dragging across the iframe edge resizes smoothly.
3. **CUJ-3 (Scannable Options & Clean Pickers/Modals):**
   - *Given* the user opens `#/studio/options/theme` or `MediaPicker` / `PatternLibraryModal`, *When* they view `Curated topics`, pick a color/icon, or browse patterns/media, *Then* repeater rows with `>1` items start collapsed with a summary, pickers do not clip, `PatternLibraryModal` clearly highlights the active tab with aligned buttons, and `MediaPicker` places `Sort` in the top toolbar.
4. **CUJ-4 (End-User Language, Sample Picker & Menu Safety):**
   - *Given* the user navigates Studio, *When* they browse `StudioSamplePickerBar`, `StudioMenuManager`, or Admin sidebar, *Then* `Published` entries appear before `Draft`, Menu cards show item counts with `×` separated from reorder buttons, `Homepage and reading` is accessible from Admin sidebar, and no raw SHA256 hashes or `db_override` jargon appear in primary labels.

## Technical Plan (Architecture)

### 1. Font-Only CORS for Studio Preview (`opendash-server`)
- In `cms/crates/opendash-server/src/routes/themes/package_assets.rs` (`readable_asset`, `legacy_asset`, `serve`) and `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs` (`theme_asset`), add `Access-Control-Allow-Origin: *` **only** when `mime.starts_with("font/")`. Non-font assets remain without CORS headers.

### 2. Preview Overlay, Interaction Mode & Resize (`cms/admin/src/builder/`, `cms/admin/src/studio/`)
- Update `previewFrameBridge.ts` and `BuilderPreviewFrame.tsx` (and recompute `BRIDGE_SCRIPT_SHA256` deterministically):
  - Hide `.od-canvas-gear` by default (`opacity: 0; pointer-events: none`) and reveal only on `:hover` / `[data-od-selected="1"]` / `:focus-visible`, positioned at a safe corner so it does not cover right-side Header avatars at rest.
  - When `browseLinks` (`Interaction` mode) is active, set `data-od-browse="1"` on `document.documentElement` so CSS suppresses `[data-od-hover="1"]` and `[data-od-selected="1"]` outlines.
- Pass `isResizing` from `StudioSidebarResize.tsx` / `StudioWorkspace.tsx` to `StudioPreviewPane.tsx` to apply `pointer-events-none` on the iframe container during active pointer drag.

### 3. Sidebar Layout, Inspector Overflow & Template Context Reset
- In `StudioWorkspace.tsx`:
  - Remove the initial `"Ready to customize the website and build templates."` status banner on load.
  - Move `StudioSidebarHeader` above `studio-shared-scope` and make `studio-shared-scope` a compact collapsible strip below the header.
  - Reset `builderView` to `'tree'` whenever `selectedTargetKey` changes.
- In `StudioFieldControls/spacing.tsx`: ensure `min-w-0` and `flex-wrap` on mode/unit toggles and input grids so `320px` sidebars never overflow horizontally.

### 4. Forms, Pickers, Modals & i18n Polish
- `StructureControls.tsx`: collapse `RepeaterControl` accordion rows by default when `rows.length > 1`, showing `resolveRowSummary` in the header.
- `StudioFieldControls/color_media.tsx`: fix `ColorSwatchControl` custom `<input type="color">` alignment/clipping; in `MediaCardControl`, display a friendly label (e.g. `"Image selected"`) instead of raw 64-hex SHA256 IDs.
- `VisualControls.tsx`: adjust `IconPickerControl` grid (`grid-cols-6`, `max-h-56`, `p-1`) so the last row is never clipped.
- `PatternLibraryModal.tsx`: style active/inactive `role="tab"` buttons with clear border/underline/background; keep `mt-auto` on `Insert a copy`.
- `MediaPicker.tsx`: move `Sort` `<select>` into the top filter toolbar alongside `Search this page`.
- `StudioSamplePickerBar.tsx`: sort `entries` so `published` items appear before `draft` items.
- `StudioMenuManager.tsx`: display item count on menu list cards; separate Delete `×` from `↑ ↓ ← →` reorder buttons.
- `AdminShellMenu.tsx`: add `Homepage and reading` (`#/studio/reading`) under `Customize Studio`.
- `AdminPrimitives.tsx` & `StudioSidebarFooter.tsx`: improve disabled `primary` button contrast and add subtle border to `Undo`/`Redo` buttons.
- Sync `cms/l10n/opendash.pot` and `cms/l10n/vi.po` for all updated/new strings.

## Alternatives Considered

- **Adding `allow-same-origin` to the Studio preview iframe:** Rejected. Weakens C-SEC isolation between untrusted preview markup and Admin session cookies. Font-only `Access-Control-Allow-Origin: *` solves the CORS font block while preserving the opaque origin sandbox.

## Non-Functional Requirements

- **LOC Ratchet:** `StudioWorkspace.tsx` (`<= 1405`) and `StudioMenuManager.tsx` (`<= 1014`) must not exceed their `cms/scripts/loc-baseline.json` limits.
- **Security:** `BRIDGE_SCRIPT_SHA256` must match `BRIDGE_SCRIPT` exactly; no CSP weakening.
- **Rollback:** Each slice is self-contained and reversible via `git revert`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- `cms/crates/opendash-server/src/routes/themes/package_assets.rs` — add `Access-Control-Allow-Origin: *` for `font/*` MIME types.
- `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs` — add `Access-Control-Allow-Origin: *` for `font/*` in `theme_asset`.
- `cms/admin/src/builder/BuilderPreviewFrame.tsx` & `cms/admin/src/builder/previewFrameBridge.ts` — gear visibility/positioning, `Interaction` outline suppression, `BRIDGE_SCRIPT_SHA256` sync.
- `cms/admin/src/studio/StudioSidebarResize.tsx`, `StudioPreviewPane.tsx`, `StudioWorkspace.tsx` — resize `pointer-events-none`, remove initial banner, move `StudioSidebarHeader` to top, reset `builderView` on template switch.
- `cms/admin/src/builder/StudioFieldControls/spacing.tsx` & `color_media.tsx` — zero horizontal overflow, clean color input, hide raw SHA256 ID.
- `cms/admin/src/fields/controls/StructureControls.tsx` & `VisualControls.tsx` — default-collapsed repeater rows (`>1`), unclipped icon picker grid.
- `cms/admin/src/builder/PatternLibraryModal.tsx` & `cms/admin/src/features/media/MediaPicker.tsx` — active tab styling, `Sort` moved to toolbar.
- `cms/admin/src/studio/StudioSamplePickerBar.tsx`, `StudioMenuManager.tsx`, `StudioSidebarHeader.tsx`, `StudioSidebarFooter.tsx`, `AdminShellMenu.tsx`, `AdminPrimitives.tsx`, `cms/l10n/{opendash.pot,vi.po}` — Published-first sorting, Menu item safety, navigation & contrast polish, i18n sync.

### Slice S01: Preview Font CORS, Overlay & Interaction Mode
- **Dependencies:** None
- **File Ownership:** `package_assets.rs`, `override_if_match.rs`, `BuilderPreviewFrame.tsx`, `previewFrameBridge.ts`
- **Acceptance Criteria:**
  - Public/dev theme `.woff2` responses include `Access-Control-Allow-Origin: *`; non-font responses do not.
  - `.od-canvas-gear` is hidden at rest and does not overlap Header avatar; `Interaction` mode hides all selection/hover outlines.
  - `test-studio-ux.mjs` and Rust theme asset tests pass.
- **Rollback:** Revert S01 commit.

### Slice S02: Sidebar Resize, Layout & Inspector Overflow
- **Dependencies:** S01
- **File Ownership:** `StudioSidebarResize.tsx`, `StudioPreviewPane.tsx`, `StudioWorkspace.tsx`, `spacing.tsx`
- **Acceptance Criteria:**
  - Dragging `StudioSidebarResize` across iframe works smoothly (`pointer-events-none` on preview while dragging).
  - `StudioSidebarHeader` sits at the top of the sidebar; initial `"Ready to customize..."` banner is removed; `builderView` resets to `'tree'` on template switch.
  - `SpacingBoxControl` produces `0` horizontal overflow at `320px` width.
- **Rollback:** Revert S02 commit.

### Slice S03: Theme Options Repeaters, Pickers & Modals
- **Dependencies:** S02
- **File Ownership:** `StructureControls.tsx`, `color_media.tsx`, `VisualControls.tsx`, `PatternLibraryModal.tsx`, `MediaPicker.tsx`
- **Acceptance Criteria:**
  - `RepeaterControl` collapses rows by default when `rows.length > 1`.
  - `ColorSwatchControl`, `MediaCardControl`, `IconPickerControl`, `PatternLibraryModal`, and `MediaPicker` render without clipping or grid misalignment.
- **Rollback:** Revert S03 commit.

### Slice S04: Sample Picker, Menu Editor, Navigation, Contrast & i18n
- **Dependencies:** S03
- **File Ownership:** `StudioSamplePickerBar.tsx`, `StudioMenuManager.tsx`, `StudioSidebarHeader.tsx`, `StudioSidebarFooter.tsx`, `AdminShellMenu.tsx`, `AdminPrimitives.tsx`, `cms/l10n/{opendash.pot,vi.po}`
- **Acceptance Criteria:**
  - `StudioSamplePickerBar` lists `Published` entries before `Draft`.
  - `StudioMenuManager` shows item counts and separates `×` from reorder arrows.
  - `AdminShellMenu` includes `Homepage and reading`; `check-i18n.mjs --strict` passes.
- **Rollback:** Revert S04 commit.

### Verification Plan
- **Tier 0 (between S01–S03):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck`
- **Tier 1 (after S04):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `node cms/admin/scripts/test-studio-ux.mjs && node cms/admin/scripts/test-admin-navigation.mjs`
  - `python3 cms/scripts/run-tests.py --changed`
  - `git diff --check`
- **Live Browser Verification:** Verify `0` CORS font errors, `0` horizontal overflow in Block Inspector, clean `Theme options`, `PatternLibraryModal`, `MediaPicker`, and `Interaction` mode on a local worktree server.
