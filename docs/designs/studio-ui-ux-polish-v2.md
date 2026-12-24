# OpenDash Customize Studio — Deep UI/UX Follow-up Polish (`studio-ui-ux-polish-v2`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "triển khai trọn gói đi" in chat on 2026-12-02
**Goldfish Review:** Exempt (Owner-requested fast UI polish follow-up to PR #653)
**Date:** 2026-12-02
**Author:** Orion / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Follow-up polish to PR #653 resolving all 18 UI/UX issues identified in the deep browser audit of Customize Studio (`1440×900` and `1280×720`): eliminating `400 Invalid component preview path`, clearing sticky error banners on navigation, removing all double nested vertical scrollbars, removing `Template source details` / `Edit shared components` from the sidebar, converting hardcoded Vietnamese in `builtin_blocks/*/block.json` and `list_studio_targets.rs` to canonical English + `vi.po`, fixing desktop preview width, and polishing pickers, tree double-click, menu editor, and `1280×720` spacing.

## The Problem

- `useStudioTemplateScope` retains stale `part_path` when navigating away from a component to another template like `archive`, causing `POST /api/admin/studio/preview` to return `400 Invalid component preview path`, and `StudioWorkspace` leaves the error banner stuck across routes.
- `StudioCustomizerNav` panels use `h-full overflow-y-auto` inside `StudioWorkspace`'s `overflow-y-auto` container, creating double parallel scrollbars and horizontal overflow in `Row` Inspector.
- `48` `builtin_blocks/*/block.json` files and `list_studio_targets.rs` hardcode Vietnamese strings, causing Vietnamese text to appear when Admin is set to English, plus duplicate `Thẻ nội dung` names for `core/card` and `core/tabs`.
- `MediaPicker`, `ColorSwatchControl`, `StudioBlockTree` double-click, `StudioMenuManager`, and `1280×720` footer height still have friction.

## Goals & Non-Goals

- **Goals:** 0 nested scrollbars in Studio sidebar, 0 `400` preview errors on route switch, 100% canonical English in `builtin_blocks` and `list_studio_targets.rs` (with `vi.po` translations), full-width desktop preview, and clean picker/menu/tree interactions.
- **Non-Goals:** 0 SQL migrations, 0 new dependencies, no C-SEC/CSP weakening.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/admin/src/studio/{useStudioTemplateScope.tsx,StudioWorkspace.tsx,StudioCustomizerNav.tsx,StudioPreviewPane.tsx,StudioBlockTree.tsx,StudioMenuManager.tsx,StudioSamplePickerBar.tsx,StudioSidebarFooter.tsx}`
- `cms/admin/src/builder/BuilderEditorCore.tsx`, `cms/admin/src/builder/StudioFieldControls/{spacing.tsx,color_media.tsx,basic.tsx}`
- `cms/admin/src/fields/controls/{SpacingControl.tsx,BasicControls.tsx}`, `cms/admin/src/features/media/MediaPicker.tsx`
- `cms/crates/opendash-server/src/storage/overrides/candidates/list_studio_targets.rs`
- `cms/crates/opendash-server/src/builtin_blocks/*/block.json`
- `cms/l10n/{opendash.pot,vi.po}`

### Slice S01: Preview 400, Sticky Error, Nested Scrollbars, `studio-shared-scope`, Row Overflow & Desktop Width
- **Dependencies:** None
- **File Ownership:** `useStudioTemplateScope.tsx`, `StudioWorkspace.tsx`, `StudioCustomizerNav.tsx`, `StudioPreviewPane.tsx`, `SpacingControl.tsx`, `BuilderEditorCore.tsx`
- **Acceptance Criteria:** External target navigation clears `part_path`; route/target switch clears `notice`/`error`; `StudioCustomizerNav` has 0 `h-full overflow-y-auto` nested scrollbars; `studio-shared-scope` omits `Template source details` & `Edit shared components`; Desktop preview fills 100% width.
- **Rollback:** Revert S01 commit.

### Slice S02: Canonical English `builtin_blocks` & `list_studio_targets.rs` + i18n
- **Dependencies:** S01
- **File Ownership:** `list_studio_targets.rs`, `builtin_blocks/*/block.json`, `cms/l10n/{opendash.pot,vi.po}`
- **Acceptance Criteria:** English UI shows 0 Vietnamese block/target strings; `core/card` ("Card") and `core/tabs` ("Tabs") are distinct; `check-i18n.mjs --strict` and Rust tests pass.
- **Rollback:** Revert S02 commit.

### Slice S03: Pickers, Tree Double-Click, Menu Editor & `1280×720` Polish
- **Dependencies:** S02
- **File Ownership:** `MediaPicker.tsx`, `color_media.tsx`, `BasicControls.tsx`, `StudioBlockTree.tsx`, `StudioMenuManager.tsx`, `StudioSamplePickerBar.tsx`, `StudioSidebarFooter.tsx`
- **Acceptance Criteria:** `Use selected media` disabled when `picked.length === 0`; toolbar `h-9` aligned; no orphan 10th swatch circle; double-click opens Inspector on all editable blocks; `primary` before `footer` in Menus; compact `1280×720` footer.
- **Rollback:** Revert S03 commit.

### Verification Plan
- **Tier 0:** `npm --prefix cms/admin run typecheck`
- **Tier 1:** `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --check`, `npm --prefix cms/admin run build`, `check-i18n.mjs --strict`, `test-studio-ux.mjs`, `test-admin-navigation.mjs`, `run-tests.py --changed`, `git diff --check`.
