# Goldfish Review Report — `mcp-theme-authoring-and-oauth.md`

- **Date:** 2026-12-04
- **Baseline:** `origin/main@044f066f`
- **Reviewers:** `egm-design` (Hostile Design Critic), `egm-implementation-readiness` (Pragmatic Tech Lead)
- **Round:** 1 (All Blockers & Majors resolved in spec revision)

## Summary of Findings & Resolutions

### Blockers (from `egm-implementation-readiness`)
1. **`preview_theme_route` underspecified (`ActiveTheme` construction & `public.rs` dispatch):**
   - **Resolution:** Specified reuse of `storage::overrides::preview_theme::build_active_theme_from_dir` via `load_preview_active_theme_with_diagnostics(themes_root, slug)` (returning `422` with `file:line:col` diagnostics on invalid theme), explicit public-path allowlist (rejecting `/api/`, `/admin/`, `/mcp`, `/oauth/`, `/.well-known/`), `PublicRenderServices { preview_theme: Some(...) }` dispatch, `functions.js` behavior during preview (disabled by default / static render only unless active), suppression of `not_found_logs` & render cache writes, and exact JSON response schema `{ status: u16, content_type: String, html: String, headers: BTreeMap<String, String>, warnings: Vec<String> }`.
2. **OAuth `/oauth/authorize` -> `#/oauth/authorize` handoff (missing `context` fetch, login preservation, `router.ts` changes):**
   - **Resolution:** Added `GET /api/admin/oauth/authorize/context` (`require_admin`) in S03 returning server-validated `{ client_id, client_name, redirect_uri, redirect_origin, scopes, state, code_challenge, resource }`, and specified `App.tsx` post-login hash preservation + `'oauth-authorize'` `AdminView` with `role === 'admin'` guard in `router.ts` (S05).

### Majors (from `egm-design` & `egm-implementation-readiness`)
3. **OAuth `LegacyAdmin` (`"admin"`) scope & client-side tampering:**
   - **Resolution:** Explicitly reject `"admin"` (`LegacyAdmin`) with `invalid_scope` in DCR, `/oauth/authorize`, `/oauth/authorize/context`, and `/oauth/authorize/decision`; re-validate `client_id`, exact `redirect_uri`, `code_challenge` (`S256` format), `scopes` subset, and `resource` server-side in `POST /api/admin/oauth/authorize/decision`.
4. **`auth.rs` `od_oat_` prefix & `last_used_at` routing:**
   - **Resolution:** Rename `extract_bearer_pat` -> `extract_bearer_token` to accept both `od_pat_` and `od_oat_` (64 hex chars), dispatch `touch_token_last_used` to `admin_api_tokens` or `oauth_tokens`, and verify `oauth_clients.revoked_at IS NULL` in `load_active_oauth_access_token`.
5. **OAuth 2.1 `/oauth/token` checks & `BEGIN IMMEDIATE` concurrency:**
   - **Resolution:** Require `BEGIN IMMEDIATE` in `storage/oauth.rs` for code consumption & refresh rotation/family revocation, and specify all `redirect_uri`, `client_id`, constant-time `client_secret`, RFC 7636 `code_verifier` (43–128 chars), and `resource` checks.
6. **`write_theme_files` lock-free validation & Windows-safe atomic directory swap:**
   - **Resolution:** Read theme files under `package_fs::gate().read()` and drop the guard **before** staging and calling `validate_theme_files_detailed`; acquire `package_fs::gate().write()` only on commit, using Windows-safe backup-rename swap (`.bak-<slug>-<id>` -> rename staging -> remove backup, rollback on error), plus explicit batch validation rules (no duplicate `path`, no `theme.json` delete or `theme_id` change).
7. **`AdmittedMutation` & `M8_WRITER_INVENTORY.md`:**
   - **Resolution:** Added `AdmittedMutation` to all new mutators (`/api/v1/themes/*` writes, `/oauth/register`, `/oauth/token`, `/oauth/revoke`, `/api/admin/oauth/*`) and added `docs/contracts/M8_WRITER_INVENTORY.md` to Target Files & S02/S03.
8. **Module split (`<= 600` LOC) & unambiguous `storage/theme/` location:**
   - **Resolution:** Committed to `storage/theme/` and split into `editor_ops.rs`, `batch_ops.rs`, and `preview_loader.rs`.

### Minors & Nits
- Fixed `0074` schema object count (`+8` including 2 `sqlite_autoindex` entries), `ON DELETE CASCADE` on `user_id`, opportunistic pruning of expired codes/tokens.
- Standardized `create_theme` on `ThemeCodeWrite`, added bounded eviction to DCR IP rate limiter, applied `WWW-Authenticate` to all `/mcp` `401`s (`POST`/`GET`/`DELETE`), moved `MCP-Protocol-Version` response header (all `POST /mcp` JSON-RPC responses) to S04 to keep S02/S03 file ownership disjoint, clarified canonical handler paths in `check-standards.py`, and reused `load_content_type_definition` in `entries.rs`.

## Outcome
- **Remaining Blockers:** `0`
- **Remaining Majors:** `0`
