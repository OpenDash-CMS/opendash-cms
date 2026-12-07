# Settings → API & MCP (`#/settings/api`)

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("/swarm  Duyệt spec settings-api-mcp để triển khai luôn; đồng thời chạy song song bước soạn EGM Spec cho 2 gói patterns-inline-editor và field-controls-and-models-ux trên các worktree riêng", 2026-12-07)
- **Author:** Nova / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `3b4bf942`
- **Migrations:** `0` (`0` SQL migrations, `0` `sqlite_schema` changes)
- **New Dependencies:** `0` (`0` new Rust crates or npm packages)
- **Goldfish Review:** Round 1 Resolved (`egm-structural`, `egm-implementation-readiness` · 2026-12-07 · `3b4bf942`) — 0 remaining Blocker/Major ([report](reviews/settings-api-mcp/goldfish_review_report.md))
- **Related:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) · [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md) · [ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md) · [ADMIN_NAVIGATION_AND_EDIT_SCREEN.md](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) · [ai-agent-blueprint-mcp-and-tokens.md](ai-agent-blueprint-mcp-and-tokens.md) · [mcp-theme-authoring-and-oauth.md](mcp-theme-authoring-and-oauth.md)

---

## Overview

OpenDash currently mounts site-wide API token management (`ApiTokensPanel`), AI/API write audit logs (`ApiAuditLogPanel`), and MCP OAuth 2.1 connected applications (`OAuthAppsPanel`) at the bottom of the **Users** screen ([`UsersPanel.tsx`](../../cms/admin/src/features/users/UsersPanel.tsx)) below the human account list.

Following Owner confirmation (2026-12-07), this specification separates API & MCP integrations from user account administration into a dedicated **Settings → API & MCP** screen (`#/settings/api`):

1. **Sidebar & Routing (`System → Settings → API & MCP`):** Registers `#/settings/api` inside the `Settings` submenu (after `Email notifications`, before dynamic Settings options/plugin pages), adds single-pass `redirectHash: '#/settings/api'` aliases for `#/settings/mcp` and `#/settings/api-mcp`, and enforces `Role::Admin` RBAC (`403` for `Editor`) plus mandatory 2FA onboarding locks.
2. **Dedicated Settings Page & Lazy Loading:** Creates `cms/admin/src/features/settings/ApiMcpSettingsPage.tsx` and relocates `ApiTokensPanel`, `ApiTokenConnectBox`, `OAuthAppsPanel`, and `ApiAuditLogPanel` from `features/users/` into `features/settings/`. Removing those panels from `UsersPanel` ensures `#/users` manages human accounts exclusively and stops Admin boot from eagerly firing 3 background requests (`/api/admin/tokens`, `/api/admin/tokens/audit-logs?limit=50`, `/api/admin/oauth/clients`) when `#/settings/api` is not visited.
3. **Persistent Endpoints Card, Token Attribution & Style A Upgrade:** Adds a persistent **MCP & REST API Endpoints** sub-panel showing `<origin>/mcp` and `<origin>/api/v1` with copy actions (useful for 1-click OAuth 2.1 / DCR clients without creating a PAT), displays the already-returned `Account` (`username`) and `Scopes` badges on the API Tokens table (with localized `formatSiteDateTime` formatting), links `ApiAuditLogPanel` to `#/tools/activity`, and brings all relocated files to strict [Admin Design System Style A](../contracts/ADMIN_UI_STYLE_A.md) conformance.
4. **Docs, AI Reference, Localization & E2E Sync:** Updates `opendash://docs/ai` ([`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs)), `.agents/skills/opendash-theme-authoring/` (verified via `pack-plugin.py --verify`), Vietnamese/English `.po`/`.pot` + i18n inventory hashes, Admin docs, navigation tests, and Playwright E2E coverage.

---

## The Problem

1. **Domain Mismatch on `#/users`:**
   - `list_oauth_clients` in [`oauth_clients.rs`](../../cms/crates/opendash-engine/src/storage/oauth_clients.rs) lists site-wide OAuth 2.1 / Dynamic Client Registration (DCR) applications for `/mcp`, not per-user applications.
   - `list_api_tokens` in [`api_tokens.rs`](../../cms/crates/opendash-engine/src/storage/api_tokens.rs) returns site-wide tokens joined with `users.username`, and `list_agent_audit_compat` in [`auth_tokens.rs`](../../cms/crates/opendash-server/src/routes/auth_tokens.rs) returns site-wide agent activity.
   - Placing these panels under the user pagination table in [`UsersPanel.tsx`](../../cms/admin/src/features/users/UsersPanel.tsx) conflates human account management (roles, passwords, 2FA, sessions) with site integration settings.
2. **Poor Discoverability & Eager Boot Overhead:**
   - Administrators expect API keys and MCP integration settings under `System → Settings` alongside `Email notifications` (`#/settings/smtp`), rather than scrolling below the accounts table in `Users`.
   - In [`AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx), the `users` section stays eagerly mounted (hidden via `.hidden`) for Admin sessions so draft account modals survive transient `401` refreshes. Mounting `ApiTokensPanel`, `ApiAuditLogPanel`, and `OAuthAppsPanel` inside `UsersPanel` therefore triggers 3 unnecessary `/api/admin/tokens*` and `/api/admin/oauth/clients` HTTP requests on every Admin page load even when API/MCP settings are untouched.
3. **Missing Persistent Endpoint Info & Incomplete Token Table Context:**
   - `ApiTokenConnectBox` only appears immediately after creating a new PAT. Admins connecting web MCP clients via OAuth 2.1 + DCR (`POST /oauth/register`) do not create a PAT and currently have nowhere in Admin UI to inspect or copy `<origin>/mcp` or `<origin>/api/v1`.
   - `ApiTokensPanel` omits the creator account (`tok.username`) and `tok.scopes` summary even though `GET /api/admin/tokens` already returns both fields, and formats `last_used_at` by slicing raw ISO strings instead of using `formatSiteDateTime`.

---

## Goals

- **G1 — Canonical `System → Settings → API & MCP` Route (`#/settings/api`):**
  - Add `API & MCP` (`#/settings/api`) to `settings.children` in [`AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx) directly after `Email notifications` (`#/settings/smtp`) and before dynamic `settings` options/plugin pages.
  - Add single-pass `redirectHash: '#/settings/api'` normalization in [`router.ts`](../../cms/admin/src/shell/router.ts) for `#/settings/mcp` and `#/settings/api-mcp`.
  - Preserve `Role::Admin` RBAC (`isRouteAllowed` / `isViewAllowed` return `false` for `Editor`, showing `rbac-forbidden`) and mandatory 2FA onboarding lock (`mandatoryTwoFactorTargetHash` redirects until 2FA setup finishes).
- **G2 — Clean `#/users` Scope & Lazy Fetching:**
  - Remove `ApiTokensPanel` and `OAuthAppsPanel` from [`UsersPanel.tsx`](../../cms/admin/src/features/users/UsersPanel.tsx).
  - Mount `cms/admin/src/features/settings/ApiMcpSettingsPage.tsx` inside `settingsContent` (`route.sub === 'api'`) in [`App.tsx`](../../cms/admin/src/App.tsx) so `AdminShell` renders and fetches API/OAuth/audit data strictly when visiting `#/settings/api`.
- **G3 — Persistent Endpoints Card, Token Attribution & Strict Style A:**
  - Render `<AdminPageHeader eyebrow={__("Settings")} title={__("API & MCP")} ... />` and a persistent **MCP & REST API Endpoints** `<AdminSubPanel>` displaying `<origin>/mcp` (Streamable HTTP + OAuth 2.1 / DCR) and `<origin>/api/v1` with `Copy` `<AdminButton variant="secondary" size="sm">` controls, distinct per-row `aria-label`/`data-testid` attributes, and reliable clipboard copy feedback.
  - Relocate `ApiTokensPanel`, `ApiTokenConnectBox`, `OAuthAppsPanel`, and `ApiAuditLogPanel` into `cms/admin/src/features/settings/` and upgrade them to strict Style A (`ADMIN_CONTROL_CLASS`, `AdminEmptyState`, `AdminSubPanel`, `min-w-[640px]` responsive tables, zero raw `<button>`, zero double-shadow cards).
  - Add **Account** (`tok.username`) and **Scopes** badges to the API tokens table (7 columns total), format `last_used_at` via `formatSiteDateTime`, and add a pill link beside `Refresh` in `ApiAuditLogPanel` to `#/tools/activity` (`Full activity history`).
- **G4 — Cross-Repo Consistency (`schemas.rs`, Skills, L10n, Docs & Tests):**
  - Update `opendash://docs/ai` ([`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs)), `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` (verified with `pack-plugin.py --verify`), `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`, Admin documentation, `test-admin-navigation.mjs`, `cms/scripts/mcp_theme_oauth_e2e.py`, `cms/scripts/admin_sidebar_ia_e2e.py`, and `cms/scripts/cms_i18n_completeness_e2e.py`.

---

## Non-Goals

- **No SQL Migrations or Backend API Changes:** Keep `0065_admin_api_tokens.sql`, `0075_oauth_mcp_clients.sql`, `/api/admin/tokens*`, `/api/admin/oauth/*`, `/api/v1/*`, `/mcp`, and the OAuth consent flow (`#/oauth/authorize`) completely unchanged.
- **No Editor-Level API Tokens or OAuth Access:** API tokens, OAuth connected apps, and `#/settings/api` remain restricted to `Role::Admin` (Editors continue using `#/users/profile`).
- **No New Client Preferences or Settings Persistence:** Endpoint display uses `window.location.origin` (matching existing `ApiTokenConnectBox`) without adding `site_settings` keys or backend configuration tables.

---

## Open Questions

None. Owner confirmed on 2026-12-07 that API & MCP configuration should move out of `#/users` into **Settings** (`System → Settings → API & MCP` at `#/settings/api`).

---

## Critical User Journeys (CUJs)

### CUJ 1: Admin Connects an OAuth 2.1 MCP Client Without Minting a PAT
- **Given:** An Administrator signs in to `/admin/` and opens `System → Settings → API & MCP` (`#/settings/api`) via the sidebar or visits `#/settings/mcp`.
- **When:** The page loads (`#/settings/mcp` normalizes cleanly to `#/settings/api`), displaying the **MCP & REST API Endpoints** panel at the top.
- **Then:** The Administrator can immediately copy `<origin>/mcp` (for Claude Web, ChatGPT, or Cursor OAuth 2.1 + DCR) or `<origin>/api/v1` without creating a Personal Access Token, and can inspect/revoke connected OAuth clients in the **Connected OAuth Apps (MCP)** section below.

### CUJ 2: Admin Mints, Audits, and Revokes a Scoped API Token
- **Given:** The Administrator opens `#/settings/api` (including on a `390×844` mobile viewport).
- **When:** They enter a token name, pick a permission preset (e.g., `theme_developer` or `full_stack_developer`), and click **Create token**.
- **Then:** `ApiTokenConnectBox` reveals the one-time `od_pat_...` token with `MCP HTTP`, `Claude Desktop (stdio)`, and `REST API (curl)` snippets; the **Admin API Tokens** table displays the token name, creator account (`tok.username`), prefix, scopes badges (count + warning badge for `theme_code:write`, `plugin_code:write`, or `admin`), status, localized last-used timestamp (`formatSiteDateTime`), and **Revoke** action, with zero horizontal overflow outside scrollable table wrappers; **Recent AI & API Activity** displays recent token writes and links to `#/tools/activity`.

### CUJ 3: Clean `#/users` Screen, Lazy Boot Loading & Editor RBAC Guard
- **Given:** An Administrator visits `#/dashboard` or `#/users`, or an Editor attempts to navigate directly to `#/settings/api` or `#/settings/mcp`.
- **When:** The Administrator views `#/dashboard` or `#/users`, and the Editor opens `#/settings/api` or `#/settings/mcp`.
- **Then:** `#/users` displays only human account management (accounts table, filters, edit/password/sessions/2FA reset modals); Admin boot and `#/users` make zero requests to `/api/admin/tokens*` or `/api/admin/oauth/clients`; and Editors see `403 — Access denied` (`[data-testid="rbac-forbidden"]`) on `#/settings/api` and `#/settings/mcp`.

---

## Technical Plan (Architecture)

### 1. Routing, Breadcrumbs & Sidebar IA (`router.ts`, `AdminShellMenu.tsx`, `App.tsx`)

- **`cms/admin/src/shell/router.ts` (`parseAdminRoute`):**
  - Inside `if (first === 'settings')`, place the alias check directly after `if (sub === 'contact')` (`router.ts#L390`):
    ```ts
    if (sub === 'mcp' || sub === 'api-mcp') {
      return {
        view: 'settings',
        sub: 'api',
        rawHash: `#/settings/${sub}`,
        redirectHash: '#/settings/api',
      };
    }
    ```
  - Canonical `#/settings/api` resolves to `{ view: 'settings', sub: 'api', typeKey: undefined, rawHash: '#/settings/api' }`.
  - Existing `isRouteAllowed` and `isViewAllowed` already reject `view === 'settings'` for `role !== 'admin'`, so Editors are blocked from `#/settings/api`, `#/settings/mcp`, and `#/settings/api-mcp`.
  - `mandatoryTwoFactorTargetHash` locks all routes except `#/users/profile?tab=security|sessions`, so mandatory 2FA onboarding continues blocking `#/settings/api` until configured.
- **`cms/admin/src/shell/AdminShellMenu.tsx`:**
  - In `buildMenuTree`, append `{ label: __("API & MCP"), hash: '#/settings/api' }` to `settings.children` immediately after `{ label: __("Email notifications"), hash: '#/settings/smtp' }` (and before dynamic `settings` Options pages and Plugin pages).
  - In `getAdminSubLabel`, add `api: __("API & MCP")` so document `<title>`, `AdminShell` active child label, and breadcrumbs (`Administration / System / Settings / API & MCP`) resolve consistently.
- **`cms/admin/src/App.tsx`:**
  - Mount `<ApiMcpSettingsPage csrfToken={csrfToken} onApiError={handleApiError} />` in `settingsContent` when `route.sub === 'api'`.
  - **LOC Ratchet Compliance:** `cms/scripts/loc-baseline.json` pins `cms/admin/src/App.tsx` at `879` LOC (currently `868` LOC). Adding `import { ApiMcpSettingsPage } ...` (+1 line) and the `route.sub === 'api'` branch (+2 lines) results in `871` LOC (`<= 879` baseline).

### 2. UI Component Structure & Style A Compliance (`features/settings/` & `features/users/`)

- **Move & Upgrade 4 Components from `features/users/` to `features/settings/`:**
  - Move `ApiTokensPanel.tsx`, `ApiTokenConnectBox.tsx`, `OAuthAppsPanel.tsx`, and `ApiAuditLogPanel.tsx` into `cms/admin/src/features/settings/` via `git mv` (zero leftover files in `features/users/`; `../../` imports remain valid at the same folder depth).
  - Remove `ApiTokensPanel` and `OAuthAppsPanel` imports and JSX from `cms/admin/src/features/users/UsersPanel.tsx`.
- **Clipboard Copy Helper (shared by `ApiMcpSettingsPage.tsx` & `ApiTokenConnectBox.tsx`):**
  - Place a small helper (`copyTextWithFallback(value: string): Promise<boolean>`) in `ApiTokenConnectBox.tsx` (exported and imported by `ApiMcpSettingsPage.tsx`, avoiding extra tiny files while removing duplication):
    1. Attempt `if (navigator.clipboard?.writeText) { await navigator.clipboard.writeText(value); return true; }` inside `try/catch`.
    2. On missing `navigator.clipboard` or error (e.g., insecure HTTP test context), create a temporary `readonly` off-screen `<textarea>` (`position: fixed; opacity: 0; pointer-events: none`), select its contents, call `document.execCommand('copy')`, remove the node, and return the boolean result.
    3. Clear the `"Copied"` button state after `2000ms` via `window.setTimeout` (with unmount cleanup via ref); if `copyTextWithFallback` returns `false`, surface an inline `AdminAlert` (`tone="error"`) with `__("Copy failed")` (existing string in `cms/l10n/opendash.pot`).
- **New Page Container `cms/admin/src/features/settings/ApiMcpSettingsPage.tsx` (`<= 140` LOC):**
  - Mounted inside `AdminShell`'s `.od-admin-card` (`route.view === 'settings'`); therefore **must never wrap itself in a white shadowed card** (`ADMIN_UI_STYLE_A.md` §3).
  - Renders in order:
    1. `<AdminPageHeader eyebrow={__("Settings")} title={__("API & MCP")} description={__("Configure MCP server access, REST API bearer tokens, connected OAuth apps, and recent agent activity.")} />`
    2. Persistent `<AdminSubPanel aria-label={__("MCP and REST API Endpoints")}>`:
       - Compute `const origin = typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:18766';`, `const mcpUrl = `${origin}/mcp`;`, and `const restUrl = `${origin}/api/v1`;` **outside JSX** and render `<code>{mcpUrl}</code>` / `<code>{restUrl}</code>` inside JSX so [`i18n-inventory.mjs`](../../cms/scripts/i18n-inventory.mjs) does not emit spurious `jsx-template` or `jsx-text` failures.
       - Render the two endpoint rows (`MCP Server (Streamable HTTP + OAuth 2.1)` and `REST API v1 (Bearer token)`) with distinct `<AdminButton variant="secondary" size="sm">` buttons:
         - Row 1 (`mcp`): `data-testid="copy-mcp-endpoint"`, `aria-label={__("Copy MCP endpoint URL")}`
         - Row 2 (`rest`): `data-testid="copy-rest-endpoint"`, `aria-label={__("Copy REST API endpoint URL")}`
    3. `<ApiTokensPanel csrfToken={csrfToken} onApiError={onApiError} />` (which keeps rendering `<ApiAuditLogPanel onApiError={onApiError} />` inside `<section aria-label={__('API Tokens')}>`, preserving existing visual hierarchy)
    4. `<OAuthAppsPanel csrfToken={csrfToken} onApiError={onApiError} />`
- **Strict Style A Upgrades in Relocated Components:**
  - Note: Importing `AdminSubPanel` opts `ApiTokensPanel.tsx` into `check_admin_style_a.py` strict mode (`STRICT_OPT_IN_MARKERS`).
  - In `ApiTokensPanel.tsx`:
    - Replace ad-hoc `fieldClass` with `ADMIN_CONTROL_CLASS`.
    - Wrap `<form className="flex flex-wrap items-end gap-3" onSubmit={handleCreate}>` directly **inside** `<AdminSubPanel>` (`AdminSubPanelProps` only supports `'div' | 'section' | 'fieldset'`, never `as="form"`).
    - Replace the `0`-token empty `<div>` with `<AdminEmptyState>`.
    - Use `<table className="w-full min-w-[640px] text-left text-sm">` with **7 exact columns**: `Name`, `Account`, `Prefix`, `Scopes`, `Status`, `Last used`, `Actions`.
    - Render `tok.username` in `Account` (`<td className="px-3 py-2.5 text-xs text-zinc-700">{tok.username}</td>`).
    - Render `Scopes` in `<td className="px-3 py-2.5"><div className="flex flex-wrap gap-1">...</div></td>`: always show `<AdminBadge tone="neutral">{_n("{{count}} scope", "{{count}} scopes", tok.scopes.length)}</AdminBadge>` plus `<AdminBadge key={s} tone="warning">{s}</AdminBadge>` for each elevated scope in `tok.scopes.filter(s => s === 'theme_code:write' || s === 'plugin_code:write' || s === 'admin')`.
    - Format `tok.last_used_at` using `formatSiteDateTime(tok.last_used_at)` from `../../i18n/format.ts` (`__('Never')` when `null`, styled `whitespace-nowrap tabular-nums text-xs text-zinc-500`).
  - In `OAuthAppsPanel.tsx`:
    - Keep `aria-label={__('Connected OAuth Apps')}`, replace raw empty `<div>` with `<AdminEmptyState>`, and widen `<table className="w-full min-w-[640px] text-left text-sm">`.
  - In `ApiAuditLogPanel.tsx`:
    - Replace raw empty `<div>` with `<AdminEmptyState>`, widen `<table className="w-full min-w-[640px] text-left text-xs">`, and update the header row to `<div className="flex flex-wrap items-center justify-between gap-2">` with a right-side actions wrapper `<div className="flex flex-wrap items-center gap-2">` containing `<a href="#/tools/activity" data-testid="api-audit-full-history-link" className={RELATED_LINK_CLASS}>{__('Full activity history')}</a>` (using the exact `Related settings` pill style from [`GeneralSettingsPanel.tsx`](../../cms/admin/src/features/system/GeneralSettingsPanel.tsx) and [`ReadingSettingsPanel.tsx`](../../cms/admin/src/features/settings/ReadingSettingsPanel.tsx)) beside the `Refresh` `<AdminButton variant="secondary" size="sm">`.
  - Keep `ApiTokensPanel.tsx` <= 260 LOC, `OAuthAppsPanel.tsx` <= 150 LOC, `ApiAuditLogPanel.tsx` <= 100 LOC, and `ApiTokenConnectBox.tsx` <= 150 LOC (well below the 600 LOC ceiling).

### 3. Localization Inventory, AI Docs & Skill Sync

- **`cms/l10n/{opendash.pot,vi.po}` & `cms/scripts/check-i18n-inventory.json`:**
  - [`i18n-inventory.mjs`](../../cms/scripts/i18n-inventory.mjs) derives deterministic exception IDs from `sha256(JSON.stringify([file, kind, source, ordinal])).slice(0, 24)`.
  - Moving `ApiTokensPanel.tsx` from `cms/admin/src/features/users/` to `cms/admin/src/features/settings/` changes the `file` field of two existing technical/authored exception entries (`placeholder="cursor-agent"` and `tok.name` at lines 767–781 of `check-i18n-inventory.json`). S02 will update `"file"`, `"id"` (recomputed via `identity()`), and `"consumer"` (updated file path + line numbers) for those two entries, and ensure `node cms/scripts/check-i18n.mjs --strict` reports `0` failures.
  - Add all new English strings and Vietnamese translations (`"API & MCP"`, endpoint copy panel labels, `"Copy MCP endpoint URL"`, `"Copy REST API endpoint URL"`, `"{{count}} scope"` / `"{{count}} scopes"`, `"Full activity history"`, `"Configure MCP server access, REST API bearer tokens, connected OAuth apps, and recent agent activity."`, etc.) into `cms/l10n/opendash.pot` and `cms/l10n/vi.po`.
- **AI Docs & Theme Authoring Skill:**
  - Update `cms/crates/opendash-core/src/schemas.rs` (`Admin UI (#/users)` → `Admin UI (#/settings/api)` in `ai_docs_markdown()`).
  - Update `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` (`Admin #/users` → `Admin #/settings/api`) and verify the portable Antigravity plugin bundle with `python cms/packages/opendash-theme-kit/pack-plugin.py --verify` (which stages a temporary export without duplicating skill files in Git).

---

## Alternatives Considered

1. **Place `API & MCP` under `System → Settings → API & MCP` (`#/settings/api`) — CHOSEN:**
   - Aligns directly with `Settings → Email notifications (SMTP)` as site-wide system integration & credential configuration, keeps the top-level sidebar concise, preserves `Editor` exclusion via existing `settings` RBAC rules, and achieves lazy loading via `settingsContent` in `AdminShell`.
2. **Place `API & MCP` as a standalone top-level entry under `Site Tools` — REJECTED:**
   - Evaluated with Owner: `Site Tools` groups SEO, Redirects & 404, and Utilities (content/traffic/maintenance diagnostics), whereas bearer tokens, OAuth apps, and integration endpoints belong conceptually under `System → Settings`. Owner explicitly selected `Settings`.
3. **Keep `ApiTokensPanel` and `OAuthAppsPanel` at the bottom of `#/users` — REJECTED:**
   - Conflates site-wide API/MCP credentials with human user accounts, hurts discoverability, and eagerly runs 3 admin API fetches on every Admin boot.

---

## Non-Functional Requirements

- **Security & RBAC:** Strictly `Role::Admin`; `Editor` accounts continue receiving `403 — Access denied` in Admin UI (`isRouteAllowed`) and `403` on backend `/api/admin/tokens*` & `/api/admin/oauth/*`. Clipboard copy never logs or caches secrets; one-time PAT plaintext continues showing only inside `ApiTokenConnectBox` immediately after creation.
- **Performance:** Eliminates 3 eager Admin-boot API requests (`/api/admin/tokens`, `/api/admin/tokens/audit-logs`, `/api/admin/oauth/clients`) whenever an Administrator signs in to `#/dashboard`, `#/posts`, or `#/users` without opening `#/settings/api`.
- **Responsive & Accessibility:** Compliant with `ADMIN_UI_STYLE_A.md` across `1440×900` Desktop and `390×844` Mobile (`scrollWidth <= innerWidth`), `<AdminPageHeader>`, `<AdminSubPanel>`, `<AdminEmptyState>`, `overflow-x-auto` table wrapper with `min-w-[640px]`, distinct endpoint button `aria-label`s, and preserved `aria-label` landmarks.
- **Data Preservation & Rollback:** `0` SQL migrations and `0` persisted config changes; reverting commits restores the prior UI layout cleanly with zero DB or token state loss.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Key Changes |
| :--- | :--- | :--- |
| `cms/admin/src/shell/router.ts` | Modify | Support canonical `#/settings/api` and add `redirectHash: '#/settings/api'` aliases for `#/settings/mcp` & `#/settings/api-mcp`. |
| `cms/admin/src/shell/AdminShellMenu.tsx` | Modify | Add `{ label: __("API & MCP"), hash: '#/settings/api' }` to `settings.children` and `api: __("API & MCP")` to `getAdminSubLabel`. |
| `cms/admin/src/features/settings/ApiMcpSettingsPage.tsx` | Create | Settings page with `AdminPageHeader`, persistent `MCP & REST API Endpoints` (`<origin>/mcp`, `<origin>/api/v1`) copy panel, `ApiTokensPanel`, and `OAuthAppsPanel`. |
| `cms/admin/src/features/settings/ApiTokensPanel.tsx` | Move & Modify | Relocate from `features/users/`; adopt `ADMIN_CONTROL_CLASS`, `<AdminSubPanel><form ...>`, `AdminEmptyState`, `min-w-[640px]`, `formatSiteDateTime`, and add `Account` + `Scopes` columns. |
| `cms/admin/src/features/settings/ApiTokenConnectBox.tsx` | Move & Modify | Relocate from `features/users/`; export `copyTextWithFallback` for shared clipboard fallback with `ApiMcpSettingsPage.tsx`. |
| `cms/admin/src/features/settings/OAuthAppsPanel.tsx` | Move & Modify | Relocate from `features/users/`; adopt `AdminEmptyState` and `min-w-[640px]` table width. |
| `cms/admin/src/features/settings/ApiAuditLogPanel.tsx` | Move & Modify | Relocate from `features/users/`; adopt `AdminEmptyState`, `min-w-[640px]`, and add `Related settings`-styled pill link to `#/tools/activity` beside `Refresh`. |
| `cms/admin/src/features/users/UsersPanel.tsx` | Modify | Remove `ApiTokensPanel` and `OAuthAppsPanel` imports and JSX from `#/users`. |
| `cms/admin/src/App.tsx` | Modify | Mount `<ApiMcpSettingsPage>` for `route.sub === 'api'` (`<= 879` LOC baseline). |
| `cms/admin/scripts/test-admin-navigation.mjs` | Modify | Assert `settings.children` includes `['API & MCP', '#/settings/api']`, `#/settings/mcp` / `#/settings/api-mcp` redirects, and Editor `403` guard on `#/settings/api` & `#/settings/mcp`. |
| `cms/l10n/opendash.pot` & `cms/l10n/vi.po` | Modify | Add English/Vietnamese catalog entries for `API & MCP`, endpoints card, `Scopes`/`Account` headers, copy notices, and activity link. |
| `cms/scripts/check-i18n-inventory.json` | Modify | Recompute deterministic `identity()` hashes and `"consumer"` line numbers for the 2 moved `ApiTokensPanel.tsx` entries under `features/settings/`. |
| `cms/crates/opendash-core/src/schemas.rs` | Modify | Update `ai_docs_markdown()` (`Admin UI (#/users)` → `Admin UI (#/settings/api)`). |
| `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` | Modify | Update `#/users` reference to `#/settings/api` (verified via `pack-plugin.py --verify`). |
| `cms/admin/src/features/README.md`, `cms/admin/src/shell/README.md`, `docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md` | Modify | Document `ApiMcpSettingsPage` & relocated panels under `features/settings/` and `#/settings/api` under Settings navigation. |
| `cms/scripts/e2e_helpers.py`, `cms/scripts/mcp_theme_oauth_e2e.py`, `cms/scripts/admin_sidebar_ia_e2e.py`, `cms/scripts/cms_i18n_completeness_e2e.py` | Modify | Share Windows-safe Playwright lifecycle (`managed_playwright`, `stop_playwright_safely`), verify `#/settings/api` (endpoints card, PAT creation, `Account`/`Scopes` columns, OAuth client revocation), `#/settings/mcp` redirect, lazy zero-request boot & `#/users` separation, Editor `403`, `/settings/api` l10n coverage, and zero overflow (`1440×900` & `390×844`). |

### Slice S01: Admin Router, Sidebar Menu & API/MCP Settings Workspace

- **Dependencies:** Owner approval of this spec (`Status: Approved`); no backend/database dependencies (`0` migrations).
- **File Ownership:**
  - `cms/admin/src/shell/router.ts`
  - `cms/admin/src/shell/AdminShellMenu.tsx`
  - `cms/admin/src/features/settings/ApiMcpSettingsPage.tsx`
  - `cms/admin/src/features/settings/{ApiTokensPanel,ApiTokenConnectBox,OAuthAppsPanel,ApiAuditLogPanel}.tsx` *(moved via `git mv` from `cms/admin/src/features/users/`)*
  - `cms/admin/src/features/users/UsersPanel.tsx`
  - `cms/admin/src/App.tsx`
  - `cms/admin/scripts/test-admin-navigation.mjs`
- **Acceptance Criteria:**
  1. Sidebar `System → Settings` renders `API & MCP` (`#/settings/api`) after `Email notifications`, and `#/settings/mcp` / `#/settings/api-mcp` normalize via single-pass `redirectHash` to `#/settings/api`.
  2. `ApiMcpSettingsPage` renders `<AdminPageHeader>`, persistent `MCP & REST API Endpoints` (`<origin>/mcp` & `<origin>/api/v1`) with fallback-safe copy buttons (`copy-mcp-endpoint`, `copy-rest-endpoint`), `ApiTokensPanel` (7 columns including `Account` and `Scopes`, `formatSiteDateTime`, and nested `ApiAuditLogPanel` linking to `#/tools/activity`), and `OAuthAppsPanel`, passing `check_admin_style_a.py` with zero errors.
  3. `#/users` renders strictly human account management (`UsersPanel`) without `ApiTokensPanel` or `OAuthAppsPanel`, and opening `#/dashboard` or `#/users` issues zero requests to `/api/admin/tokens*` or `/api/admin/oauth/clients`.
  4. `App.tsx` remains `<= 879` LOC (`loc-baseline.json`), every new/moved `.tsx` file is `<= 600` LOC, `npm --prefix cms/admin run typecheck` and `npm --prefix cms/admin run test:nav` pass.
- **Rollback:** `git revert` the S01 commit(s) cleanly moves the 4 components back to `features/users/` and restores `UsersPanel.tsx`, `router.ts`, `AdminShellMenu.tsx`, and `App.tsx` with zero stored data impact.

### Slice S02: Localization, AI Docs/Skill Sync, Documentation & Browser E2E

- **Dependencies:** `Slice S01` (`features/settings/ApiTokensPanel.tsx` finalized before recomputing `check-i18n-inventory.json` hashes and line numbers).
- **File Ownership:**
  - `cms/l10n/{opendash.pot,vi.po}`
  - `cms/scripts/check-i18n-inventory.json`
  - `cms/crates/opendash-core/src/schemas.rs`
  - `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md`
  - `cms/admin/src/features/README.md`, `cms/admin/src/shell/README.md`, `docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md`
  - `cms/scripts/{e2e_helpers.py,mcp_theme_oauth_e2e.py,admin_sidebar_ia_e2e.py,cms_i18n_completeness_e2e.py}`
- **Acceptance Criteria:**
  1. `node cms/scripts/check-i18n.mjs --strict` passes with `0` failures after updating `opendash.pot`, `vi.po`, and the 2 relocated `ApiTokensPanel.tsx` entries (`id`, `file`, `consumer`) in `cms/scripts/check-i18n-inventory.json`.
  2. `opendash://docs/ai` (`schemas.rs`) and `remote-site-assembly.md` reference `#/settings/api`, and `python cms/packages/opendash-theme-kit/pack-plugin.py --verify` plus `python .agents/scripts/check-agent-artifacts.py` pass with zero errors.
  3. `cms/scripts/mcp_theme_oauth_e2e.py` passes end-to-end against real `opendash` + Chrome Playwright, proving `#/settings/api` endpoint copy card, PAT creation (`Account`/`Scopes` visible), OAuth 2.1 DCR consent + app revocation, `#/settings/mcp` redirect, lazy zero-request boot & `#/users` separation, and zero horizontal overflow at `1440×900` and `390×844`; `admin_sidebar_ia_e2e.py` also verifies Editor `403` on `#/settings/api` and `#/settings/mcp`.
  4. Admin/module docs accurately reflect `features/settings/` and `#/settings/api`, and `python cms/scripts/check-plans.py` + `python cms/scripts/check-tier1-fast.py` pass with zero errors.
- **Rollback:** `git revert` S02 restores previous docs, `.po`/`.pot`/inventory entries, `schemas.rs` string, skill reference, and E2E scripts.

### Verification Plan

1. **Tier 0 (after Slice S01, before S02 — no full build/tests):**
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run test:nav`
   - `python cms/scripts/run-tests.py --check`
2. **Tier 1 (single batch after Slice S02 + `git fetch origin main && git merge origin/main`):**
   - `python cms/scripts/check-tier1-fast.py` (covers `check-standards.py` + `--self-test` + `check_admin_style_a.py`, `check-plans.py` + `--self-test`, `check-agent-artifacts.py`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`)
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run build`
   - `npm --prefix cms/admin run test:nav`
   - `python cms/packages/opendash-theme-kit/pack-plugin.py --verify`
   - `python cms/scripts/run-tests.py --changed --runner nextest`
3. **Browser Acceptance (Playwright Chrome E2E on disposable site using built worktree binary):**
   - Build binary (`cargo build --manifest-path cms/Cargo.toml --bin opendash`) after `npm --prefix cms/admin run build` so embedded assets include the new Admin bundle, resolving the executable at `<shared-or-isolated-target>/debug/opendash(.exe)`.
   - `python cms/scripts/mcp_theme_oauth_e2e.py --binary <built-opendash>` (verifies `#/settings/api`, `#/settings/mcp` redirect, PAT creation, OAuth 2.1 DCR + revoke, lazy boot & `#/users` separation, and `1440×900` + `390×844` zero overflow).
   - `python cms/scripts/admin_sidebar_ia_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>` (regression check for sidebar IA, `Settings` menu, Vietnamese labels, and Editor `403` incl. `#/settings/api` & `#/settings/mcp`).
   - `python cms/scripts/admin_ops_ux_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>` (regression check for `#/users` filters/modals and SMTP/Settings screens).
   - `python cms/scripts/cms_i18n_completeness_e2e.py --binary <built-opendash>` (if invoked by changed-scope coverage, verifies `/settings/api` alongside `/settings/*`).
4. **Tier 2:** Deferred to batch release schedule per `AGENTS.md`.
