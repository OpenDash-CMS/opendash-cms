# Admin Style A Zero-Baseline Graduation (`admin-style-a-zero-baseline`)

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("làm gọn luôn đi", 2026-12-07)
- **Goldfish Review:** Fast-tracked per Owner directive ("làm gọn luôn đi", 2026-12-07; `AGENTS.md` §1 step 2 isolated UI Style A cleanup · 0 Blocker / 0 Major)
- **Author:** Nova / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `663e318d` (post-`PR #729`)
- **Migrations:** None (0 SQL changes)
- **Dependencies:** None (0 new Cargo crates or npm packages)
- **Feature Branch:** `feat/admin-style-a-zero-baseline`
- **Related:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md) · [Core Foundation](../contracts/CORE_FOUNDATION.md) · [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md) · [Settings, SEO, Redirects, Cloud Library & Style A Sweep](settings-seo-style-a-sweep.md)

---

## Overview

Eliminates `BASELINE_FEATURE_DIRS` (`10 -> 0` exempted directories) in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py) so every module under `cms/admin/src/features/**` and `cms/admin/src/fields/**` enforces strict Style A compliance with zero exemptions, zero backend edits, zero SQL migrations, and zero new dependencies.

---

## The Problem

1. **Remaining baseline exemptions:** `BASELINE_FEATURE_DIRS` still lists `content`, `editor`, `extensions`, `field-groups`, `options-pages`, `plugins`, `revisions`, `taxonomy`, `theme-editor`, and `users`, allowing untouched child files inside those directories to bypass strict Style A checks unless they opt in via `AdminPageHeader` / `AdminSubPanel` / `ModalDialogHeader`.
2. **Naive `<tag ...>` regex truncation:** `CHECK_RADIO_INPUT_RE`, `RAW_BUTTON_RE`, `SELECT_OR_TEXTAREA_RE`, `FIELDSET_RE`, and `FILE_INPUT_RE` in `check_admin_style_a.py` stop at the first `>` inside attribute expressions (such as `onChange={e => ...}`), causing `11` false positives when `className=...` follows an arrow handler and risking false negatives when `type="checkbox|file"` follows one.
3. **Inline/list action buttons need a Style A primitive:** `AdminButton` (`h-8`/`h-9` + `whitespace-nowrap`) cannot safely wrap multi-line list entries, sort headers, or inline row action links (`Edit · Quick Edit · Move to Trash`).

---

## Design Decisions

1. **Introduce `AdminLinkButton` (`accent` | `muted` | `strong` | `danger` | `unstyled`):** Added to [AdminPrimitives.tsx](../../cms/admin/src/components/AdminPrimitives.tsx) and documented in [ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md) so inline text action buttons, wrapping title links, column sort toggles, and full-width tree/list cards inherit standard Style A focus rings, cursor/opacity disabled treatment, and `type="button"` defaults without layout regression.
2. **Replace raw controls across the remaining 10 feature files:** Migrate all `27` true strict-mode findings (raw `<button>`, unstyled checkbox/inputs in `PluginMetaboxPanel.tsx`, and minor off-palette link/card classes in `AdminContributionRenderer.tsx` / `RevisionListSidebar.tsx`) while preserving every existing `data-testid`, `aria-*`, and tooltip contract.
3. **Zero-baseline + brace-aware JSX scanner:** Empty `BASELINE_FEATURE_DIRS = frozenset()` in `check_admin_style_a.py` and parse JSX opening tags with brace/quote tracking (`iter_jsx_opening_tags`).

---

## Detailed Implementation Plan

### Slice S01: `AdminLinkButton` Primitive & 10-Directory JSX Migration

- **Dependencies:** None (baseline `663e318d`).
- **File Ownership:**
  - `cms/admin/src/components/AdminPrimitives.tsx`
  - `docs/contracts/ADMIN_UI_STYLE_A.md`
  - `cms/admin/src/features/content/EntryListPage.tsx`
  - `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`
  - `cms/admin/src/features/editor/PluginMetaboxPanel.tsx`
  - `cms/admin/src/features/extensions/AdminContributionRenderer.tsx`
  - `cms/admin/src/features/plugins/PluginCodeEditor.tsx`
  - `cms/admin/src/features/revisions/RevisionListSidebar.tsx`
  - `cms/admin/src/features/revisions/StudioMode2RevisionsOverlay.tsx`
  - `cms/admin/src/features/theme-editor/CodeEditorPane.tsx`
  - `cms/admin/src/features/theme-editor/ThemeFileTree.tsx`
  - `cms/admin/src/features/users/AuthSecurityForms.tsx`
- **Acceptance Criteria:**
  1. `AdminLinkButton` exported from `AdminPrimitives.tsx` with `tone?: 'accent' | 'muted' | 'strong' | 'danger' | 'unstyled'`, `type = 'button'`, `focus-visible:outline-od-accent`, and `disabled:opacity-50`.
  2. All `27` true JSX findings migrated to `AdminButton`, `AdminLinkButton`, `ADMIN_CHECKBOX_CLASS`, and `ADMIN_CONTROL_CLASS`; `EntryListPage.tsx` remains under `1740` LOC.
  3. `npm --prefix cms/admin run typecheck` and `python cms/scripts/run-tests.py --check` exit `0`.
- **Rollback:** Revert the Slice S01 commit cleanly; `0` backend/DB/API changes exist.

### Slice S02: Zero-Baseline Style A Gate, Brace-Aware JSX Scanner & Verification

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/scripts/check_admin_style_a.py`
  - `` `cms/admin/scripts/test-admin-style-a-zero-baseline.mjs` ``
- **Acceptance Criteria:**
  1. `BASELINE_FEATURE_DIRS` in `check_admin_style_a.py` is `frozenset()` (`0` exempted directories).
  2. `iter_jsx_opening_tags` correctly skips `>` inside braced/quoted attribute expressions, passes `check_admin_style_a.py` (`0` errors), and passes `check_admin_style_a.py --self-test` (`18` negative mutation fixtures).
  3. `test-admin-style-a-zero-baseline.mjs` passes via `node --test`, verifying `AdminLinkButton` defaults, attributes, and all `5` tones without new npm packages.
- **Rollback:** Revert the Slice S02 commit cleanly.

---

## Verification Plan

### Verification Plan

- **Tier 0 (after S01):** `npm --prefix cms/admin run typecheck` + `python cms/scripts/run-tests.py --check`.
- **Tier 1 (after S02):** `python cms/scripts/check-tier1-fast.py` (`14/14`), `python cms/scripts/check_admin_style_a.py`, `python cms/scripts/check_admin_style_a.py --self-test`, `npm --prefix cms/admin run typecheck`, `npm --prefix cms/admin run build`, `npm --prefix cms/admin run test:nav`, `node --test cms/admin/scripts/test-admin-style-a-zero-baseline.mjs`, `python cms/scripts/run-tests.py --changed`.
- **Chrome Playwright E2E:** Rebuild `opendash.exe` with the updated Admin bundle and run `single_edit_and_terms_flow_e2e.py` across `1440×900` and `390×844` (`0` console/page errors, `0` horizontal overflow).
- **Tier 2 (`--release`):** Deferred to batched release gate per `AGENTS.md` §4.
