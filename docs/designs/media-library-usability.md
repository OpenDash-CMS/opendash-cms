# Media Library — Usability and Bulk Selection

**Author:** Codex / Elephant
**Date:** 2026-12-02
**Status:** Verified
**Approved By:** Owner (direction approved in chat)
**Approval Evidence:** Owner: “Ok, bạn triển khai các chỉnh sửa màn Media như trên, kèm nút Chọn tất cả và Xóa mục đã chọn nhé.” on 2026-12-02. No further direction gate required; merge approval remains separate.
**Goldfish Review:** Compact independent Design Critic plan review and final code/drift review on 2026-12-02; uncertain-deletion feedback, focus fallback and metadata draft guards addressed. Focused fixes rechecked by the reviewer with no remaining defects. Review read the plan, owning frontend and bulk-delete server code.

Final code/drift review found two metadata draft-loss paths (editing during detail loading and Used in links bypassing close guards). Both were fixed and the same reviewer rechecked the focused changes with no remaining defects. No review build/tests were claimed; execution evidence is recorded separately.

**Verification:** [Feature checks and browser acceptance](../verification/media-library-usability.md); [compact drift report](../research/2026-12-02-media-library-DRIFT_REPORT.md).
**Merged:** [PR #662](https://github.com/thientran2359/opendash-cms/pull/662), `446f5e8cd47182e0bd470bd8a65657b9c8325cff`, after Owner approved merge and demo update in chat on 2026-12-02.
**Baseline:** `3888704f0`

## Overview

Implement the five Media screen improvements agreed in chat, plus Select all and Delete selected. Scope is the Media page only, using existing media APIs. No SQL migration, Rust/API change, dependency change, or Studio work.

## User-facing behavior

- One responsive toolbar contains All/Images/Video, search and sort. Show total files below it.
- Remove the global Responsive image variants card from the library. Per-file variants stay in File details; regeneration stays in Tools → Media reconciliation.
- Each media tile has a checkbox over its thumbnail, without repeated Select text. Checked tiles have a visible selected border. Clicking the thumbnail opens details and never toggles bulk selection.
- Show Select all above the grid for Admin. It selects only the current loaded page (36 maximum), honoring search/type filters. Deselect all clears it. A selected-count label and Delete selected appear when nonempty. Editors retain browse/upload/details but do not acquire admin deletion controls.
- Delete selected opens a count-specific confirmation. Use the existing bulk-delete endpoint and generation/version snapshot. Disable selection/query/upload/navigation actions within the library while a batch is pending. Successes disappear; blocked/conflicting/error files have per-file reasons. An error can occur after a tombstone is committed, so completion is uncertain: keep the filename diagnostic even if refresh removes that file from the active grid. Never call all non-deleted outcomes retained. Reload authoritative state after each batch. Do not describe deletion as permanent: existing lifecycle quarantines files. Never bypass references or version checks.
- Selection is cleared when user, page, search or type/sort changes. Same-query refresh reconciles selected IDs with returned assets. Search debounce must not allow old selections to be deleted against a new query. Refresh/partial deletion must recover a now-empty final page.
- Details are a modal right drawer opened only after clicking a tile; closing returns to the full-width grid. Native dialog traps focus, supports Escape, and restores focus to the opening tile, falling back to Upload files if the tile was deleted. Close/backdrop/Escape are blocked during file operations; unsaved metadata asks before closing. No idle details column. Existing per-file metadata, variants, replace/delete and read-only preview remain available.
- Use Media library as the shell page title; remove the duplicate body heading. Upload files is the primary action. Reload and Admin-only Media reconciliation move into More actions. Explain accepted files/limits in the upload chooser dialog, not a permanent technical subtitle. Drag/drop continues to validate uploads.

## Safety and non-goals

No live-demo mutations for verification. Use a disposable site and private port. No content/pin deletion to make a media delete pass. HTTP 401/403/412 follow existing handlers. Failures must never be reported as successful removal; network errors have an explicit retry/reload message because completion may be uncertain. Changes outside Media are limited to its shell title. Other Admin page titles remain unchanged.

## Detailed Implementation Plan

### Slice S01: Complete Media UI and bulk flow

- **Dependencies:** Owner direction above and one compact Goldfish review.
- **File Ownership:** `cms/admin/src/features/media/MediaLibraryPage.tsx` (query state, uploads, integration); new `MediaLibraryToolbar.tsx` (toolbar and selection actions), `MediaLibraryGrid.tsx` (tiles), `MediaDetailsDrawer.tsx` (native dialog), `library/bulkSelection.ts` (pure selection/result reconciliation), `MediaDetailsPanel.tsx` (dirty/busy notification), `media-library.css`; `cms/admin/src/shell/AdminShell.tsx` (Media-specific title); `cms/l10n/{opendash.pot,vi.po}`; new `cms/admin/scripts/test-media-selection.mjs` and `cms/scripts/media_library_usability_e2e.py`; `cms/admin/src/features/README.md`; this spec, `SITEMAP.md` and new `docs/verification/media-library-usability.md`.
- **Acceptance Criteria:** agreed screen updates work at 1440×900 and 390×844; select one/all/none, page/filter changes, cancel, successful and mixed-result deletion, and metadata draft close behavior are verified. No blank details column, repeated Select labels, global variants card or duplicate heading. New files <=600 LOC; existing ratchets respected.
- **Rollback:** revert the feature commits; data and existing endpoints remain compatible.

### Verification Plan

One slice, one final Tier 1 batch: standards + self-test, plans + self-test, agent artifacts, cargo fmt check, Admin build, strict i18n check, focused selection tests, relevant existing Admin tests, `run-tests.py --changed`, `git diff --check`, plus disposable-site Chrome E2E. Test read-only Editor controls, 401/error feedback, pinned + conflict + successful mixed deletion, select-all page boundary, filtered results, empty-last-page correction, upload chooser, metadata/save/close, keyboard Escape/focus return, no mobile overflow. Use the built Admin under test with an unchanged existing backend binary, recording binary path/commit uncertainty; no Rust rebuild is required for UI-only E2E. Record limitations and NOT RUN items. One compact drift review before a single Feature PR. No merge/deployment without Owner's separate approval.
