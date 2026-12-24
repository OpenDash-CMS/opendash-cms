# OpenDash Studio — Sidebar/Preview Redesign & Role-Aware Public Admin Bar (`studio-sidebar-and-public-admin-bar`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed bundled 1-PR scope for Studio sidebar/preview + Public Admin Bar (admin & editor) on 2026-12-02
**Goldfish Review:** Exempt (Owner-requested bundled UI & public admin bar feature)
**Date:** 2026-12-02
**Author:** Orion / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Bundles two cohesive improvements into a single Feature PR:
1. **Studio Sidebar & Clean Full-Height Preview:** Unified header metadata (`canonical_target_key` + source badge), Flatsome-style light rounded Block Tree labels without `border-l` guide lines, decluttered technical chrome, a compact 2-row footer (icon-only viewport + Undo/Redo on Row 1; `flex-1` Save + Open public page on Row 2), and a 100%-clean Preview pane (removing the preview toolbar and sample picker bar, always in Edit mode with all `<a>` clicks blocked).
2. **Role-Aware Public Admin Bar (0 JS, Cache-Safe):** A 32px fixed top bar on public HTML pages for logged-in `admin` and `editor` sessions, providing quick links to Dashboard, Edit Entry, and (for `admin`) an `Edit Templates` `<details>` dropdown linking directly to the active template and shared parts in Studio.

## Goals & Non-Goals

- **Goals:** Clean, distraction-free Studio sidebar & preview; 0-JS, cache-safe Public Admin Bar for `admin` and `editor`; `0` SQL migrations; `0` new dependencies.
- **Non-Goals:** No `allow-same-origin` on preview iframe; no inline `<script>` in Public Admin Bar; no SQL queries in `routes/`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/admin/src/studio/{StudioSidebarHeader.tsx,StudioCustomizerNav.tsx,StudioWorkspace.tsx,blockTreeSummary.ts,StudioBlockTree.tsx,StudioPreviewPane.tsx,StudioSidebarFooter.tsx}`
- `cms/admin/src/builder/{BuilderEditorCore.tsx,previewFrameBridge.ts}`
- `cms/crates/opendash-server/src/storage/overrides/preview_resolution.rs`
- `cms/crates/opendash-server/src/routes/public_content/{mod.rs,admin_bar.rs}` & `cms/crates/opendash-server/src/routes/public.rs`

### Slice S01: Unified Header, Flatsome-Style Light Block Tree & Decluttered Chrome
- **Dependencies:** None
- **File Ownership:** `StudioSidebarHeader.tsx`, `StudioCustomizerNav.tsx`, `blockTreeSummary.ts`, `StudioBlockTree.tsx`, `BuilderEditorCore.tsx`, `StudioWorkspace.tsx`
- **Acceptance Criteria:** `metaKey` + `sourceBadge` render in `StudioSidebarHeader`; standalone `single:type:post` card removed; Block Tree uses light rounded label cards with no `border-l` lines; `+ Add block` & `Pattern library` sit spaced below the tree; idle `Using theme default` and bottom hint text are hidden.
- **Rollback:** Revert S01 commit.

### Slice S02: Clean Full-Height Preview & Compact 2-Row Footer
- **Dependencies:** S01
- **File Ownership:** `StudioPreviewPane.tsx`, `previewFrameBridge.ts`, `preview_resolution.rs`, `StudioSidebarFooter.tsx`
- **Acceptance Criteria:** Preview toolbar and `StudioSamplePickerBar` removed; all `<a>` clicks in preview iframe prevented; `BRIDGE_SCRIPT_SHA256` updated; `search` (`/?s=`) and `part:*` (`/`) return `public_sample_url`; Footer has 2 compact rows (Undo/Redo + icon viewports; `flex-1` Save + Open public page).
- **Rollback:** Revert S02 commit.

### Slice S03: Role-Aware Public Admin Bar (0 JS, Cache-Safe)
- **Dependencies:** S02
- **File Ownership:** `admin_bar.rs`, `public_content/mod.rs`, `public.rs`
- **Acceptance Criteria:** Anonymous visitors receive 0 Admin Bar bytes; logged-in `admin` sees Dashboard + Edit + `Templates` dropdown; logged-in `editor` sees Dashboard + Edit; `Cache-Control: private, no-store` and `Vary: Cookie` set when injected.
- **Rollback:** Revert S03 commit.

### Verification Plan
- **Tier 1:** `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --check`, `npm --prefix cms/admin run build`, `check-i18n.mjs --strict`, `test-studio-ux.mjs`, `run-tests.py --changed`, `git diff --check`.
