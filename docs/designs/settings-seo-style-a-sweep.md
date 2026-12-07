# Settings, SEO, Redirects, Cloud Library & Style A Sweep (`settings-seo-style-a-sweep`)

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-07)
- **Author:** Nova / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `07e7de35` (post-`PR #726` / `#724` / `#727` / `#725`)
- **Goldfish Review:** 2 rounds (external `p2-goldfish-auditor` · 0 Blocker / 0 Major remaining · 2026-12-07) ([report](reviews/settings-seo-style-a-sweep/goldfish_review_report.md))
- **Migrations:** None (0 SQL changes)
- **Dependencies:** None (0 new Cargo crates or npm packages)
- **Feature Branch:** `feat/settings-seo-style-a-sweep`
- **Related:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md) · [Core Foundation](../contracts/CORE_FOUNDATION.md) · [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md) · [Admin Navigation & Edit Screen](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) · [Single Edit & Terms Flow (`single-edit-and-terms-flow`)](single-edit-and-terms-flow.md) · [Shell, Dashboard, Media & Contact (`shell-dashboard-media-contact`)](shell-dashboard-media-contact.md) · [Themes Safety, Plugins, Utilities & Users (`themes-plugins-safety-and-utilities`)](themes-plugins-safety-and-utilities.md) · [Cloud Template Library](cloud-template-library.md) · [Cloud Library Suite V2](cloud-library-suite-v2.md)

---

## Overview

Wave 3 P2 completes the Admin UI/UX and Style A modernization across **SEO & Sitemaps**, **Redirects & 404 Monitor**, **Site & Email Settings Cohesion**, **Cloud Template Library**, and **Entry List Mobile Responsiveness**, using strictly frontend changes (`0` SQL migrations, `0` Rust/backend edits, `0` new npm or Cargo dependencies):

1. **SEO Settings, Metadata Defaults & Smart Sitemap Polling (`#/settings/seo`):**
   - Upgrades [SeoPanel.tsx](../../cms/admin/src/features/seo/SeoPanel.tsx) to `<AdminPageHeader>` under `Site Tools / SEO`, promotes `data-testid="seo-redirects-link"` to the page header actions (removing the duplicate link from [HomeSeoPanel.tsx](../../cms/admin/src/features/seo/HomeSeoPanel.tsx#L161-L165)), moves `HomeSeoPanel` onto a desktop 2-column grid (`lg:grid-cols-12`, sticky `<HomeSearchPreview />` on the right), tucks the 64-char SHA-256 OG media ID `<input>` behind an `"Advanced media ID"` `<details>` disclosure, unifies `noindex` and embedded [RobotsFields.tsx](../../cms/admin/src/features/seo/RobotsFields.tsx) (`<AdminButton>`, humanized labels), adds `Discard changes` + active-tab `useAdminSaveShortcut`, fixes [MetadataDefaults.tsx](../../cms/admin/src/features/seo/MetadataDefaults.tsx#L54) error alert tone (`tone="error"` instead of hardcoded `tone="info"`), separates default metadata templates cleanly from sitemap inclusion diagnostics without mounting duplicate `MetadataDefaults` forms, upgrades [SitemapSettings.tsx](../../cms/admin/src/features/seo/SitemapSettings.tsx) filters to `<select>` catalogs (`<AdminEmptyState>` + `Reset filters`), and skips/pauses the `2000ms` sitemap status poll whenever the `Sitemaps` tab is inactive, hidden, or idle (`phase === 'ready' && dirty_count === 0`), firing a one-shot refresh on tab/visibility return.
2. **Redirects & 404 Operations Polish (`#/tools/redirects`, `#/tools/404-log`):**
   - Aligns [RedirectsToolsPanel.tsx](../../cms/admin/src/features/operations/RedirectsToolsPanel.tsx) to `<AdminPageHeader eyebrow={<>{__('Site Tools')} / {__('Redirects & 404')}</>}>` with a direct link to `#/settings/seo`, upgrades [RedirectFormModal.tsx](../../cms/admin/src/features/operations/RedirectFormModal.tsx) and [CsvImportModal.tsx](../../cms/admin/src/features/operations/CsvImportModal.tsx) to `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (removing duplicate `<h2>`, manual `×`, and duplicate `window` `Escape` listeners), guards dirty modal dismissal with re-entrancy-safe `useAdminConfirm`, adds internal published route target suggestions in `RedirectFormModal` (active public CPTs + `safePublicPath` + isolated local error state), extracts `` `cms/admin/src/features/operations/redirectBulkActions.ts` `` (`<= 140` LOC) so [ManualRedirectsPanel.tsx](../../cms/admin/src/features/operations/ManualRedirectsPanel.tsx) stays `< 580/600` LOC while gaining row checkboxes and sequential bulk `Enable` / `Disable` / `Delete` (clearing selection on reload/filter/page updates and handling mid-loop `412`/failures via `loadList()`), adds `<AdminEmptyState>` + `Reset filters` + `aria-label` filter selects + truncated cell tooltips, and cleans `NotFoundLogPanel.tsx:320` dropdown styling so the entire `features/operations/` directory satisfies strict Style A.
3. **System Settings Cohesion (`#/settings/{general,reading,permalinks,multilingual,smtp}`):**
   - Enhances [LocaleTabs.tsx](../../cms/admin/src/components/LocaleTabs.tsx) with `wrap` and `dirtyByLocale`, preserves `#general-settings-heading` / `#reading-heading` / `#permalink-heading` inside `<AdminPageHeader title={<span id="...">...</span>}>`, standardizes `max-w-3xl` form layouts, adds client-side timezone search in [GeneralDateTimeFields.tsx](../../cms/admin/src/features/system/GeneralDateTimeFields.tsx), surfaces site-wide `onDirtyChange` + `Discard` (`resetSignal`) from [AuthSecurityPolicyCard.tsx](../../cms/admin/src/features/users/AuthSecurityPolicyCard.tsx) into [GeneralSettingsPanel.tsx](../../cms/admin/src/features/system/GeneralSettingsPanel.tsx), splits [ReadingSettingsPanel.tsx](../../cms/admin/src/features/settings/ReadingSettingsPanel.tsx) search state between `Homepage` and `Posts page` with bidirectional links to [PermalinkSettingsPage.tsx](../../cms/admin/src/features/settings/PermalinkSettingsPage.tsx), guards & resets abandoned dirty tab drafts in [MultilingualSettingsPage.tsx](../../cms/admin/src/features/settings/MultilingualSettingsPage.tsx) and [LanguagePacksPanel.tsx](../../cms/admin/src/features/settings/LanguagePacksPanel.tsx), fixes clean-save disable, `Discard`, standalone `"Send test email"`, and initial loading state in [SmtpSettingsPanel.tsx](../../cms/admin/src/features/contact/SmtpSettingsPanel.tsx), gates `useAdminSaveShortcut` on active tabs, and adds session/site `key` props in [App.tsx](../../cms/admin/src/App.tsx) (`+0` LOC).
4. **Cloud Library & `EntryListPage` Mobile (`390×844`) Ergonomics (`#/patterns/cloud`, `#/{posts,pages,cpt/*}`):**
   - Adds `<AdminEmptyState>` + `"Reset filters"`, localized category/collection labels, card `<img>` `onError` fallback (reset on refresh/reload), explicit `core/list` pattern disable rationale + `allowPageSections` forwarding into [CloudTemplatePreviewModal.tsx](../../cms/admin/src/features/cloud-library/CloudTemplatePreviewModal.tsx), and canonical `#/patterns/:id/edit` navigation across [CloudLibraryBrowser.tsx](../../cms/admin/src/features/cloud-library/CloudLibraryBrowser.tsx) and `CloudTemplatePreviewModal.tsx`.
   - Modernizes [EntryListPage.tsx](../../cms/admin/src/features/content/EntryListPage.tsx) (`ADMIN_CHECKBOX_CLASS` across all 5 checkboxes, `ADMIN_TOOLBAR_*_CLASS` preserving `w-full min-w-0 max-w-full`, eager taxonomy filter catalog loading removing `"Tap to load…"`, and `<AdminEmptyState>` outside `<table>`) and extracts `` `cms/admin/src/features/content/EntryListMobileCards.tsx` `` (`sm:hidden`, `<= 160` LOC) for `< 640px` (`390×844`) screens while keeping `EntryListPage.tsx` well under `1740` LOC.
5. **Style A 6-Directory Graduation, L10n, Unit & E2E Verification:**
   - Graduates `'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, and `'system'` out of `BASELINE_FEATURE_DIRS` in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py) (`16 -> 10` remaining baseline dirs), syncs `cms/l10n/{opendash.pot,vi.po}` + `check-i18n-inventory.json`, adds `node --test` + `esbuild` coverage (`0` new npm deps), updates [manual_redirects_404_e2e.py](../../cms/scripts/manual_redirects_404_e2e.py) + [cloud_template_library_e2e.py](../../cms/scripts/cloud_template_library_e2e.py), and adds Chrome Playwright E2E coverage across `1440×900` and `390×844`.

---

## The Problem

Code inspection against post-P1 baseline `07e7de35` confirms concrete UX, polling, Style A, and mobile responsiveness defects across these five areas:

| Area | Verified Source Location (`07e7de35`) | Defect & User Impact |
| :--- | :--- | :--- |
| **SEO layout, SHA exposure, error tone & 2s poll** | [SeoPanel.tsx](../../cms/admin/src/features/seo/SeoPanel.tsx#L18-L44), [HomeSeoPanel.tsx](../../cms/admin/src/features/seo/HomeSeoPanel.tsx#L161-L283), [RobotsFields.tsx](../../cms/admin/src/features/seo/RobotsFields.tsx#L4-L10), [MetadataDefaults.tsx](../../cms/admin/src/features/seo/MetadataDefaults.tsx#L30-L54), [SitemapSettings.tsx](../../cms/admin/src/features/seo/SitemapSettings.tsx#L10-L52) | `SeoPanel` uses raw `<header>` and mounts `MetadataDefaults` twice (`L39`, `L42` `sitemapOnly`); `HomeSeoPanel` puts `data-testid="seo-redirects-link"` inline, stacks `<HomeSearchPreview />` above inputs, exposes raw 64-hex SHA-256 input inline (`L247-255`), separates `noindex` (`L268-277`) below `<RobotsFields />`, and lacks `Discard` + `Ctrl+S`; `RobotsFields` uses a raw `<button>` (`L8`, fails strict Style A) and untranslated `'noindex'`/`'nofollow'`/`'nosnippet'` keys (`L10`); `MetadataDefaults` renders failure messages (`L30`) inside `<AdminAlert tone="info">` (`L54`); `SitemapSettings` polls `/api/admin/seo/sitemap/status` every `2000ms` continuously (`L10-19`) even when the tab is inactive, hidden, or `'ready'` (`dirty_count === 0`), and uses raw text filters without `<AdminEmptyState>`. |
| **Redirects & 404 modal hygiene, eyebrow & bulk gaps** | [RedirectsToolsPanel.tsx](../../cms/admin/src/features/operations/RedirectsToolsPanel.tsx#L43-L47), [RedirectFormModal.tsx](../../cms/admin/src/features/operations/RedirectFormModal.tsx#L58-L231), [CsvImportModal.tsx](../../cms/admin/src/features/operations/CsvImportModal.tsx#L127-L211), [ManualRedirectsPanel.tsx](../../cms/admin/src/features/operations/ManualRedirectsPanel.tsx#L299-L417), [NotFoundLogPanel.tsx](../../cms/admin/src/features/operations/NotFoundLogPanel.tsx#L267-L397) | `RedirectsToolsPanel` labels itself `'Utilities'` (`L44`) despite living under `Site Tools` in `AdminShellMenu.tsx:273-278`; both modals install redundant `window` `Escape` listeners (`RedirectFormModal:61-67`, `CsvImportModal:128-136`) that bypass `useAdminConfirm` on dirty dismissal; `CsvImportModal` (`L141-148`) duplicates `<h2>` + manual `×` instead of `<ModalDialogHeader>`; `RedirectFormModal` offers zero published target URL suggestions; `ManualRedirectsPanel` (`533` LOC, approaching the `600`-LOC CI limit in `check-standards.py:657`) lacks bulk select/enable/disable/delete; filter/sort `<select>`s miss `aria-label` and put `onChange` before `className` (failing strict Style A alongside `NotFoundLogPanel:320` `bg-white shadow-lg`); and both empty states use raw dashed `<div>`s instead of `<AdminEmptyState>`. |
| **Settings cohesion, split search, 2FA dirty sync & SMTP test** | [LocaleTabs.tsx](../../cms/admin/src/components/LocaleTabs.tsx#L12-L19), [GeneralSettingsPanel.tsx](../../cms/admin/src/features/system/GeneralSettingsPanel.tsx#L196-L203), [GeneralDateTimeFields.tsx](../../cms/admin/src/features/system/GeneralDateTimeFields.tsx#L70-L99), [AuthSecurityPolicyCard.tsx](../../cms/admin/src/features/users/AuthSecurityPolicyCard.tsx#L68-L110), [ReadingSettingsPanel.tsx](../../cms/admin/src/features/settings/ReadingSettingsPanel.tsx#L190-L345), [PermalinkBaseChoice.tsx](../../cms/admin/src/features/settings/PermalinkBaseChoice.tsx#L24-L31), [MultilingualSettingsPage.tsx](../../cms/admin/src/features/settings/MultilingualSettingsPage.tsx#L284-L416), [SmtpSettingsPanel.tsx](../../cms/admin/src/features/contact/SmtpSettingsPanel.tsx#L91-L350), [EmailProviderFields.tsx](../../cms/admin/src/features/contact/EmailProviderFields.tsx#L112-L189), [App.tsx](../../cms/admin/src/App.tsx#L771-L790) | `LocaleTabs` omits `wrap` and per-locale dirty markers; `GeneralDateTimeFields` renders a huge unsearchable `<select>` of all IANA timezones; `AuthSecurityPolicyCard` omits `onDirtyChange`/`Discard`; `ReadingSettingsPanel` uses one `search` box for both `Homepage` and `Posts page` dropdowns (`L196-200`, `L336-341`), hiding the selected Homepage when searching for Posts; `PermalinkBaseChoice:24` puts `onChange` before `className`; `MultilingualSettingsPage` drops `dirty` badges on `AdminTabs` (including `packsDirty`), switches away from unsaved drafts without confirming/resetting, and renders raw dashed empty state (`L413`); `SmtpSettingsPanel` has no initial loading state, keeps `Save email settings` active when clean, cannot run a test email without saving, puts `onChange` before `className` (`L281`, `EmailProviderFields:112,154,186`), and lacks `Discard`; `App.tsx` lacks `key` props on `<SeoPanel />` (`L786`) and `<SmtpSettingsPanel />` (`L788`) plus site/user scope on `General`/`Multilingual` (`L772,774`). |
| **Cloud Library labels/links & EntryList mobile table** | [CloudLibraryBrowser.tsx](../../cms/admin/src/features/cloud-library/CloudLibraryBrowser.tsx#L169-L295), [CloudTemplatePreviewModal.tsx](../../cms/admin/src/features/cloud-library/CloudTemplatePreviewModal.tsx#L70-L188), [EntryListPage.tsx](../../cms/admin/src/features/content/EntryListPage.tsx#L859-L1425) | `CloudLibraryBrowser` uses a raw empty box without `"Reset filters"`, omits card `<img>` `onError` fallback (`L200`), prints raw category/collection keys (`L217`, `CloudTemplatePreviewModal:109-110`) instead of catalog `label`, silently disables `core/list` Save buttons without reason (`L187-190`), omits forwarding `allowPageSections` to `CloudTemplatePreviewModal`, and `"Open pattern"` opens `#/studio/entry/pattern/:id` (`L180`) rather than `#/patterns/:id/edit`. `EntryListPage` uses unclassed checkboxes (`L980,985,1185,1355,1423`), lazy `"Tap to load…"` selects (`L905,922,956`), raw `<tr>` empty state (`L1411-1416`), and a `min-w-[780px]` horizontal table (`L1350`) with no mobile (`390×844`) card view. |
| **Remaining baseline directories in Style A checker** | [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L18-L35) | `BASELINE_FEATURE_DIRS` still exempts `'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, and `'system'` from strict Style A enforcement due solely to the small gaps above. |

---

## Goals

- **G1 — Calm, Productive SEO & Smart Sitemap Operations (`#/settings/seo`):** Side-by-side Homepage SEO form and sticky live preview, tucked SHA-256 input, unified humanized robots controls, accurate error alert tones, single non-duplicated `MetadataDefaults` / `SitemapSettings` surface with catalog `<select>` filters, `Discard changes`, active-tab `Ctrl+S`, and battery-friendly paused sitemap polling when inactive/hidden/idle.
- **G2 — Safe Redirects & 404 Monitor (`#/tools/redirects`, `#/tools/404-log`):** `Site Tools / Redirects & 404` header with SEO cross-link, `<ModalDialogHeader>` + dirty-close `useAdminConfirm` on all close vectors, internal published URL lookup in `RedirectFormModal` (`safePublicPath`-guarded), sequential bulk `Enable`/`Disable`/`Delete` extracted cleanly into `redirectBulkActions.ts`, `<AdminEmptyState>` + tooltips + accessible filter selects, and strict Style A cleanliness.
- **G3 — Cohesive Site & Email Settings (`#/settings/*`):** Unified `<AdminPageHeader>` preserving heading DOM IDs (`#general-settings-heading`, `#reading-heading`, `#permalink-heading`), `max-w-3xl` form layouts, `LocaleTabs` `wrap` + `dirtyByLocale`, searchable timezone select, synchronized site-wide 2FA policy dirtiness + `Discard` in `GeneralSettingsPanel`, split `Homepage` vs `Posts page` search in `ReadingSettingsPanel`, dirty-tab guard + draft reset in `MultilingualSettingsPage` / `LanguagePacksPanel`, clean save/discard/`Send test email`/loading states in `SmtpSettingsPanel`, active-tab `Ctrl+S` save shortcuts, and session/site-scoped `key` mounts in `App.tsx` at `+0` LOC.
- **G4 — Cloud Library Polish & `390×844` Entry Lists:** Resettable `<AdminEmptyState>`, localized category/collection labels, `onError` card fallback, clear `core/list` disable rationale, `allowPageSections` forwarding, `#/patterns/:id/edit` link in Cloud Library; `ADMIN_CHECKBOX_CLASS`, `ADMIN_TOOLBAR_*_CLASS` (`w-full min-w-0 max-w-full`), eager filter catalogs, `<AdminEmptyState>`, and extracted mobile cards (`EntryListMobileCards.tsx`) in `EntryListPage` while staying cleanly below `1740` LOC.
- **G5 — 6-Directory Style A Graduation & Full Verification:** Graduate `'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, and `'system'` out of `BASELINE_FEATURE_DIRS` in `check_admin_style_a.py` (`16 -> 10`), `0` SQL migrations, `0` Rust changes, `0` new deps, `<= 600` LOC per new/modified non-baseline module (`App.tsx <= 868`, `EntryListPage.tsx <= 1740`), `check-i18n.mjs --strict` clean, `node --test` unit coverage, and Chrome Playwright E2E passing across `1440×900` and `390×844`.

---

## Non-Goals

- **No Backend, SQL, or Dependency Changes:** `0` Rust edits, `0` SQLite migrations, `0` new npm or Cargo packages. Specifically, bulk Redirects (`Enable`/`Disable`/`Delete`), published internal redirect suggestions, and timezone/reading filtering reuse existing endpoints (`updateManualRedirect`, `deleteManualRedirect`, `listContentTypes`, `queryContentEntryTable`, `testSmtpSettings`) with zero new backend routes.
- **Keep `EntryListPage.tsx` Under `loc-baseline.json` Without Converting All Semantic Table Text Links:** Replacing all 12 inline table header/cell `<button>` controls in `EntryListPage.tsx` with boxed `<AdminButton>` widgets is out of scope for `'content'` graduation in this wave; `EntryListPage.tsx` fixes its checkboxes (`ADMIN_CHECKBOX_CLASS`), toolbar (`ADMIN_TOOLBAR_*_CLASS`), empty state (`<AdminEmptyState>`), eager taxonomy catalogs, and extracts `` `EntryListMobileCards.tsx` `` without adding `STRICT_OPT_IN_MARKERS` directly into `EntryListPage.tsx`, leaving `'content'` in `BASELINE_FEATURE_DIRS` until table typography/sort primitives are refactored.
- **Keep `'users'` Out of Wholesale Graduation Beyond `AuthSecurityPolicyCard.tsx`:** Updating `AuthSecurityForms.tsx` and `UserPasswordFields.tsx` (already polished in Wave 2 P1-C) is out of scope; `AuthSecurityPolicyCard.tsx` adopts `<AdminSubPanel>` cleanly and passes all strict Style A checks itself.

---

## Open Questions

None. Every API contract, selector in existing E2E scripts (`manual_redirects_404_e2e.py`, `cloud_template_library_e2e.py`, `seo_editor_mcp_e2e.py`, `admin_sidebar_ia_e2e.py`, `admin_i18n_multilingual_e2e.py`, `admin_ops_ux_journeys.py`, `entry_lifecycle_quick_edit_e2e.py`), LOC ratchet (`App.tsx <= 868`, `EntryListPage.tsx <= 1740`, `<= 600` LOC CI cap via `check-standards.py`), and Style A graduation requirement has been verified directly against `07e7de35`.

---

## Critical User Journeys (CUJs)

### CUJ-01: SEO Authoring, Live Preview, Error Reporting & Smart Sitemap Polling (`#/settings/seo`)
- **Given** an Admin opens `#/settings/seo`,
- **When** the Admin edits Homepage SEO fields alongside the sticky live search preview on `1440×900`, expands `"Advanced media ID"` only if entering a raw hash, uses `Discard changes` or `Ctrl/Cmd+S` on the active tab, switches to **Metadata defaults** (observing `<AdminAlert tone="error">` on failed saves), and switches to **Sitemaps** (filtering via `<select>` dropdowns),
- **Then** the `2000ms` sitemap status polling runs **only** while the `Sitemaps` tab is active, visible (`document.visibilityState === 'visible'`), and actively building/rebuilding or reconciling dirty items—skipping initial fetches before opening `Sitemaps`, pausing cleanly on inactive/hidden/idle states, and firing an immediate refresh upon returning to `Sitemaps` or tab visibility.

### CUJ-02: Redirects & 404 Safe Modal Dismissal, Internal Target Hints & Bulk Management (`#/tools/redirects`, `#/tools/404-log`)
- **Given** an Admin opens `#/tools/redirects` or `#/tools/404-log`,
- **When** the Admin opens `Add Manual Redirect` or `Import CSV`, types unsaved changes, and attempts to dismiss via `Escape`, backdrop click, header `×`, or `Cancel`,
- **Then** `useAdminConfirm` prompts once (with re-entrancy guard) before discarding unsaved edits; when confirmed or clean, the modal closes cleanly. Inside `RedirectFormModal`, active public published internal pages/posts can be picked quickly into `Target URL` (`safePublicPath`-validated); inside `ManualRedirectsPanel`, selecting rows reveals `Enable selected`, `Disable selected`, and `Delete selected` (clearing selection on filter/page/reload changes and reloading fresh `version` rows on partial failures); and `NotFoundLogPanel` + `ManualRedirectsPanel` show `<AdminEmptyState>` (with `Reset filters`) and truncation tooltips.

### CUJ-03: Cohesive Site, Reading, Permalinks, Multilingual & Email Settings (`#/settings/*`)
- **Given** an Admin navigates across `General`, `Reading`, `Permalinks`, `Multilingual`, and `Email notifications`,
- **When** the Admin searches timezones by region/city, edits 2FA policy inside `GeneralSettingsPanel`, searches `Posts page` independently from `Homepage` in `ReadingSettingsPanel`, switches tabs in `MultilingualSettingsPage` with an open inline edit or staged pack upload, or sends a test email without modifying saved SMTP settings,
- **Then** `GeneralSettingsPanel` reflects site-wide `AuthSecurityPolicyCard` dirtiness (never clearing 2FA edits on locale switches) and reverts cleanly via `Discard changes`; `ReadingSettingsPanel` keeps both selected pages intact while filtering independently and links cleanly to `Permalinks` (and back); `MultilingualSettingsPage` shows `dirty` badges on both `languages` and `packs` tabs, prompts before switching away from unsaved edits, and cleanly resets the abandoned tab's draft if confirmed; `SmtpSettingsPanel` disables clean saves, supports standalone `"Send test email"` when clean + `"Save & send test"` when dirty; and `Ctrl/Cmd+S` triggers save only on the active tab without double-submitting hidden panels.

### CUJ-04: Cloud Library Clarity & Canonical Pattern Link (`#/patterns/cloud`)
- **Given** an Admin or Studio user opens `#/patterns/cloud` (or Cloud tab inside Studio),
- **When** filters yield 0 items, a template uses `core/list` or fails thumbnail loading, or an Admin previews an already-saved template,
- **Then** `<AdminEmptyState>` offers one-click `"Reset filters"` (clearing `search` and `debouncedQuery` synchronously); category/collection badges display human-readable catalog `label`s in both grid cards and modal; broken card thumbnails fall back cleanly and clear on catalog refresh; disabled `"Save to My Patterns"` / Studio buttons (`allowPageSections` forwarded to preview modal) expose an explicit `"Uses core/list, which cannot be saved as a reusable pattern."` tooltip/notice; and `"Open pattern"` navigates to `#/patterns/:id/edit`.

### CUJ-05: Entry List Mobile (`390×844`) Cards, Checkboxes & Eager Filters (`#/posts`, `#/pages`)
- **Given** an Editor or Admin opens `#/posts` on a `390×844` mobile screen and on `1440×900` desktop,
- **When** the user filters by category/tag/custom taxonomy, clears filters on an empty search, or selects rows for bulk actions,
- **Then** taxonomy filter dropdowns preload cleanly without `"Tap to load…"`, filter selects include `w-full min-w-0 max-w-full` preventing horizontal blowouts on long term names, empty searches render `<AdminEmptyState>` with `"Reset filters"`, `< 640px` viewports render responsive `EntryListMobileCards` (`scrollWidth <= innerWidth`, `>= 36px` tap targets) instead of panning a `780px` wide table, and all checkboxes use `ADMIN_CHECKBOX_CLASS`.

---

## Technical Plan (Architecture)

### 1. Strict Style A Attribute-Order Rule & Graduation Set (`cms/scripts/check_admin_style_a.py`)

Per [check_admin_style_a.py#L18-L35,L59-L63,L330-L358](../../cms/scripts/check_admin_style_a.py#L18-L35), `CHECK_RADIO_INPUT_RE`, `SELECT_OR_TEXTAREA_RE`, and `RAW_BUTTON_RE` scan opening JSX attributes with `[^>]*`, so any arrow function `onChange={(e) => ...}` placed **before** `className={...}` stops regex matching at `=>` and falsely reports a missing Style A class:

- **Engineering Rule for S01–S05:** On every `<input type="checkbox|radio">`, `<select>`, `<textarea>`, and `<fieldset>`, **always** declare `className={...}` (`ADMIN_CHECKBOX_CLASS`, `ADMIN_CONTROL_CLASS`, `ADMIN_TOOLBAR_SELECT_CLASS`) **before** event handlers (`onChange`, `onClick`, `onFocus`).
- **6 Directories Graduated in S05:** Simulation against `07e7de35` proved that `'system'` and `'shared'` already pass strict checks (`0` errors), `'seo'` has `1` item (`RobotsFields.tsx:8`), `'settings'` has `1` item (`PermalinkBaseChoice.tsx:24`), `'contact'` has `4` attribute-order items (`EmailProviderFields.tsx:112,154,186`, `SmtpSettingsPanel.tsx:281`), and `'operations'` has `9` items confined solely to `RedirectFormModal.tsx`, `CsvImportModal.tsx`, `ManualRedirectsPanel.tsx`, and `NotFoundLogPanel.tsx`. Removing all 6 reduces `BASELINE_FEATURE_DIRS` from 16 to 10 (`contact`, `operations`, `seo`, `settings`, `shared`, `system` removed).

### 2. SEO & Smart Sitemap Polling (`features/seo/`)

1. **`SeoPanel.tsx` (`<= 75` LOC):** Replace raw `<header>` with `<AdminPageHeader eyebrow={<>{__('Site Tools')} / {__('SEO')}</>} title={__('SEO settings')} actions={<a href="#/tools/redirects" data-testid="seo-redirects-link" ...>{__('Redirects & 404')}</a>} />`. Pass `active={tab === 'home'}` into `<HomeSeoPanel />`, `active={tab === 'metadata'}` into `<MetadataDefaults />`, and `active={tab === 'sitemap'}`, `localeState={props.localeState}`, and `onOpenMetadataDefaults={() => setTab('metadata')}` into `<SitemapSettings />`. Remove the duplicated `<MetadataDefaults sitemapOnly />` instance from `sitemap` tab.
2. **`HomeSeoPanel.tsx` (`<= 390` LOC):**
   - Add `active?: boolean` (default `true`) to `SeoPanelProps`.
   - **Remove** the inline `<a href="#/tools/redirects" data-testid="seo-redirects-link">` block at `HomeSeoPanel.tsx:161-165` so `[data-testid="seo-redirects-link"]` stays strictly unique in the DOM (`admin_sidebar_ia_e2e.py:187-188`).
   - Arrange `<form>` and `<HomeSearchPreview />` in `<div className="grid gap-6 lg:grid-cols-12 lg:items-start">` (`lg:col-span-7` form, `lg:col-span-5 lg:sticky lg:top-20` preview). Keep the `OG image` chooser + thumbnail + `Clear` prominent and tuck `#seo-og-image-input` into `<details className="pt-1"><summary ...>{__('Advanced media ID')}</summary>...</details>`.
   - Combine `noindex` (`Prevent search engines from indexing (noindex)`) and `<RobotsFields embedded ... />` cleanly inside `<AdminSubPanel as="div" className="space-y-3">` so there is zero nested rounded box inside `AdminSubPanel`.
   - Add `<AdminButton type="button" variant="secondary" disabled={saving || !dirty} onClick={handleDiscard}>` (`useAdminConfirm` -> reset `title`, `description`, `ogImageId`, `canonicalUrl`, `noindex`, and `robots` to `savedSnapshot` / `savedRobots` without forcing network reload, keeping secondary `Reload`), and bind `useAdminSaveShortcut(active && dirty && !saving && !loading && !staleConflict && Boolean(csrfToken), () => void submitSave())`.
3. **`RobotsFields.tsx`:** Add `embedded?: boolean` (when `true`, omit outer `rounded-lg border border-zinc-200 bg-zinc-50/60 p-3` card framing and render `<fieldset disabled={disabled} className="m-0 min-w-0 border-0 p-0 space-y-2.5 text-xs text-zinc-700">` so `HomeSeoPanel`'s `<AdminSubPanel>` stays flat while still satisfying `FIELDSET_RE` `border-0` enforcement in `check_admin_style_a.py#L353-L358`; when `false`, use `<AdminSubPanel as="fieldset">` for `MetadataDefaults`/`EntrySeoPanel`), replace raw `<button>` at `L8` with `<AdminButton type="button" variant="ghost" size="sm" onClick={() => onChange({})}>`, and map `'noindex' | 'nofollow' | 'nosnippet'` via localized readable labels (`Search indexing (noindex)`, `Follow links (nofollow)`, `Text snippets (nosnippet)`).
4. **`MetadataDefaults.tsx`:** Track `statusTone: 'success' | 'error'` alongside `status` so save failures (`L30`) render `<AdminAlert tone="error">` instead of `tone="info"`; add `Discard changes` (`useAdminConfirm` -> parse `baseline` back into `profile`), `ADMIN_CONTROL_CLASS` (`className` before `onChange`), and `useAdminSaveShortcut(active && dirty && !busy && Boolean(csrfToken), () => void save())`.
5. **`SitemapSettings.tsx` (`<= 390` LOC) + Pure Polling Helper `` `cms/admin/src/features/seo/sitemapPolling.ts` `` (`<= 60` LOC):**
   - `shouldPollSitemapStatus(params: { active: boolean; visible: boolean; status: SitemapIndexStatus | null; rebuilding: boolean }): boolean`: returns `true` only when `active && visible && (rebuilding || status === null || status.phase !== 'ready' || status.dirty_count > 0)`.
   - **Lifecycle & Filter Correctness:**
     - Skip initial `getSitemapIndexStatus()`, `getSitemapDiagnostics()`, and `listContentTypes()` calls while `!active` (deferring until `active === true`).
     - Whenever `active` transitions `false -> true` or `document.visibilityState` transitions to `'visible'` while `active`, fire an immediate one-shot `refreshStatus()` (and reload diagnostics on first open) **before** evaluating `shouldPollSitemapStatus` to schedule the recurring `2000ms` timer; cancel timers whenever `!active`, hidden, or `shouldPollSitemapStatus` becomes `false`.
     - Accept optional filter overrides in `load(next = '', overrides?: { locale?: string; type?: string; reason?: string })` so clicking `"Reset filters"` (`setLocale(''); setType(''); setReason(''); void load('', { locale: '', type: '', reason: '' });`) never suffers from React state-closure staleness.
     - Render `<select>` filter dropdowns (`Locale` from `localeState.allLocales`, `Content type` from `listContentTypes()`, `ADMIN_TOOLBAR_SELECT_CLASS` before `onChange`), `<AdminEmptyState>` when `!busy && page && page.items.length === 0`, and `<AdminButton variant="ghost" size="sm" onClick={onOpenMetadataDefaults}>{__('Edit sitemap inclusion defaults')}</AdminButton>` linking cleanly to the `Metadata defaults` tab.

### 3. Redirects & 404 Safety & Bulk Actions (`features/operations/`)

1. **`RedirectsToolsPanel.tsx`:** Adopt `<AdminPageHeader eyebrow={<>{__('Site Tools')} / {__('Redirects & 404')}</>} title={__('Redirects & 404')} description={__('Manage manual 301/302 redirect rules, bulk CSV migration, and grouped 404 URLs.')} actions={<a href="#/settings/seo" data-testid="redirects-seo-link" ...>{__('SEO settings')}</a>} />` (preserving `<h2>Redirects & 404</h2>` for `manual_redirects_404_e2e.py:296`).
2. **Dirty-Close Modal Contracts (`RedirectFormModal.tsx`, `CsvImportModal.tsx`):**
   - Pass `dirty: boolean` into both modals (`Boolean(draft.dirty)`).
   - Remove duplicate `window.addEventListener('keydown', Escape)` handlers (`RedirectFormModal:61-67`, `CsvImportModal:128-136`) and manual duplicate headers (`CsvImportModal:141-148`), adopting `<ModalDialog ariaLabelledBy={titleId} ...>` + `<ModalDialogHeader titleId={titleId} title={title} onClose={() => void requestClose()} busy={...} />`.
   - Use a re-entrancy-guarded `closingConfirmRef` inside `requestClose`: ignore clicks while `isBusy || closingConfirmRef.current`; when `dirty`, prompt `useAdminConfirm(__('Discard unsaved changes?'))` and close only if confirmed, routing `<ModalDialog onClose>`, `<ModalDialogHeader onClose>`, and the footer `Cancel` `<AdminButton>` identically through `requestClose`.
   - In `RedirectFormModal.tsx`: add a toggleable `"Suggest existing URL"` internal published target picker powered by `listContentTypes()` filtered strictly to active public non-`pattern`/`section` CPTs (`t.status === 'active' && !['pattern', 'section'].includes(t.descriptor.key) && effectiveContentTypeSettings(t.descriptor.key, t.descriptor.settings).public`) + `queryContentEntryTable(typeKey, { status: 'published', limit: 25 })`. Filter items through `safePublicPath` (`EntryListColumns.tsx:93-96`, rejecting `//` protocol-relative paths), hold suggestion fetch errors in a local inline alert (never calling `props.onError`, which writes `ManualRedirectsPanel` `formError`), and allow clicking a suggestion to populate `targetUrl`.
   - Place `className={ADMIN_CONTROL_CLASS}` / `className={ADMIN_CHECKBOX_CLASS}` before `onChange` on all controls.
3. **Bulk Selection & Extracted Helpers (`` `cms/admin/src/features/operations/redirectBulkActions.ts` `` <= 140 LOC, `ManualRedirectsPanel.tsx` <= 580 LOC, `NotFoundLogPanel.tsx`):**
   - Extract sequential client-side bulk loops (`executeRedirectBulkAction` for `'enable' | 'disable' | 'delete'` over existing `updateManualRedirect` / `deleteManualRedirect` plus `ManualRedirectItem` selection helpers) into `` `redirectBulkActions.ts` `` so `ManualRedirectsPanel.tsx` (`533` LOC) remains safely below the `600`-LOC CI limit in `check-standards.py:657`.
   - In `ManualRedirectsPanel.tsx`: clear `selectedIds` (`setSelectedIds([])`) whenever `loadList()`, `page`, `statusFilter`, `stateFilter`, or `query` changes; display `Enable selected`, `Disable selected`, and `Delete selected` (confirming bulk delete via `useAdminConfirm`); record succeeded/failed/412-conflict counts mid-loop and **always** call `await loadList()` after bulk mutations so remaining rows hold fresh CAS `version` numbers.
   - Replace raw dashed empty `<div>`s (`ManualRedirectsPanel:343`, `NotFoundLogPanel:349`) with `<AdminEmptyState>` (with `Reset filters` when active).
   - Add `aria-label` + `className={ADMIN_TOOLBAR_SELECT_CLASS}` before `onChange` on `redirects-status-filter`, `redirects-state-filter`, and `not-found-sort-select`; add `title={...}` on truncated cells (`ManualRedirectsPanel:372`, `NotFoundLogPanel:397`); replace `NotFoundLogPanel:320` `bg-white ... shadow-lg` dropdown menu with `bg-white ... shadow-xl` + `Escape` / outside-click close (matching `UserRowActionsMenu.tsx:96`).

### 4. System Settings Cohesion (`features/system/`, `features/settings/`, `features/contact/`, `AuthSecurityPolicyCard.tsx`, `LocaleTabs.tsx`, `App.tsx`)

1. **`LocaleTabs.tsx`:** Enable `wrap` by default on `<AdminTabs wrap ... />` and accept optional `dirtyByLocale?: Record<string, boolean>` to attach `dirty` indicators per locale tab.
2. **General & 2FA (`GeneralSettingsPanel.tsx` <= 575 LOC, `GeneralDateTimeFields.tsx`, `AuthSecurityPolicyCard.tsx` <= 160 LOC):**
   - Use `<AdminPageHeader eyebrow={__('Settings')} title={<span id="general-settings-heading">{__('General settings')}</span>} ... />` (keeping `#general-settings-heading` for `aria-labelledby` and `admin_i18n_multilingual_e2e.py:85,112`) and `max-w-3xl` container widths across forms and alerts. Pass `active={activeTab === 'public'}` to `PublicSiteSettingsSection` and gate `GeneralSettingsPanel`'s own `useAdminSaveShortcut` strictly on `activeTab === 'general' && dirty && !saving && !stale && Boolean(csrfToken)`.
   - Upgrade `GeneralDateTimeFields.tsx` with a client-side `tzFilter` search `<input type="search">` filtering `catalog.items` case-insensitively while always retaining `draft.timezone` above `<select id="od-timezone">` (`className` before `onChange`).
   - Upgrade `AuthSecurityPolicyCard.tsx`: wrap with `<AdminSubPanel as="section" className="mt-6 max-w-3xl space-y-3" ...>`, add `onDirtyChange?: (dirty: boolean) => void`, `resetSignal?: number` (incremented **only** inside the explicit `Reload from server` click handler—whose confirm check covers `dirty || authPolicyDirty`—and **never** inside `useEffect`-driven `load()` when switching content locale), and `<AdminButton variant="secondary" size="sm" disabled={saving || !dirty} onClick={handleDiscard}>{__('Discard')}</AdminButton>`. Report `dirty || stale || authPolicyDirty` on `'general'` `<AdminTabs>` item and `dirty || publicDirty || authPolicyDirty` to parent `onDirtyChange`, plus in-memory `Discard changes` (`useAdminConfirm` -> restore `saved` into `draft` on `general`/`public` tabs).
3. **Reading & Permalinks (`ReadingSettingsPanel.tsx` <= 450 LOC, `PermalinkSettingsPage.tsx`, `PermalinkBaseChoice.tsx`):**
   - Adopt `<AdminPageHeader eyebrow={__('Settings')} title={<span id="reading-heading">...</span>} ... />` (`ReadingSettingsPanel`) and `<AdminPageHeader eyebrow={__('Settings')} title={<span id="permalink-heading">...</span>} ... />` (`PermalinkSettingsPage`), plus bidirectional `<nav aria-label={__('Related settings')}>` links (`Reading <-> Permalinks`).
   - Split `ReadingSettingsPanel.tsx` page search cleanly via a shared `usePageChoicesSearch` helper into independent `homeSearch` (`data-testid="reading-page-search"`, `homeChoices`) and `postsSearch` (`data-testid="reading-posts-page-search"`, `postsChoices`) debounced `300ms` queries + per-field `Load more` pagination, preventing a Posts search from hiding the Homepage choice. Pass `dirtyByLocale` into `<LocaleTabs>`, and bind `useAdminSaveShortcut` on both `ReadingSettingsPanel` and `PermalinkSettingsPage`.
   - Put `className="h-4 w-4 shrink-0 border-zinc-300 accent-od-accent"` **before** `onChange` in `PermalinkBaseChoice.tsx:24-31`.
4. **Multilingual & Email (`MultilingualSettingsPage.tsx` <= 520 LOC, `LanguagePacksPanel.tsx`, `SmtpSettingsPanel.tsx` <= 410 LOC, `EmailProviderFields.tsx`, `App.tsx`):**
   - In `MultilingualSettingsPage.tsx`: adopt `<AdminPageHeader eyebrow={__('Settings')} ... />`, wire `dirty` on **both** `<AdminTabs>` items (`languages`: `Boolean((showAdd && (newCode || newLabel)) || edit)`, `packs`: `packsDirty`), track `packsResetSignal`, confirm via `useAdminConfirm` when switching tabs away from dirty `languages` or `packs` drafts, **reset the abandoned tab's draft upon confirm** (`setShowAdd(false); setNewCode(''); setNewLabel(''); setNewDirection('ltr'); setEdit(null);` when leaving `'languages'`, or increment `packsResetSignal` when leaving `'packs'`), and replace `#L413` dashed empty box with `<AdminEmptyState>`.
   - In `LanguagePacksPanel.tsx`: accept `resetSignal?: number` (clearing `file`, `locale`, `error` when incremented), add `<AdminButton type="button" variant="secondary" disabled={busy || (!file && !locale.trim())} onClick={handleClear}>{__('Clear')}</AdminButton>`, and ensure `className` precedes `onChange`.
   - In `SmtpSettingsPanel.tsx` & `EmailProviderFields.tsx`: adopt `<AdminPageHeader eyebrow={__('Settings')} ... />`, add explicit initial `loading` state showing `"Loading email settings…"` (with retry banner on load failure), move `className={FIELD}` **before** `onChange` on `SmtpSettingsPanel.tsx:281` and `EmailProviderFields.tsx:112,154,186` (preserving `placeholder="noreply@example.com"` and `"admin@example.com"` for `check-i18n-inventory.json:104,112`), disable `Save email settings` when `!formDirty`, add `Discard changes` (`useAdminConfirm` -> `applySettings(settings)`), render `"Send test email"` (`testSmtpSettings(csrfToken, testRecipient)` directly without touching `settings.version` or setting `conflict = true` on test send failure) when `!formDirty && settings?.enabled` alongside `"Save & send test"` when `formDirty && enabled`, and bind `useAdminSaveShortcut(formDirty && !busy && !loading && Boolean(settings) && Boolean(csrfToken), ...)`.
   - In `App.tsx` (`864 <= 868` LOC, `+0` net lines): update lines `772`, `774`, `786`, and `788` inline to include `${requestEpoch}:${siteInstanceId}:${user?.id ?? 'guest'}` on `<GeneralSettingsPanel>`, `<MultilingualSettingsPage>`, `<SeoPanel>`, and `<SmtpSettingsPanel>`.

### 5. Cloud Library & `EntryListPage` Mobile (`features/cloud-library/`, `features/content/`)

1. **`CloudLibraryBrowser.tsx` (`<= 380` LOC) & `CloudTemplatePreviewModal.tsx` (`<= 230` LOC):**
   - Precompute `categoryLabels = new Map(categories.map(c => [c.key, c.label]))` and `collectionLabels = new Map(collections.map(c => [c.key, c.label]))`, rendering resolved labels on cards (`L217`) and passing `categoryLabel`, `collectionLabel`, and `allowPageSections` into `<CloudTemplatePreviewModal />`.
   - Track `failedSlugs: Record<string, boolean>` on card `<img onError={() => ...}>` (`L200`) to fall back cleanly to the placeholder frame, and **reset `setFailedSlugs({})`** when a catalog load / `manualRefresh` succeeds.
   - Replace the dashed empty `<div>` (`L170`) with `<AdminEmptyState action={hasActiveFilters ? <AdminButton variant="secondary" size="sm" data-testid="cloud-reset-filters" onClick={resetFilters}>{__('Reset filters')}</AdminButton> : undefined}>...</AdminEmptyState>`, where `resetFilters()` resets `kindFilter`, `category`, `collection`, `search`, **and `debouncedQuery` synchronously**.
   - Compute explicit `patternDisabledReason = !isCompatible ? ... : hasList ? __('Uses core/list, which cannot be saved as a reusable pattern.') : ''`, pass it as `title={...}` on disabled buttons, and enforce `allowInsert = isCompatible && Boolean(csrfToken) && (allowPageSections || !hasListBlock)` + inline note inside `CloudTemplatePreviewModal.tsx:70,165` when `!allowPageSections && hasListBlock` or `!allowSaveAsPattern`.
   - Update `CloudTemplatePreviewModal.tsx:180` `"Open pattern"` target to `#/patterns/${savedPatternId}/edit`.
2. **`EntryListPage.tsx` (`<= 1725 / 1740` LOC) & `` `EntryListMobileCards.tsx` `` (`<= 160` LOC):**
   - Keep `EntryListPage.tsx` free of `STRICT_OPT_IN_MARKERS` while explicitly applying Style A classes: update all 5 checkboxes (`L980`, `L985`, `L1185`, `L1355`, `L1423`) to `ADMIN_CHECKBOX_CLASS` (`className` before `onChange`), switch toolbar filters (`L859-974`) to `${ADMIN_TOOLBAR_INPUT_CLASS} min-w-0 max-w-full` and `${ADMIN_TOOLBAR_SELECT_CLASS} w-full min-w-0 max-w-full` (preventing horizontal overflow at `390×844`), eagerly load taxonomy filter lists once `terms` (`categoryEnabled` / `tagEnabled` / `chosenDefinition`) resolves (`useEffect` calling `loadFilterOptions`), removing `"Tap to load…"`, and render `<AdminEmptyState>` (with `Reset filters` button when search/taxonomy/month/status filters are active) cleanly outside the `<table>`.
   - Wrap desktop `<div role="region" ...><table className="w-full min-w-[780px] ...">` in `hidden sm:block` (`>= 640px`), and mount `` `<EntryListMobileCards />` `` (`sm:hidden`, strict Style A using `<AdminBadge>`, `<AdminButton size="sm">`, `ADMIN_CHECKBOX_CLASS`, `<EntrySiteDate />`, `safePublicPath`, `metadataLabel`, thumbnail/placeholder, taxonomy chips, primary `Edit`, `Quick Edit`, `View`/`Preview`, and `Move to Trash` or `Restore`/`Delete` controls) for `390×844` viewports with zero horizontal overflow.

---

## Re-plan if

1. Any graduated directory (`'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, `'system'`) fails `python cms/scripts/check_admin_style_a.py` during S01–S05 -> inspect the reported `path:line` attribute order or wrapper and fix before removing that directory from `BASELINE_FEATURE_DIRS`.
2. Any edit pushes [App.tsx](../../cms/admin/src/App.tsx) past `868` LOC or [EntryListPage.tsx](../../cms/admin/src/features/content/EntryListPage.tsx) past `1740` LOC in [loc-baseline.json](../../cms/scripts/loc-baseline.json), or any non-baseline file approaches `600` LOC -> extract helpers cleanly into sibling modules (`redirectBulkActions.ts`, `EntryListMobileCards.tsx`, `seo/`, `settings/`) rather than exceeding either limit.
3. Existing Playwright E2E scripts (`manual_redirects_404_e2e.py`, `cloud_template_library_e2e.py`, `seo_editor_mcp_e2e.py`, `admin_sidebar_ia_e2e.py`, `admin_i18n_multilingual_e2e.py`, `admin_ops_ux_e2e.py`, `entry_lifecycle_quick_edit_e2e.py`) break due to updated modal/sidebar selectors or dirty-close confirmation -> update targeted selectors/confirm steps in S05 while keeping all behavioral assertions intact.

---

## Alternatives Considered

1. **Adding Backend Bulk Redirect Endpoint (`POST /api/admin/redirects/bulk`) & Server Timezone Filter API — REJECTED:**
   - Wave 3 P2 enforces `0` backend/SQL changes; sequential client-side bulk loops in `redirectBulkActions.ts` over existing `updateManualRedirect` / `deleteManualRedirect` (capped cleanly to current page selection <= 50 rows, with fresh `loadList()` recovery on errors) and client-side IANA catalog filtering require zero backend diff.
2. **Adding `<AdminPageHeader>` Directly Inside `EntryListPage.tsx` (1,702 LOC) — REJECTED:**
   - Directly adding a strict opt-in marker to `EntryListPage.tsx` forces 12 inline clickable title/taxonomy/row-action text `<button>` links to rewrite into boxed `<AdminButton>` controls inside an already `1,702/1,740` LOC file. Adopting `ADMIN_CHECKBOX_CLASS`, `ADMIN_TOOLBAR_*_CLASS`, `<AdminEmptyState>`, eager taxonomy catalog preloading, and strict-Style-A `` `EntryListMobileCards.tsx` `` delivers full UX & mobile value safely under `1,740` LOC.
3. **Keeping `MetadataDefaults` Mounted Twice Inside `SeoPanel` — REJECTED:**
   - Mounting `MetadataDefaults` twice (`sitemap` tab `sitemapOnly` + `metadata` tab) causes duplicate `listContentTypes()`, `listTaxonomyDefinitions()`, and `getSeoProfiles()` calls plus confusing split Save states. Consolidating `MetadataDefaults` onto the `Metadata defaults` tab with a clean navigation action from `Sitemaps` eliminates duplicate requests and draft confusion.

---

## Non-Functional Requirements

- **Security & State Preservation:** Zero `localStorage` or `sessionStorage` usage; RAM-only draft retention (`401`/`412`) remains intact on `ManualRedirectsPanel`, `ReadingSettingsPanel`, and `PermalinkSettingsPage`. Confirm prompts prevent silent discard of dirty modal (`RedirectFormModal`, `CsvImportModal`), locale, or settings tab edits. Published internal target suggestions validate only safe relative `public_url` values (`safePublicPath`).
- **Responsive Layout & Style A:** Zero horizontal overflow (`scrollWidth <= innerWidth`) across Desktop `1440×900` and Mobile `390×844`. All 6 graduated feature directories (`contact`, `operations`, `seo`, `settings`, `shared`, `system`) plus new files (`redirectBulkActions.ts`, `EntryListMobileCards.tsx`, `sitemapPolling.ts`) pass strict `check_admin_style_a.py` (`<= 600` LOC per file; `App.tsx <= 868`; `EntryListPage.tsx <= 1740`).
- **Localization & Bundle Budget:** 100% of new user-visible strings wrapped in `__()`, `_n()`, `_x()`, verified via `node cms/scripts/check-i18n.mjs --strict` (`0` failures) with complete `vi.po` translations (`check-i18n-inventory.json` synced); `0` new external runtime dependencies.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Planned Symbols |
| :--- | :--- | :--- |
| `cms/admin/src/features/seo/SeoPanel.tsx` | Modify | `<AdminPageHeader>` (`Site Tools / SEO`), `Redirects & 404` header action (`data-testid="seo-redirects-link"`), single `MetadataDefaults` mount, `active` / `localeState` / `onOpenMetadataDefaults` props (`<= 75` LOC). |
| `cms/admin/src/features/seo/HomeSeoPanel.tsx` | Modify | `active?: boolean`, remove duplicate `seo-redirects-link`, 2-col `lg:grid-cols-12` layout with sticky `<HomeSearchPreview />`, `"Advanced media ID"` `<details>`, grouped indexing subpanel, `Discard changes`, active-tab `useAdminSaveShortcut` (`<= 390` LOC). |
| `cms/admin/src/features/seo/RobotsFields.tsx` | Modify | Add `embedded?: boolean` (explicit `border-0 p-0` on `<fieldset>` when embedded), replace raw `<button>` (`L8`) with `<AdminButton variant="ghost" size="sm">`, humanize `'noindex'`/`'nofollow'`/`'nosnippet'` labels. |
| `cms/admin/src/features/seo/MetadataDefaults.tsx` | Modify | Add `active?: boolean`, track `statusTone` (`tone={statusTone}` on `L54`), add `Discard changes`, active-tab `useAdminSaveShortcut`. |
| `cms/admin/src/features/seo/sitemapPolling.ts` | Create | Pure `shouldPollSitemapStatus` predicate (`active && visible && (rebuilding || !status || status.phase !== 'ready' || status.dirty_count > 0)`, `<= 60` LOC). |
| `cms/admin/src/features/seo/SitemapSettings.tsx` | Modify | Accept `active`, `localeState`, `onOpenMetadataDefaults`; defer initial fetch until `active`; one-shot refresh on `active`/`visible` return; pause 2s poll via `shouldPollSitemapStatus`; `<select>` filters with override-safe `Reset filters`; `<AdminEmptyState>`; link to `Metadata defaults` (`<= 390` LOC). |
| `cms/admin/src/features/operations/RedirectsToolsPanel.tsx` | Modify | `<AdminPageHeader eyebrow={<>{__('Site Tools')} / {__('Redirects & 404')}</>}>` with `#/settings/seo` action. |
| `cms/admin/src/features/operations/RedirectFormModal.tsx` | Modify | `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>`, re-entrancy-safe dirty-close `useAdminConfirm` (removing duplicate `window` Escape listener), active public CPT + `safePublicPath` suggestions (`Suggest existing URL`, isolated error state), `className` before `onChange`. |
| `cms/admin/src/features/operations/CsvImportModal.tsx` | Modify | `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (removing duplicate `<h2>`/`×` & `window` Escape listener), re-entrancy-safe dirty-close `useAdminConfirm`, `className` before `onChange`. |
| `cms/admin/src/features/operations/redirectBulkActions.ts` | Create | `executeRedirectBulkAction` sequential `enable` / `disable` / `delete` runner & selection reconciliation helpers (`<= 140` LOC). |
| `cms/admin/src/features/operations/ManualRedirectsPanel.tsx` | Modify | Row checkboxes (`ADMIN_CHECKBOX_CLASS`) clearing on filter/page/reload + sequential bulk `Enable` / `Disable` / `Delete` via `redirectBulkActions.ts` (`await loadList()` on partial failures), `<AdminEmptyState>` + `Reset filters`, `aria-label` + `ADMIN_TOOLBAR_SELECT_CLASS` before `onChange`, `title` tooltip on `target_url` (`<= 580` LOC). |
| `cms/admin/src/features/operations/NotFoundLogPanel.tsx` | Modify | `<AdminEmptyState>` + `Reset filters`, `aria-label` + `ADMIN_TOOLBAR_SELECT_CLASS` before `onChange`, `title` tooltip on referrer/UA, Style-A-compliant clear dropdown (`shadow-xl` + `Escape`/outside-click). |
| `cms/admin/src/components/LocaleTabs.tsx` | Modify | Default `wrap` on `<AdminTabs>` + optional `dirtyByLocale?: Record<string, boolean>`. |
| `cms/admin/src/features/users/AuthSecurityPolicyCard.tsx` | Modify | `<AdminSubPanel>`, `onDirtyChange?: (dirty: boolean) => void`, `resetSignal?: number`, and `Discard` button (`<= 160` LOC). |
| `cms/admin/src/features/system/GeneralDateTimeFields.tsx` | Modify | Client-side timezone search filter retaining selected `draft.timezone` (`className` before `onChange`). |
| `cms/admin/src/features/system/GeneralSettingsPanel.tsx` | Modify | `<AdminPageHeader title={<span id="general-settings-heading">...</span>}>`, `max-w-3xl`, aggregate `authPolicyDirty` (`dirty || stale || authPolicyDirty`), pass `active={activeTab === 'public'}` to `PublicSiteSettingsSection`, `Discard changes`, active-tab `useAdminSaveShortcut` (`<= 575` LOC). |
| `cms/admin/src/features/settings/ReadingSettingsPanel.tsx` | Modify | `<AdminPageHeader title={<span id="reading-heading">...</span>}>`, `Related settings` link to `#/settings/permalinks`, independent `homeSearch` vs `postsSearch` pickers (`usePageChoicesSearch`), `dirtyByLocale`, `useAdminSaveShortcut` (`<= 450` LOC). |
| `cms/admin/src/features/settings/PermalinkSettingsPage.tsx` | Modify | `<AdminPageHeader title={<span id="permalink-heading">...</span>}>`, `Related settings` link to `#/settings/reading`, `useAdminSaveShortcut`. |
| `cms/admin/src/features/settings/PermalinkBaseChoice.tsx` | Modify | Move `className` before `onChange` on `<input type="radio">` (`L24-31`). |
| `cms/admin/src/features/settings/MultilingualSettingsPage.tsx` | Modify | `<AdminPageHeader>`, `dirty` markers on `languages` & `packs` tabs + `useAdminConfirm` guard that resets abandoned tab drafts cleanly, `<AdminEmptyState>` for 0 orphans (`<= 520` LOC). |
| `cms/admin/src/features/settings/LanguagePacksPanel.tsx` | Modify | Accept `resetSignal?: number`, add `Clear` reset button for staged pack upload (`locale` + `file`). |
| `cms/admin/src/features/contact/SmtpSettingsPanel.tsx` | Modify | `<AdminPageHeader>`, initial `loading` state + retry on load failure, `className` before `onChange` (`L281`), disable clean Save, `Discard changes`, standalone `"Send test email"` when `!formDirty && settings?.enabled` (without setting `conflict`), `useAdminSaveShortcut` (`<= 410` LOC). |
| `cms/admin/src/features/contact/EmailProviderFields.tsx` | Modify | Place `className={FIELD}` before `onChange` on `L112, 154, 186`. |
| `cms/admin/src/App.tsx` | Modify | Add `${requestEpoch}:${siteInstanceId}:${user?.id ?? 'guest'}` inline `key` props on `L772, 774, 786, 788` (`+0` LOC = `864/868`). |
| `cms/admin/src/features/cloud-library/CloudLibraryBrowser.tsx` | Modify | `<AdminEmptyState>` + `"Reset filters"` (clearing `search` and `debouncedQuery`), catalog category/collection display labels, `failedSlugs` image `onError` fallback (cleared on refresh/load), forward `allowPageSections` to modal, `core/list` disabled `title` rationale (`<= 380` LOC). |
| `cms/admin/src/features/cloud-library/CloudTemplatePreviewModal.tsx` | Modify | Display catalog `categoryLabel` / `collectionLabel`, enforce `allowPageSections` + explicit `core/list` notice, update `"Open pattern"` (`L180`) to `#/patterns/${savedPatternId}/edit` (`<= 230` LOC). |
| `cms/admin/src/features/content/EntryListMobileCards.tsx` | Create | Strict Style A mobile (`< sm`) entry cards reusing `safePublicPath`, `metadataLabel`, `EntrySiteDate`, `<AdminBadge>`, `<AdminButton>`, `ADMIN_CHECKBOX_CLASS` (`<= 160` LOC). |
| `cms/admin/src/features/content/EntryListPage.tsx` | Modify | `ADMIN_CHECKBOX_CLASS` on all 5 checkboxes, `ADMIN_TOOLBAR_*_CLASS` + `w-full min-w-0 max-w-full` on filter selects, eager taxonomy filter catalog load, `<AdminEmptyState>` + `Reset filters`, `hidden sm:block` desktop table + `<EntryListMobileCards />` (`<= 1725 / 1740` LOC). |
| `cms/scripts/check_admin_style_a.py` | Modify | Remove `'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, `'system'` from `BASELINE_FEATURE_DIRS` (`16 -> 10`). |
| `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json` | Modify | Translate all new strings and sync new/modified consumers (`check-i18n.mjs --strict` `0` failures). |
| `cms/admin/scripts/test-settings-seo-style-a-sweep.mjs` | Create | `node --test` + `esbuild` regressions for polling predicate, alert tone, timezone filter, split reading search, redirect bulk helpers, SMTP clean/dirty test logic, Cloud labels, `LocaleTabs`. |
| `cms/scripts/{manual_redirects_404_e2e.py,cloud_template_library_e2e.py,settings_seo_style_a_sweep_e2e.py}` | Modify / Create | Update `manual_redirects_404_e2e.py` (`L108` direct link, `L288` dirty confirm) + `cloud_template_library_e2e.py`; add full `1440×900` & `390×844` Playwright verification via `managed_playwright`. |

### Slice S01: SEO Settings, Metadata Defaults & Smart Sitemap Diagnostics

- **Dependencies:** Owner spec approval (`Status: Approved`); `0` migrations / `0` backend changes; baseline synced at `07e7de35`.
- **File Ownership:**
  - `cms/admin/src/features/seo/{SeoPanel.tsx,HomeSeoPanel.tsx,RobotsFields.tsx,MetadataDefaults.tsx,sitemapPolling.ts,SitemapSettings.tsx}`
- **Acceptance Criteria:**
  - `SeoPanel` renders `<AdminPageHeader>` under `Site Tools / SEO` with a single unique `[data-testid="seo-redirects-link"]` header action (removed from `HomeSeoPanel.tsx:161-165`), mounts a single `MetadataDefaults` instance, and passes `active`, `localeState`, and `onOpenMetadataDefaults` into `SitemapSettings`.
  - `HomeSeoPanel` arranges the form and sticky `<HomeSearchPreview />` side-by-side (`lg:grid-cols-12`), tucks the raw SHA-256 OG input inside `"Advanced media ID"` `<details>`, unifies `noindex` + embedded `RobotsFields`, adds `Discard changes`, and gates `useAdminSaveShortcut` on `active`.
  - `RobotsFields` uses `<AdminButton>` (`0` raw `<button>`) and humanized robot policy labels; `MetadataDefaults` renders `<AdminAlert tone="error">` when save fails and adds `Discard changes` + active-tab `useAdminSaveShortcut`.
  - `SitemapSettings` skips initial fetches while `!active`, fires a one-shot refresh on `active`/`visible` return, pauses the 2s poll via `shouldPollSitemapStatus` + `visibilitychange`, uses catalog `<select>` filters with override-safe `Reset filters` and `<AdminEmptyState>`, and links to `Metadata defaults`.
  - `features/seo/` passes strict `check_admin_style_a.py` (`<= 600` LOC per file) and `npm --prefix cms/admin run typecheck`.
- **Rollback:** Revert the Slice S01 commit; zero schema or stored data changes exist.

### Slice S02: Redirects & 404 Safe Modal Closure, Internal Suggestions & Bulk Actions

- **Dependencies:** Slice S01 (`0` shared files; sequential ordering).
- **File Ownership:**
  - `cms/admin/src/features/operations/{RedirectsToolsPanel.tsx,RedirectFormModal.tsx,CsvImportModal.tsx,redirectBulkActions.ts,ManualRedirectsPanel.tsx,NotFoundLogPanel.tsx}`
- **Acceptance Criteria:**
  - `RedirectsToolsPanel` renders `<AdminPageHeader>` under `Site Tools / Redirects & 404` with `#/settings/seo` action while keeping `<h2>Redirects & 404</h2>`.
  - `RedirectFormModal` and `CsvImportModal` adopt `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (zero duplicate headers/manual `×` or `window` `Escape` listeners), confirm once via `useAdminConfirm` when closing with `dirty === true`, and `RedirectFormModal` suggests published internal URLs (`active` + `public` CPTs, `safePublicPath`-validated, isolated suggestion errors).
  - `ManualRedirectsPanel` provides row selection (clearing on filter/page/reload) + sequential bulk `Enable` / `Disable` / `Delete` via `redirectBulkActions.ts` (`<= 140` LOC, refreshing fresh `version` rows on completion/errors) while remaining `<= 580/600` LOC; both `ManualRedirectsPanel` and `NotFoundLogPanel` adopt `<AdminEmptyState>` + `Reset filters`, `aria-label` + `ADMIN_TOOLBAR_SELECT_CLASS` (`className` before `onChange`), `title` truncation tooltips, and strict-Style-A dropdown styling (`L320`).
  - `features/operations/` passes strict `check_admin_style_a.py` (`<= 600` LOC per file) and `npm --prefix cms/admin run typecheck`.
- **Rollback:** Revert the Slice S02 commit.

### Slice S03: System, Reading, Permalinks, Multilingual & Email Settings Cohesion

- **Dependencies:** Slice S02 (`0` overlapping files; sequential ordering).
- **File Ownership:**
  - `cms/admin/src/components/LocaleTabs.tsx`
  - `cms/admin/src/features/users/AuthSecurityPolicyCard.tsx`
  - `cms/admin/src/features/system/{GeneralSettingsPanel.tsx,GeneralDateTimeFields.tsx}`
  - `cms/admin/src/features/settings/{ReadingSettingsPanel.tsx,PermalinkSettingsPage.tsx,PermalinkBaseChoice.tsx,MultilingualSettingsPage.tsx,LanguagePacksPanel.tsx}`
  - `cms/admin/src/features/contact/{SmtpSettingsPanel.tsx,EmailProviderFields.tsx}`
  - `cms/admin/src/App.tsx` *(inline `key` props on existing `L772, 774, 786, 788`, strictly `+0` LOC at `864/868`)*
- **Acceptance Criteria:**
  - `LocaleTabs` enables `wrap` and displays optional `dirtyByLocale` badges cleanly.
  - `GeneralSettingsPanel`, `GeneralDateTimeFields`, and `AuthSecurityPolicyCard` use `<AdminPageHeader title={<span id="general-settings-heading">...</span>}>` / `<AdminSubPanel>`, `max-w-3xl`, client-side timezone search (always keeping selected `draft.timezone`), aggregated site-wide 2FA dirtiness (never cleared on locale switches) + `Discard changes`, and active-tab `useAdminSaveShortcut` (`<= 575` LOC in `GeneralSettingsPanel.tsx`).
  - `ReadingSettingsPanel` (`<= 450` LOC) and `PermalinkSettingsPage` adopt `<AdminPageHeader title={<span id="...">...</span>}>`, bidirectional cross-links, independent `homeSearch` vs `postsSearch` pickers, `PermalinkBaseChoice` `className`-before-`onChange`, and `useAdminSaveShortcut`.
  - `MultilingualSettingsPage` and `LanguagePacksPanel` display tab `dirty` markers on both `languages` and `packs`, confirm and cleanly reset abandoned drafts on dirty tab switches, render `<AdminEmptyState>` for 0 orphans, and support `Clear` / `resetSignal` on staged pack uploads.
  - `SmtpSettingsPanel` shows initial loading + retry, places `className` before `onChange` across `SmtpSettingsPanel` & `EmailProviderFields`, disables clean Save, supports `Discard changes`, `"Send test email"` when clean + `"Save & send test"` when dirty (without setting `conflict` on standalone test failure), and `Ctrl+S`.
  - `App.tsx` stays `<= 864/868` LOC with session/site `key` isolation across Settings screens; `features/{contact,settings,system}` pass strict `check_admin_style_a.py`; `npm --prefix cms/admin run typecheck` passes cleanly.
- **Rollback:** Revert the Slice S03 commit.

### Slice S04: Cloud Library Polish & `EntryListPage` Mobile (`390×844`) Responsiveness

- **Dependencies:** Slice S03.
- **File Ownership:**
  - `cms/admin/src/features/cloud-library/{CloudLibraryBrowser.tsx,CloudTemplatePreviewModal.tsx}`
  - `cms/admin/src/features/content/{EntryListMobileCards.tsx,EntryListPage.tsx}`
- **Acceptance Criteria:**
  - `CloudLibraryBrowser` and `CloudTemplatePreviewModal` render `<AdminEmptyState>` + `"Reset filters"` (clearing `search` and `debouncedQuery`), localized category & collection catalog `label`s, card `<img>` `onError` fallback (cleared on refresh), `allowPageSections` forwarding + explicit `core/list` disable rationale, and `#/patterns/${savedPatternId}/edit` link (`"Open pattern"`).
  - `EntryListPage` uses `ADMIN_CHECKBOX_CLASS` on all 5 checkboxes, `ADMIN_TOOLBAR_*_CLASS` with `w-full min-w-0 max-w-full` on filter selects, eager taxonomy filter loading (`0` `"Tap to load…"`), `<AdminEmptyState>` + `"Reset filters"` outside `<table>`, and `<EntryListMobileCards />` (`<= 160` LOC, strict Style A clean, using `safePublicPath` + `metadataLabel`) for `< 640px` viewports while hiding `min-w-[780px]` table with `hidden sm:block` and remaining strictly `<= 1725/1740` LOC.
  - `npm --prefix cms/admin run typecheck` passes cleanly.
- **Rollback:** Revert the Slice S04 commit.

### Slice S05: Style A 6-Directory Graduation, L10n Sync, Unit Tests & Chrome Playwright E2E

- **Dependencies:** Slices S01–S04.
- **File Ownership:**
  - `cms/scripts/check_admin_style_a.py`
  - `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`
  - `cms/admin/scripts/test-settings-seo-style-a-sweep.mjs`
  - `cms/scripts/{manual_redirects_404_e2e.py,cloud_template_library_e2e.py,settings_seo_style_a_sweep_e2e.py}`
- **Acceptance Criteria:**
  - `'contact'`, `'operations'`, `'seo'`, `'settings'`, `'shared'`, and `'system'` are removed from `BASELINE_FEATURE_DIRS` (`16 -> 10`) in `check_admin_style_a.py`; `python cms/scripts/check_admin_style_a.py` and `--self-test` pass `100%`.
  - `node cms/scripts/check-i18n.mjs --strict` passes with `0` failures after updating `opendash.pot`, `vi.po`, and `check-i18n-inventory.json`.
  - `node --test cms/admin/scripts/test-settings-seo-style-a-sweep.mjs` passes `100%` covering `shouldPollSitemapStatus`, `MetadataDefaults` error alert logic, timezone filter, split reading search state, redirect bulk helpers, SMTP clean vs dirty test controls, Cloud label resolution & `core/list` reason, and `LocaleTabs`.
  - Updated `manual_redirects_404_e2e.py`, `cloud_template_library_e2e.py`, and new `settings_seo_style_a_sweep_e2e.py` (`managed_playwright`) + existing regressions pass across `1440×900` and `390×844` with zero horizontal overflow (`scrollWidth <= innerWidth`), zero console/page errors, and zero CSP errors.
- **Rollback:** Revert the Slice S05 commit.

### Verification Plan

> **Note on Admin Unit Test Runner:** OpenDash Admin (`cms/admin/package.json`) uses Node's built-in **`node --test` + `esbuild`** (`0` new npm dependencies), matching `test-admin-navigation.mjs` and `test-seo-authoring.mjs`.

1. **Between Intermediate Slices (`S01`–`S04`, Tier 0 only):**
   - `python cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck`
2. **Single Final Feature Verification Batch (after `S05` + single `git fetch origin main && git merge origin/main` sync):**
   - `python cms/scripts/check-tier1-fast.py`
   - `python cms/scripts/check_admin_style_a.py --self-test`
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run build`
   - `npm --prefix cms/admin run test:nav`
   - `node --test cms/admin/scripts/test-settings-seo-style-a-sweep.mjs`
   - `cargo nextest run --manifest-path cms/Cargo.toml --no-pager -j 4 -p opendash-server --test i18n`
   - `python cms/scripts/run-tests.py --changed --runner nextest`
3. **Browser Acceptance (Playwright Chrome E2E on isolated disposable site + built worktree binary `cargo build --manifest-path cms/Cargo.toml --bin opendash`):**
   - `python cms/scripts/settings_seo_style_a_sweep_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>` *(Desktop `1440×900` + Mobile `390×844`)*
   - `python cms/scripts/manual_redirects_404_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python cms/scripts/cloud_template_library_e2e.py --binary <built-opendash>`
   - `python cms/scripts/seo_editor_mcp_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python cms/scripts/admin_sidebar_ia_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python cms/scripts/admin_i18n_multilingual_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python cms/scripts/admin_ops_ux_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python cms/scripts/entry_lifecycle_quick_edit_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - Clean `git diff --check origin/main...HEAD`.
4. **Tier 2 (`--release`):** Deferred to batched release verification per `AGENTS.md`.
