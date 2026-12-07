# Goldfish Audit Report — `settings-seo-style-a-sweep` (Wave 3 P2)

- **Target Spec:** [Settings, SEO, Redirects, Cloud Library & Style A Sweep (`../../settings-seo-style-a-sweep.md`)](../../settings-seo-style-a-sweep.md)
- **Baseline SHA:** `07e7de35`
- **Auditor:** Independent read-only Goldfish Auditor (`p2-goldfish-auditor`)
- **Rounds:** 2 rounds (Round 1 -> Round 2 verification)
- **Final Verdict:** **0 Blocker / 0 Major remaining** — **Cleared for Owner Gate #1**

---

## Round 1 Findings & Resolutions (`Blocker: 1 | Major: 5 | Minor: 4`)

### Blocker 1 — `ManualRedirectsPanel.tsx` 600-LOC Limit Breach (`check-standards.py`)
- **Finding:** `ManualRedirectsPanel.tsx` was already `533` LOC without being exempted in `loc-baseline.json`. Adding row checkboxes, sequential bulk `Enable`/`Disable`/`Delete`, `<AdminEmptyState>`, filter `aria-label`s, and cell tooltips inline without a helper exceeded `MAX_SOURCE_LOC = 600`. Also needed `selectedIds` reset on filter/page/reload changes and fresh `loadList()` after mid-loop `412`/error failures.
- **Resolution:** Extracted `cms/admin/src/features/operations/redirectBulkActions.ts` (`<= 140` LOC) in S02 Target Files, File Ownership, Technical Plan, and `SITEMAP.md`; specified clearing `selectedIds` on `loadList()`/`page`/`statusFilter`/`stateFilter`/`query` updates and calling `await loadList()` unconditionally after bulk mutations, keeping `ManualRedirectsPanel.tsx <= 580/600` LOC.

### Major 1 — `<AdminPageHeader>` Dropped Heading IDs (`#general-settings-heading`) & E2E Plan Flags
- **Finding:** `admin_i18n_multilingual_e2e.py:85,112` asserts `#general-settings-heading`, while `AdminPrimitives.tsx:265-287` had no `titleId` prop. `Verification Plan` also omitted `admin_i18n_multilingual_e2e.py`, `admin_sidebar_ia_e2e.py`, and `--binary`/`--artifact-dir` required flags on `seo_editor_mcp_e2e.py` and `entry_lifecycle_quick_edit_e2e.py`.
- **Resolution:** Preserved `#general-settings-heading`, `#reading-heading`, and `#permalink-heading` via `<AdminPageHeader title={<span id="...">...</span>}>` and updated `Verification Plan` with exact `--binary`/`--artifact-dir` arguments plus `admin_i18n_multilingual_e2e.py` and `admin_sidebar_ia_e2e.py`.

### Major 2 — Double-Save `Ctrl+S` Across Mounted Hidden `<AdminTabPanel>`s
- **Finding:** `AdminTabPanel` keeps inactive tabs mounted (`hidden`), so registering `useAdminSaveShortcut` without an `active` guard inside `HomeSeoPanel`, `MetadataDefaults`, and `PublicSiteSettingsSection` would fire multiple saves simultaneously.
- **Resolution:** Added `active?: boolean` gating across `SeoPanelProps`, `HomeSeoPanel`, `MetadataDefaults`, `PublicSiteSettingsSection`, and `GeneralSettingsPanel`.

### Major 3 — Duplicate `seo-redirects-link` Test ID & Sitemap Polling Lifecycle Gaps
- **Finding:** Promoting `[data-testid="seo-redirects-link"]` to `SeoPanel.tsx` without removing `HomeSeoPanel.tsx:161-165` would break `admin_sidebar_ia_e2e.py:187-188`; `SitemapSettings` needed `localeState` and `onOpenMetadataDefaults`, deferred initial fetches while `!active`, and an immediate one-shot refresh upon tab/visibility return before checking `shouldPollSitemapStatus`.
- **Resolution:** Specified removing `HomeSeoPanel.tsx:161-165`, passing `active`, `localeState`, and `onOpenMetadataDefaults` into `SitemapSettings`, deferring initial fetches until `active`, and firing a one-shot refresh on `active` or `visibilitychange` return.

### Major 4 — State Reset, Prop Forwarding & Mobile `<select>` Overflow Guards
- **Finding:** Missing `dirty: packsDirty` + abandoned-tab draft resets (`packsResetSignal`) in `MultilingualSettingsPage` / `LanguagePacksPanel`; unclear site-wide persistence of `AuthSecurityPolicyCard`; missing `allowPageSections` forwarding to `CloudTemplatePreviewModal` & `failedSlugs` reset on refresh; `ADMIN_TOOLBAR_SELECT_CLASS` lacking `w-full min-w-0 max-w-full` in `EntryListPage`; stale closure in `SitemapSettings` `Reset filters` and missing `debouncedQuery` sync reset in `CloudLibraryBrowser`.
- **Resolution:** Addressed all 5 points in the spec Technical Plan, Target Files, and S01–S04 Acceptance Criteria.

### Major 5 — `RedirectFormModal` Suggestion Filtering, `safePublicPath`, and Isolated Errors
- **Finding:** Suggestion fetches in `RedirectFormModal` needed active public non-`pattern`/`section` CPT filtering, `safePublicPath` validation, and local error handling isolated from `props.onError` (`formError`).
- **Resolution:** Specified active public CPT filtering, `safePublicPath` URL validation, and isolated suggestion error state.

### Minor 1–4 — Typos, Loc Ceilings & Polish
- Fixed `/api/admin/seo/sitemap/status` path typo, `check_admin_style_a.py#L18-L35,L59-L63` line citations, generous S03 LOC caps (`GeneralSettingsPanel <= 560`, `ReadingSettingsPanel <= 450`), `RobotsFields` `embedded?: boolean` framing, `RequestClose` re-entrancy ref, `SmtpSettingsPanel` conflict guard + email placeholders preservation, and `EntryListMobileCards.tsx` helper reuse.

---

## Round 2 Confirmation (`Blocker: 0 | Major: 0 | Minor: 2 -> Addressed`)

1. Verified Round 1 Blocker 1, Majors 1–5, and Minors 1–4 are cleanly resolved across [settings-seo-style-a-sweep.md](../../settings-seo-style-a-sweep.md) and [SITEMAP.md](../../SITEMAP.md#L14).
2. Tier-0 governance & Style A checks passed freshly on `07e7de35`:
   - `python cms/scripts/check-plans.py --self-test` (`13` fixtures) and `python cms/scripts/check-plans.py` (`PASS`).
   - `python cms/scripts/check_admin_style_a.py --self-test` (`15` fixtures) and simulated removal of `'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, `'system'` from `BASELINE_FEATURE_DIRS` (exact `15` items matching S01–S03 fixes).
3. Round 2 remaining non-blocking Minor implementation notes (`border-0 p-0` explicit on embedded `RobotsFields` `<fieldset>`, `authResetSignal` triggered only inside explicit `Reload from server`, and `active?: boolean` listed on `MetadataDefaults` row in `Target Files`) were incorporated directly into `settings-seo-style-a-sweep.md`.
