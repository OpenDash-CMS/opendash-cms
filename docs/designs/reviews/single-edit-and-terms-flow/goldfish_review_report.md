# Goldfish Review Report: `single-edit-and-terms-flow`

- **Target Spec:** [single-edit-and-terms-flow.md](../../single-edit-and-terms-flow.md) (`Status: Draft`)
- **Sitemap:** [SITEMAP.md](../../SITEMAP.md) (`Status: Draft`)
- **Worktree / Branch:** `nova-single-edit-and-terms-flow` (`feat/single-edit-and-terms-flow`)
- **Baseline SHA:** `74cf4dae`
- **Review Date:** 2026-12-07
- **Reviewer (`@verifier-3`) Verdict:**
  - **Round 1:** `0` Blocker / `4` Major / `2` Minor
  - **Round 2:** **PASS** — `0` Blocker / `0` Major / `1` Minor (Minor `sprintf` -> `__("Quick edit: {{title}}", ...)` also resolved)

---

## Baseline Validation Snapshot

- `python cms/scripts/check-plans.py`: PASS (`0` broken Markdown links, sitemap coverage complete)
- `python cms/scripts/check-plans.py --self-test`: PASS (`13` fixtures)
- `git diff --check origin/main...HEAD`: PASS (`0` whitespace/conflict errors)
- `Migrations`: `0` · `New Dependencies`: `0` · `Rust Crates Modified`: `0`
- Parallel lane isolation (`P1-B` `shell-dashboard-media-contact`, `P1-C` `themes-plugins-safety-and-utilities`): `0` feature-file overlaps (`useStudioMode2Actions.ts`, `StudioMode2RevisionsOverlay.tsx`, `TaxonomyDefinitionsPage.tsx`, `TaxonomySettingsPanel.tsx`, `HomeSeoPanel.tsx`, `SeoPanel.tsx`, `MetadataDefaults.tsx`, `SitemapSettings.tsx`, `RobotsFields.tsx`, `AdminShell.tsx`, `ModalDialog.tsx`, `AdminPrimitives.tsx`, and `useAdminSaveShortcut.ts` remain untouched). `check_admin_style_a.py` edits (`FROZEN_DARK_BG_CAPS` drops `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx`) and `editor_dashboard_media_ux_e2e.py` (`L156/162`) are disjoint from P1-B/P1-C.

---

## Findings & Resolutions

### Major Findings (All 4 Resolved -> Verified in Round 2)

| # | Severity | Finding Summary | Resolution Applied in Spec |
|---|---|---|---|
| M1 | Major | **Style A graduation mismatch (Goal #3 vs S05) & strict opt-in traps:** Goal #3 stated graduating `content`, `editor`, `taxonomy`, and `seo` from `BASELINE_FEATURE_DIRS`, whereas S05 only removes `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx` from `FROZEN_DARK_BG_CAPS` (graduating whole dirs would fail on unmodified siblings such as `EntryListPage.tsx` at `1740/1740`, `HomeSeoPanel.tsx`, `TaxonomyDefinitionsPage.tsx`). Also needed explicit atomic conversion rules for `STRICT_OPT_IN_MARKERS`. | **Resolved (Goals #3, Technical Plan §1, Non-Functional Requirements, S05):** Aligned Goal #3 strictly with S05 (`FROZEN_DARK_BG_CAPS` drops `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx`; `BASELINE_FEATURE_DIRS` kept intact). Added Technical Plan §1 strict Style A matrix enumerating every P1-A file introducing `STRICT_OPT_IN_MARKERS` and enforcing full conversion of raw `<button>`, `<select>`, `<textarea>`, checkboxes, double-shadow cards, `<fieldset>`, and duplicate modal headings (`MODAL_LITERAL_TITLE_RE`). |
| M2 | Major | **`QuickEditForm.tsx` missing capability/parent candidate props:** `EntryListPage.tsx:1690-1702` did not pass `hierarchical`, `supportsMenuOrder`, or parent options, and `QuickEditForm.tsx` had no source for them. | **Resolved (Target Files, Technical Plan §2.6, S04):** Added `EntryListPage.tsx` (`<= 1740` LOC ratchet preserved by extracting `quick-edit-trashed-guard` `L1314-1360` into `QuickEditModal.tsx` as `QuickEditTrashedNotice`) to pass `typeSettings={activeTypeSettings}` (`hierarchical`, `supports`, `publication`), with `QuickEditForm` fetching up to 100 candidate parents via `listContentEntries(typeKey, 100, 0, {}, row.locale || undefined)` (descendant-cycle guard + `#id` off-page fallback). |
| M3 | Major | **`EntryExtraActions.tsx` + `bulkEntryActions.ts` Duplicate missing row/policy wiring:** `EntryListPage.tsx:1021-1030` only passed `selectedIds`, `EntryListPage.tsx:1311` uses `trash={true}`, and `BulkActionSpec` lacked `'duplicate'`. | **Resolved (Technical Plan §2.6, S04):** Passed `publicationPolicy={activeTypeSettings?.publication}` and `selectedRows={selectedRows}` from `EntryListPage.tsx:1021-1030`, hid Duplicate whenever `trash === true` (`!trash`), and extended `BulkActionSpec` in `bulkEntryActions.ts` with `{ kind: 'duplicate'; confirmImmediate?: boolean }` executed via `runSequentialBulk` (`useAdminConfirm` gated on `immediate` types). |
| M4 | Major | **Codebase symbol & premise corrections (`MixedBodyEditor`, `SingleEditWorkspace`, `TinyMceEditor`, `RobotsFields`, `RevisionHistoryModal`):** Fix nonexistent `sourceOpen`/`sourceError`/`selectedSlotKey`/`"Apply HTML"`, missing `onSourceDirtyChange` workspace dirty propagation, `hasDirtyKey(currentEditor)` vs `draftKey`, `PluginMetaboxPanel` inside `PanelRegionRenderer.tsx:510-517`, `TinyMceEditor` `#721` wrapper classes, `RobotsFields` already omitting `noindex`, and `RevisionHistoryModal` `fromTarget` vs `selectedRevId` behavior. | **Resolved (The Problem, CUJ-2/3/5, Technical Plan §2.1/§2.3/§2.4/§2.5/§2.7, S01–S04):** Aligned every symbol with real source: `sourceToken`, `error`, `sourceDirty` (`useRef(false)`), `__("Apply")`, `onSourceDirtyChange` + `discardEpoch` propagated through `PanelRegionRenderer`, `editorDraftStore.hasDirtyKey(draftKey)`, `PluginMetaboxPanel` keyed in `PanelRegionRenderer`, preserved `TinyMceEditor` `#721` classes (`min-w-0 space-y-2`, `border-rose-200 bg-rose-50`, `Retry`), kept `RobotsFields.tsx` untouched (`includeNoindex` already `false`), and scoped `RevisionHistoryModal` change cleanly to defaulting `selectedRevId` to `items[1].id` when `items.length >= 2` alongside `useAdminConfirm` and `revisionHumanDiff.ts`. |

---

### Minor Findings (Resolved)

| # | Severity | Finding Summary | Resolution Applied |
|---|---|---|---|
| m1 | Minor | **Round 1 (`SingleEditBuilderPromptDialog.tsx`):** Preserve existing `onClose` prop and document all S05 E2E selector updates (`revisions_autosave_e2e.py`, `seo_editor_mcp_e2e.py`, `acf_content_structure_e2e.py:145`, `entry_lifecycle_quick_edit_e2e.py`, `editor_dashboard_media_ux_e2e.py`). | **Resolved in Round 2:** Preserved `onClose` on `SingleEditBuilderPromptDialogProps` and enumerated exact E2E selector updates in S05. |
| m2 | Minor | **Round 2 (`QuickEditModal` L205):** `cms/admin/src/i18n/` uses `__("Quick edit: {{title}}", { title: ... })` rather than `sprintf`. | **Resolved post-Round 2:** Replaced `sprintf` example on `QuickEditModal` header line in `single-edit-and-terms-flow.md` with `__("Quick edit: {{title}}", { title: row.title || __("(Untitled)") })`. |
