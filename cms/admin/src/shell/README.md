# Admin Shell & Router (`cms/admin/src/shell/`)

## Overview

Application frame, authentication surface, RBAC enforcement, and hash URL router for the OpenDash React Admin (`cms/admin/`). Implements the four-group navigation layout (`Content`, `Appearance`, `Site Tools`, `System` plus `Dashboard`) defined in [Admin Navigation & Edit Screen](../../../../docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md).

## Interface

- **Shell Layout (`AdminShell.tsx` & Extracted Modules):**
  - `[AdminShell.tsx:AdminShell]`: Renders guest login/setup view (`#auth-main`), fullscreen Studio container (`[data-testid="studio-shell"]`), or standard sidebar + topbar + workspace (`[data-testid="admin-layout"]`), preserving router re-exports, additive sidebar group expansion, modifier-safe `<a href>` links, `[data-testid="sidebar-profile-link"]`, mobile drawer (`>= 36-44px` touch targets), and RBAC forbidden notice (`[data-testid="rbac-forbidden"]`).
  - `[AdminShellContext.tsx:AdminShellProvider]`: Bridges `cptTypes` (`useShellCptTypes`) and scoped dirty callbacks (`useShellDirtyScope`, `useShellDirtyScopes`) inside `AdminShell`'s subtree without altering `App.tsx` or `useAdminDirtyNavigation.ts`.
  - `[AdminCommandPalette.tsx:AdminCommandPalette]`: Role-filtered `Cmd/Ctrl+K` quick-jump modal (`buildCommandPaletteItems`) indexing visible routes, CPT list/`+ New`, Options Pages, Plugin Pages, Settings, and Utilities.
  - `[AdminBreadcrumbs.tsx:AdminBreadcrumbs]`: Clickable `<nav aria-label="Breadcrumb">` hierarchy (`buildBreadcrumbSegments`, `resolveShellHeaderMeta`) resolving accurate top-level `options-page` / `plugin-page` titles, `#/media/upload`, and `#/contact` vs `#/contact/inbox`.
  - `[AdminUnsavedPopover.tsx:AdminUnsavedPopover]`: Actionable `● Unsaved changes` popover with `Jump to` and registered `Discard` actions preserving RAM `401` quarantine.
  - `[ActivityBellButton.tsx:ActivityBellButton]`: Per-item read watermarks (`parseActivityWatermark`) + explicit `Mark all read` + viewport-safe mobile popover anchoring.
  - `[AdminShellMenu.tsx:buildMenuTree]`: Builds top-level and nested sidebar links dynamically (`resolveActiveParentId`, `resolveSelectedNavHash`, `getSiteToolMenuId`, distinct `Contact forms` vs `Contact inbox` sub-labels).
  - Re-exports router symbols: `[router.ts:isRouteAllowed]`, `[router.ts:isViewAllowed]`, `[router.ts:parseAdminRoute]`, `[router.ts:parseAdminView]`, `[router.ts:AdminView]`, `[router.ts:ParsedRoute]`.
- **Hash Router & RBAC (`router.ts`, `studioRouter.ts`):**
  - `[router.ts:parseAdminRoute]` & `[studioRouter.ts:parseStudioRoute]`: Parses `window.location.hash` and `pathname` (`/builder` -> `#/studio`) into `[router.ts:ParsedRoute]`, supporting canonical Studio sub-routes (`#/studio/{identity,options,options/global/:section,options/theme[/:section],options/custom/:pageKey[/:groupId],menus,reading,templates[/:targetKey]}`), `#/contact`, `#/appearance/themes/install`, `#/content-structure/{content-types,taxonomies}`, `#/settings/api`, while single-pass redirecting legacy aliases (`#/studio?panel=*`, `#/appearance/options`, `#/appearance/menus`, `#/builder?*`, `#/settings/contact*`, `#/settings/mcp`, `#/settings/api-mcp`, `#/themes/install`) to canonical hashes.
  - `[router.ts:parseAdminView]`, `[router.ts:isRouteAllowed]`, `[router.ts:isViewAllowed]`: Role-based (`'admin' | 'editor'`) and parameter-validity route guards.
  - Types: `[router.ts:AdminView]`, `[studioRouter.ts:StudioPanelId]`, `[studioRouter.ts:StudioOptionsScope]`, `[router.ts:ParsedRoute]`.
- **Authentication, Profile & Media Seam (`AuthPanel.tsx`, `AdminShell.tsx`, `MediaRoute.tsx`):**
  - `[AuthPanel.tsx:AuthPanel]`: Initial Admin setup (primary submit when `setupRequired === true`), sign-in form with top error banner and Style A `Show/Hide password` button, and status toast banner (topbar account bar removed; profile link `[data-testid="sidebar-profile-link"]` and `#auth-logout` `[data-testid="sidebar-auth-logout"]` live in the sidebar footer, alongside `[data-testid="sidebar-cms-version"]` at the sidebar brand header).
  - `[MediaRoute.tsx:MediaRoute]`, `[MediaRoute.tsx:MediaRouteProps]`: Route wrapper reading `#/media/upload` `uploadHint` and rendering `[../features/media/MediaLibraryPage.tsx:MediaLibraryPage]`.

## Invariants

- **RBAC Enforcement:** `editor` users are restricted by `[router.ts:isRouteAllowed]` and `[router.ts:isViewAllowed]` from `contact`, `themes`, `plugins`, `users`, `tools`, `settings`, `patterns`, `studio`, taxonomy `definitions`/creation, and `#/studio/entry/pattern/:id`; `adminOnly` nav items are omitted from `visibleMenu` (so Editors never see `Appearance`, `Site Tools` or `System` groups).
- **Draft Preservation Across Transient 401s:** `[AdminShell.tsx:AdminShell]` keeps initialized panel subtrees (`postsContent`, `pagesContent`, `contentContent`, `studioContent`, `usersContent`) mounted and hidden via `.hidden` / `aria-hidden` while logged out or `!routeForbidden` (in `App.tsx`, `studioContent` mounts lazily after first visit, `settingsContent` including `#/settings/api` mounts only while `route.view === 'settings'`, `usersContent` mounts for admins, and CPT `SingleEditWorkspace` unmounts when leaving `view === 'cpt'` while preserving drafts in `editorDraftStore`).
- **Canonical Routing:** `#/builder` (including `?template=entry&type=pattern&entry=<id>`), `#/appearance/options`, `#/appearance/menus`, and entry/template `#/builder?...` URLs produce `redirectHash` targets in `#/studio` or `#/studio/entry/...`.
- **Single `<main>` Landmark:** `routeOwnsMain` switches `#admin-main` from `<main>` to `<div>` when mounting `PatternsPage` or `StudioWorkspace` so only one `<main>` landmark exists per view.

## Side Effects

- Synchronizes document `<title>` section text via `useI18n().setSection`.
- Locks `document.body.style.overflow = 'hidden'` and registers a `window` `keydown` (`Escape`) listener while the mobile navigation drawer (`mobileOpen`) is open.
- Emits navigation events through `onNavigateHash` without directly mutating `window.location` (managed by [App.tsx](../App.tsx)).

## Verification

- TypeScript check & Vite build (`cms/admin/package.json`):
  ```powershell
  npm --prefix cms/admin run typecheck
  npm --prefix cms/admin run test:nav
  npm --prefix cms/admin run build
  ```
- Standards, i18n, and navigation E2E checks (`cms/scripts/`):
  ```powershell
  python cms/scripts/check-standards.py
  node cms/scripts/check-i18n.mjs
  ```
