# Themes Safety, Studio Mode 1 Exit, Plugins UX, Utilities Sub-Nav & Users/Profile Polish (`themes-plugins-safety-and-utilities`)

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt cả 3 spec Wave 2 P1", 2026-12-07)
- **Author:** Nova / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `5aad10c9` (post-`PR #720` / `#721` / `#722` / `#717`)
- **Goldfish Review:** 2 rounds (external `@verifier-3` Goldfish review · 0 Blocker / 0 Major remaining · 2026-12-07) ([report](reviews/themes-plugins-safety-and-utilities/goldfish_review_report.md))
- **Migrations:** None (0 SQL changes)
- **Dependencies:** None (0 new Cargo crates or npm packages)
- **Feature Branch:** `feat/themes-plugins-safety-and-utilities`
- **Related:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md) · [Core Foundation](../contracts/CORE_FOUNDATION.md) · [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md) · [Admin Navigation & Edit Screen](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) · [Studio Static Tailwind Preview & Admin Demo Blueprint Import](studio-tailwind-and-blueprint-import.md) · [Settings → API & MCP](settings-api-mcp.md) · [Patterns Inline Editor](patterns-inline-editor.md) · [Official Update Center](official-update-center.md) · [Open Extensibility Hooks, Media & Jobs](open-extensibility-hooks-media-jobs.md)

---

## Overview

Wave 2 P1-C upgrades operational safety, layout clarity, and daily workflow ergonomics across four Admin domains—**Themes & Studio Mode 1 Exit**, **Plugins**, **Utilities & Official Updates**, and **Users & Profile**—using strictly frontend changes (`0` SQL migrations, `0` Rust/backend changes, `0` new npm or Cargo dependencies):

1. **Themes Safety, Card Cleanup & Studio Mode 1 Exit (`#/appearance/themes*`, `#/studio*`):**
   - Eliminates accidental disk deletion in [ThemeRevisionActions.tsx](../../cms/admin/src/features/themes/ThemeRevisionActions.tsx) by defaulting `deleteFiles` to `false` and moving `"Also permanently delete theme folder from disk"` plus an explicit red destructive warning **inside** `<ConfirmDialog>`.
   - Refactors [ThemesPanel.tsx](../../cms/admin/src/features/themes/ThemesPanel.tsx) (already `429` LOC post-`PR #720`, preserving `onBlueprintApplied`) to remove nested `bg-white` / `bg-blue-50/25` double-cards inside `.od-admin-card`, replaces the two-step radio + scroll-to-bottom activation flow with direct per-theme `Activate` / `Customize` / `Theme Code` actions, separates **Installed Themes**, **Theme Options & Functions** (adding `` `ThemeOptionsForm.tsx` `` alongside upgraded [ThemeFunctionsSection.tsx](../../cms/admin/src/features/themes/ThemeFunctionsSection.tsx)), and **Sample & Blueprint Import** (upgraded [ThemeBlueprintImportSection.tsx](../../cms/admin/src/features/themes/ThemeBlueprintImportSection.tsx) + selective sample import) into `<AdminTabs wrap>` (supporting `?tab=installed|options|import`), translates sample resource types in [ThemeImportDryRunPreview.tsx](../../cms/admin/src/features/themes/ThemeImportDryRunPreview.tsx), and graduates `'themes'` from `BASELINE_FEATURE_DIRS` in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py).
   - Fixes Studio Mode 1 `Exit` ([useStudioMode2Actions.ts](../../cms/admin/src/features/revisions/useStudioMode2Actions.ts)) so exiting Mode 1 (`#/studio*`) returns to the originating Admin route hash recorded via [router.ts](../../cms/admin/src/shell/router.ts) + `applyAcceptedRoute` in [App.tsx](../../cms/admin/src/App.tsx) (`<= 864/868` LOC), falling back to `#/appearance/themes` instead of unconditionally jumping to `#/dashboard`.
2. **Plugins UX, Developer Disclosure & Read-Only Jobs/Cron Visibility (`#/plugins*`, `#/plugin-pages/*`):**
   - Fixes the hardcoded `<AdminAlert tone="error">` bug on `notice` in [PluginsPanel.tsx](../../cms/admin/src/features/plugins/PluginsPanel.tsx#L383) so success notices use `tone="success"` and errors use `tone="error"`.
   - Moves `Developer Console (JSON)` ([PluginDeveloperConsole.tsx](../../cms/admin/src/features/plugins/PluginDeveloperConsole.tsx)) behind an explicit `"Developer tools"` disclosure toggle rather than exposing raw WASM JSON execution as a primary tab to site owners.
   - Synchronizes selected plugin state across `Plugin settings`, `Workspace`, and `Logs & Jobs` tabs (using `<AdminEmptyState>` when a plugin declares no configurable settings instead of raw `settings_schema` copy), upgrades [OwnerOptionsForm.tsx](../../cms/admin/src/features/shared/OwnerOptionsForm.tsx) with a flat `embedded` mode, clean-save disable, and `Discard changes`, and surfaces read-only **Scheduled Cron & Background Jobs** status/capabilities from `plugin.permissions.cron` and existing read-only `GET /api/admin/plugins/{id}/cron` & `GET /api/admin/plugins/{id}/jobs` endpoints ([cron.rs](../../cms/crates/opendash-server/src/routes/plugin/cron.rs), [jobs.rs](../../cms/crates/opendash-server/src/routes/plugin/jobs.rs)) via typed wrappers in [api/plugins.ts](../../cms/admin/src/api/plugins.ts).
3. **Utilities Unified Sub-Nav & Controls Polish (`#/tools/{activity,backup,search,media-reconcile,health,updates}`):**
   - Adds a shared `<AdminTabs wrap>` top navigation bar inside [AdminToolsOutlet.tsx](../../cms/admin/src/features/operations/AdminToolsOutlet.tsx) linking all 6 Utilities views (while leaving `Redirects & 404` under `Site Tools` independent).
   - Debounces search (`300ms` via `useOperationsSearch`) and adds `Reset filters` in [ActivityHistoryPage.tsx](../../cms/admin/src/features/operations/ActivityHistoryPage.tsx); disables destructive `Purge quarantine (≥ 7 days)` when eligible counts equal `0` in [ReconcilePanel.tsx](../../cms/admin/src/features/operations/ReconcilePanel.tsx); enforces `minLength={16}` / `maxLength={128}` passphrase validation and `<AdminEmptyState>` in [BackupsPanel.tsx](../../cms/admin/src/features/operations/BackupsPanel.tsx); and refines [UpdatesCenterPage.tsx](../../cms/admin/src/features/updates/UpdatesCenterPage.tsx) (which already renders `<AdminPageHeader>` at `#L270`) + sibling `features/updates/*` panels to unify the `"Utilities"` eyebrow, remove nested `bg-white` cards, add `wrap` to filter `<AdminTabs>`, and isolate policy dirty state.
4. **Users & Profile Streamlining (`#/users*`, `#/users/profile`):**
   - Building on the post-`#717` [UsersPanel.tsx](../../cms/admin/src/features/users/UsersPanel.tsx) (after API Tokens & OAuth Apps moved to `#/settings/api`), replaces the 5 inline row action buttons with primary `Edit` + a compact accessible `More actions` menu popover, removes the internal `Version` column, unifies desktop and mobile markup into a single `.od-users-table` responsive Style A table (removing duplicate `.od-users-cards` DOM), adds client-side `2FA` status filter & sorting (`0` backend changes), and adds `Cancel` + post-create `#/users` redirect (retaining the success banner) on `#/users/new`.
   - In [UserProfilePanel.tsx](../../cms/admin/src/features/users/UserProfilePanel.tsx) and [ProfileTwoFactorTab.tsx](../../cms/admin/src/features/users/ProfileTwoFactorTab.tsx), disables `Save profile` when clean + adds `Discard changes`, isolates `Account info` and `Password` `<form>` scopes and current-password fields, removes `Version v{profile.version}` and raw role enums, flattens nested `bg-white` cards via `<AdminSubPanel>`, adds `<ModalDialogHeader>` (removing duplicate inner `<h3>` & close buttons) to user & 2FA modals, explains policy-locked 2FA disablement, and adds `"Copied!"` feedback on 2FA setup key and recovery codes copy actions.

---

## The Problem

Code inspection against post-P0/post-`#720` baseline `5aad10c9` confirms concrete safety, Style A, and navigation defects across these four operational areas:

| Area | Verified Source Location (`5aad10c9`) | Defect & User Impact |
| :--- | :--- | :--- |
| **Theme folder delete hazard** | [ThemeRevisionActions.tsx](../../cms/admin/src/features/themes/ThemeRevisionActions.tsx#L36), [ThemeRevisionActions.tsx](../../cms/admin/src/features/themes/ThemeRevisionActions.tsx#L108-L132) | `deleteFiles` initializes to `revision.source_kind === 'folder'` (`true`) outside `<ConfirmDialog>`, while the dialog asks `"Delete {{theme}}?"` with zero warning that disk files will be permanently erased. |
| **Themes card nesting, radio friction & raw logs** | [ThemesPanel.tsx](../../cms/admin/src/features/themes/ThemesPanel.tsx#L272-L426), [ThemeFunctionsSection.tsx](../../cms/admin/src/features/themes/ThemeFunctionsSection.tsx#L123-L170), [ThemeBlueprintImportSection.tsx](../../cms/admin/src/features/themes/ThemeBlueprintImportSection.tsx#L294-L298), [ThemeImportDryRunPreview.tsx](../../cms/admin/src/features/themes/ThemeImportDryRunPreview.tsx#L8) | Nests `bg-white` and off-brand `bg-blue-50/25` cards inside `.od-admin-card` (`ThemesPanel`, nested `OwnerOptionsForm` in `ThemeFunctionsSection`, `bg-white` dry-run box in `ThemesPanel` and `ThemeBlueprintImportSection`); requires radio selection + scrolling to `Activate`; stacks **Sample Import**, **Blueprint Import**, and **Theme Functions** inline below themes; `ThemeFunctionsSection` renders raw `(${action.required_role})` (`#L148`) and raw ISO `log.created_at` (`#L169`); `ThemeImportDryRunPreview` shows raw `pages`/`menus`/`media`/`settings`. |
| **Studio Mode 1 Exit loses origin** | [useStudioMode2Actions.ts](../../cms/admin/src/features/revisions/useStudioMode2Actions.ts#L329-L333) | `handleExit` unconditionally calls `onNavigateHash('#/dashboard')` whenever `!isMode2`, losing the originating `#/appearance/themes`, `#/appearance/library`, or Settings screen. |
| **Plugins red notice bug, dev clutter & tab desync** | [PluginsPanel.tsx](../../cms/admin/src/features/plugins/PluginsPanel.tsx#L79-L84), [PluginsPanel.tsx](../../cms/admin/src/features/plugins/PluginsPanel.tsx#L383-L535), [InstalledPluginCard.tsx](../../cms/admin/src/features/plugins/InstalledPluginCard.tsx#L31) | `notice` always renders `<AdminAlert tone="error">` (turning non-error feedback red); `Developer Console (JSON)` is a permanent top-level tab; `settingsPluginId`, `selectedPluginId`, and `logsPluginId` drift across tabs; plugins without settings expose raw `(settings_schema)` jargon; `(purge_data)` leaks in uninstall dialog; no Jobs/Cron status is surfaced despite `permissions.cron` and `/cron`/`/jobs` endpoints existing. |
| **Utilities dead-ends & guard gaps** | [AdminToolsOutlet.tsx](../../cms/admin/src/features/operations/AdminToolsOutlet.tsx#L24-L86), [ActivityHistoryPage.tsx](../../cms/admin/src/features/operations/ActivityHistoryPage.tsx#L21-L185), [ReconcilePanel.tsx](../../cms/admin/src/features/operations/ReconcilePanel.tsx#L142-L150), [BackupsPanel.tsx](../../cms/admin/src/features/operations/BackupsPanel.tsx#L166-L255), [UpdatesCenterPage.tsx](../../cms/admin/src/features/updates/UpdatesCenterPage.tsx#L238-L315) | 6 Utilities pages have no shared top sub-nav (`AdminToolsOutlet`); `ActivityHistoryPage` fires un-debounced queries per keystroke and lacks `Reset filters` (plus maps HTTP `500` to `warning`); `ReconcilePanel` keeps destructive `Purge quarantine` enabled when `0` items qualify; `BackupsPanel` omits HTML `minLength={16}` and empty state; `UpdatesCenterPage` mixes eyebrow `"System utilities"`, wraps 3 nested `bg-white` cards, omits `wrap` on `PackageUpdatesList` tabs, and silently saves unsaved `check_enabled` when toggling per-package checkboxes. |
| **Users row crowding, modal headers & Profile bugs** | [UsersPanel.tsx](../../cms/admin/src/features/users/UsersPanel.tsx#L244-L400), [UserAccountModals.tsx](../../cms/admin/src/features/users/UserAccountModals.tsx#L24-L108), [UserSessionsModal.tsx](../../cms/admin/src/features/users/UserSessionsModal.tsx#L100-L126), [UserProfilePanel.tsx](../../cms/admin/src/features/users/UserProfilePanel.tsx#L88-L251), [ProfileTwoFactorTab.tsx](../../cms/admin/src/features/users/ProfileTwoFactorTab.tsx#L170-L322) | `UsersPanel` renders 5 inline buttons + internal `Version` column across duplicate `.od-users-table`/`.od-users-cards` DOM, lacks `2FA` filter & sorting, and leaves `#/users/new` stranded without `Cancel` or post-create navigation; modals duplicate `<h3>` titles & close buttons inside `<ModalDialog title={...}>`; `UserProfilePanel` keeps `Save profile` always enabled, lacks `Discard changes`, nests both `Account info` and `Password` inside one `<form>` with two `"Current password"` fields, shows raw `{profile.role}` + `Version`, double-cards 2FA forms, and omits `"Copied!"` feedback on 2FA keys/codes. |

---

## Goals

- **G1 — Safe, Tabbed Themes & Context-Aware Studio Mode 1 Exit:** Default legacy folder deletion (`deleteFiles`) to `false` inside `<ConfirmDialog>` with explicit disk-deletion warnings; flatten `ThemesPanel` into clean Style A `<AdminTabs wrap>` (`Installed Themes`, `Theme Options & Functions`, `Sample & Blueprint Import`) with direct per-card `Activate` / `Customize` / `Theme Code` buttons, `ThemeOptionsForm`, upgraded `ThemeFunctionsSection` & `ThemeBlueprintImportSection`, and localized timestamps/enums; return Studio Mode 1 `Exit` to the originating accepted non-Studio Admin route (default `#/appearance/themes`).
- **G2 — Clean, Owner-Friendly Plugins Management:** Render distinct `success` vs `error` alerts in `PluginsPanel`; tuck `Developer Console (JSON)` behind an explicit `"Developer tools"` disclosure; unify selected plugin state across `Settings`, `Workspace`, and `Logs & Jobs`; show `<AdminEmptyState>` when a plugin lacks settings; surface read-only Scheduled Cron & Background Jobs status from `plugin.permissions.cron` and existing read-only `/cron` & `/jobs` endpoints; modernize `OwnerOptionsForm` with `embedded` flat layout, disabled clean save, and `Discard changes`.
- **G3 — Cohesive Utilities Hub & Strict Style A Updates:** Connect all 6 Utilities views (`Activity History`, `Backup & Restore`, `Search Index`, `Media Reconcile`, `System Status`, `Official Updates`) via shared `<AdminTabs wrap>` in `AdminToolsOutlet`; enforce debounced search + `Reset filters`, `0`-eligible `Purge quarantine` guard, passphrase `minLength` + empty state in Backups, unified `Utilities` eyebrow, and flat `<AdminSubPanel>` styling + `wrap` tabs in `UpdatesCenterPage`.
- **G4 — Streamlined Users & Error-Proof Profile:** Simplify `UsersPanel` to one unified `.od-users-table` responsive Style A table with `Edit` + compact actions menu, `2FA` status filter & sorting (`0` backend changes), zero `Version` leak, and `Cancel` + post-create navigation on `#/users/new`; adopt clean `<ModalDialogHeader>` without duplicate inner `<h3>`s; separate `Account info` vs `Password` forms in `UserProfilePanel` with disabled clean `Save`, `Discard changes`, flat 2FA panels, policy-lock explanation, and `"Copied!"` feedback.
- **G5 — Strict Style A, Zero Regressions & Full Test Coverage:** `0` SQL migrations, `0` backend changes, `0` new npm/Cargo deps, every new/modified `.ts`/`.tsx` file `<= 600` LOC (`App.tsx <= 868` LOC, `StudioWorkspace.tsx` untouched at `<= 1394` LOC), `'themes'` graduated cleanly from `BASELINE_FEATURE_DIRS` in `check_admin_style_a.py`, `check-i18n.mjs --strict` clean (`0` failures), `node --test` unit coverage, and Chrome Playwright E2E passing across `1440×900` and `390×844` with zero horizontal overflow.

---

## Non-Goals

- **No Backend, SQL, or Dependency Changes:** `0` Rust edits, `0` SQLite migrations, `0` new npm or Cargo packages.
- **No Interactive Cron / Jobs Mutation UI or New Schedule Endpoints (Future Scope):** Displaying scheduled Cron definitions and job queue history is strictly **read-only**. Adding manual Cron `Run now` triggers, schedule editing/enable/disable toggles, job `Retry` mutation buttons, or any new backend cron/schedule configuration endpoints is explicitly **out of scope (Non-Goal / Future)**.
- **No Overlap with Wave 2 Peer Lanes (`P1-A`, `P1-B`) & P2 Scope:**
  - Do **not** modify `TemplateLibraryPage.tsx`, `AdminShell.tsx`, `AdminShellMenu.tsx`, `useAdminDirtyNavigation.ts`, `styles.css`, `MediaVariantsRegenerateCard.tsx`, `SystemStatus.tsx`, `PluginCodeEditor.tsx`, `PluginUiControls.tsx`, `AuthSecurityForms.tsx`, `AuthSecurityPolicyCard.tsx`, `OAuthAuthorizePage.tsx`, `ResetPasswordPage.tsx`, `ManualRedirectsPanel.tsx`, `NotFoundLogPanel.tsx`, `RedirectFormModal.tsx`, `CsvImportModal.tsx`, `RedirectsToolsPanel.tsx`, or any file in `features/{editor,content,taxonomy,seo,dashboard,media,contact}/`.
  - Keep `StudioWorkspace.tsx` untouched (`<= 1394` LOC). Limit [App.tsx](../../cms/admin/src/App.tsx) changes strictly to 3 non-structural lines: importing/calling `recordStudioOriginRoute(next)` inside `applyAcceptedRoute` (`L219`) and passing `initialTab={route.tab}` to `<ThemesPanel>` (`L668`), staying `<= 864/868` LOC (`0` overlap with `P1-A` / `P1-B`).

---

## Open Questions

None. Every API contract, backend endpoint (`/api/admin/themes/*`, `/api/themes/{id}/options`, `/api/admin/plugins/{id}/{cron,jobs}`, `/api/admin/users`), Style A token, `PR #720` integration detail (`5aad10c9`), and E2E selector dependency has been verified against `5aad10c9`.

---

## Critical User Journeys (CUJs)

### CUJ-01: Safe Theme Deletion, Direct Card Actions & Tabbed Workspace (`#/appearance/themes`)
- **Given** an Admin opens `#/appearance/themes` containing an active folder theme and an inactive legacy or Storage-Format-2 folder theme,
- **When** the Admin clicks **`Delete`** on the inactive legacy folder theme,
- **Then** `<ConfirmDialog>` opens with `"Also permanently delete theme folder from disk"` **unchecked by default** (`deleteFiles = false`), displays a red `<AdminAlert tone="error">` warning when checked, and deletes only the revision (preserving disk files) if left unchecked; Storage-Format-2 themes (`install_generation !== undefined`) retain their existing package uninstall contract.
- **And** the Admin can activate any inactive theme directly from its card (`Activate`), jump to `Customize` (`#/studio`) or `Theme Code` (`#/appearance/themes/editor/:id`) from the active theme card, and switch via `<AdminTabs wrap>` (or `?tab=options` / `?tab=import`) between **Installed Themes**, **Theme Options & Functions** (editing `theme.json` options or `functions.js` settings/actions with localized `formatSiteDateTime` logs and `Discard changes`), and **Sample & Blueprint Import** (selective sample import with localized resource labels + demo blueprint upload/dry-run/apply in a flat Style A layout).

### CUJ-02: Studio Mode 1 Exit Returns to Originating Admin Screen (`#/studio*`)
- **Given** an Admin is browsing `#/appearance/themes` (or `#/themes` alias -> `#/appearance/themes`, or `#/settings/reading`) and navigates into Studio Mode 1 (`#/studio` or `#/studio/options/theme`), optionally switching between Studio Mode 1 sub-panels (`#/studio/menus`, `#/studio/templates`), or cancelling a dirty browser-Back `popstate` while inside Studio,
- **When** the Admin clicks **`Exit`** (`[data-testid="studio-exit-btn"]`),
- **Then** Studio Mode 1 returns to the last **confirmed/accepted** originating Admin hash (`#/appearance/themes`, `#/settings/reading`, etc.) rather than `#/dashboard` (prompting via existing `useAdminDirtyNavigation` first if Mode 1 has unsaved changes); cancelled `popstate` checks never overwrite the origin; and if Studio Mode 1 was opened directly in a fresh session with no prior non-Studio Admin route, `Exit` falls back to **`#/appearance/themes`**. Mode 2 (`#/studio/entry/:typeKey/:id`) continues exiting to `singleEditHashForEntry`.

### CUJ-03: Plugins Notice Tone, Developer Disclosure, Synced Plugin & Jobs/Cron Visibility (`#/plugins`)
- **Given** an Admin opens `#/plugins` where plugins with and without `settings_schema` or `permissions.cron` are installed,
- **When** the Admin uninstalls a disabled plugin, toggles `"Developer tools"`, and switches between **Installed plugins**, **Plugin settings**, **Workspace**, and **Logs & Jobs**,
- **Then** successful actions render green `<AdminAlert tone="success">` banners (errors render red `tone="error"`); `Developer Console (JSON)` stays hidden unless `"Developer tools"` is explicitly toggled open; clicking `Settings`, `Open workspace`, or `Logs` keeps the **same plugin selected** across all tabs (prompting if unsaved settings would be abandoned); plugins without settings show a clean `<AdminEmptyState>`; and **Logs & Jobs** renders formatted timestamps (`formatSiteDateTime`), log level filtering, and read-only **Scheduled Cron & Background Jobs** status without mutating triggers.

### CUJ-04: Utilities 6-Tab Sub-Navigation, Safe Purge, Debounced Search & Updates Style A (`#/tools/*`)
- **Given** an Admin navigates directly to `#/tools/media-reconcile`, `#/tools/updates`, `#/tools/activity`, or `#/tools/backup` (including on a `390×844` mobile viewport),
- **When** the Admin switches between the 6 Utilities tools, filters Activity logs, checks Quarantine purge, creates a Backup, or edits Update policy,
- **Then** a shared `<AdminTabs wrap>` bar inside `AdminToolsOutlet` lets the Admin switch cleanly among all 6 Utilities (absent on `#/tools/redirects` / `#/tools/404-log`); `ActivityHistoryPage` debounces search (`300ms`) and offers `Reset filters`; `ReconcilePanel` disables `Purge quarantine (≥ 7 days)` when `purgeable_quarantine_dirs === 0 && purgeable_secret_blobs === 0`; `BackupsPanel` validates `16–128` char passphrases and renders `<AdminEmptyState>` when 0 backups exist; and `UpdatesCenterPage` renders unified `"Utilities"` eyebrow, flat `<AdminSubPanel>` sections, wrapped `<AdminTabs wrap>`, and isolated policy dirty checks.

### CUJ-05: Streamlined Users Table, Actions Menu, Client 2FA Filter/Sort & `#/users/new` Flow
- **Given** an Admin opens `#/users` or `#/users/new`,
- **When** the Admin filters by `2FA status` (`All` / `2FA On` / `2FA Off`) or `Sort`, opens a row's actions menu, or creates a new user on `#/users/new`,
- **Then** `#/users` renders one unified `.od-users-table` responsive Style A table (no duplicate `.od-users-cards` DOM, no `Version` column) with primary `Edit` + compact `⋯` menu (`Change password`, `Sessions`, `Reset 2FA`, `Delete`); modals use `<ModalDialogHeader>` without duplicate inner headings and confirm before closing when dirty; and `#/users/new` provides `Cancel` and returns to `#/users` after creation while keeping the `"Created account ..."` success banner visible.

### CUJ-06: Clean Profile Forms, Cross-Tab Isolation & 2FA Copy Feedback (`#/users/profile`)
- **Given** any signed-in user (Admin or Editor) opens `#/users/profile`,
- **When** they inspect **Account info**, **Security & 2FA**, **Active sessions**, and **Password**,
- **Then** `Version vN` and raw lowercase role badges are replaced with localized role labels; `Save` buttons stay disabled when clean alongside `Discard changes`; `Account info` and `Password` submit independently without cross-tab `Current password` or HTML5 `required` collisions; **Security & 2FA** uses flat `<AdminSubPanel>` forms, explains when `2FA` policy locks disablement, uses `<ModalDialogHeader>` without duplicate headings on recovery codes, and displays `"Copied!"` feedback when copying setup keys or recovery codes.

---

## Technical Plan (Architecture)

### 1. Themes Safety, Tabs & `PR #720` Integration (`5aad10c9`, `features/themes/`, `features/shared/OwnerOptionsForm.tsx`)

1. **[ThemeRevisionActions.tsx](../../cms/admin/src/features/themes/ThemeRevisionActions.tsx) (Delete Safety):**
   - Initialize `const [deleteFiles, setDeleteFiles] = useState(false);` (never `true` by default!).
   - Whenever opening (`onClick={() => { setDeleteFiles(false); setConfirmOpen(true); }}`) or cancelling the delete dialog, reset `deleteFiles` to `false`.
   - Preserve Storage Format 2 branching: `const canDeleteFolderFromDisk = revision.install_generation === undefined && revision.source_kind === 'folder' && !isActive;` (Storage Format 2 uses `install_generation !== undefined` and delegates disk cleanup cleanly via `DELETE /api/admin/themes/package/{pkg}`).
   - Render the `"Also permanently delete theme folder from disk"` `<input type="checkbox" className={ADMIN_CHECKBOX_CLASS} data-testid="theme-delete-files-checkbox" />` **inside** `<ConfirmDialog>` children when `canDeleteFolderFromDisk` is true, accompanied by `<AdminAlert tone="error">` when `deleteFiles` is checked (`"Warning: permanently removes the theme folder and all edited template/asset files on disk. This cannot be undone."`) and an informational note when unchecked (`"Only the database revision is removed; files on disk and site content remain preserved."`).
   - Keep `data-testid="edit-theme-code-${revision.theme_id}"` on the `Theme Code` link (`#/appearance/themes/editor/...`) so existing E2E (`live_editable_themes_e2e.py`) passes uninterrupted.

2. **[ThemesPanel.tsx](../../cms/admin/src/features/themes/ThemesPanel.tsx) & Tab Subcomponents (`<= 600` LOC each, strict Style A across all `features/themes/`):**
   - Wrap `ThemesPanel` (`mode === 'list'` and `mode === 'install'`) with `<AdminPageHeader eyebrow={__("Appearance / Themes")} ...>` (opting `ThemesPanel.tsx` into strict Style A so `'themes'` graduates cleanly from `BASELINE_FEATURE_DIRS`). Preserve `onBlueprintApplied?: () => void`, `mode === 'install'` `installAndActivate` checkbox (`ADMIN_CHECKBOX_CLASS`), and the post-install `<AdminAlert tone="success">` link `{__("Manage themes or import a demo blueprint")}` (linking to `#/appearance/themes?tab=import`).
   - Render `<AdminTabs wrap testId="themes-workspace-tabs" idPrefix="themes-workspace">` driven by `initialTab` (`'installed' | 'options' | 'import'`, defaulting `'installed'` and synced on `initialTab` changes):
     - **`installed` (`Installed Themes`):** `` `InstalledThemesTab.tsx` `` renders flat `<AdminSubPanel>` theme cards (`border-od-accent bg-od-accent-soft/25` for active theme, `bg-zinc-50/60 border-zinc-200` for inactive themes — **zero** `bg-white` or `bg-blue-50/25` double-cards inside `.od-admin-card`). Removes the radio selector and bottom `Activate` button; puts direct `<AdminButton variant="primary" size="sm" onClick={() => onActivate(revision.revision_id)}>Activate</AdminButton>` on inactive valid cards and `<a href="#/studio">` (`Customize`) + `<ThemeRevisionActions>` (`Theme Code` / `Reload from Disk` / `Official updates` / `Delete`) on cards. Uses `<AdminEmptyState>` when `v1Revisions.length === 0`.
     - **`options` (`Theme Options & Functions`):** `` `ThemeOptionsAndFunctionsTab.tsx` `` composes:
       1. `` `ThemeOptionsForm.tsx` `` (loads `getThemeOptions(activeThemeKey)` / saves via `saveThemeOptions`, displays a direct `"Customize in Visual Studio"` link to `#/studio/options/theme`, and renders `<OwnerOptionsForm embedded hideVersionBadge onDiscard={...} />` when `fields.length > 0`).
       2. Upgraded post-`#720` [ThemeFunctionsSection.tsx](../../cms/admin/src/features/themes/ThemeFunctionsSection.tsx) (`178` -> `<= 200` LOC, already `<AdminSubPanel>`): switch `<OwnerOptionsForm>` to `<OwnerOptionsForm embedded hideVersionBadge onDiscard={() => setFnDraft(fnSettings.values)} ... />`, replace `#L148`'s raw `(${action.required_role})` suffix with `<AdminBadge tone="neutral">{enumLabel(action.required_role)}</AdminBadge>`, replace `#L168-169`'s raw `{log.level}` / ISO `{log.created_at}` with `enumLabel(log.level)` and `formatSiteDateTime(log.created_at)`, and report `hasFunctions` via callback so `` `ThemeOptionsAndFunctionsTab.tsx` `` displays `<AdminEmptyState>` whenever the active theme defines neither `theme.json` options nor `functions.js`.
     - **`import` (`Sample & Blueprint Import`):** `` `ThemeSampleImportTab.tsx` `` renders two stacked flat `<AdminSubPanel>` sections:
       1. **Selective sample import** (`data-testid="sample-import-box"`): maps `SampleGroup` (`'pages' | 'menus' | 'media' | 'settings'`) and [ThemeImportDryRunPreview.tsx](../../cms/admin/src/features/themes/ThemeImportDryRunPreview.tsx) `item.resource_kind` through localized labels (`Pages`, `Menus`, `Media`, `Settings`), uses `ADMIN_CHECKBOX_CLASS`, flattens `#L389`'s nested `bg-white` dry-run wrapper (`border-zinc-200 bg-zinc-50/70` — zero `bg-white` double-cards), and preserves `data-testid="theme-import-plan-items"` (`studio_ux_polish_e2e.py`).
       2. Post-`#720` [ThemeBlueprintImportSection.tsx](../../cms/admin/src/features/themes/ThemeBlueprintImportSection.tsx) (`409` LOC, already `<AdminSubPanel>`): flatten `#L296`'s `bg-white` dry-run summary box to `bg-zinc-50/70` (zero nested `bg-white` card inside `.od-admin-card` while retaining `data-testid="blueprint-import-section"`, `blueprint-dry-run-summary`, `blueprint-file-input`, `blueprint-mode-select`, `blueprint-apply-button`, `blueprint-apply-success`, `blueprint-open-studio-link`, and `onBlueprintApplied`). Verify `check_admin_style_a.py` passes strict checks across ALL 9 files in `cms/admin/src/features/themes/` before removing `'themes'` from `BASELINE_FEATURE_DIRS`.

3. **[OwnerOptionsForm.tsx](../../cms/admin/src/features/shared/OwnerOptionsForm.tsx) (Shared by Themes & Plugins):**
   - Add optional props: `embedded?: boolean` (defaults `false`; when `true`, renders a flat `<form className="space-y-4">` without `rounded-xl border border-zinc-200 bg-white p-5`, preventing card-in-card inside `.od-admin-card`), `onDiscard?: () => void`, and `hideVersionBadge?: boolean`.
   - Compute `const dirty = savedValues ? !sameOwnerOptionValues(values, savedValues) : true;`.
   - Disable primary `Save settings` when `!csrfToken || saving || !dirty`, and render `<AdminButton type="button" variant="secondary" disabled={saving || !dirty} onClick={onDiscard}>{__("Discard changes")}</AdminButton>` whenever `onDiscard` is provided.

### 2. Studio Mode 1 Exit Origin Return Path (`shell/router.ts`, `App.tsx`, `useStudioMode2Actions.ts`)

- **Why `parseAdminRoute` Must Remain Pure:** In [App.tsx](../../cms/admin/src/App.tsx#L226-L238), `mayLeave(destination)` calls `parseAdminRoute(destination)` **before** `requestLeaveConfirmation`. During browser Back (`popstate`), `window.location.hash` already equals `destination` and `window.history.state.__openDashAdminHistoryIndex` is already a safe integer before confirmation; mutating `lastStudioReturnHash` inside `parseAdminRoute` would falsely overwrite the origin when a user hits Back while Studio is dirty and chooses "Stay", and comparing `window.location.hash === result.rawHash` fails on aliases like `#/themes`.
- **Clean Accepted-Navigation Origin Tracker ([router.ts](../../cms/admin/src/shell/router.ts) + [App.tsx](../../cms/admin/src/App.tsx)):**
  - Keep `parseAdminRoute(hash, pathname)` 100% pure (zero `window` reads or side effects; `assert.deepEqual` assertions in `test-admin-navigation.mjs` remain untouched). Also parse optional `tab` (`installed` | `options` | `import`) on `#/appearance/themes` in `router.ts:343` via `params.get('tab')`, attaching `...(tab ? { tab } : {})` **only** when `?tab=` is present so `parseAdminRoute('#/appearance/themes')` preserves exact object equality (`rawHash: '#/appearance/themes'`, zero spurious `tab: undefined` property) while `#/appearance/themes?tab=import` yields `tab: 'import'` and `rawHash: '#/appearance/themes?tab=import'`.
  - Export from `router.ts`:
    - `isStudioReturnOriginRoute(route: ParsedRoute): boolean`: returns `true` iff `route.view !== 'studio' && route.view !== 'studio-entry' && route.view !== 'forgot-password' && route.view !== 'reset-password' && route.view !== 'oauth-authorize' && route.sub !== 'invalid' && route.taxonomyMode !== 'invalid' && !route.redirectHash && !route.isLegacyContentRedirect`.
    - `recordStudioOriginRoute(route: ParsedRoute): void`: stores `lastStudioReturnHash = route.rawHash` iff `isStudioReturnOriginRoute(route)` is `true` (so booting into `#/studio` or clicking sub-tabs like `#/studio/menus` leaves `lastStudioReturnHash` intact).
    - `getStudioMode1ReturnHash(fallback = '#/appearance/themes'): string` and `resetStudioMode1ReturnHashForTests(): void`.
  - In [App.tsx](../../cms/admin/src/App.tsx) (`861` -> `864/868` LOC, untouched by `P1-A` / `P1-B`), import `{ recordStudioOriginRoute } from './shell/router.ts'`, call `recordStudioOriginRoute(next);` inside `applyAcceptedRoute(hash)` (`L219`, which runs strictly **after** `mayLeave` passes and aliases/redirects resolve!), and pass `initialTab={route.tab}` to `<ThemesPanel>` (`L668`).
  - **Call site ([useStudioMode2Actions.ts](../../cms/admin/src/features/revisions/useStudioMode2Actions.ts#L329-L333)):** Replace `onNavigateHash('#/dashboard')` with `onNavigateHash(getStudioMode1ReturnHash('#/appearance/themes'))`. Routing through `onNavigateHash` invokes `App.tsx`'s `mayLeave` dirty confirmation cleanly if Mode 1 has unsaved changes.
  - **`StudioWorkspace.tsx` Impact:** `0` lines edited (`1394 <= 1394` baseline preserved).

### 3. Plugins UX, Developer Tools Toggle & Read-Only Jobs/Cron (`features/plugins/`, `api/plugins.ts`)

1. **Fix `notice` Alert Tone ([PluginsPanel.tsx](../../cms/admin/src/features/plugins/PluginsPanel.tsx)):**
   - Separate `notice` (renders `<AdminAlert tone="success">`) from `actionError` (renders `<AdminAlert tone="error">`). Route upload validation errors, create errors, card mutation errors, and delete/CAS errors to `setActionError(...)`; route successful uninstall, enable/disable, and create actions to `setNotice(...)`.
2. **Gate `Developer Console (JSON)` Behind `"Developer tools"` Disclosure:**
   - Remove `'run'` (`Developer Console (JSON)`) from the primary `<AdminTabs wrap>` tab list (`installed`, `settings`, `workspace`, `logs`).
   - Add an explicit disclosure `<AdminButton variant="ghost" size="sm" aria-expanded={devToolsOpen} data-testid="plugins-dev-tools-toggle" onClick={() => setDevToolsOpen(v => !v)}>{__("Developer tools")}</AdminButton>` (showing a compact `DEV` badge if `devPlugins.length > 0`). When `devToolsOpen === true`, render `<AdminSubPanel data-testid="plugins-dev-tools-panel">` hosting `<PluginDeveloperConsole />` upgraded with `ADMIN_TOOLBAR_SELECT_CLASS`, `ADMIN_CONTROL_CLASS`, and `<AdminAlert tone="warning">` when the selected plugin is disabled.
3. **Unified Selected Plugin State & Empty Settings State:**
   - Remove `settingsPluginId` and `logsPluginId` local states; bind `Installed`, `Plugin settings`, `Workspace`, `Developer tools`, and `Logs & Jobs` to the single shared `selectedPluginId` + `onSelectPlugin` prop.
   - Before switching `selectedPluginId` (via `<select>` or card `Settings` button) while `currentSettingsDirty` is true, confirm via `useAdminConfirm` (preserving `412` rebase + `settingsCache` safety when staying or confirming).
   - In `` `PluginSettingsTab.tsx` ``, replace `"This plugin does not declare a settings schema (settings_schema)."` with `<AdminEmptyState>` (`"This plugin has no configurable settings."`) + quick actions to `Open workspace` (when enabled) or `View logs`.
   - Use `<OwnerOptionsForm embedded hideVersionBadge onDiscard={handleDiscardSettings} ... />` so `PluginsPanel` has `Discard changes`, disabled clean Save, and zero nested `bg-white` cards.
4. **Read-Only Scheduled `Jobs / Cron` Capabilities & Status:**
   - In [InstalledPluginCard.tsx](../../cms/admin/src/features/plugins/InstalledPluginCard.tsx), flatten the nested `bg-white` permissions card into `<div className="border-t border-zinc-200 pt-3">` (preserving `data-testid` and `Edit account`/`Plugin settings: ...` aria-labels) and render `<AdminBadge tone="neutral">{__("Scheduled cron")}</AdminBadge>` when `plugin.permissions?.cron` is true.
   - Add typed read-only DTOs & `GET` helpers in [api/plugins.ts](../../cms/admin/src/api/plugins.ts) matching exact Rust backend structs (`storage/plugin/cron.rs` & `jobs.rs`):
     - `PluginCronRunRecord` (`GET /api/admin/plugins/{id}/cron` -> `{ items }`): `{ job_id: string; schedule: string; description: string | null; last_run_at: string | null; next_run_at: string | null; last_status: string; last_error: string | null }`.
     - `PluginJobRecord` (`GET /api/admin/plugins/{id}/jobs` -> `{ items }`): `{ id: string; plugin_id: string; job_name: string; idempotency_key: string | null; payload_json: string; enqueued_by_principal: string; status: 'pending' | 'running' | 'succeeded' | 'failed' | string; attempts: number; max_attempts: number; available_at: string; locked_at: string | null; last_error: string | null; created_at: string; updated_at: string }`.
     - Expose `getPluginCronRuns(pluginId: string)` and `getPluginJobs(pluginId: string, status?: string)` via `requestJson`.
   - Create `` `cms/admin/src/features/plugins/PluginCronJobsSection.tsx` `` (`<= 220` LOC) mounted alongside [PluginLogsTab.tsx](../../cms/admin/src/features/plugins/PluginLogsTab.tsx) (in tab `'logs'`, labeled `"Logs & Jobs"`): renders read-only Scheduled Cron definitions (`job_id`, `schedule`, `description`, `last_status` via `enumLabel`, `last_run_at` / `next_run_at` via `formatSiteDateTime`, `last_error`) when `plugin.permissions?.cron` is true, and Background Jobs (`job_name`, `status` via `enumLabel`, `attempts / max_attempts`, `available_at` via `formatSiteDateTime`, `last_error`) with a read-only status filter (`All`, `Pending`, `Running`, `Succeeded`, `Failed`) and `<AdminEmptyState>` when empty — **zero** trigger, retry, or schedule-mutation buttons (Non-Goal / Future).
   - Upgrade [PluginLogsTab.tsx](../../cms/admin/src/features/plugins/PluginLogsTab.tsx) (level filter `All`/`Info`/`Warn`/`Error`, `formatSiteDateTime(item.created_at)`, `<AdminEmptyState>`, zero nested `bg-white`), [DeclarativePluginUi.tsx](../../cms/admin/src/features/plugins/DeclarativePluginUi.tsx) (`embedded?: boolean` suppressing duplicate `"Declarative UI (plugin_id)"` heading inside `PluginAdminPageView.tsx`, `<AdminSubPanel>`, `AdminTabs wrap`), and [PluginAdminPageView.tsx](../../cms/admin/src/features/plugins/PluginAdminPageView.tsx) (`<AdminPageHeader>`, passing `embedded`).
   - Extract `` `PluginInstalledTab.tsx` `` (`<= 180` LOC, adding missing `className={ADMIN_CONTROL_CLASS}` on template `<select>` from `#L364`), `` `PluginSettingsTab.tsx` `` (`<= 200` LOC), and `` `PluginCronJobsSection.tsx` `` (`<= 220` LOC) so `PluginsPanel.tsx` shrinks from `578` LOC to `<= 320` LOC (and fixes `#L572` uninstall `purgeData` checkbox to use `ADMIN_CHECKBOX_CLASS` and remove `(purge_data)` copy).

### 4. Utilities Unified Sub-Nav & Polish (`features/operations/`, `features/updates/`)

1. **[AdminToolsOutlet.tsx](../../cms/admin/src/features/operations/AdminToolsOutlet.tsx) Shared Utilities `<AdminTabs wrap>`:**
   - Define `UTILITY_TABS`: `activity` (`#/tools/activity`, `"Activity history"`), `backup` (`#/tools/backup`, `"Backup & restore"`), `search` (`#/tools/search`, `"Search index"`), `media-reconcile` (`#/tools/media-reconcile`, `"Media reconciliation"`), `health` (`#/tools/health`, `"System health"`), `updates` (`#/tools/updates`, `"Official updates"`).
   - When `UTILITY_TABS.some(t => t.id === sub)`, render `<nav aria-label={__("Utilities navigation")} className="mb-5"><AdminTabs tabs={UTILITY_TABS} activeId={sub} onChange={id => onNavigateHash(\`#/tools/\${id}\`)} ariaLabel={__("Utilities")} testId="utilities-subnav-tabs" idPrefix="utilities-nav" wrap /></nav>` directly above the active utility panel.
   - When `sub === 'redirects' || sub === '404-log'`, do **not** render the Utilities tab bar.
2. **Individual Utility Upgrades:**
   - [ActivityHistoryPage.tsx](../../cms/admin/src/features/operations/ActivityHistoryPage.tsx): adopt `<AdminPageHeader eyebrow={__("Utilities")} ... />`, debounce `q` (`300ms` via existing `useOperationsSearch(q)`), add `Reset filters` `<AdminButton>` when `q || actorType || category` is active (both in toolbar and `<AdminEmptyState>`), adopt `ADMIN_TOOLBAR_INPUT_CLASS` / `ADMIN_TOOLBAR_SELECT_CLASS`, map `item.http_status >= 500` badge tone to `'danger'` (4xx -> `'warning'`, ok -> `'success'`), and add `flex-wrap gap-2` to pagination.
   - [ReconcilePanel.tsx](../../cms/admin/src/features/operations/ReconcilePanel.tsx): adopt `<AdminPageHeader>`, compute `const hasPurgeableItems = Boolean(diagnostics && (diagnostics.purgeable_quarantine_dirs > 0 || diagnostics.purgeable_secret_blobs > 0));`, disable `Purge quarantine (≥ 7 days)` when `busy || !csrfToken || loading || !hasPurgeableItems` (with helper hint explaining `0` eligible items), format `item.lifecycle_state` via `enumLabel`, and use `<AdminSubPanel>` for metric tiles while keeping `<MediaVariantsRegenerateCard />` untouched.
   - [BackupsPanel.tsx](../../cms/admin/src/features/operations/BackupsPanel.tsx), [BackupToolsPanel.tsx](../../cms/admin/src/features/operations/BackupToolsPanel.tsx), [RestorePanel.tsx](../../cms/admin/src/features/operations/RestorePanel.tsx), [SearchIndexToolsPanel.tsx](../../cms/admin/src/features/operations/SearchIndexToolsPanel.tsx): adopt `<AdminPageHeader>` in `BackupToolsPanel` & `SearchIndexToolsPanel`, enforce `minLength={16}` + `maxLength={128}` HTML attributes and explicit length guard (`16..128` chars) in `BackupsPanel.handleCreateBackup`, render `<AdminEmptyState>` when `!loading && data && data.artifacts.length === 0`, use `ADMIN_CONTROL_CLASS` and `enumLabel(activeJob.state)`, and show an inline requirement hint when `RestorePanel`'s submit button is disabled.
   - `features/updates/*`: preserve existing `<AdminPageHeader>` on [UpdatesCenterPage.tsx#L270](../../cms/admin/src/features/updates/UpdatesCenterPage.tsx#L270) and unify its eyebrow from `'System utilities'` to `__('Utilities')`, convert [CoreUpdateNoticeCard.tsx](../../cms/admin/src/features/updates/CoreUpdateNoticeCard.tsx), [UpdatePolicyCard.tsx](../../cms/admin/src/features/updates/UpdatePolicyCard.tsx), and [PackageUpdatesList.tsx](../../cms/admin/src/features/updates/PackageUpdatesList.tsx) outer `bg-white` wrappers to `<AdminSubPanel>` (preserving `ADMIN_CHECKBOX_CLASS` on checkboxes), add `wrap` on `<AdminTabs>` in `PackageUpdatesList`, apply `ADMIN_TOOLBAR_SELECT_CLASS` in `CoreUpdateNoticeCard`, disable `Save update policy` when `draftPolicy.check_enabled === data.policy.check_enabled` + add `Discard`, and build `handleTogglePackageAutoUpdate` from `data.policy` (merging only `auto_update_packages` into `draftPolicy` without silently committing an unsaved `check_enabled` edit).

### 5. Users & Profile Streamlining (`features/users/`)

1. **[UsersPanel.tsx](../../cms/admin/src/features/users/UsersPanel.tsx) & `` `UserRowActionsMenu.tsx` `` (`<= 140` LOC):**
   - Adopt `<AdminPageHeader>`, `ADMIN_CONTROL_CLASS`, `ADMIN_TOOLBAR_INPUT_CLASS`, `ADMIN_TOOLBAR_SELECT_CLASS`, and `<AdminEmptyState>` (with `Reset filters` when active).
   - **Single Unified Responsive Table:** Remove the duplicate `.od-users-cards` block and **keep `.od-users-table`** on the unified responsive wrapper (`<div className="od-users-table w-full min-w-0 overflow-x-auto rounded-xl border border-zinc-200 bg-white"><table className="w-full min-w-[640px] border-collapse text-left text-sm">`) with **6 columns**: `Account` (`username` + `You` badge), `Email`, `Role`, `2FA`, `Created`, `Actions` (removing the internal `Version` column!).
   - **Compact Row Actions:** Render primary `<AdminButton variant="secondary" size="sm" aria-label={__("Edit account {{username}}", ...)}>Edit</AdminButton>` beside `` `<UserRowActionsMenu />` `` (`data-testid="user-actions-menu-${item.id}"` `⋯` trigger with `aria-haspopup="menu"`, `aria-expanded`, `Escape`/outside-click close) containing `Change password`, `Sessions`, `Reset 2FA` (preserving `data-testid="user-reset-2fa-button"` when `totp_enabled && id !== currentUserId`), and `Delete`.
   - **`2FA` Filter & Sort (`0` Backend Changes):** Add `twoFaFilter` (`'' | 'enabled' | 'disabled'`) and `sortBy` (`'id_asc' | 'username_asc' | 'created_desc' | 'created_asc'`) toolbar `<select>`s. When both are at default (`''` and `'id_asc'`), use standard server pagination (`listUsers(20, page * 20, { q, role })`). When either is active, `fetchAllMatchingUsers({ q, role, signal })` in [userAccountHelpers.ts](../../cms/admin/src/features/users/userAccountHelpers.ts) iterates `listUsers(100, offset, ...)` safely, applies pure `filterAndSortUsers(items, { twoFaFilter, sortBy })`, and slices client-side (`PAGE_SIZE = 20`) with accurate totals.
   - **`#/users/new` Fixes:** Unify `'Admin'` -> `'Administrator'`, add `<AdminButton type="button" variant="secondary" onClick={handleCancelNew}>Cancel</AdminButton>` (confirming if dirty, then clearing and navigating to `#/users`), and on successful `createUser`, clear fields, call `onDirtyChange?.(false)` synchronously (clearing `dirtyRef.current.users` before navigation), retain `notice` (`"Created account {{username}}."`), and set `window.location.hash = '#/users'`.
   - **Modals ([UserAccountModals.tsx](../../cms/admin/src/features/users/UserAccountModals.tsx), [UserSessionsModal.tsx](../../cms/admin/src/features/users/UserSessionsModal.tsx)):** Adopt `<ModalDialog ariaLabelledBy={titleId} ...>` + `<ModalDialogHeader titleId={titleId} title={title} busy={busy} onClose={onClose} actions={...} />`, **explicitly removing** the manual duplicate inner `<h3>` tags and manual close buttons (`UserAccountModals.tsx:28-33` including `(v{account.version})`, `UserAccountModals.tsx:103-108`, and `UserSessionsModal.tsx:107-126` moving `Revoke all sessions` into `<ModalDialogHeader actions={...} />`), confirm before closing `UserAccountModals` when edits are dirty, retain version context only in `conflict` alert, and unify `'Administrator'` (`#L51`).
2. **[UserProfilePanel.tsx](../../cms/admin/src/features/users/UserProfilePanel.tsx), [ProfileTwoFactorTab.tsx](../../cms/admin/src/features/users/ProfileTwoFactorTab.tsx), [ProfileSessionsTab.tsx](../../cms/admin/src/features/users/ProfileSessionsTab.tsx):**
   - Replace raw header in `UserProfilePanel` with `<AdminPageHeader>`, remove `Version v{profile.version}`, localize role badge with `enumLabel(profile.role)`, and adopt `ADMIN_CONTROL_CLASS`.
   - Split **Account info** (`username`, `email`, `emailCurrentPassword`) and **Password** (`currentPassword`, `newPassword`, `confirmation`) into **two independent `<form>` blocks** inside their respective `<AdminTabPanel>`s — preventing cross-tab HTML5 `required` blocking and accidental password submission while saving email/username — each with `Save` disabled when clean/invalid plus `Discard changes` (`AdminButton variant="secondary"`). Remove `" (optional)"` from the `Password` tab heading.
   - Flatten double-card nesting in `ProfileTwoFactorTab.tsx` (`bg-white` forms -> `<AdminSubPanel as="form">`), replace `<ModalDialog title={...}>` + duplicate inner `<h3>Save your 2FA recovery codes</h3>` (`#L297-304`) with `<ModalDialog ariaLabelledBy="2fa-recovery-codes-title">` + `<ModalDialogHeader titleId="2fa-recovery-codes-title" ... />`, show an inline `<AdminAlert tone="info">` explanation whenever `policyLocked` disables `"Disable 2FA"`, and add clipboard fallback + `2000ms` `"Copied!"` visual confirmation on both `"Copy key"` and `"Copy all"`.
   - Add `<AdminEmptyState>` when `items.length === 0` in `ProfileSessionsTab.tsx`.

### 6. Strict Style A Opt-In Checklist Across Non-Graduated Directories (`plugins/`, `operations/`, `updates/`, `users/`)

Per [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py), adding `AdminPageHeader`, `AdminSubPanel`, or `ModalDialogHeader` opts that individual file into full strict checking (`RAW_BUTTON_RE`, `MODAL_LITERAL_TITLE_RE`, `H_LITERAL_RE`, `CHECK_RADIO_INPUT_RE`, `SELECT_OR_TEXTAREA_RE`, `FIELDSET_RE`, `DOUBLE_SHADOW_CARD_RE`). Because `check_admin_style_a.py` scans JSX opening tags with `[^>]*`, always place `type`, `role`, and `className={...}` **before** arrow callbacks (`onChange={e => ...}` / `onClick={() => ...}`) on `<input>`, `<select>`, `<textarea>`, `<fieldset>`, and `role="menuitem"` controls:

| File | Strict Marker Added/Kept | Required Strict Style A Cleanups Verified |
| :--- | :--- | :--- |
| `features/themes/*` (all 9 files) | `AdminPageHeader` / `AdminSubPanel` | `'themes'` removed from `BASELINE_FEATURE_DIRS`; flat cards (`0` `bg-white`), `ADMIN_CHECKBOX_CLASS` (`ThemeRevisionActions`, `ThemesPanel`, `ThemeSampleImportTab`, `ThemeBlueprintImportSection`), `formatSiteDateTime` & `enumLabel` (`ThemeFunctionsSection`, `ThemeImportDryRunPreview`). |
| `PluginsPanel.tsx`, `PluginInstalledTab.tsx`, `PluginSettingsTab.tsx`, `PluginCronJobsSection.tsx`, `PluginLogsTab.tsx`, `DeclarativePluginUi.tsx`, `PluginAdminPageView.tsx` | `AdminPageHeader` / `AdminSubPanel` | Fix missing `<select className>` (`PluginsPanel.tsx:364` -> `ADMIN_CONTROL_CLASS`), fix unclassed uninstall `<input type="checkbox">` (`PluginsPanel.tsx:572` -> `ADMIN_CHECKBOX_CLASS`), keep `<AdminButton>` / `<AdminTabs wrap>` (`0` raw buttons/headings/`bg-white` shadow cards). |
| `ActivityHistoryPage.tsx`, `BackupToolsPanel.tsx`, `SearchIndexToolsPanel.tsx`, `ReconcilePanel.tsx`, `BackupsPanel.tsx`, `RestorePanel.tsx` | `AdminPageHeader` / `AdminSubPanel` | Keep `RestorePanel.tsx` `<fieldset className="... border-0 ...">` + `accent-od-accent` radios + explicit `<select className>`; use `ADMIN_TOOLBAR_*_CLASS` & `ADMIN_CONTROL_CLASS`; `0` raw buttons/literals. |
| `UpdatesCenterPage.tsx`, `CoreUpdateNoticeCard.tsx`, `UpdatePolicyCard.tsx`, `PackageUpdatesList.tsx` | `AdminPageHeader` (`L270`) / `AdminSubPanel` | Preserve `ADMIN_CHECKBOX_CLASS` on `UpdatePolicyCard.tsx:82` and `PackageUpdatesList.tsx:220`; use `ADMIN_TOOLBAR_SELECT_CLASS`; replace nested `bg-white` outer wrappers cleanly. |
| `UsersPanel.tsx`, `UserRowActionsMenu.tsx`, `UserAccountModals.tsx`, `UserSessionsModal.tsx`, `UserProfilePanel.tsx`, `ProfileTwoFactorTab.tsx` | `AdminPageHeader` / `AdminSubPanel` / `ModalDialogHeader` | Use `ADMIN_CONTROL_CLASS` / `ADMIN_TOOLBAR_*_CLASS`; `UserRowActionsMenu` items use `role="menuitem"` + `<AdminButton>` trigger; remove duplicate inner `<h3>` & close buttons (`UserAccountModals.tsx:28-33,103-108`, `UserSessionsModal.tsx:107-126`, `ProfileTwoFactorTab.tsx:303`) and switch `<ModalDialog>` to `ariaLabelledBy` (satisfying `MODAL_LITERAL_TITLE_RE`). |

---

## Re-plan if

1. Any `features/themes/` file fails strict `check_admin_style_a.py` rules during S01/S05 -> fix that `features/themes/` file before removing `'themes'` from `BASELINE_FEATURE_DIRS`.
2. Any edit in `App.tsx` exceeds the `868` LOC cap in `cms/scripts/loc-baseline.json` (projected `861 -> 864` LOC) or conflicts with an incoming `main` commit -> collapse `App.tsx` additions to a single `recordStudioOriginRoute(next)` call inside `applyAcceptedRoute` (`862/868`) rather than exceeding the ratchet.
3. Existing Chrome E2E tests (`admin_ops_ux_e2e.py` via `admin_ops_ux_journeys.py`, `auth_security_reset_2fa_sessions_e2e.py`, `studio_tailwind_and_blueprint_import_e2e.py`, `studio_ux_polish_e2e.py`, `live_editable_themes_e2e.py`) break due to moved selectors -> update the targeted selector sequence in `S05` without weakening behavioral assertions.

---

## Alternatives Considered

1. **Adding Backend `2FA`/`sort` Query Parameters to `/api/admin/users` and New `DELETE /api/admin/plugins/{id}/cron/{job_id}` Toggles — REJECTED:**
   - Wave 2 P1-C enforces `0` backend/SQL changes so backend stability and existing migrations stay untouched; bounded client-side filtering/sorting for `UsersPanel` (`2FA` & `Sort`) and strictly read-only consumption of existing `/cron` and `/jobs` endpoints deliver full UX value with zero server diff.
2. **Recording Studio Mode 1 Origin Inside `parseAdminRoute` Using `window.location.hash` — REJECTED:**
   - Verified `App.tsx:226-238` calls `parseAdminRoute(destination)` speculatively inside `mayLeave` before confirmation, when a `popstate` Back navigation has already mutated `window.location.hash` and stamped `HISTORY_INDEX`. Calling pure `recordStudioOriginRoute(next)` strictly inside `applyAcceptedRoute` (post-`mayLeave` and post-alias normalization) eliminates cancelled-Back overwrites, records alias targets accurately, and avoids `localStorage`/`sessionStorage` (`features/README.md`).
3. **Graduating `plugins/`, `operations/`, and `users/` Immediately from `BASELINE_FEATURE_DIRS` in `check_admin_style_a.py` — REJECTED:**
   - Those directories contain sibling files owned by concurrent P1-B (`OAuthAuthorizePage.tsx`) and deferred P2 (`ManualRedirectsPanel.tsx`, `NotFoundLogPanel.tsx`, `AuthSecurityPolicyCard.tsx`, `PluginCodeEditor.tsx`). Graduating `'themes'` completely while opting all P1-C modified files into strict mode via `AdminPageHeader` / `AdminSubPanel` / `ModalDialogHeader` achieves 100% strict enforcement on our diff with zero out-of-scope churn.

---

## Non-Functional Requirements

- **Security & Data Safety:** Defaulting `deleteFiles` to `false` inside `<ConfirmDialog>` eliminates accidental theme folder erasure on disk. Read-only `Cron`/`Jobs` panels issue only `GET` requests. No `localStorage` or `sessionStorage` is used. `401` and `412` error handlers keep unsaved forms/drafts intact (`UsersPanel`, `UserProfilePanel`, `PluginsPanel`, `OwnerOptionsForm`, `ThemeOptionsForm`).
- **Responsive Layout & Style A:** Zero horizontal overflow (`scrollWidth <= innerWidth`) across Desktop `1440×900` and Mobile `390×844`; all `<AdminTabs>` on multi-tab workspaces (`Themes`, `Plugins`, `Utilities`, `Updates`, `Profile`) use `wrap`; tables use `<div className="overflow-x-auto ..."><table className="w-full min-w-[640px] ...">`; zero nested `bg-white` / `bg-blue-50/25` cards inside `.od-admin-card`.
- **Localization & File Size Budgets:** 100% user-facing copy wrapped in `__()`, `_n()`, `_x()`, timestamps formatted via `formatSiteDateTime`, enums mapped via `enumLabel` (`node cms/scripts/check-i18n.mjs --strict` passes `0` errors). All created/modified `.ts`/`.tsx` files remain `<= 600` LOC (`App.tsx <= 868` LOC; `StudioWorkspace.tsx` remains `<= 1394` LOC).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Planned Symbols |
| :--- | :--- | :--- |
| `cms/admin/src/shell/router.ts` | Modify | Keep `parseAdminRoute` pure; parse optional `?tab=installed\|options\|import` on `#/appearance/themes` (`...(tab ? { tab } : {})` only when present); export `isStudioReturnOriginRoute`, `recordStudioOriginRoute`, `getStudioMode1ReturnHash`, `resetStudioMode1ReturnHashForTests`. |
| `cms/admin/src/App.tsx` | Modify | Import `recordStudioOriginRoute`, invoke inside `applyAcceptedRoute(hash)` (`L219`), and pass `initialTab={route.tab}` to `<ThemesPanel>` (`L668`) (`<= 864/868` LOC). |
| `cms/admin/src/features/revisions/useStudioMode2Actions.ts` | Modify | Update Mode 1 `handleExit` (`L329-333`) to navigate to `getStudioMode1ReturnHash('#/appearance/themes')` instead of `#/dashboard`. |
| `cms/admin/src/features/shared/OwnerOptionsForm.tsx` | Modify | Add `embedded?: boolean`, `hideVersionBadge?: boolean`, `onDiscard?: () => void`; disable clean `Save settings` and render `Discard changes` (`<= 260` LOC). |
| `cms/admin/src/features/themes/ThemeRevisionActions.tsx` | Modify | Default `deleteFiles` to `false`; reset on open/close; move disk-deletion opt-in checkbox (`ADMIN_CHECKBOX_CLASS`) + red `<AdminAlert tone="error">` inside `<ConfirmDialog>` preserving Storage Format 2 guard. |
| `cms/admin/src/features/themes/ThemeFunctionsSection.tsx` | Modify | Switch `<OwnerOptionsForm>` to `embedded hideVersionBadge onDiscard`; replace raw `(${action.required_role})` (`#L148`) with `<AdminBadge>` + `enumLabel`; format `#L169` timestamps with `formatSiteDateTime` and `enumLabel(log.level)` (`<= 200` LOC). |
| `cms/admin/src/features/themes/ThemeBlueprintImportSection.tsx` | Modify | Flatten `#L296` nested `bg-white` dry-run box to `bg-zinc-50/70` (`0` nested white cards, preserving `onBlueprintApplied` & testids, `<= 420` LOC). |
| `cms/admin/src/features/themes/ThemeImportDryRunPreview.tsx` | Modify | Localize `item.resource_kind` (`pages`/`menus`/`media`/`settings`) with Style A table border. |
| `cms/admin/src/features/themes/ThemeOptionsForm.tsx` | Create | Active theme `theme.json` options editor (`getThemeOptions`, `saveThemeOptions`, `#/studio/options/theme` shortcut, `OwnerOptionsForm embedded`, `Discard changes`, `<= 220` LOC). |
| `cms/admin/src/features/themes/InstalledThemesTab.tsx` | Create | Flat `<AdminSubPanel>` theme cards, direct per-card `Activate` / `Customize` / `Theme Code`, `<AdminEmptyState>` (`<= 260` LOC). |
| `cms/admin/src/features/themes/ThemeOptionsAndFunctionsTab.tsx` | Create | Combined `Theme Options & Functions` tab composing `ThemeOptionsForm` + `ThemeFunctionsSection` + unified `<AdminEmptyState>` (`<= 220` LOC). |
| `cms/admin/src/features/themes/ThemeSampleImportTab.tsx` | Create | Selective sample import (`ADMIN_CHECKBOX_CLASS`, localized groups, flat preview) + `ThemeBlueprintImportSection` tab container (`<= 220` LOC). |
| `cms/admin/src/features/themes/ThemesPanel.tsx` | Modify | `<AdminPageHeader>` + `<AdminTabs wrap>` shell (`installed` · `options` · `import`, `initialTab`) + ZIP install mode preserving `onBlueprintApplied` and `?tab=import` blueprint link (`<= 240` LOC). |
| `cms/admin/src/api/plugins.ts` | Modify | Export typed `PluginCronRunRecord`, `PluginJobRecord`, `getPluginCronRuns`, `getPluginJobs` matching backend `storage/plugin/{cron,jobs}.rs` DTOs. |
| `cms/admin/src/features/plugins/InstalledPluginCard.tsx` | Modify | Flatten nested `bg-white` permissions box, add `Scheduled cron` capability badge (`plugin.permissions?.cron`), keep existing `data-testid`/`aria-label`. |
| `cms/admin/src/features/plugins/PluginDeveloperConsole.tsx` | Modify | Adopt `ADMIN_TOOLBAR_SELECT_CLASS`, `ADMIN_CONTROL_CLASS`, and `<AdminAlert tone="warning">` disabled-plugin banner. |
| `cms/admin/src/features/plugins/PluginCronJobsSection.tsx` | Create | Read-only Scheduled Cron & Background Jobs panel consuming `plugin.permissions?.cron` + `getPluginCronRuns` / `getPluginJobs` (`<= 220` LOC). |
| `cms/admin/src/features/plugins/PluginLogsTab.tsx` | Modify | Replace dashed boxes & nested `bg-white` cards with `<AdminEmptyState>` + flat rows, format `created_at` with `formatSiteDateTime`, add log level filter, mount `PluginCronJobsSection` (`<= 220` LOC). |
| `cms/admin/src/features/plugins/PluginInstalledTab.tsx` | Create | Extracted Installed plugins grid, `<AdminEmptyState>`, and Style A `New Plugin` form (`ADMIN_CONTROL_CLASS` on `#L364` select, `<= 180` LOC). |
| `cms/admin/src/features/plugins/PluginSettingsTab.tsx` | Create | Extracted Plugin settings tab synced to `selectedPluginId` with dirty-switch confirm, `<AdminEmptyState>` for empty schemas, and `OwnerOptionsForm embedded` (`<= 200` LOC). |
| `cms/admin/src/features/plugins/PluginsPanel.tsx` | Modify | `<AdminPageHeader>`, separate `notice` (`success`) vs `actionError` (`error`), gate `Developer Console (JSON)` behind `"Developer tools"` toggle, sync `selectedPluginId` across tabs, localize uninstall dialog & `ADMIN_CHECKBOX_CLASS` (`#L572`) (`<= 320` LOC). |
| `cms/admin/src/features/plugins/DeclarativePluginUi.tsx` | Modify | Add `embedded?: boolean` to hide redundant heading inside `PluginAdminPageView`, flatten nested `bg-white` via `<AdminSubPanel>`, add `wrap` to `<AdminTabs>`. |
| `cms/admin/src/features/plugins/PluginAdminPageView.tsx` | Modify | Adopt `<AdminPageHeader>` and pass `embedded` to `<DeclarativePluginUi>`. |
| `cms/admin/src/features/operations/AdminToolsOutlet.tsx` | Modify | Render shared `<AdminTabs wrap>` top sub-navigation across all 6 Utilities routes (`activity`, `backup`, `search`, `media-reconcile`, `health`, `updates`). |
| `cms/admin/src/features/operations/ActivityHistoryPage.tsx` | Modify | `<AdminPageHeader>`, `300ms` search debounce (`useOperationsSearch`), `Reset filters` (toolbar + `<AdminEmptyState>`), `ADMIN_TOOLBAR_*_CLASS`, `danger` badge on `>= 500`, `flex-wrap` pagination. |
| `cms/admin/src/features/operations/ReconcilePanel.tsx` | Modify | `<AdminPageHeader>`, disable `Purge quarantine` when eligible counts are `0`, `enumLabel` on `lifecycle_state`, `<AdminSubPanel>` summary cards. |
| `cms/admin/src/features/operations/BackupToolsPanel.tsx` | Modify | `<AdminPageHeader>` with consistent `Utilities` eyebrow. |
| `cms/admin/src/features/operations/BackupsPanel.tsx` | Modify | Enforce `minLength={16}`/`maxLength={128}` HTML + submit validation, `<AdminEmptyState>` for 0 backups, `ADMIN_CONTROL_CLASS`, `enumLabel(activeJob.state)`. |
| `cms/admin/src/features/operations/RestorePanel.tsx` | Modify | Adopt `ADMIN_CONTROL_CLASS` and explicit disabled-button requirement hint. |
| `cms/admin/src/features/operations/SearchIndexToolsPanel.tsx` | Modify | `<AdminPageHeader>`, `<AdminSubPanel>`, consistent `Utilities` eyebrow. |
| `cms/admin/src/features/updates/{UpdatesCenterPage.tsx,CoreUpdateNoticeCard.tsx,UpdatePolicyCard.tsx,PackageUpdatesList.tsx}` | Modify | Unify `Utilities` eyebrow (`UpdatesCenterPage.tsx:271`), replace nested `bg-white` cards with `<AdminSubPanel>`, preserve `ADMIN_CHECKBOX_CLASS`, add `wrap` to `PackageUpdatesList` `<AdminTabs>`, isolate policy dirty state (`Save` disabled when clean + `Discard`). |
| `cms/admin/src/features/users/userAccountHelpers.ts` | Modify | Add pure `filterAndSortUsers` and bounded `fetchAllMatchingUsers` helpers (`0` backend changes). |
| `cms/admin/src/features/users/UserRowActionsMenu.tsx` | Create | Accessible `⋯` popover menu (`data-testid="user-actions-menu-${id}"`) for secondary actions (`Change password`, `Sessions`, `Reset 2FA` keeping `user-reset-2fa-button`, `Delete`, `<= 140` LOC). |
| `cms/admin/src/features/users/UsersPanel.tsx` | Modify | `<AdminPageHeader>`, single `.od-users-table` responsive table (no `.od-users-cards` duplicate DOM, no `Version` column), `Edit` + `UserRowActionsMenu`, `2FA` filter + `Sort`, `<AdminEmptyState>`, `Cancel` + `#/users` redirect on `#/users/new`, `'Administrator'` label (`<= 420` LOC). |
| `cms/admin/src/features/users/UserAccountModals.tsx` | Modify | Adopt `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (removing manual `#L28-33,103-108` `<h3>` + close buttons and `(vN)`), dirty-close confirmation, `'Administrator'` label (`#L51`). |
| `cms/admin/src/features/users/UserSessionsModal.tsx` | Modify | Adopt `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader actions={...} />`, removing manual `#L107-126` `<h3>Sessions: ...</h3>` & `Close` button. |
| `cms/admin/src/features/users/UserProfilePanel.tsx` | Modify | `<AdminPageHeader>`, remove `Version vN`, `enumLabel(profile.role)`, `ADMIN_CONTROL_CLASS`, split `Account info` & `Password` `<form>` blocks, clean-disabled `Save` + `Discard changes`. |
| `cms/admin/src/features/users/ProfileTwoFactorTab.tsx` | Modify | Flatten forms with `<AdminSubPanel>`, policy-lock notice, `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (removing `#L303` duplicate `<h3>`), `"Copied!"` 2s feedback + fallback clipboard helper. |
| `cms/admin/src/features/users/ProfileSessionsTab.tsx` | Modify | Use `<AdminEmptyState>` when no active sessions exist. |
| `cms/scripts/check_admin_style_a.py` | Modify | Graduate `'themes'` from `BASELINE_FEATURE_DIRS`. |
| `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json` | Modify | Translate all new strings (`__()`, `_n()`, `_x()`) and reconcile inventory hashes/consumers (`check-i18n.mjs --strict` `0` failures). |
| `cms/admin/scripts/{test-admin-navigation.mjs,test-themes-plugins-ops-users.mjs}` | Modify / Create | Node `--test` + `esbuild` regressions (`0` new npm deps) for Studio Mode 1 return hash/fallback/cancelled-`popstate`/alias, `deleteFiles=false`, plugin alerts/cron helpers, user 2FA filter/sort, backup length validation, and reconcile purge eligibility. |
| `cms/scripts/{studio_tailwind_and_blueprint_import_e2e.py,studio_ux_polish_e2e.py,admin_ops_ux_journeys.py,auth_security_reset_2fa_sessions_e2e.py,themes_plugins_safety_and_utilities_e2e.py}` | Modify / Create | Update `Sample & Blueprint Import` tab selection (`studio_tailwind_and_blueprint_import_e2e.py:215-217`, `studio_ux_polish_e2e.py:86`) and `UserRowActionsMenu` clicks (`admin_ops_ux_journeys.py:89` imported by `admin_ops_ux_e2e.py`, `auth_security_reset_2fa_sessions_e2e.py:258-259`); add full Desktop (`1440×900`) & Mobile (`390×844`) Playwright suite via `managed_playwright`. |

### Slice S01: Themes Safety, Style A Tabs & Studio Mode 1 Exit Return Path

- **Dependencies:** Owner spec approval (`Status: Approved`); `0` migrations / `0` backend changes; baseline synced with `PR #720` (`5aad10c9`).
- **File Ownership:**
  - `cms/admin/src/shell/router.ts`
  - `cms/admin/src/App.tsx` *(3 lines max: `recordStudioOriginRoute` in `applyAcceptedRoute` + `initialTab={route.tab}` on `<ThemesPanel>`, staying `<= 864/868` LOC)*
  - `cms/admin/src/features/revisions/useStudioMode2Actions.ts`
  - `cms/admin/src/features/shared/OwnerOptionsForm.tsx`
  - `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeRevisionActions.tsx,ThemeFunctionsSection.tsx,ThemeBlueprintImportSection.tsx,ThemeImportDryRunPreview.tsx,ThemeOptionsForm.tsx,InstalledThemesTab.tsx,ThemeOptionsAndFunctionsTab.tsx,ThemeSampleImportTab.tsx}`
- **Acceptance Criteria:**
  - `ThemeRevisionActions` defaults `deleteFiles` to `false`, resets on open/cancel, and places the folder-delete opt-in checkbox (`ADMIN_CHECKBOX_CLASS`) + explicit red `<AdminAlert tone="error">` warning inside `<ConfirmDialog>` (keeping Storage Format 2 `install_generation` behavior intact).
  - `ThemesPanel` wraps with `<AdminPageHeader>`, `<AdminTabs wrap>` (`Installed Themes` · `Theme Options & Functions` · `Sample & Blueprint Import`, supporting `?tab=`), flat `<AdminSubPanel>` cards (`0` nested `bg-white` or `bg-blue-50/25` across `InstalledThemesTab`, `ThemeFunctionsSection`, `ThemeSampleImportTab`, `ThemeBlueprintImportSection`), direct per-theme `Activate` / `Customize` / `Theme Code` controls, `ThemeOptionsForm`, `formatSiteDateTime` + `enumLabel` in `ThemeFunctionsSection`, localized sample labels, and preserved `onBlueprintApplied` + install-notice blueprint link (`<= 600` LOC per file, every file in `features/themes/` strict-Style-A clean).
  - `OwnerOptionsForm` supports `embedded`, `hideVersionBadge`, clean-disabled `Save settings`, and `Discard changes`.
  - Studio Mode 1 `Exit` (`useStudioMode2Actions.ts`) navigates to `getStudioMode1ReturnHash('#/appearance/themes')`, where `App.tsx:applyAcceptedRoute` calls pure `recordStudioOriginRoute(next)` strictly post-`mayLeave` / post-redirect (so cancelled dirty `popstate` Back never overwrites origin and aliases record canonical targets), keeping `StudioWorkspace.tsx` untouched (`<= 1394` LOC).
  - `npm --prefix cms/admin run typecheck` passes cleanly.
- **Rollback:** Revert the Slice S01 commit; zero stored data or schema changes exist.

### Slice S02: Plugins UX, Developer Disclosure, Synced Selection & Read-Only Jobs/Cron

- **Dependencies:** Slice S01 (`OwnerOptionsForm.tsx` updated with `embedded`, `hideVersionBadge`, and `onDiscard`).
- **File Ownership:**
  - `cms/admin/src/api/plugins.ts`
  - `cms/admin/src/features/plugins/{PluginsPanel.tsx,InstalledPluginCard.tsx,PluginDeveloperConsole.tsx,PluginLogsTab.tsx,DeclarativePluginUi.tsx,PluginAdminPageView.tsx,PluginInstalledTab.tsx,PluginSettingsTab.tsx,PluginCronJobsSection.tsx}`
- **Acceptance Criteria:**
  - `PluginsPanel` renders success notices with `<AdminAlert tone="success">` and errors with `<AdminAlert tone="error">`.
  - `Developer Console (JSON)` is removed from primary `<AdminTabs wrap>` and revealed only when `"Developer tools"` disclosure is toggled open.
  - Selected plugin state (`selectedPluginId`) stays synchronized across `Installed`, `Plugin settings`, `Workspace`, and `Logs & Jobs` with dirty confirmation on switch and clean `<AdminEmptyState>` when a plugin lacks settings.
  - `InstalledPluginCard` shows `Scheduled cron` capability badge (`plugin.permissions?.cron`) without nested `bg-white` cards, and `PluginCronJobsSection` renders strictly read-only Scheduled Cron & Background Jobs status (`getPluginCronRuns` / `getPluginJobs` + `formatSiteDateTime` + `enumLabel`, zero mutation controls).
  - `PluginLogsTab` uses `formatSiteDateTime`, level filter, `<AdminEmptyState>`, and flat rows; `DeclarativePluginUi` + `PluginAdminPageView` flatten nested `bg-white` and eliminate duplicate headings; all strict-opted plugin files satisfy `check_admin_style_a.py` (`ADMIN_CONTROL_CLASS` on template `<select>`, `ADMIN_CHECKBOX_CLASS` on uninstall `purgeData`, `<= 600` LOC per file).
  - `npm --prefix cms/admin run typecheck` passes cleanly.
- **Rollback:** Revert the Slice S02 commit.

### Slice S03: Utilities Unified Sub-Nav, Controls Polish & Updates Style A

- **Dependencies:** Slice S01 (independent of `features/themes/`, grouped sequentially after S02).
- **File Ownership:**
  - `cms/admin/src/features/operations/{AdminToolsOutlet.tsx,ActivityHistoryPage.tsx,BackupToolsPanel.tsx,BackupsPanel.tsx,RestorePanel.tsx,SearchIndexToolsPanel.tsx,ReconcilePanel.tsx}`
  - `cms/admin/src/features/updates/{UpdatesCenterPage.tsx,CoreUpdateNoticeCard.tsx,UpdatePolicyCard.tsx,PackageUpdatesList.tsx}`
- **Acceptance Criteria:**
  - `AdminToolsOutlet` renders shared `<AdminTabs wrap>` across the 6 Utilities routes (`activity`, `backup`, `search`, `media-reconcile`, `health`, `updates`) and omits it on `redirects`/`404-log`.
  - `ActivityHistoryPage` debounces search (`300ms`), adds `Reset filters` in toolbar + `<AdminEmptyState>`, and maps HTTP `>= 500` to `danger`.
  - `ReconcilePanel` disables `Purge quarantine (≥ 7 days)` when eligible counts are `0` and maps `lifecycle_state` via `enumLabel` (leaving `MediaVariantsRegenerateCard.tsx` untouched).
  - `BackupsPanel` validates `16–128` char passphrases (`minLength={16}`/`maxLength={128}` + submit check) and renders `<AdminEmptyState>` when 0 artifacts exist.
  - `UpdatesCenterPage` & `features/updates/*` unify `Utilities` eyebrow (`#L271`), replace nested `bg-white` cards with `<AdminSubPanel>`, preserve `ADMIN_CHECKBOX_CLASS`, add `wrap` to `PackageUpdatesList` tabs, and isolate policy dirty state (`<= 600` LOC per file).
  - `npm --prefix cms/admin run typecheck` passes cleanly.
- **Rollback:** Revert the Slice S03 commit.

### Slice S04: Users & Profile Streamlining (`UsersPanel`, Modals, `UserProfilePanel`, `ProfileTwoFactorTab`, `ProfileSessionsTab`)

- **Dependencies:** Slice S03.
- **File Ownership:**
  - `cms/admin/src/features/users/{userAccountHelpers.ts,UserRowActionsMenu.tsx,UsersPanel.tsx,UserAccountModals.tsx,UserSessionsModal.tsx,UserProfilePanel.tsx,ProfileTwoFactorTab.tsx,ProfileSessionsTab.tsx}`
- **Acceptance Criteria:**
  - `UsersPanel` renders one unified `.od-users-table` responsive Style A table (removing `.od-users-cards` duplicate DOM and `Version` column) with primary `Edit` + `UserRowActionsMenu` (`data-testid="user-actions-menu-${id}"`), client-side `2FA` filter & `Sort`, `<AdminEmptyState>`, and `Cancel` + `#/users` redirect (retaining creation notice) + `'Administrator'` label on `#/users/new`.
  - `UserAccountModals` & `UserSessionsModal` adopt `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (removing duplicate inner `<h3>` & close buttons and `(vN)`), dirty-close confirm, and `'Administrator'` role label.
  - `UserProfilePanel` removes `Version vN`, translates `{profile.role}` via `enumLabel`, isolates `Account info` and `Password` `<form>` scopes cleanly, disables `Save` when clean, and adds `Discard changes`.
  - `ProfileTwoFactorTab` & `ProfileSessionsTab` flatten nested `bg-white` cards via `<AdminSubPanel>`, explain policy-locked 2FA disablement, adopt `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>` (removing `#L303` duplicate `<h3>`) in recovery codes modal, show `"Copied!"` feedback on secret & recovery copies, and use `<AdminEmptyState>` (`<= 600` LOC per file).
  - `npm --prefix cms/admin run typecheck` passes cleanly.
- **Rollback:** Revert the Slice S04 commit.

### Slice S05: Style A Graduation, L10n Inventory Sync, Unit Tests (`node --test`) & Chrome Playwright E2E

- **Dependencies:** Slices S01–S04.
- **File Ownership:**
  - `cms/scripts/check_admin_style_a.py`
  - `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`
  - `cms/admin/scripts/{test-admin-navigation.mjs,test-themes-plugins-ops-users.mjs}`
  - `cms/scripts/{studio_tailwind_and_blueprint_import_e2e.py,studio_ux_polish_e2e.py,admin_ops_ux_journeys.py,auth_security_reset_2fa_sessions_e2e.py,themes_plugins_safety_and_utilities_e2e.py}`
- **Acceptance Criteria:**
  - `'themes'` is removed from `BASELINE_FEATURE_DIRS` in `check_admin_style_a.py`, and `python cms/scripts/check_admin_style_a.py` + `--self-test` pass `100%` (including strict checks on all modified files in `plugins/`, `operations/`, `updates/`, `users/`).
  - `node cms/scripts/check-i18n.mjs --strict` passes with `0` failures after updating `opendash.pot`, `vi.po`, and `check-i18n-inventory.json`.
  - `npm --prefix cms/admin run test:nav` (including Studio Mode 1 origin tracking, alias normalization, direct-boot fallback, and cancelled-`popstate` safety) and `node --test cms/admin/scripts/test-themes-plugins-ops-users.mjs` pass `100%`.
  - `studio_tailwind_and_blueprint_import_e2e.py` (using `#/appearance/themes?tab=import` or clicking `themes-workspace-tab-import`), `studio_ux_polish_e2e.py` (clicking `themes-workspace-tab-import` after checking theme cards before `"Preview (dry run)"`), `admin_ops_ux_e2e.py` (via `admin_ops_ux_journeys.py` opening row actions menu at `#L89` while keeping `#L82` `Edit account`, `#L132` `"Plugin settings: ..."`, `#L144` `"Workspace"`), `auth_security_reset_2fa_sessions_e2e.py` (opening `UserRowActionsMenu` before `#L258-259` `user-reset-2fa-button`), `live_editable_themes_e2e.py`, `official_update_center_e2e.py`, and new `themes_plugins_safety_and_utilities_e2e.py` (using `managed_playwright`) pass against the built worktree binary across `1440×900` and `390×844` with zero horizontal overflow (`scrollWidth <= innerWidth`), zero console/page errors, and zero CSP errors.
- **Rollback:** Revert the Slice S05 commit.

### Verification Plan

> **Note on Admin Unit Test Runner:** OpenDash Admin (`cms/admin/package.json`) uses Node's built-in **`node --test` + `esbuild`** (`0` new npm dependencies) rather than `vitest`, matching `test-admin-navigation.mjs`, `test-studio-ux.mjs`, and `pluginWidgets.test.mjs`.

1. **Between Intermediate Slices (`S01`–`S04`, Tier 0 only — no full build/test):**
   - `python cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck`
2. **Single Final Feature Verification Batch (after `S05` + single `git fetch origin main && git merge origin/main` sync):**
   - `python cms/scripts/check-tier1-fast.py` *(runs `check-standards.py`, `check_admin_style_a.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`, and script `--self-test` suites)*
   - `python cms/scripts/check_admin_style_a.py --self-test`
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run build`
   - `npm --prefix cms/admin run test:nav`
   - `node --test cms/admin/scripts/test-themes-plugins-ops-users.mjs`
   - `node --test cms/admin/src/features/plugins/pluginWidgets.test.mjs cms/admin/src/features/shared/settingsDraft.test.mjs`
   - `python cms/scripts/run-tests.py --changed --runner nextest`
3. **Browser Acceptance (Playwright Chrome E2E on isolated disposable site + built worktree binary `cargo build --manifest-path cms/Cargo.toml --bin opendash`):**
   - `python cms/scripts/themes_plugins_safety_and_utilities_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>` *(Desktop `1440×900` + Mobile `390×844` across all 4 UX pillars)*
   - `python cms/scripts/admin_ops_ux_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>` *(runs updated `admin_ops_ux_journeys.py`)*
   - `python cms/scripts/auth_security_reset_2fa_sessions_e2e.py --binary <built-opendash>`
   - `python cms/scripts/official_update_center_e2e.py`
   - `python cms/scripts/live_editable_themes_e2e.py --binary <built-opendash>`
   - `python cms/scripts/studio_ux_polish_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python cms/scripts/studio_tailwind_and_blueprint_import_e2e.py --binary <built-opendash> --artifact-dir <temp-dir> --fallback-fixture` *(verifying `?tab=import` / tab-switched Blueprint import after Themes tab refactor)*
   - Compact `/egm-drift-report` on `feat/themes-plugins-safety-and-utilities` and `git diff --check`.
4. **Tier 2 (`--release`):** Deferred to batched release verification per `AGENTS.md`.
