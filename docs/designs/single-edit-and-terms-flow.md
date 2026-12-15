# Single Edit, Mixed Body, SEO, Quick Edit, Revisions & Terms Flow Overhaul (Wave 2 P1-A)

- **Status:** Verified
- **Date:** 2026-12-07
- **Author:** Nova / Elephant
- **Lane:** Wave 2 P1-A (`feat/single-edit-and-terms-flow`)
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt cả 3 spec Wave 2 P1", 2026-12-07)
- **Goldfish Review:** 2 rounds (external `@verifier-3` Goldfish review · 0 Blocker / 0 Major remaining · 2026-12-07) (report *(lịch sử trong Git)*)
- **Migrations:** None (0 SQL changes)
- **New Dependencies:** None (0 npm / Cargo additions)
**Related Specs & Contracts:**
- [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md)
- [ADMIN_NAVIGATION_AND_EDIT_SCREEN.md](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md)
- [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md)
- [ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md)
- [ADMIN_NAVIGATION_AND_SINGLE_EDIT.md (archived)](../archive/contracts/ADMIN_NAVIGATION_AND_SINGLE_EDIT.md)
- [field-controls-and-models-ux.md](field-controls-and-models-ux.md) (PR #721 baseline)

---

## Overview

Wave 2 P1-A resolves the highest-friction daily authoring, metadata editing, history recovery, and taxonomy management failures across the Admin React UI—strictly in frontend Admin components, l10n catalogs, Style A checks, unit tests, and E2E suites with **zero Rust backend edits, zero SQL migrations, and zero new npm/Cargo dependencies**:

1. **Single Edit Header Bar, Sticky Publish Sidebar & Safe Discard:** Render `core:header_bar` (`data-region="header_bar"`, `data-panel-id="core:header_bar"`) sticky above a responsive `lg:grid-cols-12` layout (`lg:col-span-8` primary + `lg:col-span-4` sticky right sidebar) in [SingleEditWorkspace.tsx](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx) / [PanelRegionRenderer.tsx](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx), with a confirmed `Discard changes` action that preserves `401` draft quarantine, preserves `412` stale-conflict drafts, and keeps [useAdminDirtyNavigation.ts](../../cms/admin/src/shell/useAdminDirtyNavigation.ts) synchronized.
2. **Clear `PublishBoxPanel` State Machine:** Remove the duplicate `Save draft` button when switching `published -> draft`, add `Cancel` controls to inline status and schedule editors, separate `draft_publish` vs `immediate` CTA wording cleanly, and add published live-view navigation.
3. **Resilient `MixedBodyEditor` & `SingleEditBuilderPromptDialog`:** Fix the `sourceDirty` permanent save-lock trap and propagate unapplied HTML edits cleanly to workspace dirty/discard state, wire `Open Visual Studio` directly into the damaged Builder alert, clarify OpenDash Visual Studio Mode 2 copy (replacing legacy `"Appearance customization"` text), display dirty section summaries before `"Discard & open"`, migrate to [ModalDialog.tsx](../../cms/admin/src/components/ModalDialog.tsx) primitives (`ModalDialogHeader`), and keep the prompt open on failed saves.
4. **In-Iframe `Ctrl/Cmd+S` in `TinyMceEditor`:** Preserve `#721` Style A classes on [TinyMceEditor.tsx](../../cms/admin/src/fields/controls/TinyMceEditor.tsx), register TinyMCE `'meta+s'` (plus `keydown` guard) inside the iframe to flush HTML and trigger workspace save instead of opening the browser's Save Page dialog, and guard [useEditorSaveShortcut.ts](../../cms/admin/src/features/editor/useEditorSaveShortcut.ts) against open `<dialog>` modals.
5. **Style A & Preview-First `EntrySeoPanel`:** Elevate `Search result preview` above/beside SEO fields using Style A `text-od-accent` tokens (eliminating off-brand `text-blue-700`), unify `noindex` handling in [EntrySeoPanel.tsx](../../cms/admin/src/features/editor/EntrySeoPanel.tsx) (coexisting cleanly with [RobotsFields.tsx](../../cms/admin/src/features/seo/RobotsFields.tsx) without touching sibling global SEO files), convert sub-tabs to `<AdminTabs wrap>` with live badge counts, and use `<AdminEmptyState>` in [SeoProposalInbox.tsx](../../cms/admin/src/features/editor/SeoProposalInbox.tsx).
6. **Direct-Checklist `QuickEditForm` & `EntryExtraActions`:** Upgrade [QuickEditModal.tsx](../../cms/admin/src/features/content/QuickEditModal.tsx) / [QuickEditForm.tsx](../../cms/admin/src/features/content/QuickEditForm.tsx) to `<ModalDialogHeader>`, format `Last updated` with [format.ts](../../cms/admin/src/i18n/format.ts) (`EntrySiteDate`), gate `Parent` (human `<select>`) and `Menu order` behind `hierarchical` / `menu_order` capability passed from [EntryListPage.tsx](../../cms/admin/src/features/content/EntryListPage.tsx), replace the 2-step `Add taxonomy change` op builder with direct pre-populated term checklists (`QuickEditTaxonomyChecklist.tsx`), and wire non-trash Duplicate in [EntryExtraActions.tsx](../../cms/admin/src/features/content/EntryExtraActions.tsx) through `runSequentialBulk` from [bulkEntryActions.ts](../../cms/admin/src/features/content/bulkEntryActions.ts).
7. **Human-Readable `Revisions` & Safe Restore:** Migrate [RevisionHistoryModal.tsx](../../cms/admin/src/features/revisions/RevisionHistoryModal.tsx) to `<ModalDialog>`, `<ModalDialogHeader>`, and `<AdminTabs wrap>` (eliminating banned `bg-zinc-900` tabs), align initial `selectedRevId` to `items[1].id` when `items.length >= 2`, enforce `useAdminConfirm()` before `Restore #N`, humanize diffs and snapshots in [RevisionDiffView.tsx](../../cms/admin/src/features/revisions/RevisionDiffView.tsx) and [RevisionSnapshotView.tsx](../../cms/admin/src/features/revisions/RevisionSnapshotView.tsx) behind a `"Technical diff"` toggle, show `'—'` in [PublishBoxRevisionsControl.tsx](../../cms/admin/src/features/revisions/PublishBoxRevisionsControl.tsx) while loading (`revisionCount === null`), and align [AutosaveRecoveryBanner.tsx](../../cms/admin/src/features/revisions/AutosaveRecoveryBanner.tsx) to Style A.
8. **Responsive & Non-No-Op `TaxonomyPage` / `TermEditPage`:** Pass `onCancelEdit` on embedded new-term mode in [TaxonomyPage.tsx](../../cms/admin/src/features/taxonomy/TaxonomyPage.tsx) so `"Cancel edits"` resets the form cleanly, scroll and focus `#taxonomy-term-form` on `< 1024px` mobile when editing a row (with sticky desktop form positioning), and fold `Sort order` + [TermSeoFields.tsx](../../cms/admin/src/features/taxonomy/TermSeoFields.tsx) into a progressive `<details>` disclosure on non-hierarchical taxonomies while keeping it default-open when `hierarchical` or non-default metadata exists.

---

## The Problem

Direct inspection of the post-P0 worktree (`74cf4daebfbfb90ada3b79d2771529a66408e75b`) confirms the following structural and UX gaps:

- **No sticky `header_bar` or reliable Discard path:** Although `core:header_bar` (`EditorRegion::HeaderBar`) is defined in core contracts and `types.ts`, `EffectiveEditorRegionsProjection` omits `header_bar` on the wire, so `PanelRegionRenderer` renders no sticky editor header bar. Long-form editors lack top-level `<- All <Type>`, dirty status badge, `Preview`, `Discard changes`, and sticky `Save` actions, while desktop `PublishBoxPanel` scrolls out of view instead of riding a `lg:sticky` right column.
- **`PublishBoxPanel` button & copy collisions:** Switching a `published` entry to `draft` renders two simultaneous `"Save draft"` controls; inline status and schedule forms lack explicit `"Cancel"` controls; and `immediate` content types expose ambiguous wording without distinguishing live-immediately persistence from `draft_publish`.
- **`MixedBodyEditor` trap & legacy Builder prompt:** In [MixedBodyEditor.tsx](../../cms/admin/src/features/editor/MixedBodyEditor.tsx), editing slot HTML sets `sourceDirty.current = true` locally without notifying `SingleEditWorkspace`'s `dirty` flag, and changing/clearing the active slot `<select>` leaves unapplied HTML (`sourceToken`/`error`/`sourceDirty`) untracked or trapped while hiding the `<textarea>` and `__("Apply")` button. Damaged Builder region alerts show prose without an `"Open Visual Studio"` button. `SingleEditBuilderPromptDialog` still mentions `"Appearance customization"`, uses a raw `<div role="dialog">`, omits changed-section visibility before `"Discard & open"`, and closes even if `onSaveAndOpen()` fails.
- **`TinyMceEditor` iframe swallows `Ctrl/Cmd+S`:** Pressing `Ctrl/Cmd+S` while focus is inside the TinyMCE iframe does not cross into `window`'s `useEditorSaveShortcut` listener, triggering the browser Save Page dialog; meanwhile `useEditorSaveShortcut` lacks an open-dialog guard (`<dialog open>` / `[role="dialog"][aria-modal="true"]`).
- **Low-visibility `EntrySeoPanel` preview & indexing split:** `Search result preview` sits after inputs with off-brand `text-blue-700`; `RobotsFields` already omits `noindex` by default (`['nofollow', 'nosnippet']`), yet `EntrySeoPanel` needs clean alignment between `seo.noindex` and `seo_authoring.robots` (`seoDraft.ts`), Style A `<AdminTabs wrap>` with issue/proposal counts, and `<AdminEmptyState>` in `SeoProposalInbox`.
- **Cumbersome `QuickEditForm` & ad-hoc `EntryExtraActions`:** `QuickEditModal` lacks `<ModalDialogHeader>`; `Last updated` formats raw ISO/UTC text instead of site timezone via `formatSiteDateTime`; `Parent ID` renders as a raw numeric input alongside `Menu order` because `EntryListPage` does not pass `activeTypeSettings` capabilities into `QuickEditModal`; taxonomy editing forces a 2-step `Add taxonomy change` op builder; and `EntryExtraActions` lacks `publicationPolicy`, row metadata, and `'duplicate'` integration in `BulkActionSpec` / `runSequentialBulk`.
- **Unfriendly `RevisionHistoryModal` & noisy raw diffs:** `RevisionHistoryModal` uses a raw `<dialog>`, banned `bg-zinc-900` tabs (`FROZEN_DARK_BG_CAPS: 2`), already sets diff targets `fromTarget = items[1].id, toTarget = items[0].id` when `items.length >= 2` (or `items[0].id -> 'current'` when length is `1`) **but** leaves `selectedRevId` defaulting to `items[0].id` instead of `items[1].id` (so Snapshot/Restore highlights the head revision on open), restores immediately without `useAdminConfirm()`, dumps raw `<!-- od:block -->` / JSON / internal field keys by default, and renders blank/ambiguous counts in `PublishBoxRevisionsControl` when `revisionCount === null`.
- **Embedded `TaxonomyPage` traps:** On `TaxonomyPage`, clicking `"Cancel edits"` in embedded `mode="new"` runs a no-op hash navigation; on mobile (`< 1024px`), clicking `Edit` updates state above the viewport without scrolling/focusing the form; and flat taxonomies show `Sort order` + full SEO fields unconditionally.
- **Strict LOC & Style A Constraints:** `SingleEditWorkspace.tsx` (`1342/1342` LOC), `QuickEditForm.tsx` (`794/794` LOC), and `EntryListPage.tsx` (`1740/1740` LOC) sit at their exact [loc-baseline.json](../../cms/scripts/loc-baseline.json) ratchets, while `PanelRegionRenderer.tsx` (`591/600` LOC) and `RevisionHistoryModal.tsx` (`583/600` LOC) sit near the strict `600`-LOC ceiling. Adding any strict Style A opt-in marker (`AdminPageHeader`, `AdminSubPanel`, `ModalDialogHeader`) activates **all** strict checks in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py) across that entire file (`RAW_BUTTON_RE`, `SELECT_OR_TEXTAREA_RE`, `CHECK_RADIO_INPUT_RE`, `DOUBLE_SHADOW_CARD_RE`, `FIELDSET_RE`, `MODAL_LITERAL_TITLE_RE`).

---

## Goals

1. Deliver all 8 P1-A Admin UX improvements completely inside existing REST/projection contracts (**0 backend files, 0 SQL migrations, 0 new npm/Cargo packages**).
2. Extract cohesive feature modules (`SingleEditHeaderBar.tsx`, `singleEditDirtySummary.ts`, `QuickEditTaxonomyChecklist.tsx`, `revisionHumanDiff.ts`, and `QuickEditTrashedNotice` inside `QuickEditModal.tsx`) so **every** modified file stays within its LOC cap (`SingleEditWorkspace.tsx <= 1342`, `QuickEditForm.tsx <= 794`, `EntryListPage.tsx <= 1740`, and all non-baselined files `<= 600` LOC).
3. Eliminate banned `bg-zinc-900` / `bg-slate-900` classes in `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx`, removing both entries from `FROZEN_DARK_BG_CAPS` in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py), while keeping `BASELINE_FEATURE_DIRS` untouched so unmodified P1-B/P1-C siblings (`HomeSeoPanel.tsx`, `TaxonomyDefinitionsPage.tsx`, `StudioMode2RevisionsOverlay.tsx`) do not fail, AND ensuring every P1-A file introducing `STRICT_OPT_IN_MARKERS` passes full strict Style A checks atomically.
4. Preserve all kernel invariants: `401` session-expiry draft quarantine, `412` stale-version draft preservation, `useAdminDirtyNavigation` navigation blocking/unblocking, `draft_publish` vs `immediate` semantics, and accessible Top-Layer `<dialog>` focus management.
5. Maintain strict file isolation with zero edits outside the P1-A boundary (leaving `useStudioMode2Actions.ts`, `StudioMode2RevisionsOverlay.tsx`, `TaxonomyDefinitionsPage.tsx`, `TaxonomySettingsPanel.tsx`, `HomeSeoPanel.tsx`, `SeoPanel.tsx`, `MetadataDefaults.tsx`, `SitemapSettings.tsx`, `RobotsFields.tsx`, `AdminShell.tsx`, `ModalDialog.tsx`, `AdminPrimitives.tsx`, and `useAdminSaveShortcut.ts` untouched).

---

## Non-Goals

- Modifying Rust core (`cms/crates/*`), API payloads (`EffectiveEditorRegionsProjection`, `MetadataPatch`, `RevisionsResponse`), or SQL migrations (`cms/migrations/*`).
- Touching Studio Mode 2 actions or revision overlays (`useStudioMode2Actions.ts`, `StudioMode2RevisionsOverlay.tsx`), owned by Wave 2 P1-C.
- Modifying Taxonomy Definitions (`TaxonomyDefinitionsPage.tsx`, `TaxonomySettingsPanel.tsx`) or global/home SEO (`SeoPanel.tsx`, `HomeSeoPanel.tsx`, `SitemapSettings.tsx`, `MetadataDefaults.tsx`, `RobotsFields.tsx`).
- Modifying shared layout/primitives (`AdminShell.tsx`, `App.tsx`, `ModalDialog.tsx`, `AdminPrimitives.tsx`, `useAdminSaveShortcut.ts`) or `cms/admin/src/fields/*` other than `TinyMceEditor.tsx`.
- Adding `vitest` or external dependencies to `cms/admin/package.json` — pure TypeScript logic unit tests run on the repo's built-in `node --test` + `esbuild` harness (`cms/admin/scripts/test-*.mjs`), paired with Chrome Playwright E2E via `managed_playwright`.

---

## Critical User Journeys (CUJs)

### CUJ-1: Sticky Header Save, Preview, Safe Discard & `401`/`412` Resilience
- Author opens a post or page in `SingleEditWorkspace`, scrolls down custom fields, sees sticky `SingleEditHeaderBar` (`<- All Posts`, title, `Draft` badge, `Unsaved changes` badge, `Preview`/`View live`, `Discard changes`, primary save CTA) and sticky right `PublishBoxPanel` (`lg:col-span-4`).
- Pressing `Ctrl/Cmd+S` inside Title, Meta fields, or TinyMCE iframe flushes pending rich-text edits and invokes the active workspace save without triggering the browser Save Page dialog.
- If `401` (`user === null`) or `412` occurs, local edits and drafts stay preserved in `editorDraftStore`; Save/Discard stay disabled during `401`, and after `412` only explicit confirmation on `Discard changes` clears `editorDraftStore` and resets `dirty` so `useAdminDirtyNavigation` permits leaving cleanly.

### CUJ-2: Switching `published -> draft`, Inline Cancel & Visual Studio Mode Prompts
- Editor clicks `Edit` on Status in `PublishBoxPanel` on a published post, switches to `Draft`, sees **one** `"Save draft"` action (plus `"Cancel"` to revert inline status without saving); on an `immediate` CPT, sees `"Live (saves immediately)"` and `"Publish now"` / `"Save changes"`.
- In `MixedBodyEditor`, editing HTML in a slot marks `sourceDirty.current = true` and notifies `SingleEditWorkspace` (`onSourceDirtyChange(true)`) so top-bar `Discard changes` activates; clicking `"Cancel HTML edit"` or confirming `"Discard unapplied HTML edits in this slot?"` when changing/clearing the slot `<select>` exits edit mode cleanly. On damaged Builder regions, clicking `"Open Visual Studio"` opens Visual Studio directly.
- When clicking `"Open Visual Studio"` with unsaved Classic edits (`Title & slug`, `SEO`, `Content fields`), `SingleEditBuilderPromptDialog` explains Visual Studio mode switching (no `"Appearance customization"` wording), lists dirty sections before `"Discard & open"`, and stays open showing `errorMessage` if `"Save & open"` fails validation or `412`.

### CUJ-3: Preview-First Entry SEO & Unified Indexing Control
- Editor opens SEO panel, sees `Search result preview` rendered at top on mobile (`order-first`) and beside SEO inputs on desktop (`lg:col-span-5 lg:order-last`) with Style A `text-od-accent` title links (`border-zinc-200 bg-zinc-50/50`).
- Indexing directive (`Use default` / `Allow indexing` / `Block search indexing`) controls `seo.noindex` cleanly and clears any stale `seo_authoring.robots.noindex` override through `seoDraft.ts`, alongside `RobotsFields` (already omitting `noindex` by default). Sub-tabs use `<AdminTabs wrap>` showing issue and pending-proposal badge counts, and empty proposals show `<AdminEmptyState>`.

### CUJ-4: Direct Quick Edit Checklists & Unified Bulk Duplicate
- Editor clicks `Quick Edit` on an entry row (`EntryListPage`), sees `<ModalDialogHeader>`, site-localized `Last updated` via `formatSiteDateTime`, capability-gated `Parent` title `<select>` + `Menu order` (driven by `activeTypeSettings` from `EntryListPage`), and pre-populated inline term checklists (`QuickEditTaxonomyChecklist`) allowing direct check/uncheck across multiple taxonomies before saving.
- Triggering Duplicate in `EntryExtraActions` (non-trash view only) executes through `runSequentialBulk` (`bulkEntryActions.ts`, `confirm_immediate_duplicate: true` gated via `useAdminConfirm` for `immediate` types) with consistent `ActionResult` feedback and list refresh.

### CUJ-5: Human-Readable Revision History, Safe Restore & Embedded Taxonomy Editing
- Opening Revision History on an entry with `>= 2` revisions highlights `items[1].id` (`selectedRevId`) to align Snapshot/Restore with the diff (`items[1] -> items[0]`); diffs and snapshots render humanized field labels, block summaries, status names, and term titles by default, with a `"Technical diff"` toggle revealing raw `<!-- od: -->` markers and JSON. Clicking `"Restore #N"` opens `useAdminConfirm()` before mutating the entry.
- On `TaxonomyPage`, clicking `Edit` on mobile (`< 1024px`) scrolls smoothly to and focuses `#taxonomy-term-form`; `"Cancel edits"` resets the embedded creation/edit form back to clean `"Add new"` mode via `onCancelEdit`; and non-hierarchical taxonomies collapse `Sort order` + `TermSeoFields` inside `<details data-testid="term-advanced-disclosure">` unless `hierarchical` or pre-populated metadata exists.

---

## Technical Plan (Architecture)

### 1. Strict Opt-In Style A Matrix (Atomic Compliance Rule)

In [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py), introducing **any** strict marker (`AdminPageHeader`, `AdminSubPanel`, `ModalDialogHeader`) inside a `.tsx` file enables full strict checking across that entire file (`RAW_BUTTON_RE`, `SELECT_OR_TEXTAREA_RE`, `CHECK_RADIO_INPUT_RE`, `DOUBLE_SHADOW_CARD_RE`, `FIELDSET_RE`, `MODAL_LITERAL_TITLE_RE`). Every P1-A `.tsx` file we modify or create must satisfy:
- **Zero raw `<button>`** (use `<AdminButton>` or accessible `role="tab"`/`role="option"` primitives), **zero raw `<select>`/`<textarea>`** without `ADMIN_SELECT_CLASS`/`ADMIN_TEXTAREA_CLASS`, **zero raw `<fieldset>`**, **zero `bg-white shadow-*` double cards**, **zero `text-blue-*`**, and **zero `bg-zinc-900`/`bg-slate-900`** (removing both `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx` from `FROZEN_DARK_BG_CAPS`).
- **`MODAL_LITERAL_TITLE_RE` rule:** When a modal renders `<ModalDialog title={...}>` + `<ModalDialogHeader title={...}>`, remove any duplicate inner `<h2>`/`<h3>` heading inside the modal body (`QuickEditForm`, `RevisionHistoryModal`, `SingleEditBuilderPromptDialog`, `SingleEditTranslationModal`, `TermInlineCreateModal`).
- **Explicit Strict-Checked File Set in P1-A:** `SingleEditHeaderBar.tsx`, `PanelRegionRenderer.tsx`, `PublishBoxPanel.tsx`, `MixedBodyEditor.tsx`, `SingleEditBuilderPromptDialog.tsx`, `EntrySeoPanel.tsx`, `SeoProposalInbox.tsx`, `SingleEditTranslationsPanel.tsx`, `SingleEditTranslationModal.tsx`, `QuickEditModal.tsx`, `QuickEditForm.tsx`, `QuickEditTaxonomyChecklist.tsx`, `RevisionHistoryModal.tsx`, `AutosaveRecoveryBanner.tsx`, `PublishBoxRevisionsControl.tsx`, `TaxonomyPage.tsx`, `TermEditPage.tsx`, `TermSeoFields.tsx`, `TermPicker.tsx`, `TermPickerGroupBody.tsx`, `TermInlineCreateModal.tsx`.

### 2. Exact Component Contracts, Props & State Semantics

#### 2.1 `SingleEditHeaderBar.tsx`, `PanelRegionRenderer.tsx` & `SingleEditWorkspace.tsx`
Because `EffectiveEditorRegionsProjection` (`cms/admin/src/features/content/types.ts`) omits `header_bar` on the wire, `SingleEditWorkspace` passes `headerBar` props / slot to `PanelRegionRenderer`, which renders `<SingleEditHeaderBar>` inside `<div data-region="header_bar" data-panel-id="core:header_bar">` above the 12-column grid (matching [ADMIN_NAVIGATION_AND_SINGLE_EDIT.md](../archive/contracts/ADMIN_NAVIGATION_AND_SINGLE_EDIT.md)):

```ts
export interface SingleEditHeaderBarProps {
  listHref: string;
  listLabel: string;          // e.g. __("All Posts") / __("All {{value1}}", ...)
  entryTitle: string;
  publicationPolicy: 'draft_publish' | 'immediate';
  persistedStatus: 'draft' | 'published';
  trashed: boolean;
  dirty: boolean;
  saving: boolean;
  canSave: boolean;           // Boolean(user && config && !trashedBlockedReason)
  canDiscard: boolean;        // Boolean(user && config && dirty && !saving && hasBaseline)
  hasStaleConflict: boolean;  // 412 state
  primaryActionLabel: string; // matches PublishBox primary CTA for current mode/status
  publicUrl: string | null;
  previewLabel: string;       // "View live" when published else "Preview"
  onSavePrimary: () => void;
  onDiscardChanges: () => void;
}
```

- **Sticky Header & Style A:** `<header data-testid="single-edit-header-bar" className="sticky top-0 z-20 -mx-1 border-b border-zinc-200 bg-zinc-50/95 px-3 py-3 backdrop-blur-sm sm:px-4">` uses `bg-zinc-50/95` (zero `shadow-*`, zero `bg-slate-900`/`bg-zinc-900`).
- **List Navigation & `useAdminDirtyNavigation`:** `<- All <Type>` renders `<a href={listHref} data-testid="single-edit-back-link" ...>` so [App.tsx](../../cms/admin/src/App.tsx) / [useAdminDirtyNavigation.ts](../../cms/admin/src/shell/useAdminDirtyNavigation.ts) intercepts dirty navigation natively.
- **Responsive 12-col Grid in `PanelRegionRenderer.tsx`:**
  - Outer wrapper: `grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-start`.
  - Main regions (`main_top`, `main_primary`, `main_bottom`): `lg:col-span-8 min-w-0 space-y-6`.
  - Sidebar (`sidebar`): `lg:col-span-4 min-w-0 space-y-4 lg:sticky lg:top-20 lg:self-start`.
  - Replace `PanelRegionRenderer.tsx`'s dark `bg-slate-900` pill (`FROZEN_DARK_BG_CAPS: 1`) with `border border-zinc-200 bg-zinc-100 text-zinc-700`.
  - Pass `discardEpoch: number` into `PanelRegionRenderer` so it keys `<PluginMetaboxPanel key={\`metabox-${entryId ?? 'new'}-${discardEpoch}\`} ... />` (at `PanelRegionRenderer.tsx:510-517`) and forwards `discardEpoch`, `onSourceDirtyChange`, `onOpenBuilder`, and `canOpenBuilder` down to `<MixedBodyEditor>`.
- **Confirmed Discard Sequence in `SingleEditWorkspace.tsx` (`handleDiscardChanges`):**
  1. Guard: `if (!user || !config || !dirty || saving || !baselineRef.current) return;` (`canDiscard === false` keeps button disabled on `401` when `user === null`, and while clean). Note `dirty` includes both persisted-field dirty state AND `mixedSourceDirty` propagated from `MixedBodyEditor`.
  2. Confirm via `useAdminConfirm()`: `"Discard unsaved changes?"` (`tone: 'destructive'`).
  3. On confirm:
     - Call `editorDraftStore.delete(draftKey)` (using the workspace's active `EditorDraftKey` `draftKey`, clearing both `drafts` and `pendingRichText`, so `editorDraftStore.hasDirtyKey(draftKey)` becomes `false`).
     - Reset `draftRef.current = cloneEditorDraftPayload(baselineRef.current)`, `selectedThemeKeyRef.current = savedThemeKeyRef.current`, `themeKeyDirtyRef.current = false`, `metaboxDirtyRef.current = false`, `setMixedSourceDirty(false)`, and clear `staleConflictError` (`412` banner).
     - Increment `setDiscardEpoch(v => v + 1)` so `MixedBodyEditor` resets `sourceDirty.current`, `sourceToken`, `error`, and `PluginMetaboxPanel` remounts clean from saved baseline.
     - Call `applyPayload(baselineRef.current)` and `setDirty(false); onDirtyChange(false)`.
- **`401` & `412` Invariant:** During `401` (`user === null`), `editorDraftStore` retains local drafts (`hasDirtyKey(draftKey) === true`) while Save/Discard stay disabled until re-authentication. On `412`, `dirty` stays `true` and drafts remain intact until Reload or explicit confirmed Discard.
- **LOC Budget Control (`SingleEditWorkspace.tsx <= 1342`):** Extract dirty-section calculation (`summarizeDirtySections`) and payload cloning (`cloneEditorDraftPayload`) into `` `cms/admin/src/features/editor/singleEditDirtySummary.ts` `` (`<= 120` LOC) so `SingleEditWorkspace.tsx` drops below `1300` LOC and `PanelRegionRenderer.tsx` stays `<= 560` LOC.

#### 2.2 `PublishBoxPanel.tsx` State Machine & Copy
- **Zero Duplicate `Save draft` Buttons (`draft_publish`):**
  - Derive `pendingStatus = editingStatus ? draftStatus : status`.
  - `persistedStatus === 'draft' && pendingStatus === 'draft'`: show secondary `<AdminButton data-testid="publish-box-save-draft">` `"Save draft"` + primary `<AdminButton data-testid="publish-box-primary-action">` `"Publish"`.
  - `persistedStatus === 'published' && pendingStatus === 'published'`: show primary `publish-box-primary-action` `"Update"`.
  - `persistedStatus === 'published' && pendingStatus === 'draft'`: suppress secondary `publish-box-save-draft` (`showSaveDraft = false`), rendering **only one** primary button `publish-box-primary-action` labeled `"Save draft"`.
  - `persistedStatus === 'draft' && pendingStatus === 'published'`: show primary `publish-box-primary-action` `"Publish"`.
- **Distinct `immediate` CPT Wording:**
  - Hide draft-publish controls; render status pill `"Live (saves immediately)"`, helper text `"Saves go live immediately without a separate draft step."`, and `publish-box-primary-action` labeled `"Publish now"` (`mode === 'new'`) or `"Save changes"` (`mode === 'edit'`).
- **Inline `"Cancel"` Buttons, Live View Link & Cleanup:**
  - Inline status and schedule editors render explicit `<AdminButton size="sm" variant="ghost" data-testid="publish-box-status-cancel">` / `publish-box-date-cancel` `"Cancel"` buttons that restore prior state cleanly without triggering saves.
  - Render `"View live"` anchor when `publicUrl` is set on a published entry; remove dead unused props (`onOpenBuilder` / `canOpenBuilder`) from `PublishBoxPanelProps`.

#### 2.3 `MixedBodyEditor.tsx` & `SingleEditBuilderPromptDialog.tsx`
- **`MixedBodyEditor.tsx` (matching exact codebase symbols):**
  - Existing symbols (`MixedBodyEditor.tsx:39-46,140`): `sourceToken` (`''`), `error` (`''`), `sourceDirty` (`useRef<boolean>(false)`), active slot selector (`<select>`), textarea (`sourceValue`), and submit button `__("Apply")`.
  - Add props: `discardEpoch?: number`, `onSourceDirtyChange?: (dirty: boolean) => void`, `onOpenBuilder?: () => void`, `canOpenBuilder?: boolean`.
  - **Dirty Propagation Fix:** Whenever the user edits HTML in `<textarea>`, set `sourceDirty.current = true` AND call `onSourceDirtyChange?.(true)` so `SingleEditWorkspace` marks `dirty = true` (`SingleEditHeaderBar` `canDiscard` enables immediately!). Whenever `"Apply"`, `"Cancel HTML edit"`, slot switch confirm, or `discardEpoch` clears `sourceDirty.current = false`, call `onSourceDirtyChange?.(false)`.
  - **`Cancel HTML edit` & Slot Switch/Clear Guard:**
    - Add `<AdminButton size="sm" variant="secondary" data-testid="mixed-body-cancel-html">` `"Cancel HTML edit"` beside `__("Apply")`, resetting `sourceToken = ''`, `sourceValue = ''`, `error = ''`, `sourceDirty.current = false`, and notifying `onSourceDirtyChange?.(false)`.
    - When the user changes or clears the slot `<select>` while `sourceDirty.current === true`, invoke `useAdminConfirm()` (`"Discard unapplied HTML edits in this slot?"`). If cancelled, keep the active `<select>` slot selected and `sourceDirty.current === true` so unapplied HTML can never become orphaned!
    - On `discardEpoch` change: reset `sourceToken = ''`, `sourceValue = ''`, `error = ''`, `sourceDirty.current = false`, and re-sync base slot HTML projection (`onSourceDirtyChange?.(false)`).
  - **Direct Visual Studio CTA on Damaged Alert:** Inside `<AdminAlert tone="warning">` for damaged Builder regions, render `<AdminButton size="sm" variant="secondary" data-testid="mixed-body-open-studio-btn" onClick={onOpenBuilder}>` `"Open Visual Studio"` when `canOpenBuilder && onOpenBuilder` are set.
- **`SingleEditBuilderPromptDialog.tsx`:**
  - Keep existing `onClose: () => void` prop name (zero signature break for callers) and add: `{ open: boolean; saving: boolean; dirtySections: string[]; errorMessage?: string | null; onSaveAndOpen: () => Promise<boolean>; onDiscardAndOpen: () => void; onClose: () => void }`.
  - Migrate `<div role="dialog">` to `<ModalDialog>` + `<ModalDialogHeader title={__("Open Visual Studio")} ... onClose={onClose}>` + `<AdminButton>` (mounting only when `open` is true).
  - Replace `"Appearance customization"` text with `"Visual Studio edits the full visual layout of this entry using live page blocks."`.
  - Render `dirtySections` summary list (`summarizeDirtySections` from `singleEditDirtySummary.ts`) above `"Discard & open"`.
  - Gate dialog closure on `await onSaveAndOpen()`: remain open showing `<AdminAlert tone="error">{errorMessage}</AdminAlert>` if `onSaveAndOpen()` returns `false` (`null` save result / validation / `412` failure).

#### 2.4 `TinyMceEditor.tsx` & `useEditorSaveShortcut.ts`
- **`TinyMceEditor.tsx`:**
  - Keep all `#721` Style A classes intact (`min-w-0 space-y-2`, `border-rose-200 bg-rose-50`, `Retry` fallback, editor shell borders/focus rings).
  - Add optional `onSaveShortcut?: () => void` prop on `TinyMceEditorProps`, tracked in an always-fresh ref (`onSaveShortcutRef`) alongside `wrapperRef`.
  - Inside `setup(editor)`:
    1. Register `editor.addShortcut('meta+s', 'Save entry', handleEditorSaveShortcut)` (matching `Cmd+S` on macOS and `Ctrl+S` on Windows/Linux in TinyMCE).
    2. Attach `editor.on('keydown', (e) => { if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') { e.preventDefault(); e.stopPropagation(); handleEditorSaveShortcut(); } })` as defense-in-depth against browser Save Page dialog popups.
    3. `handleEditorSaveShortcut`: call `emit()` synchronously so React `draftRef.current` receives the current iframe HTML; on next microtask, if `onSaveShortcutRef.current` exists invoke it, otherwise dispatch a bubbling `KeyboardEvent('keydown', { key: 's', code: 'KeyS', ctrlKey: true, bubbles: true, cancelable: true })` from `wrapperRef.current ?? window` so `useEditorSaveShortcut` executes active workspace save with zero prop-drilling edits outside `TinyMceEditor.tsx`.
- **`useEditorSaveShortcut.ts`:**
  - Skip triggering `onSave()` whenever `document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]') !== null`.

#### 2.5 `EntrySeoPanel.tsx` & `SeoProposalInbox.tsx` (with untouched `RobotsFields.tsx`)
- **`EntrySeoPanel.tsx`:**
  - Verify `RobotsFields.tsx` already defaults `includeNoindex = false` (`['nofollow', 'nosnippet']` + `max_image_preview`); keep `RobotsFields.tsx` untouched and render a single unified indexing `<select>` inside `EntrySeoPanel.tsx` controlling `seo.noindex` while setting `seo_authoring.robots` with `noindex: undefined` when resetting to `"Use default"` (`seoDraft.ts:12` `reconcileSeoAcceptance` respected).
  - Render Style A `Search result preview` (`rounded-xl border border-zinc-200 bg-zinc-50/50 p-4`, `text-lg font-medium text-od-accent`, zero `text-blue-700`, matching [HomeSearchPreview.tsx](../../cms/admin/src/features/seo/HomeSearchPreview.tsx)) in a `lg:grid-cols-12` layout: preview uses `order-first lg:order-last lg:col-span-5 lg:sticky lg:top-20 lg:self-start` (above inputs on `< 1024px`, beside inputs on desktop) and SEO inputs use `lg:col-span-7`.
  - Convert sub-tabs (`fields`, `checks`, `proposals`) to `<AdminTabs testId="entry-seo-tab" wrap items={...} />` with live `badge` counts for failing checks (`> 0`) and pending proposals (`> 0`).
- **`SeoProposalInbox.tsx`:**
  - Render `<AdminEmptyState>` when no pending proposals exist, and Style A badges / `<AdminButton>` actions.

#### 2.6 `EntryListPage.tsx`, `QuickEditModal.tsx`, `QuickEditForm.tsx`, `QuickEditTaxonomyChecklist.tsx`, `EntryExtraActions.tsx` & `bulkEntryActions.ts`
- **`EntryListPage.tsx` (`<= 1740` LOC ratchet):**
  - Extract the inline `quick-edit-trashed-guard` panel (`EntryListPage.tsx:1314-1360`) into `QuickEditModal.tsx` as exported `QuickEditTrashedNotice` (`-40` LOC headroom -> `EntryListPage.tsx` stays `<= 1715` LOC).
  - Pass `typeSettings={activeTypeSettings}` (`hierarchical`, `supports`, `publication`) to `<QuickEditModal>` (`L1690-1702`).
  - Pass `publicationPolicy={activeTypeSettings?.publication}` and `selectedRows={selectedRows}` to `<EntryExtraActions>` (`L1021-1030`), keeping `trash={true}` at `L1311`.
- **`QuickEditModal.tsx` & `QuickEditForm.tsx` (`<= 794` ratchet, target `< 680` LOC):**
  - Render `<ModalDialog>` + `<ModalDialogHeader title={__("Quick edit: {{title}}", { title: row.title || __("(Untitled)") })} titleId="quick-edit-modal-title" onClose={onCancel} busy={saving}>`, removing duplicate inner modal headings.
  - Format `Last updated` using `<EntrySiteDate value={row.updated_at} />` (`formatSiteDateTime`).
  - Gate `Parent` (`<select id="quick-edit-parent" data-testid="quick-edit-parent" className={ADMIN_SELECT_CLASS}>`) behind `Boolean(typeSettings?.hierarchical)` (fallback `getEffectiveEditorConfig(typeKey)` if `typeSettings` is null), fetching up to 100 candidate entries via `listContentEntries(typeKey, 100, 0, {}, row.locale || undefined)` filtered to exclude `row.id` and descendants, plus a `#${row.parent_id}` fallback `<option>` if current parent is off-page.
  - Gate `Menu order` behind `Boolean(typeSettings?.hierarchical || typeSettings?.supports?.includes('menu_order'))`.
  - Replace the 2-step `Add taxonomy change` op builder with `` `QuickEditTaxonomyChecklist.tsx` `` (`<= 220` LOC): pre-populated inline checklists from `row.terms_by_taxonomy[tax.key]` (`data-testid={\`quick-edit-term-${term.id}\`}`, inline search input when `terms.length > 8`), emitting minimal `patch.taxonomy` (`operation: 'replace'` when 1 taxonomy changed, preserving hook support) or `patch.taxonomies` (`>= 2` taxonomies changed) on save, or omitting both when unchanged.
  - Humanize `412` conflict field labels (`"Title"`, `"Slug"`, `"Publication status"`, `"Published date"`, `"Parent"`, `"Menu order"`, `"Taxonomies"`).
- **`EntryExtraActions.tsx` & `bulkEntryActions.ts`:**
  - Extend `BulkActionSpec` in `bulkEntryActions.ts` with `{ kind: 'duplicate'; confirmImmediate?: boolean }` executed through `runSequentialBulk`, calling `duplicateEntry(typeKey, id, { confirm_immediate_duplicate: confirmImmediate }, csrfToken)`.
  - In `EntryExtraActions.tsx`: hide Duplicate whenever `trash === true` (`!trash`); when `!trash`, prompt via `useAdminConfirm()` when `publicationPolicy === 'immediate'`, run via `runSequentialBulk`, render sequential `ActionResult` feedback or route through `onError`, and invoke `onChanged()`.

#### 2.7 `RevisionHistoryModal.tsx`, `revisionHumanDiff.ts`, `RevisionDiffView.tsx`, `RevisionSnapshotView.tsx`, `PublishBoxRevisionsControl.tsx` & `AutosaveRecoveryBanner.tsx`
- **`RevisionHistoryModal.tsx` (`<= 560` LOC):**
  - Replace raw `<dialog>` and banned `bg-zinc-900` tabs (`FROZEN_DARK_BG_CAPS: 2`) with `<ModalDialog>` + `<ModalDialogHeader title={__("Revision history")} ...>` + `<AdminTabs testId="revision-view-tab" wrap items={...} />` + `<AdminButton>` (mounting cleanly only when `open` is true, with no duplicate inner modal heading).
  - Preserve existing diff target calculation (`fromTarget = items[1].id, toTarget = items[0].id` when `items.length >= 2`, else `items[0].id -> 'current'`) AND align initial `selectedRevId` to `items[1].id` when `items.length >= 2` (unless `initialCompare` specifies otherwise) so Snapshot/Restore starts on the previous revision (`rev[1]`) rather than self-highlighting `rev[0]`.
  - Gate `Restore #N` behind `useAdminConfirm()` (`ConfirmDialog` stacks cleanly above `<ModalDialog>` in HTML5 Top Layer).
- **Humanized Diffs & Snapshots (`revisionHumanDiff.ts`, NEW `<= 240` LOC):**
  - Export `humanizeBuilderValue`, `formatHumanDiffFieldLabel`, `formatHumanRevisionScalar`, and `normalizeHumanDiffLines` to strip HTML / `<!-- od:block ... -->` / Builder JSON trees into readable summaries and human field labels by default (`technicalDiff = false`).
  - Render toggle button `<AdminButton size="sm" variant="ghost" data-testid="revision-technical-diff-toggle" aria-pressed={technicalDiff}>` `"Technical diff"` inside `RevisionHistoryModal` / `RevisionDiffView` / `RevisionSnapshotView` to toggle raw markers & JSON when debugging.
- **`PublishBoxRevisionsControl.tsx` & `AutosaveRecoveryBanner.tsx`:**
  - `PublishBoxRevisionsControl` renders `'—'` when `revisionCount === null` (loading state).
  - `AutosaveRecoveryBanner` converts raw buttons to `<AdminButton>` and clarifies local draft vs server autosave timestamp (`formatSiteDateTime`) copy.

#### 2.8 `TaxonomyPage.tsx`, `TermEditPage.tsx`, `TermSeoFields.tsx`, `TermPicker*` & `TermInlineCreateModal.tsx`
- **`TaxonomyPage.tsx` & `TermEditPage.tsx`:**
  - Pass `onCancelEdit={handleResetOrReturnToCreate}` to `<TermEditPage>` in both `mode="new"` and `mode="edit"` so `"Cancel edits"` resets the embedded form (`dirty` confirms via `useAdminConfirm()`) back to clean `"Add new"` state instead of triggering a no-op hash push.
  - Give the embedded form container `id="taxonomy-term-form"` (`ref={termFormContainerRef}`, `tabIndex={-1}`): clicking `"Edit"` on mobile (`window.innerWidth < 1024`) calls `scrollIntoView({ behavior: 'smooth', block: 'start' })` and focuses `#term-name`; desktop column applies `lg:sticky lg:top-6 lg:self-start`.
  - Wrap `Sort order` and `<TermSeoFields>` in `<details data-testid="term-advanced-disclosure" open={advancedDefaultOpen}>` where `advancedDefaultOpen = Boolean(taxonomy.hierarchical || sortOrder !== 0 || hasAnyTermSeoValue(seoState))` (keeping `hierarchical: true` taxonomies like `topic_tag` in [acf_content_structure_e2e.py](../../cms/scripts/e2e/content/acf_content_structure_e2e.py) default-open).
- **Style A cleanup across `features/taxonomy/*`:**
  - Convert raw buttons, selects, and double-shadow cards across `TaxonomyPage.tsx`, `TermEditPage.tsx`, `TermSeoFields.tsx`, `TermPicker.tsx`, `TermPickerGroupBody.tsx`, and `TermInlineCreateModal.tsx` (`<ModalDialog>` + `<ModalDialogHeader>`), keeping every file `<= 600` LOC.

---

## Alternatives Considered

1. **Extend backend `EffectiveEditorRegionsProjection` JSON to send a `header_bar` panel config array:** Rejected to keep `0` backend/SQL changes. Rendering `SingleEditHeaderBar` in the React workspace with `data-region="header_bar"` and `data-panel-id="core:header_bar"` provides full DOM telemetry and sticky header UX on existing DTOs.
2. **Thread `onSaveShortcut` through `PanelFieldSliceForm` -> `UnifiedFieldForm` -> `FieldControl` -> `TinyMceEditor`:** Rejected because shared `src/fields/*` registries lie outside P1-A's boundary. TinyMCE `'meta+s'` + `keydown` guard + `emit()` + bubbling outer `KeyboardEvent` reaches `useEditorSaveShortcut` cleanly with zero edits outside `TinyMceEditor.tsx`.
3. **Add `vitest` and `@testing-library/react` to `cms/admin/package.json`:** Rejected to keep `0` new dependencies (`package-lock.json` untouched). The workspace already tests pure TypeScript modules directly with `esbuild` + `node --test` (`cms/admin/scripts/test-*.mjs`), paired with Chrome Playwright E2E via `managed_playwright`.

---

## Non-Functional Requirements

- **LOC & Ratchet Discipline:**
  - `SingleEditWorkspace.tsx <= 1342` (target `< 1300`)
  - `QuickEditForm.tsx <= 794` (target `< 680`)
  - `EntryListPage.tsx <= 1740` (target `<= 1715`)
  - All strict/extracted files (`PanelRegionRenderer.tsx`, `SingleEditHeaderBar.tsx`, `singleEditDirtySummary.ts`, `QuickEditTaxonomyChecklist.tsx`, `RevisionHistoryModal.tsx`, `revisionHumanDiff.ts`, `TaxonomyPage.tsx`, `TermEditPage.tsx`, `TinyMceEditor.tsx`, etc.) `<= 600` LOC.
- **Style A Enforcement (`check_admin_style_a.py`):**
  - Remove `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx` from `FROZEN_DARK_BG_CAPS` in `cms/scripts/check_admin_style_a.py` while leaving `BASELINE_FEATURE_DIRS` intact.
  - Every file introducing strict opt-in markers (`AdminPageHeader`, `AdminSubPanel`, `ModalDialogHeader`) passes all strict regex checks atomically with zero duplicate modal headings (`MODAL_LITERAL_TITLE_RE`), zero `text-blue-*`, and zero `bg-zinc-900`/`bg-slate-900`.
- **Responsive Viewports:** Zero horizontal overflow at `1440x900` (Desktop), `768x1024` (Tablet), and `375x812` (Mobile), including `< 1024px` SEO preview (`order-first`), stacked Single Edit sidebar below `main_bottom`, sticky header wrapping cleanly, and mobile `TaxonomyPage` auto-scroll on edit.
- **L10n Completeness:** All user-facing strings wrapped in `__()` / `N__()`, synchronized in `cms/l10n/opendash.pot`, `cms/l10n/vi.po`, and `cms/scripts/check-i18n-inventory.json`, passing `node cms/scripts/check-i18n.mjs --strict`.
- **Zero Side-Channel Storage & Data Preservation:** Zero `localStorage`/`sessionStorage` content caching; rely strictly on `editorDraftStore` and existing REST endpoints (`401` and `412` draft retention invariants preserved).
- **Re-plan if:**
  1. Any requirement turns out to demand a backend/SQL DTO change (`cms/crates/` or `cms/migrations/`) — stop and escalate rather than breaking the `0`-backend-change contract.
  2. Any file exceeds its LOC ratchet (`SingleEditWorkspace > 1342`, `QuickEditForm > 794`, `EntryListPage > 1740`, or any non-baseline file `> 600`) after planned extraction — split a cohesive pure module before adding code.
  3. Any change requires editing files owned by P1-B or P1-C (`useStudioMode2Actions.ts`, `StudioMode2RevisionsOverlay.tsx`, `TaxonomyDefinitionsPage.tsx`, `HomeSeoPanel.tsx`, `SeoPanel.tsx`, `AdminShell.tsx`) — stop and coordinate on the board.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **New modules (planned — created during Slice execution):**
  - `` `cms/admin/src/features/editor/SingleEditHeaderBar.tsx` `` (`<= 220` LOC)
  - `` `cms/admin/src/features/editor/singleEditDirtySummary.ts` `` (`<= 120` LOC)
  - `` `cms/admin/src/features/content/QuickEditTaxonomyChecklist.tsx` `` (`<= 220` LOC)
  - `` `cms/admin/src/features/revisions/revisionHumanDiff.ts` `` (`<= 240` LOC)
  - `` `cms/admin/scripts/test-single-edit-and-terms-flow.mjs` `` (`<= 260` LOC — Node unit tests via `esbuild` + `node:test`)
  - `` `cms/scripts/single_edit_and_terms_flow_e2e.py` `` (`<= 380` LOC — Chrome Playwright E2E via `managed_playwright`)
- **Modified Admin source files (strictly inside exclusive P1-A boundary):**
  - `cms/admin/src/features/editor/`: [SingleEditWorkspace.tsx](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx), [PanelRegionRenderer.tsx](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx), [PublishBoxPanel.tsx](../../cms/admin/src/features/editor/PublishBoxPanel.tsx), [MixedBodyEditor.tsx](../../cms/admin/src/features/editor/MixedBodyEditor.tsx), [SingleEditBuilderPromptDialog.tsx](../../cms/admin/src/features/editor/SingleEditBuilderPromptDialog.tsx), [EntrySeoPanel.tsx](../../cms/admin/src/features/editor/EntrySeoPanel.tsx), [SeoProposalInbox.tsx](../../cms/admin/src/features/editor/SeoProposalInbox.tsx), [SingleEditTranslationsPanel.tsx](../../cms/admin/src/features/editor/SingleEditTranslationsPanel.tsx), [SingleEditTranslationModal.tsx](../../cms/admin/src/features/editor/SingleEditTranslationModal.tsx), [useEditorSaveShortcut.ts](../../cms/admin/src/features/editor/useEditorSaveShortcut.ts)
  - `cms/admin/src/fields/controls/`: [TinyMceEditor.tsx](../../cms/admin/src/fields/controls/TinyMceEditor.tsx)
  - `cms/admin/src/features/content/`: [EntryListPage.tsx](../../cms/admin/src/features/content/EntryListPage.tsx), [QuickEditModal.tsx](../../cms/admin/src/features/content/QuickEditModal.tsx), [QuickEditForm.tsx](../../cms/admin/src/features/content/QuickEditForm.tsx), [EntryExtraActions.tsx](../../cms/admin/src/features/content/EntryExtraActions.tsx), [bulkEntryActions.ts](../../cms/admin/src/features/content/bulkEntryActions.ts)
  - `cms/admin/src/features/revisions/`: [RevisionHistoryModal.tsx](../../cms/admin/src/features/revisions/RevisionHistoryModal.tsx), [RevisionDiffView.tsx](../../cms/admin/src/features/revisions/RevisionDiffView.tsx), [RevisionSnapshotView.tsx](../../cms/admin/src/features/revisions/RevisionSnapshotView.tsx), [AutosaveRecoveryBanner.tsx](../../cms/admin/src/features/revisions/AutosaveRecoveryBanner.tsx), [PublishBoxRevisionsControl.tsx](../../cms/admin/src/features/revisions/PublishBoxRevisionsControl.tsx)
  - `cms/admin/src/features/taxonomy/`: [TaxonomyPage.tsx](../../cms/admin/src/features/taxonomy/TaxonomyPage.tsx), [TermEditPage.tsx](../../cms/admin/src/features/taxonomy/TermEditPage.tsx), [TermSeoFields.tsx](../../cms/admin/src/features/taxonomy/TermSeoFields.tsx), [TermPicker.tsx](../../cms/admin/src/features/taxonomy/TermPicker.tsx), [TermPickerGroupBody.tsx](../../cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx), [TermInlineCreateModal.tsx](../../cms/admin/src/features/taxonomy/TermInlineCreateModal.tsx)
- **Tooling, Style A Caps, L10n & Existing E2E Sync:**
  - [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py), [opendash.pot](../../cms/l10n/opendash.pot), [vi.po](../../cms/l10n/vi.po), [check-i18n-inventory.json](../../cms/scripts/check-i18n-inventory.json)
  - Sync existing E2E selector assertions affected strictly by intentional UX changes: [acf_content_structure_e2e.py](../../cms/scripts/e2e/content/acf_content_structure_e2e.py) (`L145` immediate CTA locator -> `publish-box-primary-action`), [seo_editor_mcp_e2e.py](../../cms/scripts/e2e/admin/seo_editor_mcp_e2e.py) (`L44/49` `<AdminTabs>` badge locator), [entry_lifecycle_quick_edit_e2e.py](../../cms/scripts/e2e/content/entry_lifecycle_quick_edit_e2e.py) (`L124-144` direct checklist instead of removed op builder), [editor_dashboard_media_ux_e2e.py](../../cms/scripts/e2e/content/editor_dashboard_media_ux_e2e.py) (`L156/162` `Parent` `<select>` instead of numeric input), [revisions_autosave_e2e.py](../../cms/scripts/e2e/content/revisions_autosave_e2e.py) (`useAdminConfirm` restore confirmation & `ModalDialogHeader` `Close` button).

---

### Slice S01 — Sticky `core:header_bar`, Responsive `lg:grid-cols-12` Sidebar, Safe Discard & `PublishBoxPanel` State Machine

- **Dependencies:** None
- **File Ownership:** `` `cms/admin/src/features/editor/SingleEditHeaderBar.tsx` ``, `` `cms/admin/src/features/editor/singleEditDirtySummary.ts` ``, `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/features/editor/SingleEditWorkspace.tsx`, `cms/admin/src/features/editor/PublishBoxPanel.tsx`, `cms/admin/src/features/editor/SingleEditTranslationsPanel.tsx`, `cms/admin/src/features/editor/SingleEditTranslationModal.tsx`
- **Acceptance Criteria:**
- `SingleEditHeaderBar` renders inside `PanelRegionRenderer`'s `data-region="header_bar"` (`data-panel-id="core:header_bar"`, `data-testid="single-edit-header-bar"`) sticky at top (`sticky top-0 z-20`), showing `<- All <Type>` back anchor (`useAdminDirtyNavigation` compatible), entry title, status badge, dirty badge (`data-testid="single-edit-dirty-badge"`), `Preview`/`View live`, `Discard changes` (`data-testid="single-edit-discard-btn"`), and primary save CTA (`data-testid="single-edit-header-save-btn"`).
- `PanelRegionRenderer` renders `lg:grid-cols-12` (`lg:col-span-8` main stack; `lg:col-span-4 lg:sticky lg:top-20 lg:self-start` sidebar), passes `discardEpoch` to `PluginMetaboxPanel` key (`PanelRegionRenderer.tsx:510-517`) and `MixedBodyEditor`, and replaces `bg-slate-900` pill with `border border-zinc-200 bg-zinc-100 text-zinc-700`.
- Confirmed `Discard changes` deletes `editorDraftStore.delete(draftKey)`, resets `draftRef`, `selectedThemeKeyRef`, `metaboxDirtyRef`, increments `discardEpoch`, calls `applyPayload(baselineRef.current)`, sets `dirty = false` and `onDirtyChange(false)`, stays disabled on `401` (`!user`), and preserves drafts on `412` prior to confirmation.
- `PublishBoxPanel` eliminates duplicate `Save draft` buttons when switching `published -> draft`, adds `Cancel` controls on inline status/date editors, distinguishes `draft_publish` vs `immediate` copy (`"Live (saves immediately)"`, `"Publish now"` / `"Save changes"`), renders `"View live"` when `publicUrl` is set, and removes unused `onOpenBuilder`/`canOpenBuilder` dead props.
- Strict Style A passes across all S01 files (`SingleEditWorkspace.tsx <= 1342` LOC, `PanelRegionRenderer.tsx <= 600` LOC).
**Rollback:** Revert Slice S01 commit — zero backend/migration impact.

---

### Slice S02 — `MixedBodyEditor` Trap Fix, `SingleEditBuilderPromptDialog` & `TinyMceEditor` `Ctrl/Cmd+S`

- **Dependencies:** S01 (`discardEpoch`, `singleEditDirtySummary.ts`, `onSourceDirtyChange` wiring)
- **File Ownership:** `cms/admin/src/features/editor/MixedBodyEditor.tsx`, `cms/admin/src/features/editor/SingleEditBuilderPromptDialog.tsx`, `cms/admin/src/features/editor/useEditorSaveShortcut.ts`, `cms/admin/src/fields/controls/TinyMceEditor.tsx`
- **Acceptance Criteria:**
- `MixedBodyEditor` notifies `SingleEditWorkspace` via `onSourceDirtyChange?.(true)` on HTML textarea edits (activating `canDiscard`), provides `"Cancel HTML edit"` (`data-testid="mixed-body-cancel-html"`), prompts via `useAdminConfirm()` when switching/clearing slot `<select>` while `sourceDirty.current === true` (keeping the active slot if cancelled), resets `sourceToken`/`error`/`sourceDirty.current` on `discardEpoch` change, and renders `"Open Visual Studio"` (`data-testid="mixed-body-open-studio-btn"`) directly inside the damaged Builder alert when `canOpenBuilder && onOpenBuilder` are present.
- `SingleEditBuilderPromptDialog` retains `onClose`, migrates to `<ModalDialog>` + `<ModalDialogHeader title={__("Open Visual Studio")} ...>` + `<AdminButton>`, replaces `"Appearance customization"` text, lists `dirtySections` before `"Discard & open"`, and remains open displaying `<AdminAlert tone="error">` if `onSaveAndOpen()` returns `false`.
- `TinyMceEditor` preserves all `#721` Style A classes (`min-w-0 space-y-2`, `border-rose-200 bg-rose-50`, `Retry`), registers `'meta+s'` + `keydown` guard inside the iframe, flushes `emit()` synchronously, and invokes `onSaveShortcut?.()` or dispatches an outer bubbling `Ctrl+S` `KeyboardEvent` without opening the browser Save Page dialog.
- `useEditorSaveShortcut` skips firing while any `<dialog open>` or `[role="dialog"][aria-modal="true"]` is present.
**Rollback:** Revert Slice S02 commit cleanly with zero impact on persisted HTML or Studio documents.

---

### Slice S03 — Preview-First `EntrySeoPanel`, Unified `noindex` & `SeoProposalInbox` Style A

- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/editor/EntrySeoPanel.tsx`, `cms/admin/src/features/editor/SeoProposalInbox.tsx`
- **Acceptance Criteria:**
- `EntrySeoPanel` renders `Search result preview` with Style A tokens (`border-zinc-200 bg-zinc-50/50`, `text-od-accent`, zero `text-blue-700`) via responsive `lg:grid-cols-12` (`order-first lg:order-last lg:col-span-5 lg:sticky lg:top-20`), placing preview **above** inputs on mobile and **beside** inputs on desktop.
- Indexing selector inside `EntrySeoPanel` acts as the single UI control for `seo.noindex` while syncing `seo_authoring.robots` (`noindex: undefined` on default) cleanly through `seoDraft.ts`, alongside untouched `RobotsFields.tsx` (which already excludes `noindex` by default).
- Sub-tabs (`fields`, `checks`, `proposals`) use `<AdminTabs testId="entry-seo-tab" wrap items={...} />` with live `badge` counts on failing checks and pending proposals; `SeoProposalInbox` renders `<AdminEmptyState>` when empty and Style A buttons/badges.
**Rollback:** Revert Slice S03 commit — persisted SEO schema untouched.

---

### Slice S04 — `QuickEdit`, `EntryExtraActions` Bulk Duplicate, Humanized `Revisions` & `TaxonomyPage` Flow

- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/content/EntryListPage.tsx`, `cms/admin/src/features/content/QuickEditModal.tsx`, `cms/admin/src/features/content/QuickEditForm.tsx`, `` `cms/admin/src/features/content/QuickEditTaxonomyChecklist.tsx` ``, `cms/admin/src/features/content/EntryExtraActions.tsx`, `cms/admin/src/features/content/bulkEntryActions.ts`, `cms/admin/src/features/revisions/RevisionHistoryModal.tsx`, `` `cms/admin/src/features/revisions/revisionHumanDiff.ts` ``, `cms/admin/src/features/revisions/RevisionDiffView.tsx`, `cms/admin/src/features/revisions/RevisionSnapshotView.tsx`, `cms/admin/src/features/revisions/AutosaveRecoveryBanner.tsx`, `cms/admin/src/features/revisions/PublishBoxRevisionsControl.tsx`, `cms/admin/src/features/taxonomy/TaxonomyPage.tsx`, `cms/admin/src/features/taxonomy/TermEditPage.tsx`, `cms/admin/src/features/taxonomy/TermSeoFields.tsx`, `cms/admin/src/features/taxonomy/TermPicker.tsx`, `cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx`, `cms/admin/src/features/taxonomy/TermInlineCreateModal.tsx`
- **Acceptance Criteria:**
- `EntryListPage.tsx` (`<= 1740` LOC after extracting `quick-edit-trashed-guard` into `QuickEditModal.tsx`) passes `typeSettings={activeTypeSettings}` to `<QuickEditModal>` and passes `publicationPolicy={activeTypeSettings?.publication}` + `selectedRows={selectedRows}` to non-trash `<EntryExtraActions>`.
- `QuickEditModal` + `QuickEditForm` (`<= 794` LOC) + `QuickEditTaxonomyChecklist` (`<= 220` LOC) use `<ModalDialogHeader>` (no duplicate inner heading), `<EntrySiteDate>`, capability-gated `Parent` title `<select>` (populated via `listContentEntries(typeKey, 100, 0, {}, row.locale || undefined)` excluding descendants + off-page fallback `#id`), capability-gated `Menu order`, pre-checked inline checklists sending minimal `patch.taxonomy` (`1` changed) or `patch.taxonomies` (`>= 2` changed), and humanized `412` conflict diffs.
- `EntryExtraActions` hides Duplicate in Trash (`!trash`), prompts via `useAdminConfirm()` for `immediate` types, and runs Duplicate through `runSequentialBulk` (`BulkActionSpec` `'duplicate'` in `bulkEntryActions.ts`).
- `RevisionHistoryModal` (`<= 600` LOC) uses `<ModalDialog>` + `<ModalDialogHeader>` + `<AdminTabs wrap>` (zero `bg-zinc-900`, no duplicate inner heading), defaults `selectedRevId` to `items[1].id` when `items.length >= 2`, requires `useAdminConfirm()` before `Restore #N`, and defaults `RevisionDiffView` / `RevisionSnapshotView` to humanized mode (`revisionHumanDiff.ts`) behind `"Technical diff"` toggle (`data-testid="revision-technical-diff-toggle"`). `PublishBoxRevisionsControl` renders `'—'` on `revisionCount === null`, and `AutosaveRecoveryBanner` passes strict Style A.
- `TaxonomyPage` passes `onCancelEdit` in both `mode="new"` and `mode="edit"` so `"Cancel edits"` resets the form cleanly; mobile `< 1024px` `Edit` scrolls `#taxonomy-term-form` into view and focuses `#term-name`; non-hierarchical terms collapse `Sort order` + `TermSeoFields` inside `<details data-testid="term-advanced-disclosure">` unless `hierarchical` or non-default metadata exists; all `taxonomy/*` files pass strict Style A and stay `<= 600` LOC.
**Rollback:** Revert Slice S04 commit cleanly — zero backend/migration impact.

---

### Slice S05 — Style A Cap Cleanup, L10n Sync, Unit Tests, E2E Selector Sync & Comprehensive Playwright E2E

- **Dependencies:** S01, S02, S03, S04
- **File Ownership:** `cms/scripts/check_admin_style_a.py`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po`, `cms/scripts/check-i18n-inventory.json`, `` `cms/admin/scripts/test-single-edit-and-terms-flow.mjs` ``, `cms/scripts/acf_content_structure_e2e.py`, `cms/scripts/seo_editor_mcp_e2e.py`, `cms/scripts/entry_lifecycle_quick_edit_e2e.py`, `cms/scripts/editor_dashboard_media_ux_e2e.py`, `cms/scripts/revisions_autosave_e2e.py`, `` `cms/scripts/single_edit_and_terms_flow_e2e.py` ``
- **Acceptance Criteria:**
- `FROZEN_DARK_BG_CAPS` in `check_admin_style_a.py` drops `RevisionHistoryModal.tsx` and `PanelRegionRenderer.tsx` (leaving `BASELINE_FEATURE_DIRS` intact); `check_admin_style_a.py` and `--self-test` pass 100%.
- `opendash.pot`, `vi.po`, and `check-i18n-inventory.json` pass `node cms/scripts/check-i18n.mjs --strict`.
- `` `cms/admin/scripts/test-single-edit-and-terms-flow.mjs` `` covers `singleEditDirtySummary.ts`, `QuickEdit` taxonomy delta + parent cycle filtering, `PublishBox` action matrix, and `revisionHumanDiff.ts` via `esbuild` + `node --test`.
- Synced existing E2E scripts and new `` `cms/scripts/single_edit_and_terms_flow_e2e.py` `` pass in Chrome (`managed_playwright`) on isolated ephemeral `--site` across Desktop (`1440x900`), Tablet (`768x1024`), and Mobile (`375x812`) with zero console/network errors and zero horizontal overflow.
**Rollback:** Revert Slice S05 diff cleanly.

---

### Verification Plan

- **Tier 0 (between intermediate Slices S01–S04 — typecheck/check only, no binary rebuilds or E2E):**
  ```bash
  npm --prefix cms/admin run typecheck
  python3 cms/scripts/run-tests.py --check
  ```
- **Tier 1 (single unified pass at end of S05 after merging `origin/main` once):**
  ```bash
  python3 cms/scripts/check-tier1-fast.py
  python3 cms/scripts/check_admin_style_a.py
  python3 cms/scripts/check_admin_style_a.py --self-test
  python3 cms/scripts/check-plans.py
  python3 cms/scripts/check-plans.py --self-test
  node cms/scripts/check-i18n.mjs --strict
  npm --prefix cms/admin run typecheck
  npm --prefix cms/admin run build
  node --test cms/admin/scripts/test-single-edit-and-terms-flow.mjs
  node --test cms/admin/scripts/test-mixed-body-editor.mjs
  node --test cms/admin/scripts/test-seo-authoring.mjs
  node --test cms/admin/scripts/test-admin-navigation.mjs
  ```
- **Chrome Real-Browser Playwright E2E (via `managed_playwright` on isolated worktree binary & ephemeral `--site`):**
  - `python3 cms/scripts/single_edit_and_terms_flow_e2e.py` (Desktop `1440x900`, Tablet `768x1024`, Mobile `375x812` covering CUJ-1..5)
  - `python3 cms/scripts/tinymce_editor_e2e.py`
  - `python3 cms/scripts/seo_editor_mcp_e2e.py`
  - `python3 cms/scripts/entry_lifecycle_quick_edit_e2e.py`
  - `python3 cms/scripts/revisions_autosave_e2e.py`
  - `python3 cms/scripts/editor_dashboard_media_ux_e2e.py`
  - `python3 cms/scripts/acf_content_structure_e2e.py`
- **Tier 2 Note:** Full Rust `--release` suite stays deferred to batched release verification per EGM policy (`0` Rust/SQL edits in P1-A).
