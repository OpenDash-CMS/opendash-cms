# OpenDash Admin UI/UX Consistency & Layout Polish (`admin-ui-ux-consistency-polish`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "duyệt" in chat on 2026-12-02 after reviewing two-pass live & codebase audit
**Goldfish Review:** Skipped (isolated Admin UI/UX polish approved directly by Owner per 7-step EGM)
**Date:** 2026-12-02
**Author:** Orion / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

This specification covers a comprehensive 4-slice UI/UX consistency, spacing, alignment, and layout polish of the **OpenDash React Admin** (`cms/admin/src/`). All issues addressed were directly observed during a two-pass read-only live audit (`1280×800`, `1024×768`, `900×768`) and codebase audit.

## The Problem

1. **Design Tokens, Shell & Tab Overflow:**
   - `AdminPrimitives.tsx` uses `bg-od-accent-soft` and `text-od-accent-ink`, which are missing from `@theme` in `styles.css`. `.od-input` and `.btn-primary` are used in components without CSS definitions.
   - `AdminTabs` (`[role="tablist"]`) renders a permanent vertical scrollbar across 11+ screens due to `-mb-px` inside `overflow-x-auto`, while `ContactPanel` and `TemplateLibraryPage` use full-outline boxes instead of standard underline tabs.
   - `AdminShell` topbar stacks breadcrumb, `<h1>`, and `"View site ↗"` into 3 vertical lines (`121px` tall) and misaligns left padding at `900×768`. Sidebar submenu rows (`24px`) are cramped and all groups default-expand, causing vertical overflow.
2. **Dashboard, Content Lists & Editor:**
   - `DashboardWidgets` renders Quick Actions and bottom metric links as unstyled plain text; `DashboardActivityCard` `<ul>` retains ~40px browser default left padding.
   - `EntryExtraActions` renders an unstyled `"Duplicate [Choose entry ▼] Duplicate"` bar; `#/posts` table overflows `main` horizontally at `1280×800` and `1024×768`; thumbnail column header says `"Images"` instead of `"Image"`.
   - `PublishBoxPanel` hardcodes `"Publish post"` on `#/pages/new`; `SingleEditWorkspace` `Title` input is wider than SEO card inputs below; `PatternsPage` shows a redundant `"All patterns"` button and secondary-styled `"Add pattern"` CTA.
3. **Card Widths, Forms, Media, Contact & Tools:**
   - `OptionsPagesListPage`, `PluginsPanel`, `TaxonomyDefinitionsPage`, `ContactPanel`, `UsersPanel` (`#/users/new`), and `SmtpSettingsPanel` constrain cards to 45%–75% width or nest double borders.
   - `SmtpSettingsPanel` has `0px` vertical gap between fieldset rows and an unstyled `Test recipient` input; `SeoPanel` misaligns `OG image` and `Custom canonical URL` by `40px`; `UsersPanel` (`#/users/new`) orphans `Confirm new password` in the middle column; `ContactInboxPanel` wraps `"All statuses"` / `"All forms"` and crowds `"Bulk action"`.
   - `MediaLibraryPage` places `Sort` outside the toolbar, reports `"Uploaded 0 files"` on total failure, and lacks dirty-navigation wiring for `MediaDetailsPanel` and `ThemesPanel`.
   - `ManualRedirectsPanel` clips search placeholder; `ThemesPanel` runs `"FolderActive"` together and shows raw import keys; `SystemStatus` labels manual refresh `"Retry"`.
4. **Settings vs Studio Clarity & Technical Noise:**
   - `Settings` and `Customize Studio` duplicate `Reading` and `Site identity` with mismatched labels (`"Homepage & posts"` vs `"Homepage and reading"`) and `maxLength` (`240` vs `300`).
   - Standard UI exposes internal metadata (`(site_title)`, `v0`/`v1`/`v2` badges, `"VERSION"` column in `UsersPanel`, `"from the public_url field in the API"`), and `cms/l10n/` needs sync for updated strings.

## Goals

- Fix `AdminTabs` vertical scrollbar, missing CSS tokens/classes, compact topbar (`~56–64px`), and sidebar rhythm.
- Polish Dashboard Quick Actions/metrics, `#/posts`/`#/pages` tables (zero horizontal overflow), `PublishBoxPanel` type-aware CTA, and `#/patterns` header/table.
- Standardize card widths, remove nested double borders, fix form grid/spacing in `SmtpSettingsPanel`, `SeoPanel`, `UsersPanel`, `ContactPanel`/`ContactInboxPanel`, `MediaLibraryPage`, `ManualRedirectsPanel`, `ThemesPanel`, and `SystemStatus`.
- Clarify `Settings` vs `Customize Studio`, hide internal version/API noise from standard UI, and pass `check-i18n.mjs --strict`.

## Non-Goals

- Zero SQL migrations (`0` migrations).
- Zero new Rust or npm dependencies.
- No backend API contract changes.
- No removal of either `Settings` or `Customize Studio` entry points.

## Critical User Journeys (CUJs)

1. **CUJ-1 (Clean Shell & Tabs):** Topbar stays compact on one primary title/action row, `[role="tablist"]` has zero vertical scrollbar across all tabbed screens, and sidebar submenus have comfortable spacing.
2. **CUJ-2 (Dashboard, Tables & Editor):** Dashboard Quick Actions and metrics look like interactive controls, `#/posts` fits without clipping `main`, and `#/pages/new` shows `"Publish page"`.
3. **CUJ-3 (Forms & Media):** `#/settings/smtp`, `#/settings/seo`, `#/users/new`, `#/contact`, and `#/media` have balanced widths, aligned grids, and clean feedback/dirty-state protection.
4. **CUJ-4 (Clarity & i18n):** `Settings` and `Studio` share consistent labels/limits with clear role notes, internal `v1`/`v2`/`public_url` noise is hidden, and `check-i18n --strict` passes.

## Detailed Implementation Plan

### Slice S01: Design Tokens, Shell (Topbar & Sidebar) & `AdminTabs`
- **Dependencies:** None
- **File Ownership:** `cms/admin/src/styles.css`, `cms/admin/src/components/AdminPrimitives.tsx`, `cms/admin/src/shell/AdminShell.tsx`, `cms/admin/src/features/contact/ContactPanel.tsx`, `cms/admin/src/features/library/TemplateLibraryPage.tsx`
- **Acceptance Criteria:** `--color-od-accent-soft` and `--color-od-accent-ink` defined in `@theme`; `.od-input` styled; `AdminTabs` has no vertical scrollbar; `ContactPanel` and `TemplateLibraryPage` use `AdminTabs`; topbar stacks cleanly without 3-line bloat; `npm --prefix cms/admin run typecheck` passes.
- **Rollback:** `git revert` S01 commit.

### Slice S02: Dashboard, Content Lists & Editor
- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/dashboard/{DashboardWidgets,DashboardActivityCard}.tsx`, `cms/admin/src/features/content/{EntryExtraActions,EntryListPage,EntryListColumns}.tsx`, `cms/admin/src/features/editor/{PublishBoxPanel,SingleEditWorkspace}.tsx`, `cms/admin/src/features/patterns/PatternsPage.tsx`
- **Acceptance Criteria:** Dashboard Quick Actions & metric links styled; `DashboardActivityCard` `<ul>` has `list-none p-0 m-0`; `EntryExtraActions` styled cleanly without repeated `"Duplicate"` text; `#/posts` table wrapped in `overflow-x-auto` with compact columns; `"Image"` singular header; `PublishBoxPanel` uses `"Publish page"` for pages; `PatternsPage` removes redundant `"All patterns"` button and uses primary CTA; `typecheck` passes.
- **Rollback:** `git revert` S02 commit.

### Slice S03: Card Widths, Forms, Media, Contact, Tools, Themes & Dirty Guards
- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/contact/{SmtpSettingsPanel,ContactInboxPanel,ContactPanel}.tsx`, `cms/admin/src/features/seo/SeoPanel.tsx`, `cms/admin/src/features/users/UsersPanel.tsx`, `cms/admin/src/features/media/{MediaLibraryPage,MediaDetailsPanel}.tsx`, `cms/admin/src/features/media/media-library.css`, `cms/admin/src/features/operations/{ManualRedirectsPanel,RedirectsToolsPanel,SearchIndexToolsPanel,ActivityHistoryPage}.tsx`, `cms/admin/src/features/system/SystemStatus.tsx`, `cms/admin/src/features/themes/ThemesPanel.tsx`, `cms/admin/src/features/plugins/PluginsPanel.tsx`, `cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx`, `cms/admin/src/features/options-pages/OptionsPagesListPage.tsx`, `cms/admin/src/shell/useAdminDirtyNavigation.ts`, `cms/admin/src/App.tsx`
- **Acceptance Criteria:** Narrow card constraints & nested double borders removed; `SmtpSettingsPanel` fieldset spacing fixed; `SeoPanel` 2-column alignment fixed; `UsersPanel` create form uses balanced 2-column grid; `ContactPanel` loading state + `ContactInboxPanel` select widths fixed; `MediaLibraryPage` `Sort` in toolbar + no `"Uploaded 0 files"` on failure + dirty guards wired; `ThemesPanel` `"Folder" / "Active"` badge gap + readable import labels; `SystemStatus` uses `"Refresh"`; `typecheck` passes.
- **Rollback:** `git revert` S03 commit.

### Slice S04: Settings vs Studio Clarity, Hide Technical Noise & i18n Sync
- **Dependencies:** S01–S03
- **File Ownership:** `cms/admin/src/studio/{StudioCustomizerNav,StudioWorkspace}.tsx`, `cms/admin/src/shell/AdminShellMenu.tsx`, `cms/admin/src/features/system/GeneralSettingsPanel.tsx`, `cms/admin/src/features/settings/{ReadingSettingsPanel,PermalinkSettingsPage}.tsx`, `cms/admin/src/features/seo/SeoPanel.tsx`, `cms/admin/src/features/content/ContentTypeSchemaSettings.tsx`, `cms/admin/src/features/users/{UsersPanel,UserProfilePanel}.tsx`, `cms/admin/src/features/field-groups/FieldGroupsListPage.tsx`, `cms/admin/src/features/options-pages/OptionsPagesListPage.tsx`, `cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx`, `cms/l10n/{opendash.pot,vi.po}`
- **Acceptance Criteria:** `"Homepage & reading"` and `maxLength: 300` unified; helper notes distinguish Settings vs Studio; internal `v0`/`v1`/`v2` badges, `(site_title)`, `VERSION` column, and `public_url field in the API` removed from standard UI; `check-i18n.mjs --strict` passes.
- **Rollback:** `git revert` S04 commit.

### Verification Plan
- **Tier 0 (between slices):** `npm --prefix cms/admin run typecheck`
- **Tier 1 (end of S04):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  - `node cms/scripts/check-i18n.mjs --strict`
  - `npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:media-preview`
  - `node cms/admin/scripts/test-studio-ux.mjs`
  - `python3 cms/scripts/run-tests.py --changed`
  - `git diff --check`
- **Tier 2:** Deferred to release batch per `AGENTS.md`.
