# Shell Navigation, Dashboard, Media Library & Contact UX Overhaul (`shell-dashboard-media-contact`)

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt cả 3 spec Wave 2 P1", 2026-12-07)
- **Goldfish Review:** 2 rounds (external `@verifier-3` Goldfish review · 0 Blocker / 0 Major remaining · 2026-12-07) (report *(lịch sử trong Git)*)
- **Author:** Nova / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `74cf4dae`
- **Migrations:** None (`0` SQL changes)
- **Dependencies:** None (`0` new npm packages or Rust crates)
- **Feature Branch:** `feat/shell-dashboard-media-contact`
- **Related Contracts & Specs:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md) · [Core Foundation](../contracts/CORE_FOUNDATION.md) · [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md) · [Admin Navigation & Edit Screen](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) · [Patterns Inline Editor](patterns-inline-editor.md)

---

## Overview

Wave 2 P1-B upgrades the four primary operational surfaces of OpenDash React Admin — **Shell & Auth/OAuth**, **Dashboard**, **Media Library & Picker**, and **Contact Forms & Inbox** — with **0 Backend/SQL changes** and **0 new external dependencies**. Every targeted screen relies solely on existing HTTP endpoints and shared `cms/admin/src/components/` primitives while keeping every new and edited `.ts`/`.tsx` file `<= 600` LOC (strictly modularizing [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx), currently at `600/600` LOC), graduating `dashboard` and `media` out of `BASELINE_FEATURE_DIRS` in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py), and opting all modified `contact` panels into strict Style A checks via `STRICT_OPT_IN_MARKERS`.

1. **Shell Navigation, Command Palette, Mobile Topbar, Activity Bell, Auth & OAuth Consent:**
   - Extract `AdminCommandPalette.tsx` (`Cmd/Ctrl+K` + topbar trigger button) searching role-filtered sidebar routes, CPT lists & `+ New <Type>`, Options Pages, Plugin Pages, Settings tabs, and Utilities tools.
   - Extract `AdminBreadcrumbs.tsx` (`<nav aria-label="Breadcrumb">`), fix the topbar `pageTitle` fallback bug where top-level `options-page` / `plugin-page` routes (`route.sub === 'view'`) display `"Options page"`, and distinguish `#/contact` (`Contact forms`) vs `#/contact/inbox` (`Contact inbox`).
   - Preserve user-expanded sidebar groups across route changes instead of overwriting `expandedMenus`, remove dead `"Coming soon"` menu branches, compact mobile topbar account/sign-out controls via `AdminTopbarAccountMenu.tsx` (`<= 390px` zero wrapping collisions), and raise mobile touch targets (`>= 36–44px`).
   - Extract `AdminUnsavedPopover.tsx` + `AdminShellContext.tsx` to make the `● Unsaved changes` pill interactive with `Jump to` and scoped `Discard` actions around existing dirty navigation without modifying `App.tsx`, `useAdminDirtyNavigation.ts`, or `401` draft retention.
   - Fix [ActivityBellButton.tsx](../../cms/admin/src/shell/ActivityBellButton.tsx) mobile popover positioning, mark individual clicked items read without clearing all 20 items, and require an explicit `Mark all read` button.
   - Polish [AuthPanel.tsx](../../cms/admin/src/shell/AuthPanel.tsx) (`Show/Hide password` Style A control, `Set up admin (first time)` promoted to primary submit when `setupRequired === true`, login error banner positioned above actions) and [OAuthAuthorizePage.tsx](../../cms/admin/src/features/users/OAuthAuthorizePage.tsx) (Style A alerts/canvas, brand header, breakable origin, human-readable scope descriptions).
2. **Dashboard (`#/dashboard`):**
   - Extract `DashboardRecentEntriesCard.tsx` to render the already-returned `dashboard.recent_entries` payload (`formatSiteDateTime`, status `AdminBadge`, direct edit links via `singleEditHashForEntry`).
   - Extract `DashboardQuickDraftCard.tsx` (`Title` + `Notes/Content` + draft-capable Content Type selector calling `createEntryComposite` with `expected_schema_token` and `auto_unique_slug: true`).
   - Gate `"Open Studio"` quick action behind `isAdmin` (hiding the `403` trap from `editor`), consolidate the duplicate CPT grids across [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx) and [DashboardWidgets.tsx](../../cms/admin/src/features/dashboard/DashboardWidgets.tsx) into one unified CPT overview with `+ New`, promote unread contact / 404 counters for admins, and keep `DashboardWidgets` mounted (`aria-busy`) during `Refresh`.
3. **Media Library & `MediaPicker` (`#/media`):**
   - Open the native file picker directly on `+ Upload files` (removing the redundant pre-picker `ConfirmDialog`), add a visible drag-and-drop highlight via drag-depth tracking, keep the grid mounted (`aria-busy`) across search/filter/page transitions, and separate **bulk-checked** card tinting from the **currently inspected** detail card accent ring.
   - Upgrade [MediaDetailsDrawer.tsx](../../cms/admin/src/features/media/MediaDetailsDrawer.tsx) and [MediaDetailsPanel.tsx](../../cms/admin/src/features/media/MediaDetailsPanel.tsx) (`ModalDialogHeader`, `ADMIN_CONTROL_CLASS`, disabled `Save metadata` when clean + `Discard changes` + dialog-scoped `Ctrl/Cmd+S`, localized `source_kind`/`phase` labels, clickable delete-conflict links).
   - Fix [MediaPicker.tsx](../../cms/admin/src/features/media/MediaPicker.tsx) (`"Uploaded 0 media files."` false-green notice, `"Search this page"` -> `"Search media library"`, banned `bg-zinc-900` / `bg-slate-950/55` / `bg-blue-50/70`, `<ModalDialog>` + `<ModalDialogHeader>`, `<AdminTabs>` filter, double-click apply in `image` mode, `Select all` / `Clear selection` / order badges in `gallery` mode, inspectable preview in `browse` mode) without touching `MediaVariantsRegenerateCard.tsx`.
4. **Contact Forms & Inbox (`#/contact`, `#/contact/inbox`):**
   - Guard form switching and `+ New form` in [ContactPanel.tsx](../../cms/admin/src/features/contact/ContactPanel.tsx) with `useAdminConfirm` when form schema or Google Sheets config is dirty; add `Discard changes`, `409`/`412` form rebase/reload recovery, `uniqueFieldKey` on field add, distinct Step 1 (`Forms`) vs Step 2 (`Google Sheets`) framing, and accurate initial `Inbox` unread badge fetch on mount.
   - Reorder `Label` before `Key` and organize advanced inputs cleanly in [ContactFieldRowEditor.tsx](../../cms/admin/src/features/contact/ContactFieldRowEditor.tsx); flatten [ContactFormSheetPanel.tsx](../../cms/admin/src/features/contact/ContactFormSheetPanel.tsx) to Style A `AdminSubPanel` + `Discard changes`.
   - Extract `ContactMessageDrawer.tsx` to render [ContactMessageDetails.tsx](../../cms/admin/src/features/contact/ContactMessageDetails.tsx) in a sticky right-hand split pane (`>= lg`) and a `<ModalDialog>` (`< lg`), update triage state in-place on auto-`read` to eliminate vanishing rows and checkbox loss, hide empty tables behind `AdminEmptyState`, and format `sheet_sync_state` (`enumLabel`), timestamps (`formatSiteDateTime`), and boolean values (`Yes` / `No`).

---

## The Problem

Code inspection against post-P0 `main` (`74cf4dae`) confirms concrete UX regressions, RBAC leaks, and Style A compliance gaps across all four areas:

| Area | Verified Location | Concrete Gap |
| :--- | :--- | :--- |
| **Shell & Navigation** | [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx#L156-L495), [AdminShellMenu.tsx](../../cms/admin/src/shell/AdminShellMenu.tsx#L379-L384) | No `Cmd/Ctrl+K` quick-jump palette; `expandedMenus` resets all user-opened groups on route change (`#L156-158, #L346`); dead `"Coming soon"` branch (`#L326-335, #L388-389`); `24×24px` (`h-6 w-6`) chevron touch targets (`#L359`); plain-text non-clickable breadcrumb `<p>` (`#L456`); `getAdminSubLabel('view')` overwrites top-level plugin/options page titles with `"Options page"` (`#L240-242`); `#/contact` and `#/contact/inbox` share identical label `"Contact"`; `AdminShell.tsx` sits at `600/600` LOC; `● Unsaved changes` pill is non-interactive (`#L487`); mobile `< 720px` topbar wraps `Sign out` beside title (`AuthPanel.tsx#L167-175`); `#/media/upload` ignores `route.sub` (`MediaRoute.tsx#L15-16`). |
| **Activity Bell** | [ActivityBellButton.tsx](../../cms/admin/src/shell/ActivityBellButton.tsx#L102-L201) | Mobile popover `fixed inset-x-3 top-16` collides with wrapped topbar; raw `<button>` tags (`#L115, #L151`); `aria-label` omits unread count; clicking one item or `View all` calls `markAllRead()` clearing all 20 items (`#L164, #L201`) while only 8 are displayed (`#L182`). |
| **Auth & OAuth Consent** | [AuthPanel.tsx](../../cms/admin/src/shell/AuthPanel.tsx#L71-L202), [OAuthAuthorizePage.tsx](../../cms/admin/src/features/users/OAuthAuthorizePage.tsx#L75-L125) | Raw unstyled `<button>` for `Show password` (`AuthPanel.tsx#L92`); `Sign in` steals `variant="primary"` `type="submit"` even when `setupRequired === true` (`#L108-127`); guest login errors appear below submit buttons (`#L178-202`). `OAuthAuthorizePage` uses off-palette `bg-red-50`, raw warning boxes, `bg-zinc-50` + `shadow-sm`, unbreakable `<code>`, and raw scope codes (`theme_code:write`). |
| **Dashboard** | [DashboardPage.tsx](../../cms/admin/src/features/dashboard/DashboardPage.tsx#L19-L108), [DashboardWidgets.tsx](../../cms/admin/src/features/dashboard/DashboardWidgets.tsx#L19-L62), [DashboardActivityCard.tsx](../../cms/admin/src/features/dashboard/DashboardActivityCard.tsx#L38-L222), [DashboardWidgetsSection.tsx](../../cms/admin/src/features/dashboard/DashboardWidgetsSection.tsx#L38-L102), [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx#L514-L547) | `Open Studio` shown to `editor` (`403` trap at `DashboardWidgets.tsx#L26`); `isAdmin` inferred from `recent_contact_count !== null` (`DashboardPage.tsx#L104`); duplicate CPT blocks (`DashboardWidgets` leaks raw slug `key`, `AdminShell` renders a second grid at bottom); `counts.recent_entries` unrendered; no Quick Draft; `setCounts(null)` unmounts active `DashboardActivityCard` tab on refresh; `AdminTabs` lacks `wrap`; `m`/`h`/`d` unlocalized and `title={item.created_at}` leaks raw ISO; `DashboardWidgetsSection` swallows errors silently and leaks raw `payload.status ?? 'ok'`. |
| **Media Library & Picker** | [MediaLibraryPage.tsx](../../cms/admin/src/features/media/MediaLibraryPage.tsx#L80-L270), [MediaLibraryGrid.tsx](../../cms/admin/src/features/media/MediaLibraryGrid.tsx#L21), [MediaDetailsDrawer.tsx](../../cms/admin/src/features/media/MediaDetailsDrawer.tsx#L50), [MediaDetailsPanel.tsx](../../cms/admin/src/features/media/MediaDetailsPanel.tsx#L93-L395), [MediaPicker.tsx](../../cms/admin/src/features/media/MediaPicker.tsx#L112-L306) | Pre-picker `ConfirmDialog` blocks `+ Upload files`; no drag-over feedback; query changes wipe `assets` and `checked`; `.od-media-card-selected` conflates bulk-checked vs inspected tiles; `MediaDetailsPanel` has no `Discard changes`, keeps `Save metadata` enabled when clean, and leaks `pin.source_kind`/`job.phase`. `MediaPicker` flashes green `"Uploaded 0 media files."` when all uploads fail (`#L112`), labels search `"Search this page"` (`#L228`), renders banned `bg-zinc-900` (`#L275`) & `bg-blue-50/70` (`#L266`), re-implements modal without `<ModalDialog>`, and disables `browse` cards (`#L271`). |
| **Contact Forms & Inbox** | [ContactPanel.tsx](../../cms/admin/src/features/contact/ContactPanel.tsx#L63-L399), [ContactFormSheetPanel.tsx](../../cms/admin/src/features/contact/ContactFormSheetPanel.tsx#L216-L345), [ContactFieldRowEditor.tsx](../../cms/admin/src/features/contact/ContactFieldRowEditor.tsx#L47-L262), [ContactInboxPanel.tsx](../../cms/admin/src/features/contact/ContactInboxPanel.tsx#L27-L61), [ContactMessageDetails.tsx](../../cms/admin/src/features/contact/ContactMessageDetails.tsx#L84-L173) | Switching form or `+ New form` silently discards unsaved form/sheet edits; `Inbox` tab badge stays `0` until tab visited; `Save form` & `Save Google Sheets settings` ambiguity; nested white cards in `ContactFormSheetPanel`; `handleAddField` collides keys (`field_${length + 1}`); `ContactFieldRowEditor` puts `Key` before `Label`, uses raw `<button>`s, and omits visible labels on row 2/3. `ContactMessageDetails` sits below table & pagination; auto-`read` reload makes `Unread`-filtered rows vanish and clears checkboxes; empty table renders `<table>`/`<thead>`; raw `sheet_sync_state` (`disabled`) and booleans (`"true"`/`"false"`) leak into UI. |

---

## Goals

1. **Fast Keyboard & Hierarchy Navigation:** Provide a role-aware `Cmd/Ctrl+K` Command Palette, clickable `<nav aria-label="Breadcrumb">` hierarchy, accurate topbar titles (`options-page`, `plugin-page`, `#/contact` vs `#/contact/inbox`, `#/media/upload`), persistent sidebar group expansion, clean `<= 390px` mobile topbar, and an actionable `● Unsaved changes` popover.
2. **Accurate Notifications, Auth & OAuth Consent:** Fix mobile bell popover placement and per-item vs explicit `Mark all read` behavior, modernize `AuthPanel` (first-time setup primary CTA, styled password toggle, top error placement), and align `OAuthAuthorizePage` with Style A and plain-language scope descriptions.
3. **Actionable Role-Safe Dashboard:** Activate `recent_entries`, add inline `Quick Draft` creation (`createEntryComposite`), consolidate CPT overview cards, hide Studio links from `editor`, promote admin unread/404 metrics, and eliminate refresh flicker.
4. **Frictionless Media & Style A Picker:** Streamline upload & drag-and-drop UX, clearly separate bulk selection vs inspected item state, add dirty/discard & human-readable pin diagnostics in `MediaDetailsPanel`, fix `MediaPicker` notice/search/dark-surface bugs, and graduate `media/` cleanly.
5. **Safe Contact Authoring & Split Master-Detail Inbox:** Guard unsaved form/sheet switches, initialize accurate unread `Inbox` badge counts (decoupled from filtered inbox queries), move `ContactMessageDetails` beside the inbox table (`>= lg`) / inside `ModalDialog` (`< lg`), eliminate auto-read row vanishing, and pass strict Style A checks across `dashboard/`, `media/`, and every P1-B-edited `contact/` file (`check_admin_style_a.py`) with every `.ts`/`.tsx` file `<= 600` LOC.

---

## Non-Goals

- **Zero Backend, Rust, or SQL Changes:** `0` changes to `cms/crates/`, `cms/crates/opendash-migrations/`, or API endpoints (`0` new routes or payload fields).
- **Zero New Dependencies:** `0` new packages in `cms/admin/package.json` or `cms/Cargo.toml` (unit tests use the existing `node --test` + `esbuild` toolchain already in `cms/admin/scripts/`).
- **Zero Modifications to Out-of-Boundary Shared/Adjacent Files:**
  - No edits to `cms/admin/src/App.tsx`, `cms/admin/src/shell/useAdminDirtyNavigation.ts`, `cms/admin/src/shell/router.ts`, `cms/admin/src/styles.css`, or `cms/admin/src/features/media/MediaVariantsRegenerateCard.tsx`.
  - No edits to P1-A files (`features/editor/*`, `fields/controls/*`, `features/content/*`, `features/revisions/*`, `features/taxonomy/*`, `features/seo/*`) or P1-C files (`features/themes/*`, `features/plugins/*`, `features/operations/*`, `features/updates/*`, `features/users/{UsersPanel,UserProfilePanel,ProfileTwoFactorTab,...}` except `OAuthAuthorizePage.tsx`, `studio/*`, `useStudioMode2Actions.ts`).
- **No Unfiltered Media `localStorage` Caching or Auth Draft Persistence:** Drafts remain exclusively in RAM per `CORE_FOUNDATION.md`; `ActivityBellButton` continues storing only numeric notification read watermarks in `localStorage`.

---

## Critical User Journeys (CUJs)

### CUJ-01: Command Palette (`Cmd/Ctrl+K`), Breadcrumbs, Mobile Topbar & Unsaved Popover
- **Given** an authenticated `admin` or `editor` inside Admin (`1440×900` or `390×844`),
- **When** the user presses `Cmd/Ctrl+K` (or clicks the topbar search trigger), types `"backup"` or a custom CPT name, uses `ArrowDown`/`Enter` to navigate, and also expands a second sidebar section while working,
- **Then** `AdminCommandPalette` lists only routes/actions permitted for that role (an `editor` never sees `#/studio`, `#/tools/*`, `#/settings/*`, or `#/contact`), navigates via `onNavigateHash`, preserves previously expanded sidebar groups, renders clickable parent links inside `<nav aria-label="Breadcrumb">`, renders top-level plugin/options page titles accurately (never `"Options page"`), compacts the `390×844` topbar without horizontal overflow, and opening `● Unsaved changes` lists the active dirty workspace with `Jump to` and `Discard` (for registered scopes like Contact) without clearing `401`-quarantined drafts.

### CUJ-02: Per-Item Activity Notifications, First-Time Setup Auth & OAuth Scope Consent
- **Given** unread activity entries exist, or a site is on first-time setup / OAuth MCP consent,
- **When** the user opens the Activity Bell popover on `390×844`, clicks one unread notification link, or clicks `Mark all read`; OR visits guest setup (`setupRequired === true`), enters invalid credentials, or inspects `#/oauth/authorize?...`,
- **Then** the bell popover anchors cleanly below the topbar without overlapping wrapped controls, clicking one item marks only that item read while leaving remaining unread items highlighted until `Mark all read` is clicked, guest setup submits `#auth-setup` (`variant="primary"`) on `Enter` with styled `Show/Hide password` and error banner above inputs, and `OAuthAuthorizePage` renders Style A alerts and clear human-readable scope descriptions alongside each permission badge.

### CUJ-03: Dashboard Recent Edits, Inline Quick Draft & Role-Safe Consolidated CPTs
- **Given** an `admin` or `editor` opens `#/dashboard` (with `recent_entries`, custom CPTs, and existing activity/plugin widgets),
- **When** the user views recent drafts/edits, creates a quick draft in `DashboardQuickDraftCard` (`post`, `page`, or a `draft_publish` CPT), and clicks `Refresh statistics`,
- **Then** `editor` never sees `Open Studio`, CPTs appear in one unified card grid (`data-testid="dashboard-cpt-shortcuts"`) with translated labels, draft/published links, and `+ New`, `DashboardRecentEntriesCard` renders up to 8 recent entries with `formatSiteDateTime` and edit links, `Quick Draft` creates a `draft` via `createEntryComposite` and refreshes dashboard metrics in place without unmounting `DashboardActivityCard`'s active filter tab.

### CUJ-04: Media Direct Upload, Drag-and-Drop, Split Selection & Style A `MediaPicker`
- **Given** an `admin` or `editor` opens `#/media` or invokes `MediaPicker` from an editor/SEO field,
- **When** the user clicks `+ Upload files`, drops valid/invalid files onto the library, types a search query, checks items for bulk action while inspecting one item in `MediaDetailsDrawer`, or uploads an invalid file in `MediaPicker`,
- **Then** `+ Upload files` opens the native file picker immediately without a `ConfirmDialog`, drag-over highlights the dropzone, filtering keeps existing tiles visible (`aria-busy={loading}`), checked tiles show checkbox + subtle tint while the inspected tile shows a distinct accent ring, `MediaDetailsPanel` guards `Save metadata` behind `dirty` + `Discard changes` + localized pins, and `MediaPicker` never shows green `"Uploaded 0 media files."` when uploads fail, labels search `"Search media library"`, uses Style A `<ModalDialog>` + light video placeholders (`0` `bg-zinc-900`), and supports double-click select (`image`) and ordered multi-select (`gallery`).

### CUJ-05: Contact Form Dirty Guard, Unread Badge & Split Master-Detail Inbox
- **Given** an `admin` opens `#/contact` and edits fields or Google Sheets configuration, then switches to `#/contact/inbox`,
- **When** the user attempts to switch forms or click `+ New form` while dirty, opens an unread submission on `1440×900` vs `390×844`, or filters to an empty inbox query,
- **Then** `ContactPanel` prompts via `useAdminConfirm` before discarding unsaved form/sheet edits, displays an accurate unread count on the `Inbox` tab badge on initial mount, orders `Label` before `Key` in `ContactFieldRowEditor` with `uniqueFieldKey` collision prevention, opens `ContactMessageDetails` in a sticky right-hand split pane on `>= lg` (and `<ModalDialog>` on `< lg`), updates auto-`read` rows in-place without vanishing from `Unread` filter or wiping checkboxes, hides `<table>` behind `AdminEmptyState` on `0` matches, and formats `sheet_sync_state` (`enumLabel`), timestamps, and booleans cleanly.

---

## Technical Plan (Architecture)

### 1. Shell & Auth Architecture (`cms/admin/src/shell/*`, `OAuthAuthorizePage.tsx`)

Because [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx) sits at `600/600` LOC (strict cap in [check-standards.py](../../cms/scripts/check-standards.py#L657)), all new shell capabilities and topbar clusters are extracted into focused feature-named modules under `cms/admin/src/shell/`, reducing `AdminShell.tsx` to `<= 450` LOC without editing `App.tsx`, `useAdminDirtyNavigation.ts`, `router.ts`, or `styles.css`.

```text
AdminShell.tsx (<= 450 LOC)
  ├── AdminShellContext.tsx        (CptTypes + Scoped Dirty Registry contexts, no App.tsx edit)
  ├── AdminCommandPalette.tsx      (Cmd/Ctrl+K modal + RBAC-filtered searchable index + keyboard nav)
  ├── AdminBreadcrumbs.tsx         (pure title/breadcrumb/nav-hash resolver + <nav aria-label="Breadcrumb">)
  ├── AdminUnsavedPopover.tsx      (clickable ● Unsaved changes pill + Jump to / registered Discard popover)
  ├── AdminTopbarAccountMenu.tsx   (desktop topbar-profile-link + logout / mobile <=390px compact menu)
  ├── AdminShellMenu.tsx           (fix forms vs inbox sub-labels; pure search entry builder helpers)
  ├── ActivityBellButton.tsx       (per-item + explicit Mark all read watermark; dynamic mobile anchor)
  ├── AuthPanel.tsx                (Style A guest form: top errors, setup primary submit, styled Show password)
  └── MediaRoute.tsx               (read #/media/upload intent -> pass uploadHint to MediaLibraryPage)
```

1. **Shell Context Bridge (`cms/admin/src/shell/AdminShellContext.tsx`, `<= 120` LOC):**
   - **`AdminShellCptContext`:** Provided by `AdminShell` with `cptTypes: OwnedContentTypeWithSettings[]` and `onNavigateHash`. Consumed by `DashboardPage` so the duplicate CPT section at the bottom of `AdminShell.tsx` (`#L514-547`) is removed cleanly without modifying `App.tsx#L629` or firing duplicate `/api/admin/content-types` fetches.
   - **`AdminShellDirtyRegistryContext`:** Exposes `registerDirtyScope(scope: { key: string; label: string; hash: string; dirty: boolean; onDiscard?: () => void })` and `useShellDirtyScope(...)`. Panels inside P1-B (`ContactPanel`) register an `onDiscard` callback; `AdminUnsavedPopover` merges registered scopes with the current active route when `hasUnsavedChanges === true` and never touches `editorDraftStore` on `401` (popover hides when `!user`, preserving `401` quarantine in RAM).
2. **Command Palette (`cms/admin/src/shell/AdminCommandPalette.tsx`, `<= 280` LOC):**
   - Pure helper `buildCommandPaletteItems({ visibleMenu, cptTypes, optionsPages, pluginPages, isAdmin, __, _x })` (exported for `node --test` unit testing):
     - Indexes every item and child from `visibleMenu` (`already` filtered by `!item.adminOnly || isAdmin` and `totpSetupRequired` in `AdminShell.tsx`).
     - Indexes active custom CPTs (`key !== 'post' && key !== 'page' && key !== 'section' && key !== 'pattern'`) with both list (`#/cpt/:key`) and `+ New <Label>` (`#/cpt/:key/new`) entries using `metadataLabel`.
     - Indexes declared Options Pages (`isAdmin || min_edit_role === 'editor'`), Settings tabs, Utilities tools, Plugin Pages, and quick actions (`New post`, `New page`, `Open Studio` when `isAdmin`, `My profile`). Deduplicates by `hash`.
   - Renders inside `<ModalDialog>` + `<ModalDialogHeader title={__("Quick jump")}>` when open (`Cmd/Ctrl+K`, suppressed if `totpSetupRequired`, `!user`, or another `<dialog open>` is already active). Supports live filtering (case-insensitive substring over label, group, and keywords), `ArrowDown`/`ArrowUp`/`Home`/`End`, `Enter` to `onNavigateHash(item.hash)` and close, `Escape` to close, and `role="listbox"` / `role="option"` (`aria-selected`).
   - Topbar button (`data-testid="topbar-command-palette-btn"`, `AdminButton variant="secondary" size="sm" className="h-9"`): displays search icon + compact `"Quick jump"` / `⌘K` badge (`hidden sm:inline`).
3. **Topbar Titles, Breadcrumbs & `selectedNavHash` (`cms/admin/src/shell/AdminBreadcrumbs.tsx`, `AdminShellMenu.tsx`):**
   - Export pure `resolveShellHeaderMeta({ route, routeForbidden, user, activeParent, activeChild, activeOptionsPageMeta, activePluginPage, activeGroupLabel, __, _x })` so `test-admin-navigation.mjs` can test every edge case directly:
     - Top-level `options-page` (`route.view === 'options-page'`): resolve `activeOptionsPageMeta?.menu_label` **before** calling `getAdminSubLabel(route.sub)`.
     - Top-level/child `plugin-page` (`route.view === 'plugin-page'`): resolve `activePluginPage?.menu_label` **before** calling `getAdminSubLabel(route.sub)`. Fix `selectedNavHash` in `AdminShell.tsx` for `route.view === 'plugin-page'` to `#/plugin-pages/${encodeURIComponent(pluginId)}/${encodeURIComponent(pluginPageKey)}`.
     - Media upload route (`route.view === 'media' && route.sub === 'upload'`): title `"Upload media"`, else `"Media library"`. Pass `uploadHint={parseAdminRoute(window.location.hash).sub === 'upload'}` from `MediaRoute.tsx` to `MediaLibraryPage`.
     - Contact forms vs inbox (`AdminShellMenu.tsx#L381`): map `forms: _x("Contact forms", "shell.contact")` and `inbox: _x("Contact inbox", "shell.contact")` (replacing duplicate `"Contact"`).
   - Render `<nav aria-label={__("Breadcrumb")} data-testid="breadcrumb">` with clickable `<a href=...>` links for `Administration` (`#/dashboard`) and `activeParent` (when `pageTitle !== activeParent.label`), static group label `<span>`, `<span aria-current="page">` for final segment, and `{" / "}` separators so `to_have_text("Administration / Appearance / Themes / Template library")` in [admin_sidebar_ia_e2e.py](../../cms/scripts/e2e/admin/admin_sidebar_ia_e2e.py#L155-L157) stays 100% compatible.
4. **Sidebar Accordion, Re-exports, Dead Code Removal & Mobile Topbar (`AdminShell.tsx`, `AdminTopbarAccountMenu.tsx`):**
   - Preserve all existing router helper/type re-exports in `AdminShell.tsx#L20-L27` (`isRouteAllowed`, `isViewAllowed`, `parseAdminRoute`, `parseAdminView`, `type AdminView`, `type ParsedRoute`) so existing imports across `cms/admin/src/` and `test-admin-navigation.mjs` remain unbroken while modularizing `AdminShell.tsx` to `<= 450` LOC.
   - Update `AdminShell.tsx#L156-158` so the `useEffect` depends only on `[activeParentId, activeParentHasChildren]` and performs an additive merge `setExpandedMenus(prev => (prev[activeParentId] ? prev : { ...prev, [activeParentId]: true }))`; similarly update parent link click (`#L346`) to merge `{ ...prev, [item.id]: true }` while keeping the sidebar chevron button toggling `!isExpanded`. Manually collapsed groups stay collapsed on the current route (`admin_sidebar_ia_e2e.py` CUJ 3) while user-expanded sibling groups remain open across route navigation.
   - Remove the dead `item.disabled` / `sub.disabled` `"Coming soon"` branches from `AdminShell.tsx#L326-335, #L388-389` and `SubMenuItem`/`ParentMenuItem` (`disabled` is never set anywhere in `AdminShellMenu.tsx`).
   - Raise mobile touch targets without editing `styles.css`:
     - `.od-menu-toggle` (`AdminShell.tsx#L452`): `className="od-menu-toggle !h-10 !w-10 sm:!h-9 sm:!w-9"`.
     - Sidebar chevron toggle (`AdminShell.tsx#L359`): `h-10 w-10 sm:h-8 sm:w-8` (and sublinks `min-h-[38px] sm:min-h-[30px]`).
     - Replace raw `<button>` on `Dev sync` (`#L475`) with `<AdminButton variant="secondary" size="sm">`.
   - Extract signed-in topbar controls into `AdminTopbarAccountMenu.tsx` (`<= 150` LOC) rendered by `AuthPanel.tsx` when `user !== null`:
     - Desktop (`md:flex`, `>= 720px`): keeps `data-testid="topbar-profile-link"` (`className="od-topbar-profile ..."` hidden `< 720px` by existing CSS rule [styles.css](../../cms/admin/src/styles.css#L217), preserving [admin_sidebar_ia_e2e.py](../../cms/scripts/e2e/admin/admin_sidebar_ia_e2e.py#L257-L334)) + `#auth-logout` `<AdminButton size="sm">`.
     - Mobile (`< 720px` / `max-[719px]:inline-flex md:hidden`): renders one compact `h-9` account menu trigger (`aria-haspopup="menu"`, `aria-expanded`) opening a right-aligned popover with `My profile` (`#/users/profile`) and `Sign out` (`#auth-logout` action), ensuring zero wrapping collisions at `390×844`.
5. **Interactive `● Unsaved changes` Popover (`cms/admin/src/shell/AdminUnsavedPopover.tsx`, `<= 220` LOC):**
   - Renders inside `<header className="od-topbar">` only when `hasUnsavedChanges && user`:
     - Trigger `<button type="button" className="od-unsaved-label cursor-pointer ...">` (keeps `"● Unsaved changes"` text and `.od-unsaved-label` selector tested by [editor_dashboard_media_ux_e2e.py](../../cms/scripts/e2e/content/editor_dashboard_media_ux_e2e.py#L124)).
     - Popover (`role="dialog"`, `data-testid="unsaved-changes-popover"`) lists:
       - All registered dirty scopes (`Contact forms`, etc.) with `Jump to` and `Discard` (gated by `useAdminConfirm`).
       - If no registered dirty scope matches (e.g., `SingleEditWorkspace` / `Settings` owned outside P1-B), lists the active dirty workspace `{ label: pageTitle, hash: route.rawHash }` with `Jump to controls` (scrolls/focuses `#admin-main` or navigates to `hash`) and an explicit note that editor drafts remain quarantined across `401` session expiry.
6. **Activity Bell (`cms/admin/src/shell/ActivityBellButton.tsx`):**
   - Replace `readLastSeenId` / `writeLastSeenId` with backward-compatible JSON watermark `{ lastSeenId: number; readIds: number[] }` (parsing legacy plain-integer strings seamlessly; pruning `readIds` to IDs `> lastSeenId`, max 50).
   - Clicking a single item marks **only that item ID** read (`markItemRead(item.id)`); clicking `View all` (`#/tools/activity`) navigates without wiping unread items; clicking explicit **`Mark all read`** (`AdminButton variant="ghost" size="sm"`) advances `lastSeenId = maxItemId` and clears `readIds`.
   - Render up to `20` fetched items inside scrollable `max-h-80 overflow-y-auto` so `unreadCount` matches reachable items; include unread count in bell button `aria-label`; use `<AdminButton>` for bell (`h-9 w-9`) and `Mark all read`; compute mobile `< 640px` popover `top` dynamically from `containerRef.current.getBoundingClientRect().bottom + 8` (clamped inside viewport) so it never collides with a wrapped mobile topbar.
7. **Auth & OAuth Consent (`AuthPanel.tsx`, `OAuthAuthorizePage.tsx`):**
   - In `AuthPanel.tsx` guest mode (`!user`):
     - Move `<ToastBanner floating={false} ... />` to the top of `<form id="guest-panel">` above `#auth-username`.
     - Add `text-xs font-medium text-zinc-700` to `<label>`s (`L71, L81, L95`) and render `Show password` / `Hide password` as `<AdminButton type="button" variant="ghost" size="sm" aria-pressed={showPassword}>` aligned next to the password label/input (preserving exact button name `"Show password"` / `"Hide password"`).
     - When `setupRequired === true`: form `onSubmit` invokes `onSetup()`, `#auth-setup` (`Set up admin (first time)`) becomes `type="submit" variant="primary" className="h-10 w-full"`, and `#auth-login` (`Sign in`) moves below as `type="button" variant="secondary" className="h-9 w-full" onClick={onLogin}`.
   - In `OAuthAuthorizePage.tsx`:
     - Add OpenDash brand header (`O` logo + `OpenDash CMS`), switch wrapper from `bg-zinc-50` + `shadow-sm` to `bg-od-canvas` + flat `border border-zinc-200 bg-white`, replace error `div` with `<AdminAlert tone="error">`, replace high-privilege amber `div`s with `<AdminAlert tone="warning">` (retaining `"High-privilege scope requested:"` for [mcp_theme_oauth_e2e.py](../../cms/scripts/e2e/ecosystem/mcp_theme_oauth_e2e.py#L204)), add `break-all` on `ctx.redirect_origin`, and map all 11 `oauth_supported_scopes()` + `admin` via a typed `OAUTH_SCOPE_DESCRIPTIONS` table showing human-readable title + description alongside each `<AdminBadge>`.

---

### 2. Dashboard Architecture (`cms/admin/src/features/dashboard/*`)

1. **Consolidated CPTs, Top Metrics & Non-Flicker Refresh (`DashboardPage.tsx`, `DashboardWidgets.tsx`):**
   - Wrap page in `<AdminPageHeader eyebrow={__("Overview")} title={_x("Dashboard", "shell.dashboard")} description={__("Overview of site content, recent edits, and site activity.")} actions={...Refresh statistics...} />`.
   - On `Refresh statistics` (`retryVersion` increment), **do not** call `setCounts(null)` — keep existing `counts` and `DashboardWidgets` mounted with `aria-busy={loading}` so `DashboardActivityCard`'s active filter tab and scroll position stay intact.
   - Pass `isAdmin={isAdmin}` (from prop, not `counts.recent_contact_count !== null`) into `DashboardWidgets`.
   - Promote admin counters (`recent_contact_count` -> `#/contact/inbox`, `recent_404_count` -> `#/tools/404-log`) to compact KPI tiles right beneath the 4 Post/Page KPI cards (formatted via `formatNumber()`), rather than burying them at the bottom.
   - Read `cptTypes` from `useShellCptTypes()` (`AdminShellContext.tsx`):
     - Exclude `post`, `page`, `section`, `pattern` and `settings?.show_in_menu === false`.
     - Render ONE unified CPT overview (`data-testid="dashboard-cpt-shortcuts"`) showing translated label (`metadataLabel(ct.descriptor, 'label', ...)`), `/{key}`, `formatNumber(draft)` & `formatNumber(published)` status-filtered links (`#/cpt/:key?status=draft`, `#/cpt/:key?status=published`), **`List`** (`#/cpt/:key`), and **`+ New`** (`#/cpt/:key/new`). Fall back gracefully if `counts.cpt_counts` contains a key not yet in `cptTypes`.
   - Gate `Open Studio` quick action (`#/studio`) strictly behind `isAdmin === true` (`AdminButton`/link) so `editor` users never hit `403`.
2. **Recent Drafts & Edits (`cms/admin/src/features/dashboard/DashboardRecentEntriesCard.tsx`, `<= 160` LOC):**
   - Renders `counts.recent_entries` (`<= 8` items) inside a flat Style A canvas card (`rounded-xl border border-zinc-200 bg-white p-4`, `data-testid="dashboard-recent-entries"`):
     - Header `"Recent drafts & edits"` + `AdminEmptyState` when `recent_entries.length === 0`.
     - Each row displays clickable title (`singleEditHashForEntry(entry.content_type_key, entry.id)`), human-readable type label (from `cptTypes` or built-in `Post`/`Page`), `<AdminBadge tone={entry.publication_status === 'published' ? 'success' : 'neutral'}>` via `enumLabel(entry.publication_status)`, locale badge when present, and `formatSiteDateTime(entry.updated_at)`.
3. **Quick Draft (`cms/admin/src/features/dashboard/DashboardQuickDraftCard.tsx`, `<= 220` LOC):**
   - Inline Style A card (`data-testid="dashboard-quick-draft"`) allowing `admin` and `editor` to save a draft directly from Dashboard:
     - **Content Type `<select>`:** Populated from `cptTypes` filtered to **draft-capable** types (`effectiveContentTypeSettings(key, settings).publication === 'draft_publish'` and `key !== 'pattern' && key !== 'section'`, always defaulting to `'post'`, fallback `['post', 'page']` if `cptTypes` is empty in standalone mounts). *Note:* `immediate` CPTs are excluded because `prepare_composite_entry_save` (`#L75-81`) rejects `publication_status: 'draft'` on `immediate` CPTs with `422`.
     - **Inputs:** `Title` (`ADMIN_CONTROL_CLASS`, required) + `Notes / Content` `<textarea>` (`ADMIN_CONTROL_CLASS`).
     - **Submit flow (`createEntryComposite`):**
       1. Fetch `const cfg = await getEffectiveEditorConfig(typeKey)` on submit (or cached per `typeKey`) to obtain fresh `schema_token` and `effective_fields`.
       2. Check `cfg.effective_fields.body?.editable` and `effectiveContentTypeSettings(typeKey, cfg.settings).supports.includes('editor')`: if supported, serialize plain-text notes safely into `<p>` blocks (HTML-escaping `<`, `>`, `&`, `"` — never passing raw HTML); if a custom CPT lacks `body`, fill the first editable `textarea`/`text` field if non-empty or send `values: {}`.
       3. Call `createEntryComposite(typeKey, { expected_schema_token: cfg.schema_token, title: title.trim(), slug: slugFromTitle(title) || 'quick-draft', auto_unique_slug: true, publication_status: 'draft', values }, csrfToken)`.
       4. On success: reset inputs, display `<AdminAlert tone="success">` with clickable link (`singleEditHashForEntry(res.entry.content_type_key, res.entry.id)` -> `"Continue editing"`), and trigger `onCreated()` to refresh Dashboard KPIs and `"Recent drafts & edits"` without unmounting widgets.
       5. On `422` (e.g., custom CPT has additional required custom fields): display `<AdminAlert tone="error">` retaining inputs with a direct `"Open full editor"` link (`#/cpt/${typeKey}/new`). On `401`, forward via `onApiError` while retaining form state in RAM.
4. **Activity & Plugin Widgets Polish (`DashboardActivityCard.tsx`, `DashboardWidgetsSection.tsx`):**
   - `DashboardActivityCard.tsx`: add `wrap` to `<AdminTabs>` (`L166`), use `singleEditHashForEntry` for entry URLs, replace `m`/`h`/`d` literals in `formatRelativeTime` with localized `__()`, replace raw `title={item.created_at}` with `formatSiteDateTime(item.created_at)`, map common `item.action` values and humanize unknown fallbacks (replacing `.` / `_` with spaces). Keep exported `describeActivityAction`, `targetHrefForActivity`, `formatRelativeTime` signatures compatible with `ActivityBellButton.tsx` and `ActivityHistoryPage.tsx`!
   - `DashboardWidgetsSection.tsx`: display `<AdminAlert tone="error">` on widget load / `runAction` failures instead of swallowing errors; render loading placeholders (`aria-busy`); format `payload.status ?? 'ok'` via `enumLabel`; render `item.subtitle` and `safeAdminProviderLink(item.href)` in `list` widgets.

---

### 3. Media Library & `MediaPicker` Architecture (`cms/admin/src/features/media/*`)

*Boundary invariant:* `MediaVariantsRegenerateCard.tsx` is **strictly untouched**.

1. **`MediaLibraryPage.tsx`:**
   - Add `<AdminPageHeader eyebrow={__("Content")} title={__("Media library")} description={__("Upload, filter, inspect metadata, and manage images and MP4 videos.")} />` (highlight upload dropzone / focus upload button when `uploadHint` prop is true from `#/media/upload`).
   - Remove `uploadOpen` state and pre-picker `ConfirmDialog` (`media-upload-dialog`); clicking `+ Upload files` (or `<AdminEmptyState>` `Upload files`) directly triggers `fileUploadRef.current?.click()`.
   - Add `dragDepthRef` + `dragActive` state on `.od-media-library` (`onDragEnter`, `onDragOver`, `onDragLeave`, `onDrop`), guarding `if (busy || loading || !csrfToken) return;` and passing `Array.from(event.dataTransfer.files)` directly to `uploadFileList(files)`. Highlight dropzone cleanly (`ring-2 ring-dashed ring-od-accent bg-od-accent-soft/30` + status hint).
   - Keep existing `assets` mounted with `aria-busy={loading}` across search/filter/sort/page transitions (remove `setAssets([])` at `#L82` and guard stale responses using a monotonic `requestSeqRef` so `api/media.ts` needs no signature changes).
   - Replace empty `div` (`#L262-270`) with `<AdminEmptyState>` distinguishing active filters (`"Clear filters"`) vs empty library (`"Upload files"`).
2. **`MediaLibraryToolbar.tsx` & `MediaLibraryGrid.tsx`:**
   - Replace `CONTROL_CLASS` (`#L26-28`) with `ADMIN_TOOLBAR_INPUT_CLASS` and `ADMIN_TOOLBAR_SELECT_CLASS` (always placing `className={...}` **before** arrow-function handlers such as `onChange={(e) => ...}` so `SELECT_OR_TEXTAREA_RE` / `CHECK_RADIO_INPUT_RE` in `check_admin_style_a.py` never truncates at `=>`); add `role="menu"` / `role="menuitem"` to `MediaLibraryMoreActions` (`#L122-128`) and keep `<AdminButton>` for actions.
   - In `MediaLibraryGrid.tsx`: convert the raw card `<button>` (`#L25`) to `<AdminButton variant="ghost" ... className="!flex !h-auto !w-full !flex-col !items-stretch !justify-start !gap-0 !whitespace-normal !p-0 !text-left od-media-card ...">` (satisfies strict Style A `RAW_BUTTON_RE` while keeping `role="button"` for `editor_dashboard_media_ux_e2e.py#L179`), convert the raw `<input type="checkbox">` (`#L32`) to use `className={ADMIN_CHECKBOX_CLASS}` placed **before** `onChange`, and separate visual states:
     - **Bulk-checked (`checked.includes(asset.id)`):** `border-od-accent bg-od-accent-soft` tint + `data-media-checked="true"`.
     - **Currently inspected (`selectedId === asset.id`):** `ring-2 ring-od-accent ring-offset-2` + `data-media-inspected="true"`.
     - Keep `>= 36–44px` hit box via existing `.od-media-tile-check` on the `ADMIN_CHECKBOX_CLASS` bulk selection input.
3. **`MediaDetailsDrawer.tsx` & `MediaDetailsPanel.tsx`:**
   - Replace manual header (`MediaDetailsDrawer.tsx#L50-54`) with `<ModalDialogHeader title={__("File details")} onClose={() => void requestClose()} busy={state.busy || panel.busy} />` and add `data-testid="media-details-drawer"`.
   - In `MediaDetailsPanel.tsx`:
     - Replace `fieldClass` (`#L175-177`) with `ADMIN_CONTROL_CLASS`.
     - Guard `getMedia(selected.id)` with a monotonic request ref so rapid selection switches never overwrite newer details.
     - Compute `dirty = title !== active.title || alt !== active.alt_text`: disable `Save metadata` when `!dirty || actionDisabled`, add **`Discard changes`** (`AdminButton variant="secondary" size="sm" disabled={!dirty || operationBusy}`), and bind `Ctrl/Cmd+S` via `onKeyDown` on the metadata `<form>` (note `useAdminSaveShortcut` suppresses events while `dialog[open]`, so form-scoped `onKeyDown` ensures `Ctrl/Cmd+S` works inside the drawer without closing it).
     - Humanize `pin.source_kind` (`entry`, `entry_seo`, `template`, `site_option`, `theme_option`, `home_seo`, `term`, `content_entry`, `template_override`) and `job.phase` (`tombstoned`, `moving`, `quarantined`, `finalized`) with localized labels, and link delete-conflict pins (`deleteDiagnostics.pins`) via matching `details?.pins` `admin_hash` links when available.
4. **`MediaPicker.tsx`:**
   - Reuse `validateImageUpload` and `validateVideoUpload` from `./library/fileValidation.ts` instead of duplicating checks inline.
   - Fix false-green banner (`#L112`): only call `setNotice(...)` when `uploaded.length > 0` (`_n("Uploaded {{count}} media file.", "Uploaded {{count}} media files.", uploaded.length)`); when all files fail (`uploaded.length === 0`), keep `notice` empty so only `<AdminAlert tone="error">` renders.
   - Rename `"Search this page"` (`#L228`) to `__("Search media library")`.
   - Replace bespoke overlay (`#L164-195`) with `<ModalDialog>` + `<ModalDialogHeader>` (moving drag-and-drop handlers inside the modal content container), convert the raw media tile `<button>` (`#L262`) to `<AdminButton variant="ghost">` (matching `MediaLibraryGrid` styling), remove `bg-zinc-900` (`#L275`) in favor of `bg-zinc-100 text-zinc-800 border border-zinc-200`, replace `bg-blue-50/70` (`#L266`) with `bg-od-accent-soft`, use `<AdminTabs>` for `All`/`Images`/`Video` when `acceptKind === 'any'`, use `ADMIN_TOOLBAR_INPUT_CLASS` / `ADMIN_TOOLBAR_SELECT_CLASS` placed **before** `onChange={(e) => ...}`, replace empty `<p>` with `<AdminEmptyState>` (`"Clear filters"`), keep grid rendered with `aria-busy={loading}` while querying, and show `"Showing X–Y / Z · Page P / T"` pagination.
   - UX upgrades: double-click tile in `image` mode selects and invokes `onApply([asset.id])`; `gallery` mode adds `"Select all on page"`, `"Clear selection"`, and `#1`..`#N` selection order badges; `browse` mode lets users click a tile to preview metadata & copy URL instead of disabling cards.
   - Update [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L18-L46): remove `'cms/admin/src/features/media/MediaPicker.tsx'` from `FROZEN_DARK_BG_CAPS` and graduate `'media'` out of `BASELINE_FEATURE_DIRS` (leaving untouched `MediaVariantsRegenerateCard.tsx` clean).

---

### 4. Contact Forms & Inbox Architecture (`cms/admin/src/features/contact/*`)

1. **Form Builder Dirty Guard, `Inbox` Badge, Conflict Recovery & Clearer Framing (`ContactPanel.tsx`, `ContactFormSheetPanel.tsx`, `ContactFieldRowEditor.tsx`):**
   - Add `<AdminPageHeader eyebrow={__("Content")} title={__("Contact forms & inbox")} description={...} actions={...} />` (`Email notifications` link `#/settings/smtp` + `+ New form` button).
   - **Initial & decoupled `Inbox` badge count:** In `ContactPanel.tsx`, extract a dedicated `refreshUnreadCount()` helper calling `getContactInbox({ triage_status: 'unread', limit: 1 })` and invoke it in `loadAll()` so `inboxUnreadCount` renders immediately on `#/contact` load. Pass `onInboxMutated={refreshUnreadCount}` into `ContactInboxPanel` (replacing the existing `onCountChange` wiring at `ContactPanel.tsx#L397` / `ContactInboxPanel.tsx#L9, #L23` that piped filtered `data.total` into `inboxUnreadCount`) and invoke `onInboxMutated()` after single auto-`read`, manual triage, bulk triage, or deletion. Filtered searches in `ContactInboxPanel` continue updating `contact-inbox-total` (`admin_ops_ux_e2e.py#L77-L79`) without corrupting the `Inbox` tab unread badge. Also convert the raw form-pill `<button>` controls at `ContactPanel.tsx#L238` into `<AdminButton>` and keep `className={...}` before `onChange={(e) => ...}` across all `<select>`/`<input>` elements in `ContactPanel.tsx`, `ContactFormSheetPanel.tsx`, and `ContactFieldRowEditor.tsx`.
   - **Dirty confirmation guard & `Discard changes`:**
     - `requestDiscardOrSwitch(nextAction)` checks `if (formDirty || sheetDirty)` -> prompts via `useAdminConfirm(__("Discard unsaved form or Google Sheets changes?"))` before switching selected form (`selectForm(f)`) or clicking `+ New form` (`selectForm(null)`).
     - Add **`Discard changes`** `<AdminButton variant="secondary" disabled={!formDirty || busy}>` resetting form fields to `saved` (or blank defaults).
     - Register `{ key: 'contact', label: __("Contact forms"), hash: '#/contact', dirty: formDirty || sheetDirty, onDiscard: discardAllContactChanges }` via `useShellDirtyScope` (`AdminShellContext.tsx`) so `AdminUnsavedPopover`'s `Discard` action resets `ContactPanel` + `ContactFormSheetPanel` cleanly.
     - Add `409`/`412` error recovery (`Reload latest form`) inside `<AdminAlert tone="error">` on `updateContactForm` conflicts and `Ctrl/Cmd+S` (`useAdminSaveShortcut` while `activeTab === 'forms'`).
   - **Tab hash sync without losing dirty drafts:** Pass `dirty: formDirty || sheetDirty` and `wrap` to `<AdminTabs>`. On tab switch, if `!formDirty && !sheetDirty`, update `window.location.hash = next === 'inbox' ? '#/contact/inbox' : '#/contact'`; if dirty, toggle `activeTab` locally so `AdminTabPanel` keeps the unsaved form mounted without triggering a false leave-page confirmation.
   - **Clear Step 1 vs Step 2 separation:** Keep `ContactFormSheetPanel` visible below a clear `<div className="border-t border-zinc-200 pt-6">` divider inside its `<AdminSubPanel>` (`data-testid="contact-form-sheets-panel"` preserved for [contact_google_sheets_e2e.py](../../cms/scripts/e2e/admin/contact_google_sheets_e2e.py#L85)) with explicit section headers (`"Form fields & settings"` vs `"Google Sheets sync (optional)"`), `ADMIN_CONTROL_CLASS`, `ADMIN_CHECKBOX_CLASS`, flattened inner boxes (no white card-in-card), and **`Discard changes`** button.
   - **Field builder fixes:** Use `uniqueFieldKey('field', fields)` in `handleAddField` (`#L180`), allow auto-key derivation on newly added rows of existing forms until manually edited, reorder `Label` before `Key` in `ContactFieldRowEditor.tsx`, replace raw `<button>` tags (`Remove`, `Move up`, `Move down`) with `<AdminButton>`, and group `Placeholder`, `Default value`, `Width`, and `Options` under explicit visible `<label>`s inside a collapsible `"Advanced options"` disclosure (auto-opened for `select` rows).
2. **Split Master-Detail Inbox & Safe Triage (`ContactInboxPanel.tsx`, `ContactMessageDetails.tsx`, `ContactMessageDrawer.tsx`):**
   - Extract `cms/admin/src/features/contact/ContactMessageDrawer.tsx` (`<= 140` LOC):
     - Uses a `useMediaQuery('(min-width: 1024px)')` listener so `<ContactMessageDetails>` mounts **once** per selected message:
       - On `>= lg`: renders as a sticky right-hand split pane (`lg:col-span-5 lg:sticky lg:top-20`) alongside the `lg:col-span-7` inbox list.
       - On `< lg`: renders inside `<ModalDialog testId="contact-message-modal">` + `<ModalDialogHeader title={__("Message #{{id}}", { id: detail.id })} onClose={onClose} />`.
   - **Prevent vanishing rows on auto-`read` (`ContactInboxPanel.tsx#L27-31`):**
     - When `open(item)` marks an `unread` message `'read'` via `triageContact(csrfToken, item.id, 'read')`, update `items` **in-place** (`row.id === item.id ? { ...row, triage_status: 'read' } : row`) and call `onInboxMutated()` instead of calling `reload()` (preserving bulk checkboxes and keeping the opened row visible while the user reads it, even when `status === 'unread'`).
   - **Empty state, pagination & Style A:**
     - Hide `<table>`/`<thead>` when `!loading && items.length === 0`; render `<AdminEmptyState>` with `"Clear filters"` when filters are active (`q || status || form`).
     - Use `<AdminSubPanel as="fieldset">` + `ADMIN_TOOLBAR_INPUT_CLASS` / `ADMIN_TOOLBAR_SELECT_CLASS` / `ADMIN_CHECKBOX_CLASS` (with `className={...}` placed **before** `onChange={(e) => ...}`) and `<AdminButton>` for message open trigger (`data-testid="contact-open-message"`).
     - Map `item.sheet_sync_state` through `enumLabel(item.sheet_sync_state)` with semantic `AdminBadge` tones (`sent -> success`, `sending`/`pending -> warning`, `failed`/`unknown -> danger`, `disabled -> neutral`); update [contact_google_sheets_e2e.py](../../cms/scripts/e2e/admin/contact_google_sheets_e2e.py#L277) assertion `"disabled"` -> `"Disabled"`.
     - Add pagination summary `"Showing X–Y / Z · Page P / T"`.
   - **Message detail completeness (`ContactMessageDetails.tsx`):**
     - Display form name (`forms.find(f => f.id === selectedSub.form_id)?.title`), `formatSiteDateTime(selectedSub.created_at)`, `Reply by email` (`data-testid="contact-reply-link"`), `Mark unread` / `Mark read`, `Mark spam`, `Delete` (`ConfirmDialog`), and `Close` actions cleanly using Style A controls.
     - Format boolean values (`typeof val === 'boolean'`) as localized `__("Yes")` / `__("No")` instead of `String(val)` (`"true"`/`"false"`).
     - Tuck raw `diagnostic_code` inside an expandable technical details note rather than appending `(raw_code)` inline.
   - **Style A policy for `check_admin_style_a.py`:** Graduate `'dashboard'` and `'media'` out of `BASELINE_FEATURE_DIRS` (and clear `MediaPicker.tsx` from `FROZEN_DARK_BG_CAPS`). Keep `'contact'` in `BASELINE_FEATURE_DIRS` solely because untouched sibling files [EmailProviderFields.tsx](../../cms/admin/src/features/contact/EmailProviderFields.tsx#L112) (`#L112, #L154, #L186`) and [SmtpSettingsPanel.tsx](../../cms/admin/src/features/contact/SmtpSettingsPanel.tsx#L281) (outside P1-B's exclusive boundary, deferred to P2) fail `SELECT_OR_TEXTAREA_RE` due to `onChange={(e) => ...}` appearing before `className`; meanwhile, `ContactPanel.tsx`, `ContactFormSheetPanel.tsx`, `ContactInboxPanel.tsx`, and `ContactMessageDrawer.tsx` automatically enforce strict Style A via `STRICT_OPT_IN_MARKERS` (`AdminPageHeader`, `AdminSubPanel`, `ModalDialogHeader`), and `ContactFieldRowEditor.tsx` + `ContactMessageDetails.tsx` adhere to strict Style A controls and `className`-before-`onChange` attribute order.

---

## Alternatives Considered

1. **Passing `dirtyMap` and `cptTypes` directly through `App.tsx` props vs. `AdminShellContext.tsx`:**
   - *Rejected editing `App.tsx` / `useAdminDirtyNavigation.ts`:* `App.tsx` is `864/868` LOC and shared across concurrent Wave 2 lanes. Providing `AdminShellCptContext` and `AdminShellDirtyRegistryContext` inside `cms/admin/src/shell/AdminShellContext.tsx` shares `cptTypes` with `DashboardPage` and scoped `Discard` callbacks with `ContactPanel` inside `AdminShell`'s existing React subtree with zero edits to `App.tsx` or `useAdminDirtyNavigation.ts`.
2. **Adding `vitest` / `@testing-library/react` to `cms/admin/package.json` vs. reusing `node --test` + `esbuild`:**
   - *Rejected adding `vitest`:* `vitest` is not installed in `cms/admin/package.json`, and this lane forbids adding new npm dependencies (`0` deps). Pure TypeScript helper suites run natively via `node --test` + `esbuild` (matching `test-admin-navigation.mjs` and `test-media-selection.mjs`), paired with full real-browser Playwright Chrome E2E verification.
3. **Moving `ContactFormSheetPanel` to a separate third tab (`Google Sheets`) vs. keeping it under `Forms` below a clear divider:**
   - *Rejected separate third tab:* [contact_google_sheets_e2e.py](../../cms/scripts/e2e/admin/contact_google_sheets_e2e.py#L85-L90) expects `contact-form-sheets-panel` to become visible immediately on `#/contact` right after creating a form. Using clearly separated Step 1 (`Forms`) and Step 2 (`Google Sheets sync`) sections with `AdminSubPanel` eliminates save-button confusion while keeping existing workflows and tests intact.

---

## Non-Functional Requirements

- **Security & RBAC:** Command Palette, Dashboard quick actions, Media bulk delete, and Contact routes enforce exact `admin` vs `editor` permissions matching `router.ts` (`editor` never sees `#/studio`, `#/contact`, `#/tools/*`, `#/settings/*`, or `#/users`). Quick Draft HTML-escapes plain notes or relies on `CompositeEntrySaveInput` server validation.
- **Data & Draft Preservation:** `401` quarantine in `EditorDraftStore` and `AdminShell`'s `.hidden` mount strategy for `postsContent`/`pagesContent`/`contentContent` remain untouched. `ContactPanel`, `ContactFormSheetPanel`, `MediaDetailsPanel`, and `DashboardQuickDraftCard` retain unsaved inputs on `409`/`412`/`422`/`401` failures. Zero `localStorage` usage for drafts or auth tokens.
- **Responsive Layout, Touch Targets & Style A:** Zero horizontal overflow (`scrollWidth <= innerWidth`) across Desktop `1440×900` and Mobile `390×844`; mobile interactive shell targets `>= 36–44px`; strict Style A compliance verified by `check_admin_style_a.py` with `'dashboard'` and `'media'` graduated out of `BASELINE_FEATURE_DIRS`, `MediaPicker.tsx` cleared from `FROZEN_DARK_BG_CAPS`, and all P1-B `contact/` panels passing strict Style A via `STRICT_OPT_IN_MARKERS`.
- **Localization & File Size Caps:** `100%` of new/updated UI prose wrapped in `__()`, `_x()`, or `_n()` with complete English POT + Vietnamese PO translations passing `node cms/scripts/check-i18n.mjs --strict`. Every new and modified `.ts`/`.tsx` file stays `<= 600` LOC (verified automatically by `check-standards.py`).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Planned Symbols |
| :--- | :--- | :--- |
| `cms/admin/src/shell/AdminShellContext.tsx` | Create | `AdminShellProvider`, `useShellCptTypes`, `useShellDirtyScope`, `DirtyScopeEntry` (`<= 120` LOC) |
| `cms/admin/src/shell/AdminCommandPalette.tsx` | Create | `CommandPaletteItem`, `buildCommandPaletteItems`, `AdminCommandPalette` (`Cmd/Ctrl+K`, keyboard listbox, `<= 280` LOC) |
| `cms/admin/src/shell/AdminBreadcrumbs.tsx` | Create | `BreadcrumbSegment`, `resolveShellHeaderMeta`, `buildBreadcrumbSegments`, `AdminBreadcrumbs` (`<= 150` LOC) |
| `cms/admin/src/shell/AdminUnsavedPopover.tsx` | Create | `AdminUnsavedPopover` (`Jump to` + registered `Discard` + `ConfirmDialog`, `<= 220` LOC) |
| `cms/admin/src/shell/AdminTopbarAccountMenu.tsx` | Create | `AdminTopbarAccountMenu` (desktop profile link + logout, `<720px` compact menu, `<= 150` LOC) |
| `cms/admin/src/shell/AdminShell.tsx` | Modify | Integrate extracted shell modules, preserve `#L20-L27` router re-exports, preserve `expandedMenus` on route changes (additive merge), remove `"Coming soon"`, remove bottom CPT duplicate, fix `selectedNavHash` for `plugin-page`, raise mobile touch targets (`<= 450` LOC) |
| `cms/admin/src/shell/AdminShellMenu.tsx` | Modify | Distinct `forms` (`Contact forms`) vs `inbox` (`Contact inbox`) sub-labels; remove unused `disabled` field |
| `cms/admin/src/shell/ActivityBellButton.tsx` | Modify | Per-item `readIds` + `lastSeenId` watermark, explicit `Mark all read`, dynamic mobile anchor, `<AdminButton>`, unread count in `aria-label` (`<= 250` LOC) |
| `cms/admin/src/shell/AuthPanel.tsx` | Modify | Top guest error `<ToastBanner>`, styled `Show/Hide password` `<AdminButton>`, promote `#auth-setup` when `setupRequired === true`, delegate signed-in topbar to `AdminTopbarAccountMenu` (`<= 210` LOC) |
| `cms/admin/src/shell/MediaRoute.tsx` | Modify | Detect `#/media/upload` hash to pass `uploadHint` into `MediaLibraryPage` (`<= 30` LOC) |
| `cms/admin/src/features/users/OAuthAuthorizePage.tsx` | Modify | Style A `bg-od-canvas`, flat card, `<AdminAlert>`, brand header, `break-all` origin, `OAUTH_SCOPE_DESCRIPTIONS` (`<= 230` LOC) |
| `cms/admin/src/features/dashboard/DashboardRecentEntriesCard.tsx` | Create | `DashboardRecentEntriesCard` rendering `recent_entries` via `singleEditHashForEntry` + `formatSiteDateTime` (`<= 160` LOC) |
| `cms/admin/src/features/dashboard/DashboardQuickDraftCard.tsx` | Create | `DashboardQuickDraftCard`, `pickQuickDraftTypes`, `plainTextToHtmlParagraphs` calling `createEntryComposite` (`<= 220` LOC) |
| `cms/admin/src/features/dashboard/DashboardPage.tsx` | Modify | `<AdminPageHeader>`, non-flicker `aria-busy` refresh, accurate `isAdmin` prop, promoted contact/404 counters, mount Quick Draft + Recent Entries (`<= 190` LOC) |
| `cms/admin/src/features/dashboard/DashboardWidgets.tsx` | Modify | Gate `Open Studio` to `isAdmin`, unified CPT cards (`cptTypes` + `counts.cpt_counts`) with `+ New` (`<= 140` LOC) |
| `cms/admin/src/features/dashboard/DashboardWidgetsSection.tsx` | Modify | Error alerts (`AdminAlert`), loading state, `enumLabel` status badges, `item.subtitle`/`safeAdminProviderLink` (`<= 160` LOC) |
| `cms/admin/src/features/dashboard/DashboardActivityCard.tsx` | Modify | `<AdminTabs wrap>`, `singleEditHashForEntry`, localized `formatRelativeTime`, `formatSiteDateTime` tooltip, expanded action labels (`<= 260` LOC) |
| `cms/admin/src/features/media/MediaLibraryPage.tsx` | Modify | `<AdminPageHeader>`, direct `+ Upload files`, `dragDepthRef` dropzone highlight, keep grid rendered while loading, `<AdminEmptyState>` (`<= 330` LOC) |
| `cms/admin/src/features/media/MediaLibraryToolbar.tsx` | Modify | `ADMIN_TOOLBAR_INPUT_CLASS`/`ADMIN_TOOLBAR_SELECT_CLASS`, `role="menu"`/`role="menuitem"` in `MediaLibraryMoreActions` (`<= 150` LOC) |
| `cms/admin/src/features/media/MediaLibraryGrid.tsx` | Modify | `<AdminButton variant="ghost">` tile button; distinct bulk-checked tint vs inspected accent ring (`<= 60` LOC) |
| `cms/admin/src/features/media/MediaDetailsDrawer.tsx` | Modify | `<ModalDialogHeader>`, `data-testid="media-details-drawer"` (`<= 75` LOC) |
| `cms/admin/src/features/media/MediaDetailsPanel.tsx` | Modify | `ADMIN_CONTROL_CLASS`, request guard, `dirty` guard + `Discard changes` + form `Ctrl/Cmd+S`, localized pin/phase labels + clickable delete-conflict links (`<= 460` LOC) |
| `cms/admin/src/features/media/MediaPicker.tsx` | Modify | `<ModalDialog>` + `<ModalDialogHeader>`, `<AdminButton variant="ghost">` tile cards, `<AdminTabs>`, `<AdminEmptyState>`, fix `"Uploaded 0"` bug & `"Search media library"` label, light video card (`0` `bg-zinc-900`), `className` before `onChange`, reuse `fileValidation`, double-click & gallery order badges (`<= 420` LOC) |
| `cms/admin/src/features/contact/ContactMessageDrawer.tsx` | Create | `ContactMessageDrawer` (`>= lg` sticky right split pane vs `< lg` `<ModalDialog>`, `<= 140` LOC) |
| `cms/admin/src/features/contact/ContactPanel.tsx` | Modify | `<AdminPageHeader>`, decoupled `refreshUnreadCount` (`onInboxMutated`), `<AdminButton>` form pills, dirty guard (`useAdminConfirm`), `Discard changes`, `409`/`412` form rebase, `uniqueFieldKey`, `useShellDirtyScope`, Step 1/2 clarity, `className` before `onChange` (`<= 480` LOC) |
| `cms/admin/src/features/contact/ContactFormSheetPanel.tsx` | Modify | `<AdminSubPanel>`, `ADMIN_CONTROL_CLASS`, `ADMIN_CHECKBOX_CLASS` (`className` before `onChange`), flatten nested white cards, `Discard changes` (`<= 390` LOC) |
| `cms/admin/src/features/contact/ContactFieldRowEditor.tsx` | Modify | `Label` before `Key`, `<AdminButton>`, `className` before `onChange`, visible labels inside collapsible advanced options (`<= 290` LOC) |
| `cms/admin/src/features/contact/ContactInboxPanel.tsx` | Modify | Split pane integration (`ContactMessageDrawer`), `onInboxMutated` callback + in-place auto-`read` update, `<AdminEmptyState>`, `enumLabel(sheet_sync_state)`, Style A toolbar & pagination (`<= 220` LOC) |
| `cms/admin/src/features/contact/ContactMessageDetails.tsx` | Modify | Form name + `formatSiteDateTime`, triage/delete actions, localized booleans (`Yes`/`No`), collapsible `diagnostic_code`, `className` before `onChange` (`<= 290` LOC) |
| `cms/scripts/check_admin_style_a.py` | Modify | Remove `'dashboard'` and `'media'` from `BASELINE_FEATURE_DIRS` (keep `'contact'` for untouched `EmailProviderFields.tsx`/`SmtpSettingsPanel.tsx`); remove `MediaPicker.tsx` from `FROZEN_DARK_BG_CAPS` |
| `cms/admin/src/{shell,features}/README.md` | Modify | Document extracted modules and updated invariants |
| `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json` | Modify | Complete EN/VI gettext entries and update shifted inventory consumer lines (if any) |
| `cms/admin/scripts/test-admin-navigation.mjs` | Modify | Unit tests for `resolveShellHeaderMeta`, `buildBreadcrumbSegments`, `buildCommandPaletteItems`, `forms` vs `inbox` sub-labels |
| `cms/admin/scripts/test-shell-dashboard-media-contact.mjs` | Create | Node `--test` + `esbuild` unit tests for activity watermark reader, Quick Draft helpers, OAuth scope table, Media upload message rules, Contact key/boolean helpers |
| `cms/scripts/shell_dashboard_media_contact_e2e.py` | Create | Chrome Playwright E2E (`managed_playwright`) verifying CUJ-01..CUJ-05 on `1440×900` & `390×844` |
| `cms/scripts/{editor_dashboard_media_ux_e2e.py,contact_google_sheets_e2e.py}` | Modify | Update `editor_dashboard_media_ux_e2e.py#L194` (`.od-media-details-open` -> `[data-testid="media-details-drawer"]`) and `#L199` (`"Recent entries"` -> `"Recent drafts & edits"`, strictly disjoint from P1-A `#L156, #L162`), plus `contact_google_sheets_e2e.py#L277` (`"disabled"` -> `"Disabled"` badge) |

---

### Slice S01: Shell Navigation, Command Palette, Breadcrumbs, Mobile Topbar & Unsaved Popover

- **Dependencies:** None (baseline `74cf4dae`).
- **File Ownership:**
  - `cms/admin/src/shell/AdminShellContext.tsx`
  - `cms/admin/src/shell/AdminCommandPalette.tsx`
  - `cms/admin/src/shell/AdminBreadcrumbs.tsx`
  - `cms/admin/src/shell/AdminUnsavedPopover.tsx`
  - `cms/admin/src/shell/AdminTopbarAccountMenu.tsx`
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/shell/AdminShellMenu.tsx`
  - `cms/admin/src/shell/MediaRoute.tsx`
- **Acceptance Criteria:**
  - `AdminShell.tsx` drops from `600` LOC to `<= 450` LOC; every extracted shell file is `<= 280` LOC.
  - `Cmd/Ctrl+K` and topbar search trigger open `AdminCommandPalette` with role-filtered routes, CPT list/`+ New` links, Options Pages, Plugin Pages, Settings, and Utilities; keyboard navigation (`ArrowUp`/`ArrowDown`/`Enter`/`Escape`) works cleanly.
  - `<nav aria-label="Breadcrumb" data-testid="breadcrumb">` renders clickable links for `Administration` and parent items while preserving `admin_sidebar_ia_e2e.py` text format; top-level `options-page` and `plugin-page` titles render their actual `menu_label`; `#/contact` shows `"Contact forms"` and `#/contact/inbox` shows `"Contact inbox"`; `#/media/upload` shows `"Upload media"` and triggers `uploadHint`.
  - `AdminShell.tsx#L20-L27` router re-exports remain intact; sidebar `expandedMenus` merges rather than overwriting user-expanded groups while manual collapse stays respected (`admin_sidebar_ia_e2e.py` CUJ 3); `"Coming soon"` branch is removed; mobile touch targets (`od-menu-toggle`, sidebar chevrons, sublinks) are `>= 36–44px`; `< 720px` topbar collapses account + `Sign out` cleanly without horizontal overflow while preserving desktop `topbar-profile-link`.
  - `AdminUnsavedPopover` opens from `● Unsaved changes` with `Jump to` and registered `Discard` actions, preserving `401` quarantine.
- **Rollback:** Revert the Slice S01 commit; no `App.tsx`, `router.ts`, or backend files are affected.

### Slice S02: Activity Bell, Auth Screen & OAuth Consent Style A Polish

- **Dependencies:** Slice S01 (uses `AdminTopbarAccountMenu` / shell topbar spacing).
- **File Ownership:**
  - `cms/admin/src/shell/ActivityBellButton.tsx`
  - `cms/admin/src/shell/AuthPanel.tsx`
  - `cms/admin/src/features/users/OAuthAuthorizePage.tsx`
- **Acceptance Criteria:**
  - `ActivityBellButton` dynamically anchors mobile `< 640px` popover beneath its container (zero topbar overlap), renders `<AdminButton>` controls with unread count in `aria-label`, marks only the clicked item read via `{ lastSeenId, readIds }` JSON watermark (backward-compatible with legacy integer strings), never marks all 20 read on `View all`, and exposes an explicit `Mark all read` button.
  - Guest `AuthPanel` renders `<ToastBanner floating={false}>` above `#auth-username`, styles `<label>`s and `Show/Hide password` (`<AdminButton variant="ghost" size="sm">`), and promotes `#auth-setup` to `type="submit" variant="primary"` when `setupRequired === true`.
  - `OAuthAuthorizePage` renders OpenDash brand header on `bg-od-canvas`, uses `<AdminAlert tone="error|warning">`, wraps `redirect_origin` cleanly (`break-all`), and pairs every scope badge with a localized human-readable description.
- **Rollback:** Revert the Slice S02 commit.

### Slice S03: Dashboard Recent Edits, Quick Draft, CPT Consolidation & Role Gating

- **Dependencies:** Slice S01 (`useShellCptTypes` from `AdminShellContext.tsx`).
- **File Ownership:**
  - `cms/admin/src/features/dashboard/DashboardRecentEntriesCard.tsx`
  - `cms/admin/src/features/dashboard/DashboardQuickDraftCard.tsx`
  - `cms/admin/src/features/dashboard/DashboardPage.tsx`
  - `cms/admin/src/features/dashboard/DashboardWidgets.tsx`
  - `cms/admin/src/features/dashboard/DashboardWidgetsSection.tsx`
  - `cms/admin/src/features/dashboard/DashboardActivityCard.tsx`
- **Acceptance Criteria:**
  - `Open Studio` quick action is hidden from `editor` (`isAdmin` passed directly from `DashboardPage` prop); single unified CPT grid (`data-testid="dashboard-cpt-shortcuts"`) renders translated labels, status links, and `+ New`.
  - `DashboardRecentEntriesCard` renders up to 8 `counts.recent_entries` rows (`formatSiteDateTime`, `enumLabel`, `singleEditHashForEntry`).
  - `DashboardQuickDraftCard` saves `draft` entries for `post`, `page`, and `draft_publish` CPTs via `createEntryComposite` (`expected_schema_token`, `auto_unique_slug: true`, escaped HTML paragraphs for `body`), displays a `"Continue editing"` link, and refreshes dashboard counts without unmounting `DashboardWidgets` or resetting `DashboardActivityCard`'s active filter tab.
  - `DashboardActivityCard` adds `wrap` to `<AdminTabs>`, localizes relative units, uses `formatSiteDateTime` in `title`, and keeps exported helper signatures intact; `DashboardWidgetsSection` surfaces errors in `<AdminAlert tone="error">` and formats statuses with `enumLabel`.
- **Rollback:** Revert the Slice S03 commit.

### Slice S04: Media Library Dropzone, Split Selection States & `MediaPicker` Style A

- **Dependencies:** Slice S01 (`MediaRoute.tsx` `uploadHint`).
- **File Ownership:**
  - `cms/admin/src/features/media/MediaLibraryPage.tsx`
  - `cms/admin/src/features/media/MediaLibraryToolbar.tsx`
  - `cms/admin/src/features/media/MediaLibraryGrid.tsx`
  - `cms/admin/src/features/media/MediaDetailsDrawer.tsx`
  - `cms/admin/src/features/media/MediaDetailsPanel.tsx`
  - `cms/admin/src/features/media/MediaPicker.tsx`
- **Acceptance Criteria:**
  - `MediaVariantsRegenerateCard.tsx` remains 100% unmodified.
  - `+ Upload files` opens the file picker directly (no pre-picker `ConfirmDialog`); drag-and-drop highlights dropzone safely; grid stays rendered (`aria-busy={loading}`) across queries with stale-response suppression; checked cards (subtle tint) and inspected card (accent ring) have distinct styling; empty states use `<AdminEmptyState>` with `"Clear filters"`.
  - `MediaDetailsDrawer` uses `<ModalDialogHeader>` (`data-testid="media-details-drawer"`); `MediaDetailsPanel` guards `Save metadata` behind `dirty`, adds `Discard changes` + dialog-scoped `Ctrl/Cmd+S`, localizes `source_kind`/`phase`, and links delete-conflict pins.
  - `MediaPicker` eliminates `"Uploaded 0 media files."` false-green notices, reuses `fileValidation.ts`, renames search to `"Search media library"`, uses `<ModalDialog>` + `<ModalDialogHeader>` + `<AdminTabs>` + `<AdminEmptyState>`, removes `bg-zinc-900` (`0` frozen dark caps), supports double-click in `image` mode, `Select all`/`Clear selection`/order badges in `gallery` mode, and inspection in `browse` mode.
- **Rollback:** Revert the Slice S04 commit.

### Slice S05: Contact Dirty Guard, Split Inbox Drawer, Style A Graduation, L10n & Acceptance

- **Dependencies:** Slices S01–S04 (`useShellDirtyScope` from S01; all Style A features ready before graduating `check_admin_style_a.py`).
- **File Ownership:**
  - `cms/admin/src/features/contact/ContactMessageDrawer.tsx`
  - `cms/admin/src/features/contact/ContactPanel.tsx`
  - `cms/admin/src/features/contact/ContactFormSheetPanel.tsx`
  - `cms/admin/src/features/contact/ContactFieldRowEditor.tsx`
  - `cms/admin/src/features/contact/ContactInboxPanel.tsx`
  - `cms/admin/src/features/contact/ContactMessageDetails.tsx`
  - `cms/scripts/check_admin_style_a.py`
  - `cms/admin/src/shell/README.md`
  - `cms/admin/src/features/README.md`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/scripts/check-i18n-inventory.json`
  - `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/admin/scripts/test-shell-dashboard-media-contact.mjs`
  - `cms/scripts/shell_dashboard_media_contact_e2e.py`
  - `cms/scripts/editor_dashboard_media_ux_e2e.py`
  - `cms/scripts/contact_google_sheets_e2e.py`
- **Acceptance Criteria:**
  - `ContactPanel` prompts before losing unsaved form/sheet edits on form switch or `+ New form`, uses `<AdminButton>` form selector pills, adds `Discard changes` + `409`/`412` form rebase + `uniqueFieldKey` + `useShellDirtyScope` integration + decoupled `refreshUnreadCount` (`onInboxMutated`) keeping the unread `Inbox` badge accurate independently of filtered `contact-inbox-total`.
  - `ContactFieldRowEditor` puts `Label` before `Key` and uses `<AdminButton>` + `className`-before-`onChange` + labeled advanced disclosure; `ContactFormSheetPanel` uses `<AdminSubPanel>` without nested white cards + `Discard changes` + `className`-before-`onChange`.
  - `ContactInboxPanel` renders `ContactMessageDetails` via `ContactMessageDrawer` (`>= lg` right split pane, `< lg` `<ModalDialog>`), updates auto-`read` rows in-place and invokes `onInboxMutated()`, hides empty tables behind `<AdminEmptyState>`, and formats `sheet_sync_state` (`enumLabel`) and boolean submission values (`Yes`/`No`).
  - `'dashboard'` and `'media'` are removed from `BASELINE_FEATURE_DIRS` and `MediaPicker.tsx` from `FROZEN_DARK_BG_CAPS`, while `ContactPanel.tsx`, `ContactFormSheetPanel.tsx`, `ContactInboxPanel.tsx`, and `ContactMessageDrawer.tsx` opt into strict Style A via `STRICT_OPT_IN_MARKERS`; `check_admin_style_a.py`, `check-standards.py`, `check-i18n.mjs --strict`, unit tests, and Chrome Playwright E2E suites (`editor_dashboard_media_ux_e2e.py#L194,#L199` and `contact_google_sheets_e2e.py#L277` updated) pass `100%` across `1440×900` and `390×844` with zero horizontal overflow or console/CSP errors.
- **Rollback:** Revert Slice S05 (or individual file diffs in reverse slice order).

---

### Verification Plan

1. **Between Intermediate Slices (Tier 0 only — no full Vite bundle or Rust test run):**
   - `python cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck`
2. **Final Feature Verification (single Tier 1 batch after `git fetch origin main && git merge origin/main` at end of Step 5):**
   - Static & governance suite:
     - `python cms/scripts/check-tier1-fast.py`
     - `python cms/scripts/check-standards.py --self-test`
     - `python cms/scripts/check-plans.py --self-test`
     - `python cms/scripts/check_admin_style_a.py --self-test`
     - `node cms/scripts/check-i18n.mjs --strict`
   - Admin build & Node (`node --test` + `esbuild`, zero new npm deps) unit tests:
     - `npm --prefix cms/admin run build`
     - `npm --prefix cms/admin run test:nav`
     - `node --test cms/admin/scripts/test-shell-dashboard-media-contact.mjs`
     - `node --test cms/admin/scripts/test-media-selection.mjs`
   - Targeted Rust suite (verifying embedded asset packaging after `cms/admin/dist` rebuild):
     - `python cms/scripts/run-tests.py --changed --runner nextest`
   - Chrome Playwright E2E (`managed_playwright`, isolated site root & ephemeral port, Desktop `1440×900` + Mobile `390×844` zero horizontal overflow, zero pageerror/CSP errors):
     - `python cms/scripts/shell_dashboard_media_contact_e2e.py --binary ... --artifact-dir ...`
     - Regression suites: `admin_sidebar_ia_e2e.py`, `editor_dashboard_media_ux_e2e.py`, `contact_google_sheets_e2e.py`, `admin_ops_ux_e2e.py`, `mcp_theme_oauth_e2e.py`, `auth_security_reset_2fa_sessions_e2e.py`, `cms_i18n_completeness_e2e.py`
   - Compact `/egm-drift-report` on `feat/shell-dashboard-media-contact` and `git diff --check origin/main...HEAD`.
3. **Tier 2 (`--release`):** Deferred to batched release verification per `AGENTS.md`.
4. **Re-plan if:**
   - Any file outside the exclusive boundary (`App.tsx`, `useAdminDirtyNavigation.ts`, `router.ts`, `styles.css`, `MediaVariantsRegenerateCard.tsx`, or P1-A / P1-C files) becomes strictly necessary.
   - Any new or modified `.ts`/`.tsx` file approaches `600` LOC without an obvious subcomponent extraction.
   - An existing E2E script (`admin_sidebar_ia_e2e.py`, `mcp_theme_oauth_e2e.py`, `admin_ops_ux_e2e.py`, `auth_security_reset_2fa_sessions_e2e.py`) uncovers an undocumented selector dependency requiring coordinator alignment.
