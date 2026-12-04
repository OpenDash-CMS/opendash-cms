# AI Theme Authoring (Full Code + `functions.js`), Non-Active Theme Preview & OAuth 2.1 / DCR for MCP

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-04)
- **Author:** Nova / Elephant
- **Date:** 2026-12-04
- **Baseline:** `origin/main@7e4b6850` (migrations `0001`–`0074` incl. `0074_contact_form_google_sheets.sql`)
- **Migrations:** `1` (reserved `0075_oauth_mcp_clients.sql`, `+11` `sqlite_schema` objects including `sqlite_autoindex_*` — within `1,024` schema budget)
- **New Dependencies:** `0` (reuses `axum`, `serde_json`, `sha2`, `base64`, `url`, `sqlx` already in `cms/Cargo.toml`)
- **Goldfish Review:** Round 1 (`egm-design`, `egm-implementation-readiness` · 2026-12-04 · `origin/main@044f066f`) — 2 Blockers, 6 Majors, 3 Minors, 2 Nits all resolved; 0 remaining Blocker/Major ([report](reviews/mcp-theme-authoring-and-oauth/goldfish_review_report.md))
- **Related:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) · [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md) · [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md) · [agent-api-v1-and-mcp-v2.md](agent-api-v1-and-mcp-v2.md) · [live-editable-auto-discovered-themes.md](live-editable-auto-discovered-themes.md)

---

## Overview

OpenDash already ships Agent REST API v1 (`/api/v1/*`, 46 paths), Built-in MCP Server v2 (`/mcp`, 52 tools), and the Admin Theme Code Editor ([PR #674](https://github.com/thientran2359/opendash-cms/pull/674)). However, an AI agent connected remotely via `/mcp` still cannot create, fork, read, edit, validate, or preview theme source code (HTML, CSS, JSON, JS assets, or `functions.js`), and web-based AI clients (Claude Web, ChatGPT, Cursor) still require manually copying and pasting `od_pat_...` bearer tokens.

This specification closes both gaps in one cohesive delivery:
1. **AI Theme Authoring & Non-Active Theme Preview (`/api/v1/themes/*` + MCP tools):** Grants AI agents full theme authoring capabilities (including `functions.js`) gated by a dedicated, opt-in `theme_code:write` scope, with atomic multi-file batch writes (`write_theme_files`), `file:line:col` validation diagnostics, and non-active theme route preview (`preview_theme_route`) against real site content before activation.
2. **OAuth 2.1 + Dynamic Client Registration (DCR) for `/mcp`:** Adds standard RFC 9728 / RFC 8414 discovery, RFC 7591 DCR, PKCE `S256` authorization flow with an explicit Admin Consent UI, refresh token rotation with reuse detection, RFC 7009 revocation, and a Connected Apps management panel in `#/users`.
3. **Live-Tested API/MCP Fixes:** Returns structured `404` JSON errors for undeclared `type_key` on `/api/v1/content-types/{type_key}/entries` and emits the `MCP-Protocol-Version` HTTP response header on `POST /mcp`.

---

## The Problem

1. **Theme Code Editor is locked to Cookie Admin UI (`/api/admin/themes/{theme_id}/files*`):**
   - `routes/themes/file_editor.rs` requires `require_admin` / `require_admin_with_csrf`, which rejects scoped Bearer tokens (`403`).
   - Remote AI agents via `/mcp` have no `create_theme`, `fork_theme`, `list_theme_files`, `read_theme_file`, `write_theme_file`, `write_theme_files` (atomic batch), `delete_theme_file`, `validate_theme`, `reload_theme`, or `delete_theme` tools.
2. **No safe non-active theme preview via API/MCP:**
   - An AI agent building a new theme cannot render `/` or `/blog` with that theme against real site data without activating it globally first.
3. **No OAuth 2.1 / DCR for remote MCP clients:**
   - `GET /mcp` and `POST /mcp` return `401` without a `WWW-Authenticate` `resource_metadata` challenge; web connectors that mandate OAuth 2.1 + DCR cannot connect without manual PAT setup.
4. **Two minor API/MCP protocol gaps observed in live testing on `https://opendashcms.com`:**
   - `GET /api/v1/content-types/__nonexistent__/entries` returns `200 OK` `{"items": []}` instead of `404` JSON error.
   - `POST /mcp` does not include the `MCP-Protocol-Version` header on HTTP responses.

---

## Goals

- **G1 — Dedicated `theme_code:write` Scope & Full Theme Authoring:**
  - Add `ApiScope::ThemeCodeWrite` (`"theme_code:write"`) and `TokenPreset::ThemeDeveloper` (plus opt-in selection in Custom PATs and OAuth consent). Keep `SafeDraftAssistant` and `FullSiteBuilder` unchanged so existing tokens do not gain code-write access silently.
  - Allow AI agents with `theme_code:write` to create, fork, read, edit, batch-write, validate, reload, and delete editable folder themes (`themes/<slug>/`), **including `functions.js`**, while blocking writes to built-in read-only themes (`403`).
- **G2 — Atomic Batch Writes & Non-Active Theme Preview:**
  - Provide `write_theme_files` (`POST /api/v1/themes/{slug}/files/batch`) that stages all edits in a temporary copy, runs full V1 validation (`validate_theme_files`), and commits atomically under `package_fs::gate().write()` — rolling back on any failure with structured `file:line:col` diagnostics.
  - Provide `preview_theme_route` (`POST /api/v1/themes/{slug}/preview`) to render any public route (`/`, `/blog`, `/posts/...`) using the target folder theme in isolation without changing the active theme.
- **G3 — OAuth 2.1 + DCR (`0075_oauth_mcp_clients.sql`):**
  - Implement RFC 9728 (`/.well-known/oauth-protected-resource`), RFC 8414 (`/.well-known/oauth-authorization-server`), `WWW-Authenticate` on `/mcp` `401`, RFC 7591 (`POST /oauth/register`), OAuth 2.1 PKCE `S256` (`GET /oauth/authorize`, `POST /api/admin/oauth/authorize/decision`, `POST /oauth/token` with refresh rotation + reuse detection), and RFC 7009 (`POST /oauth/revoke`).
  - Enforce identical Bearer guardrails (hard deny-list on `/api/admin/{users,tokens,smtp,operations,oauth}`, Safe Mode `503`, `storage/restore.rs` cleanup, `runtime/api-audit.jsonl`).
- **G4 — Admin Consent UI, Connected Apps & AI Docs/Prompts:**
  - Add `#/oauth/authorize` consent page (with a prominent warning badge when `theme_code:write` is requested) and Connected OAuth Apps list/revoke UI in `#/users`.
  - Update `opendash://docs/ai` and add MCP prompts `create_new_theme` and `customize_existing_theme`.
  - Fix the 2 observed API/MCP protocol gaps (`404` for unknown `type_key`, `MCP-Protocol-Version` response header).

## Non-Goals

- **No Plugin Code Editing/Upload via MCP:** `plugins/` remains outside `/api/v1/*` and `/mcp`.
- **No Editing Built-In Themes in Place:** Built-in themes (`opendash-starter`, etc.) remain read-only; AI agents must `fork_theme` to a folder theme first.
- **No Third-Party IdP / Social SSO:** OpenDash acts as its own OAuth 2.1 Authorization Server for Admin users connecting MCP clients.
- **No Wildcard CORS on `/api/admin/*`:** Admin endpoints stay same-origin + CSRF protected.

---

## Open Questions

*(None. Owner confirmed on 2026-12-04 that AI agents should be able to edit all theme files including `functions.js` under explicit permission, and that OAuth 2.1 / DCR should be included in this release.)*

---

## Critical User Journeys (CUJs)

1. **CUJ-1 — 1-Click OAuth 2.1 + DCR Connection from MCP Client:**
   - **Given** an unauthenticated MCP client connects to `https://example.com/mcp`.
   - **When** the server responds `401` with `WWW-Authenticate: Bearer resource_metadata="https://example.com/.well-known/oauth-protected-resource"`, the client discovers `/.well-known/oauth-authorization-server`, registers via `POST /oauth/register`, and opens `GET /oauth/authorize` with PKCE `S256`.
   - **Then** the Admin logs in at `/admin/#/oauth/authorize`, reviews the requested scopes (seeing a high-risk warning if `theme_code:write` is included), clicks **Approve**, and the client exchanges the code at `POST /oauth/token` for `od_oat_...` + `od_ort_...` to call `/mcp`.
2. **CUJ-2 — AI Agent Creates & Previews a Brand-New Theme Without Breaking Live Site:**
   - **Given** an AI agent holds a token with `theme_code:write`, `site:read`, and `mcp:access`.
   - **When** it calls `create_theme(slug="acme-v1")`, `write_theme_files` (writing `theme.json`, templates, `blocks/`, `patterns/`, `assets/style.css`, and `functions.js`), `validate_theme`, and `preview_theme_route(slug="acme-v1", route="/")`.
   - **Then** the server validates all files atomically, renders `/` using `acme-v1` against real site data while visitors still see the existing live theme, and only switches live after `activate_theme`.
3. **CUJ-3 — AI Agent Forks & Customizes an Existing Theme:**
   - **Given** the site runs `opendash-starter` (built-in) or an active folder theme.
   - **When** the agent calls `fork_theme(source_slug="opendash-starter", new_slug="acme-custom")`, `list_theme_files`, `read_theme_file`, `write_theme_file` (with `If-Match` ETag), and `preview_theme_route`.
   - **Then** the forked theme is edited safely without touching `opendash-starter` or the active site until approved.
4. **CUJ-4 — Security Guardrails, Refresh Rotation & Revocation:**
   - **Given** a `SafeDraftAssistant` token (missing `theme_code:write`) or an OAuth client whose refresh token is replayed after rotation, or a site restore event.
   - **When** the token attempts `write_theme_file`, or edits a built-in theme, or replays a rotated refresh token, or the Admin revokes the app in `#/users`.
   - **Then** unauthorized writes return `403`, built-in edits return `403`, Safe Mode returns `503`, replayed refresh tokens revoke the entire `token_family_id`, and `storage/restore.rs` wipes `oauth_tokens`, `oauth_auth_codes`, and `oauth_clients`.

---

## Technical Plan (Architecture)

### 1. Scope `theme_code:write` (`cms/crates/opendash-core/src/api_auth.rs`)

- Add `ApiScope::ThemeCodeWrite` (`"theme_code:write"`).
- Add `TokenPreset::ThemeDeveloper` (`"theme_developer"`) containing `SiteRead`, `ContentRead`, `ContentWrite`, `BuilderWrite`, `DesignWrite`, `MediaWrite`, `ThemeCodeWrite`, `McpAccess` (no `ContentPublish` or `SchemaWrite` by default; `FullSiteBuilder` remains unchanged for backward safety).
- All Bearer mutations on `/api/v1/themes/*` (except read/validate/preview) require `require_api_scope_for_mutation(&headers, &state.db, &state.recovery, ApiScope::ThemeCodeWrite)`.

### 2. Shared Theme File Editor Service & `/api/v1/themes/*`

Extract reusable file/validation/staging logic from `cms/crates/opendash-server/src/routes/themes/file_editor*.rs` into focused `storage/theme/` modules (`editor_ops.rs`, `batch_ops.rs`, `preview_loader.rs`, each `<= 600` LOC, 0 SQL in `routes/`) so Admin Cookie routes and `/api/v1/themes/*` + MCP share one implementation:

- `POST /api/v1/themes` (`ThemeCodeWrite` + `AdmittedMutation`) → `create_theme`: scaffolds a valid V1 folder theme under `themes/<slug>/`, validates slug & non-collision, syncs metadata.
- `POST /api/v1/themes/{slug}/fork` (`ThemeCodeWrite` + `AdmittedMutation`) → `fork_theme`: copies an existing folder theme or built-in theme (using `load_theme_files_from_dir` / builtin theme files) into `themes/<new_slug>/`, updates `theme_id`/`name` in `theme.json`, validates & registers in DB.
- `GET /api/v1/themes/{slug}/files` (`SiteRead`) → `list_theme_files`: lists all theme files with size, kind, editable flag.
- `GET /api/v1/themes/{slug}/files/{*path}` (`SiteRead`) → `read_theme_file`: returns UTF-8 content + SHA-256 `etag`.
- `PUT /api/v1/themes/{slug}/files/{*path}` (`ThemeCodeWrite` + `AdmittedMutation`) → `write_theme_file`: supports `If-Match`, allows all V1 theme paths including `functions.js`, runs `validate_put_candidate` + `file:line:col` diagnostics, reloads if active.
- `POST /api/v1/themes/{slug}/files/batch` (`ThemeCodeWrite` + `AdmittedMutation`) → `write_theme_files`:
  - Accepts `{ files: [{ path, content?, delete? }], message? }` (max 50 operations, max 4 MiB total). Rejects duplicate `path` entries, missing/ambiguous `content` vs `delete`, deleting `theme.json`, or changing `theme.json` `theme_id` (`409`). Uses `sanitize_rel_path_str(raw_path)` (no `OriginalUri` dependency).
  - **Lock-free validation + Windows-safe commit:** Reads existing files (preserving binary assets) under `package_fs::gate().read()`, drops the guard **before** applying edits in temp staging and running `validate_theme_files_detailed` (returning `422` with `file:line:col` diagnostics on failure). Only after validation passes acquires `package_fs::gate().write()`, re-checks digest, performs a Windows-safe swap (`themes/<slug>` → `.bak-<slug>-<id>`, rename staging → `themes/<slug>`, remove backup, rolling back on error), and calls `sync_theme_metadata_after_disk_change` + `refresh_active_theme_runtime` if active.
- `DELETE /api/v1/themes/{slug}/files/{*path}` (`ThemeCodeWrite` + `AdmittedMutation`) → `delete_theme_file`.
- `POST /api/v1/themes/{slug}/validate` (`SiteRead`) → `validate_theme`: validates disk files via `validate_theme_files_detailed` and returns `{ valid, diagnostics: [...] }`.
- `POST /api/v1/themes/{slug}/reload` (`ThemeCodeWrite` + `AdmittedMutation`) → `reload_theme`.
- `DELETE /api/v1/themes/{slug}` (`ThemeCodeWrite` + `AdmittedMutation`) → `delete_theme`: deletes a **non-active** editable folder theme; rejects active or built-in themes with `409`/`403`.
- `POST /api/v1/themes/{slug}/preview` (`SiteRead`) → `preview_theme_route`:
  - Accepts `{ route: "/...", locale?: "en" }`. Rejects non-public prefixes (`/api/`, `/admin/`, `/mcp`, `/oauth/`, `/.well-known/`) with `400`.
  - Validates the folder theme via `storage::theme::preview_loader::load_preview_active_theme_with_diagnostics(themes_root, slug)` (reusing `storage::overrides::preview_theme::build_active_theme_from_dir`; returns `422` with `file:line:col` diagnostics if invalid).
  - Routes through `routes/public.rs` (`PublicRenderServices { preview_theme: Some(target_theme), ... }` + `render_home_for_locale` / `public_content` dispatch) rendering only published content, without running non-active `functions.js` hooks, without writing `ExtensionRenderCache` / `ThemeCompositionCache`, and without recording `not_found_logs`.
  - Returns `{ status: u16, content_type: String, html: String, headers: BTreeMap<String, String>, warnings: Vec<String> }`.
- **Live-tested fixes:**
  - `GET /api/v1/content-types/{type_key}/entries`: reuse `load_content_type_definition(&state.db, &type_key).await?.is_none()` in `entries.rs` and return `404` `ApiV1Error` (`content_type_not_found`) if undeclared.
  - `POST /mcp`: attach `MCP-Protocol-Version` response header on **all** successful `POST /mcp` JSON-RPC responses (`2025-03-26` or `2024-11-05`).

### 3. OAuth 2.1 + DCR (`0075_oauth_mcp_clients.sql` & `storage/oauth.rs`)

- **Schema (`cms/migrations/0075_oauth_mcp_clients.sql`, `+11` `sqlite_schema` objects including `sqlite_autoindex_*`):**
  - `oauth_clients` (`client_id TEXT PRIMARY KEY`, `client_name TEXT`, `redirect_uris_json TEXT`, `token_endpoint_auth_method TEXT`, `client_secret_hash TEXT`, `grant_types_json TEXT`, `scopes_json TEXT`, `created_by_ip TEXT`, `created_at TEXT`, `revoked_at TEXT`).
  - `oauth_auth_codes` (`code_hash TEXT PRIMARY KEY`, `client_id TEXT`, `user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE`, `redirect_uri TEXT`, `scopes_json TEXT`, `code_challenge TEXT`, `resource TEXT`, `expires_at TEXT`, `consumed_at TEXT`).
  - `oauth_tokens` (`id TEXT PRIMARY KEY`, `client_id TEXT`, `user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE`, `token_family_id TEXT`, `access_token_hash TEXT UNIQUE`, `refresh_token_hash TEXT UNIQUE`, `scopes_json TEXT`, `resource TEXT`, `access_expires_at TEXT`, `refresh_expires_at TEXT`, `rotated_at TEXT`, `revoked_at TEXT`, `last_used_at TEXT`, `created_at TEXT`).
  - Indexes on `oauth_tokens(client_id)`, `oauth_tokens(token_family_id)`, `oauth_auth_codes(client_id)`; opportunistic pruning of expired codes and expired+revoked tokens on issuance.
- **Scope Ceiling:** `ApiScope::LegacyAdmin` (`"admin"`) is **explicitly forbidden** (`invalid_scope`) in `scopes_supported`, DCR registration, `/oauth/authorize`, `/api/admin/oauth/authorize/context`, and `/api/admin/oauth/authorize/decision`.
- **Endpoints (`cms/crates/opendash-server/src/routes/oauth/`):**
  - `GET /.well-known/oauth-protected-resource` (RFC 9728): returns `{ resource: "<origin>/mcp", authorization_servers: ["<origin>"], scopes_supported: [...], bearer_methods_supported: ["header"] }`.
  - `GET /.well-known/oauth-authorization-server` (RFC 8414): returns `{ issuer, authorization_endpoint, token_endpoint, registration_endpoint, revocation_endpoint, response_types_supported: ["code"], grant_types_supported: ["authorization_code", "refresh_token"], code_challenge_methods_supported: ["S256"], token_endpoint_auth_methods_supported: ["none", "client_secret_post", "client_secret_basic"], scopes_supported: [...] }`.
  - `POST /oauth/register` (RFC 7591 DCR + `AdmittedMutation`): validates `redirect_uris` (must be `https://` or loopback `http://127.0.0.1` / `http://[::1]` / `http://localhost`, no `#` fragment, no wildcards), bounded IP rate limiter (10/hour with stale-entry eviction), max 64 active clients.
  - `GET /oauth/authorize`: validates `client_id`, exact `redirect_uri`, `response_type=code`, mandatory `code_challenge_method=S256` & `code_challenge` (43–128 chars), `scope` (excluding `"admin"`), `state`, optional `resource`; redirects `302` to `/admin/#/oauth/authorize?...` (URL-encoded query params).
  - `GET /api/admin/oauth/authorize/context` (`require_admin`): re-validates query params against `oauth_clients` and returns `{ client_id, client_name, redirect_uri, redirect_origin, scopes, state, code_challenge, resource }` for Consent UI.
  - `POST /api/admin/oauth/authorize/decision` (`require_admin_with_csrf` + `AdmittedMutation`): re-validates `client_id`, exact `redirect_uri`, `code_challenge` (`S256`), `scopes` (subset of `scopes_supported` & client's `scopes_json`, never `"admin"`), and `resource`; creates 5-min single-use `od_oac_...` code (if approved) or `access_denied` error; returns `{ redirect_to }`.
  - `POST /oauth/token` (`AdmittedMutation`): `application/x-www-form-urlencoded` inside `BEGIN IMMEDIATE` transactions in `storage/oauth.rs`:
    - `authorization_code`: verifies `redirect_uri == oauth_auth_codes.redirect_uri`, `client_id == oauth_auth_codes.client_id`, constant-time `client_secret` (for confidential clients), RFC 7636 `code_verifier` (43–128 chars) PKCE `S256`, `resource` matching `<origin>/mcp` if set, and single-use consumption.
    - `refresh_token`: verifies `client_id` (+ `client_secret` if confidential) and `oauth_clients.revoked_at IS NULL`; rotates `od_oat_...` (1h) + `od_ort_...` (30d); if an already-rotated refresh token is presented, revokes entire `token_family_id`.
  - `POST /oauth/revoke` (RFC 7009 + `AdmittedMutation`): revokes access or refresh token (and its family).
  - `GET /api/admin/oauth/clients` (`require_admin`) & `DELETE /api/admin/oauth/clients/{client_id}` (`require_admin_with_csrf` + `AdmittedMutation`): list and revoke connected OAuth apps.
- **Auth, Restore & Standards Integration:**
  - `auth.rs`: rename `extract_bearer_pat` → `extract_bearer_token` to accept both `od_pat_` and `od_oat_` (64 hex chars); `load_active_bearer_token` routes `od_oat_` to `storage/oauth.rs::load_active_oauth_access_token` (requiring `oauth_clients.revoked_at IS NULL`); dispatch `touch_token_last_used` to `admin_api_tokens` or `oauth_tokens`.
  - `storage/restore.rs`: inside `validate_and_rebase_copy`, delete `oauth_tokens`, `oauth_auth_codes`, and `oauth_clients` right next to `DELETE FROM admin_api_tokens`.
  - `routes/mcp_http/mod.rs`: shared `401` helper across `POST`, `GET`, and `DELETE` emits `WWW-Authenticate: Bearer resource_metadata="<origin>/.well-known/oauth-protected-resource"`.
  - `cms/scripts/check-standards.py` & `docs/contracts/M8_WRITER_INVENTORY.md`: register canonical handler paths in `app.rs` (`crate::routes::oauth::*`) for `/oauth/register`, `/oauth/token`, `/oauth/revoke` as protocol-exempt public OAuth endpoints without relaxing any `/api/admin/*` CSRF rule, and document all new `AdmittedMutation` writers.

### 4. Admin UI & MCP Prompts/Docs

- `cms/admin/src/features/users/OAuthAuthorizePage.tsx` (mounted at `#/oauth/authorize` in `App.tsx` / `router.ts`): displays app name, `redirect_uri` origin, requested scopes with plain-language descriptions and a **high-risk warning banner** if `theme_code:write` is requested, plus Approve/Deny actions.
- `cms/admin/src/features/users/OAuthAppsPanel.tsx`: lists connected OAuth clients & active sessions in `#/users`, with 1-click **Revoke**.
- `cms/admin/src/features/users/ApiTokensPanel.tsx`: adds `ThemeDeveloper` preset & `theme_code:write` checkbox with warning.
- `cms/crates/opendash-server/src/mcp/{prompts.rs,resources.rs}` & `routes/mcp_http/{dispatch.rs,tools_theme.rs}`: add the 11 new theme authoring/preview MCP tools, update `opendash://docs/ai`, and add `create_new_theme` + `customize_existing_theme` prompts.

---

## Alternatives Considered

1. **Reuse `design:write` for Theme Code & `functions.js`:** *Rejected* — `design:write` only edits visual options/tokens/overrides; granting arbitrary `functions.js` execution to existing `FullSiteBuilder` tokens would silently escalate privileges.
2. **File-by-file writes without atomic batching:** *Rejected* — creating a block requires both `blocks/<slug>/block.json` and `blocks/<slug>/render.html`; atomic `write_theme_files` prevents half-broken states and reduces AI round-trips.
3. **Store OAuth state in memory instead of SQLite:** *Rejected* — server restarts would invalidate registered MCP clients and refresh tokens; 3 small SQLite tables (`+6` schema objects) fit comfortably inside the `1,024` schema budget.

## Non-Functional Requirements

- **Security:** SHA-256 hashed secrets/codes/tokens at rest; mandatory PKCE `S256`; exact `redirect_uri` match; DCR rate-limiting and client cap (`64`); `oauth_*` tables cleared on restore; `theme_code:write` isolated from `SafeDraftAssistant`/`FullSiteBuilder`; built-in themes strictly read-only.
- **File Size & Layering:** All new Rust/TS files `<= 600` LOC; 100% SQL inside `storage/`; 0 new Cargo/npm dependencies.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Migrations & Core:**
  - `cms/migrations/0075_oauth_mcp_clients.sql` *(create)*
  - `cms/crates/opendash-core/src/api_auth.rs` *(modify: add `ThemeCodeWrite`, `ThemeDeveloper`)*
- **Storage & Auth:**
  - `cms/crates/opendash-server/src/storage/oauth.rs` *(create: OAuth clients, auth codes, tokens, rotation, revocation)*
  - `cms/crates/opendash-server/src/storage/mod.rs` *(modify: export `oauth`)*
  - `cms/crates/opendash-server/src/storage/restore.rs` *(modify: clear `oauth_*` tables on restore)*
  - `cms/crates/opendash-server/src/storage/theme/{editor_ops,batch_ops,preview_loader}.rs` *(create: split `<= 600` LOC each — theme file CRUD/fork, atomic batch stage+validate+swap, non-active `ActiveTheme` loader)*
  - `cms/crates/opendash-server/src/storage/theme/mod.rs` *(modify: export `editor_ops`, `batch_ops`, `preview_loader`)*
  - `docs/contracts/M8_WRITER_INVENTORY.md` *(modify: document new `AdmittedMutation` routes)*
  - `cms/crates/opendash-server/src/auth.rs` *(modify: `od_oat_` lookup)*
- **Routes & MCP:**
  - `cms/crates/opendash-server/src/routes/themes/file_editor.rs` *(modify: delegate to shared `editor_ops`)*
  - `cms/crates/opendash-server/src/routes/api_v1/themes.rs` *(create: `/api/v1/themes*` authoring + preview endpoints)*
  - `cms/crates/opendash-server/src/routes/api_v1/{mod.rs,openapi.rs,entries.rs}` *(modify: mount themes router, OpenAPI paths, `404` unknown `type_key`)*
  - `cms/crates/opendash-server/src/routes/oauth/{mod.rs,discovery.rs,endpoints.rs,admin.rs}` *(create: `.well-known`, `/oauth/*`, `/api/admin/oauth/*`)*
  - `cms/crates/opendash-server/src/routes/mod.rs` & `cms/crates/opendash-server/src/app.rs` *(modify: mount OAuth & discovery routes)*
  - `cms/crates/opendash-server/src/routes/mcp_http/{mod.rs,dispatch.rs,tools_theme.rs}` *(modify/create: `WWW-Authenticate`, `MCP-Protocol-Version` header, 11 theme authoring/preview MCP tools)*
  - `cms/crates/opendash-server/src/mcp/{prompts.rs,resources.rs}` *(modify: `create_new_theme`, `customize_existing_theme`, updated `docs/ai`)*
- **Admin UI, Standards & Tests:**
  - `cms/admin/src/api/oauth.ts` *(create)* & `cms/admin/src/api/auth.ts` *(modify)*
  - `cms/admin/src/features/users/{OAuthAuthorizePage.tsx,OAuthAppsPanel.tsx,ApiTokensPanel.tsx,UsersPanel.tsx}` *(create/modify)*
  - `cms/admin/src/{App.tsx,shell/router.ts}` *(modify: `#/oauth/authorize` route)*
  - `cms/l10n/{opendash.pot,vi.po}` *(modify)*
  - `cms/scripts/check-standards.py` *(modify: OAuth public protocol exemptions)*
  - `cms/crates/opendash-server/tests/{theme/api_v1_themes.rs,ops/oauth_mcp.rs}` *(create)*
  - `cms/scripts/mcp_theme_oauth_e2e.py` *(create)*

### Slice S01: `theme_code:write` Scope, OAuth Migration `0075`, `storage/oauth.rs` & Auth/Restore Wiring
- **Dependencies:** None.
- **File Ownership:** `cms/migrations/0075_oauth_mcp_clients.sql`, `cms/crates/opendash-core/src/api_auth.rs`, `cms/crates/opendash-server/src/storage/{mod.rs,oauth.rs,restore.rs}`, `cms/crates/opendash-server/src/auth.rs`, `cms/scripts/check-standards.py`.
- **Acceptance Criteria:**
  - `ApiScope::ThemeCodeWrite` (`"theme_code:write"`) and `TokenPreset::ThemeDeveloper` serialize/parse cleanly; `SafeDraftAssistant` and `FullSiteBuilder` do NOT include `ThemeCodeWrite`.
  - Migration `0075` applies cleanly and stays well within the `1,024` schema budget (`compiled_schema_budget` passes).
  - `auth.rs` authenticates both `od_pat_` and `od_oat_` tokens with identical scope/deny-list/Safe Mode semantics.
  - `storage/restore.rs` deletes `oauth_tokens`, `oauth_auth_codes`, and `oauth_clients` on restore.
- **Rollback:** Revert S01 files; drop migration `0075` if not yet merged.

### Slice S02: Shared Theme Authoring Service, `/api/v1/themes/*`, Non-Active Preview & API `404` Fix
- **Dependencies:** S01.
- **File Ownership:** `cms/crates/opendash-server/src/storage/theme/{mod.rs,editor_ops.rs,batch_ops.rs,preview_loader.rs}`, `cms/crates/opendash-server/src/routes/themes/file_editor.rs`, `cms/crates/opendash-server/src/routes/api_v1/{mod.rs,themes.rs,openapi.rs,entries.rs}`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - `create_theme`, `fork_theme`, `list_theme_files`, `read_theme_file`, `write_theme_file`, `write_theme_files` (lock-free validation + Windows-safe atomic swap with `file:line:col` rollback), `delete_theme_file`, `validate_theme`, `reload_theme`, and `delete_theme` work via `/api/v1/themes/*` and enforce `theme_code:write` + `AdmittedMutation` + built-in read-only protection.
  - `POST /api/v1/themes/{slug}/preview` renders `/` and subroutes for a non-active folder theme without changing the active theme or writing `not_found_logs`/caches.
  - `GET /api/v1/content-types/__nonexistent__/entries` returns `404` JSON error.
- **Rollback:** Revert S02 files; existing Admin Theme Code Editor remains unaffected.

### Slice S03: OAuth 2.1 + DCR HTTP Endpoints & Admin Management API
- **Dependencies:** S01.
- **File Ownership:** `cms/crates/opendash-server/src/routes/oauth/{mod.rs,discovery.rs,endpoints.rs,admin.rs}`, `cms/crates/opendash-server/src/routes/mod.rs`, `cms/crates/opendash-server/src/app.rs`, `cms/crates/opendash-server/src/routes/mcp_http/mod.rs` (`WWW-Authenticate` on `401` + `MCP-Protocol-Version` header), `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - `/.well-known/oauth-protected-resource` and `/.well-known/oauth-authorization-server` return valid RFC 9728 / RFC 8414 metadata; `/mcp` `401` (`POST`/`GET`/`DELETE`) includes `WWW-Authenticate: Bearer resource_metadata="..."`; `POST /mcp` returns `MCP-Protocol-Version` response header.
  - DCR (`POST /oauth/register`) validates redirect URIs, enforces bounded IP rate limit & client cap (`64`), and blocks `"admin"` scope.
  - `GET /oauth/authorize` + `GET /api/admin/oauth/authorize/context` + `POST /api/admin/oauth/authorize/decision` + `POST /oauth/token` enforce PKCE `S256`, `BEGIN IMMEDIATE` single-use auth codes, and refresh token rotation with family revocation on reuse.
  - `POST /oauth/revoke` and `/api/admin/oauth/clients` work with `AdmittedMutation` and pass `check-standards.py`.
- **Rollback:** Unmount OAuth router in `app.rs` and revert S03 files.

### Slice S04: MCP v2 Theme Authoring Tools, AI Docs & Prompts
- **Dependencies:** S02, S03.
- **File Ownership:** `cms/crates/opendash-server/src/routes/mcp_http/{dispatch.rs,tools_theme.rs}`, `cms/crates/opendash-server/src/mcp/{prompts.rs,resources.rs}`.
- **Acceptance Criteria:**
  - All 11 new theme tools (`create_theme`, `fork_theme`, `list_theme_files`, `read_theme_file`, `write_theme_file`, `write_theme_files`, `delete_theme_file`, `validate_theme`, `reload_theme`, `delete_theme`, `preview_theme_route`) appear in `tools/list` and execute cleanly.
  - `opendash://docs/ai` documents V1 theme structure, `od_head()`/`od_footer()`/`od_part()`, `od:layout`, `functions.js`, and `theme_code:write` workflow.
  - `prompts/list` includes `create_new_theme` and `customize_existing_theme`.
- **Rollback:** Revert S04 files.

### Slice S05: Admin Consent UI, Connected Apps Panel, i18n & Integration/E2E Tests
- **Dependencies:** S01, S02, S03, S04.
- **File Ownership:** `cms/admin/src/api/{auth.ts,oauth.ts}`, `cms/admin/src/features/users/{OAuthAuthorizePage.tsx,OAuthAppsPanel.tsx,ApiTokensPanel.tsx,UsersPanel.tsx}`, `cms/admin/src/{App.tsx,shell/router.ts}`, `cms/l10n/{opendash.pot,vi.po}`, `cms/crates/opendash-server/tests/{theme/api_v1_themes.rs,ops/oauth_mcp.rs}`, `cms/scripts/mcp_theme_oauth_e2e.py`.
- **Acceptance Criteria:**
  - `App.tsx` preserves `#/oauth/authorize?...` across Admin login; `router.ts` routes `'oauth-authorize'` with `role === 'admin'` guard; `OAuthAuthorizePage.tsx` fetches `/api/admin/oauth/authorize/context`, displays `client_name`, `redirect_origin`, scopes, and `theme_code:write` warning, and completes approval/denial.
  - Admin can view/revoke connected apps in `#/users` and create `ThemeDeveloper` PATs.
  - Rust integration tests cover full OAuth PKCE + DCR + refresh reuse revocation, atomic `write_theme_files` rollback, `functions.js` authoring, non-active `preview_theme_route`, and restore cleanup.
  - Playwright E2E passes on Chromium.
- **Rollback:** Revert S05 files.

### Verification Plan

- **Tier 0 (between intermediate slices S01–S04):**
  - `python cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` (for S05)
- **Tier 1 (once after S05 completes):**
  - `python cms/scripts/check-standards.py && python cms/scripts/check-standards.py --self-test`
  - `python cms/scripts/check-plans.py && python cms/scripts/check-plans.py --self-test`
  - `python .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
  - `python cms/scripts/run-tests.py --changed`
  - `python cms/scripts/mcp_theme_oauth_e2e.py`
  - `git diff --check`
