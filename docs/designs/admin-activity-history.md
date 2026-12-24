# Admin Activity History (User & AI Agent)

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval 2026-12-02 ("duyệt. bạn triển khai cả đi")
- **Goldfish Review:** egm-design + egm-codebase-details · 2026-12-02 · baseline 6c6dbbc94 (0 Blocker, 2 Major & 4 Minor resolved)
- **Author:** Orion / Elephant
- **Date:** 2026-12-02
- **Reserved Migration:** `0070_activity_logs.sql` (`+2` `sqlite_schema` objects)

---

## Overview

OpenDash Admin currently shows a static `Recent entries` list on the Dashboard (`cms/admin/src/features/dashboard/DashboardWidgets.tsx`) and keeps a separate, raw technical log for AI Agent Bearer tokens in `runtime/api-audit.jsonl` (`cms/crates/opendash-server/src/api_audit.rs`) tucked inside `Users → API Tokens`.

This specification introduces a unified **Activity History** system that:
1. Captures authentication events (`login`, `login_failed`, `logout`) and all write/mutation actions performed by both **Users** (`CookieSession` via Admin UI) and **AI Agents** (`BearerToken` via `/api/v1/*` and `/mcp`) into a single SQLite table `activity_logs`.
2. Replaces the `Recent entries` card on the Admin Dashboard with an interactive **Activity History** card (`DashboardActivityCard.tsx`) featuring actor/category filters, clear User vs. Agent badges, direct deep-links to edited targets, and a link to the full log.
3. Adds a dedicated **Tools → Activity History** page (`#/tools/activity`) with search, filtering, and pagination, while keeping `GET /api/admin/tokens/audit-logs` backward-compatible for `ApiAuditLogPanel.tsx`.
4. Enforces automatic retention pruning (**90 days** max age and **10,000 rows** max) and role-based access control (**Admin** sees all events; **Editor** sees content-only events without sensitive security/IP metadata).

---

## The Problem

- **No visibility into User actions:** Administrators cannot see who logged in, failed to log in, edited, published, trashed, or changed settings/themes/plugins.
- **Fragmented Agent audit:** `runtime/api-audit.jsonl` only logs raw `METHOD + /api/v1/...` or `MCP + tool_name` lines for Bearer tokens, cannot be filtered or searched efficiently, and is disconnected from the Dashboard.
- **Low-value Dashboard widget:** `Recent entries` only shows the last 8 updated entries without telling *who* (User or Agent) changed them or *what* happened (created, published, trashed, settings changed).

---

## Goals

- Unified SQLite storage (`activity_logs` via `0070_activity_logs.sql`) for both User and AI Agent activities, replacing `runtime/api-audit.jsonl`.
- Capture Auth events (`login`, `login_failed`, `logout`) + all write/mutation actions across Content, Studio/Themes/Options, Media, Settings, Users/Tokens, and Plugins.
- Replace `Recent entries` on the Dashboard with `DashboardActivityCard.tsx` (preserving the 4 top metric cards and Quick actions bar).
- Provide a full `#/tools/activity` page (`ActivityHistoryPage.tsx`) with search, actor/category filters, and pagination.
- Automatic retention pruning: keep at most **10,000** newest rows and **90 days** max age.
- Strict RBAC: Admin sees all categories and IP/token metadata; Editor sees only `category = 'content'` with `ip_address`, `token_id`, `token_prefix`, and `meta_json` redacted at the SQL/storage boundary.
- Best-effort recording: logging failures must never fail or roll back the primary user/agent operation.

## Non-Goals

- **No read-only Agent logging:** Do NOT log Agent `GET` requests (`/api/v1/*` reads) or MCP read tools.
- **No User UI `GET` navigation logging:** Do NOT log routine Admin UI `GET` requests (e.g., loading Dashboard, listing posts).
- **No full content diffs:** Revision diffs already exist in `revisions`; `activity_logs` stores lightweight metadata (`target_type`, `target_id`, `target_title`, `locale`, small `meta_json` summary).
- **No external log shipping or analytics:** Single-binary Rust + SQLite invariant is preserved.

---

## Critical User Journeys (CUJs)

1. **CUJ-1: Admin reviews mixed User & Agent activity on Dashboard**
   - **Given** an Admin logs into Admin UI and an AI Agent updates a post via `/api/v1/entries/{id}` or `/mcp`.
   - **When** the Admin opens `#/dashboard`.
   - **Then** the `Recent entries` card is replaced by `Activity History`, showing both the User's login/edits and the Agent's post update with distinct `User` and `Agent` badges, human-readable summaries, relative timestamps, and clickable target links.
2. **CUJ-2: Admin filters and searches full history at `#/tools/activity`**
   - **Given** multiple User and Agent events exist.
   - **When** the Admin clicks `View all history →` (or navigates to `Tools → Activity History` at `#/tools/activity`) and filters by `Actor: Agent` or searches by keyword.
   - **Then** matching paginated records are returned from `GET /api/admin/activity` with accurate `total` count.
3. **CUJ-3: Editor RBAC isolation**
   - **Given** an Editor logs into Admin UI.
   - **When** the Editor views `#/dashboard` or calls `GET /api/admin/activity`.
   - **Then** only `category = 'content'` events are returned, and `ip_address`, `token_id`, `token_prefix`, and `meta_json` are `null`/omitted; `auth`, `settings`, `users`, and `plugins` events are never exposed.
4. **CUJ-4: Retention & Restore safety**
   - **Given** `activity_logs` has > 10,000 rows or rows older than 90 days, or a site backup is restored.
   - **When** new activity is recorded (triggering periodic pruning) or `restore` runs.
   - **Then** rows older than 90 days or beyond the newest 10,000 are pruned, and `restore` clears stale `activity_logs` cleanly.

---

## Technical Plan (Architecture)

### 1. SQLite Schema (`cms/migrations/0070_activity_logs.sql`)
Adds `+2` `sqlite_schema` objects (within the `256` budget):
- Table `activity_logs`:
  - `id INTEGER PRIMARY KEY AUTOINCREMENT`
  - `created_at TEXT NOT NULL` (RFC3339 UTC)
  - `actor_type TEXT NOT NULL CHECK (actor_type IN ('user', 'agent', 'anonymous', 'system'))`
  - `actor_user_id INTEGER` (nullable)
  - `actor_label TEXT NOT NULL` (e.g. `admin` or `Claude · od_pat_9a2f`)
  - `token_id TEXT` (nullable)
  - `token_prefix TEXT` (nullable)
  - `channel TEXT NOT NULL CHECK (channel IN ('admin_ui', 'api_v1', 'mcp', 'system'))`
  - `category TEXT NOT NULL CHECK (category IN ('auth', 'content', 'studio', 'media', 'settings', 'plugins', 'system'))`
  - `action TEXT NOT NULL` (e.g. `login`, `login_failed`, `logout`, `entry.create`, `entry.update`, `entry.publish`, `entry.trash`, `studio.save`, `media.upload`, `token.create`)
  - `target_type TEXT` (nullable, e.g. `post`, `page`, `media`, `template`, `menu`, `user`, `token`, `plugin`, `theme`)
  - `target_id TEXT` (nullable)
  - `target_title TEXT` (nullable)
  - `locale TEXT` (nullable)
  - `outcome TEXT NOT NULL CHECK (outcome IN ('ok', 'denied', 'error'))`
  - `http_status INTEGER NOT NULL`
  - `ip_address TEXT` (nullable, populated for `auth` events via `normalize_peer_ip`)
  - `meta_json TEXT` (nullable, small JSON summary; never stores passwords, tokens, CSRF, or full HTML bodies)
- Index `idx_activity_logs_created_id ON activity_logs (created_at DESC, id DESC)`.

### 2. Storage Layer (`cms/crates/opendash-server/src/storage/activity_logs.rs`)
100% of SQLite queries live in `storage/activity_logs.rs`:
- `insert_activity_log(db, &NewActivityLog) -> ApiResult<()>`: inserts row and runs throttled retention pruning (every N inserts, e.g. atomic counter `% 50 == 0`, deletes `created_at < now - 90 days` and rows beyond newest `10,000`).
- `list_activity_logs(db, &ActivityQuery, is_admin: bool) -> ApiResult<ActivityListResult>`:
  - Supports `limit` (1..=100, default 20), `offset` (>= 0), `actor_type`, `category`, `q` (LIKE on `actor_label`, `action`, `target_title`, `target_type`), `from`, `to`.
  - Enforces SQL-level RBAC: if `!is_admin`, forces `category = 'content'`, zeroes out `ip_address`, `token_id`, `token_prefix`, `meta_json`, and strips `token_prefix` from `actor_label`.
- `list_agent_audit_compat(db, limit: usize) -> ApiResult<Vec<ApiAuditEntry>>`: queries `WHERE actor_type = 'agent'` (reading `method` and `target` from `meta_json`) to preserve `GET /api/admin/tokens/audit-logs` compatibility.
- `clear_activity_logs_on_staged_db` inside `storage::restore::validate_and_rebase_copy` (targeting `stage_db_path` before `db_sha256` is computed, while keeping `api_audit::clear_audit_logs(&staged_paths.runtime_dir())` for legacy backups).

### 3. Unified Capture Layer (`cms/crates/opendash-server/src/activity.rs`)
- `record_activity(db: &SqlitePool, event: ActivityEvent)` — best-effort (`let _ = ...` or `tracing::warn!` on error, never fails the HTTP handler).
- `record_session_activity(db: &SqlitePool, actor: &SessionContext, ...)` — derives `actor_type` (`user` vs `agent`), `actor_user_id`, `actor_label`, `token_id`, `token_prefix`, and `channel` (`admin_ui` vs `api_v1`/`mcp`) from `SessionContext`.
- **Integration points:**
  - `routes/auth.rs`: `auth_login` (ok + `login_failed` with `normalize_peer_ip`), `auth_logout`.
  - `routes/auth_tokens.rs` & `routes/users.rs`: token create/revoke, user create/update/delete.
  - `routes/entries/`: create, update/save draft, publish, unpublish, trash, restore, delete, duplicate, empty trash.
  - `routes/builder.rs`, `routes/themes/`, `routes/options_pages.rs`, `routes/media/`, `routes/settings.rs`, `routes/extensions/`: write/mutation handlers.
  - `routes/api_v1/mod.rs`: upgrade `record_bearer_audit` (already called by `routes/api_v1/*` and `routes/mcp_http/*` write handlers) to write to `activity_logs` via `storage::activity_logs::insert_activity_log`, retiring `runtime/api-audit.jsonl`.

### 4. HTTP API (`cms/crates/opendash-server/src/routes/activity.rs`)
- `GET /api/admin/activity` (`require_session`, `Cache-Control: no-store`):
  - Query params: `limit`, `offset`, `actor_type`, `category`, `q`, `from`, `to`.
  - Returns `{ items: ActivityLogItem[], total: number, limit: number, offset: number }`.
- `GET /api/admin/tokens/audit-logs` in `routes/auth_tokens.rs` (`require_admin`): reads from `storage::activity_logs::list_agent_audit_compat` so `ApiAuditLogPanel.tsx` and existing `api_tokens.rs` tests continue working seamlessly.

### 5. Admin UI (`cms/admin/src/`)
- `cms/admin/src/api/activity.ts`: `listActivityLogs(params, signal)` + TypeScript interfaces.
- `cms/admin/src/features/dashboard/DashboardActivityCard.tsx`: replaces the `Recent entries` `<section>` in `DashboardWidgets.tsx`. Includes quick filter pills (`All`, `User`, `Agent`, `Content`, `Auth`), `User` vs `Agent` badges, human-readable action labels, clickable target links (`#/posts/:id/edit`, `#/pages/:id/edit`, `#/cpt/:type/:id/edit`, `#/studio`), relative timestamps, and `View all history →` (`#/tools/activity`).
- `cms/admin/src/features/operations/ActivityHistoryPage.tsx`: full-page table/timeline at `#/tools/activity` with search input, actor/category filters, pagination, and refresh button.
- `cms/admin/src/shell/router.ts`, `AdminShellMenu.tsx`, `AdminToolsOutlet.tsx`: register `#/tools/activity` under `Tools` (Admin-only in sidebar).
- `cms/l10n/opendash.pot` & `cms/l10n/vi.po`: full English/Vietnamese translations.

---

## Alternatives Considered

1. **Keep `runtime/api-audit.jsonl` and add a separate `user-audit.jsonl`:** Rejected because flat JSONL files cannot be efficiently filtered, searched, paginated, or RBAC-redacted, and splitting User vs. Agent logs fragments the Dashboard timeline.
2. **Log all `GET` requests (including User UI navigation and Agent reads):** Rejected per Owner decision; `GET` noise floods the timeline and obscures meaningful edits and auth events.

---

## Non-Functional Requirements

- **Security & Privacy:** Never log passwords, raw tokens, CSRF tokens, or full entry HTML bodies. Redact `ip_address`, `token_id`, `token_prefix`, and `meta_json` for non-Admin (`Editor`) callers at the storage layer.
- **Performance:** Single indexed `INSERT` per mutation; throttled retention `DELETE` runs only every 50 inserts. Dashboard query uses `idx_activity_logs_created_id` (`LIMIT 10`).
- **LOC Limit:** All new `.rs`, `.ts`, `.tsx` files must be `<= 600` LOC (`check-standards.py`).

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/migrations/0070_activity_logs.sql` (new)
- `cms/crates/opendash-server/src/storage/activity_logs.rs` (new)
- `cms/crates/opendash-server/src/storage/mod.rs` (register `activity_logs`)
- `cms/crates/opendash-server/src/activity.rs` (new)
- `cms/crates/opendash-server/src/routes/activity.rs` (new)
- `cms/crates/opendash-server/src/routes/mod.rs` & `src/app.rs` (register `/api/admin/activity`)
- `cms/crates/opendash-server/src/main.rs` (replace `mod api_audit` or keep compat shim)
- `cms/crates/opendash-server/src/restore.rs` (call `clear_activity_logs`)
- `cms/crates/opendash-server/src/routes/{auth,auth_tokens,users,builder,options_pages,settings}.rs` & `routes/{entries,themes,media,extensions,api_v1}/` (wire `record_activity` / `record_session_activity`)
- `cms/admin/src/api/activity.ts` (new)
- `cms/admin/src/features/dashboard/{DashboardWidgets.tsx,DashboardActivityCard.tsx}`
- `cms/admin/src/features/operations/{ActivityHistoryPage.tsx,AdminToolsOutlet.tsx}`
- `cms/admin/src/shell/{router.ts,AdminShellMenu.tsx}`
- `cms/l10n/{opendash.pot,vi.po}`
- `cms/scripts/activity_history_e2e.py` (new)

### Slice S01: Migration `0070`, Storage & Core Activity Module
- **Dependencies:** None
- **File Ownership:** `cms/migrations/0070_activity_logs.sql`, `cms/crates/opendash-server/src/storage/{mod.rs,activity_logs.rs}`, `cms/crates/opendash-server/src/activity.rs`
- **Acceptance Criteria:**
  - Migration `0070` applies cleanly and stays within `256` `sqlite_schema` objects (`+2`).
  - `insert_activity_log`, `list_activity_logs` (with Editor RBAC redaction), `list_agent_audit_compat`, `clear_activity_logs`, and 90d/10k pruning unit tests pass.
- **Rollback:** Drop `0070_activity_logs.sql` and revert `storage/activity_logs.rs` and `activity.rs`.

### Slice S02: Backend Route Instrumentation & `/api/admin/activity`
- **Dependencies:** `S01`
- **File Ownership:** `cms/crates/opendash-server/src/routes/activity.rs`, `app.rs`, `restore.rs`, `routes/{auth,auth_tokens,users,builder,options_pages,settings}.rs`, `routes/{entries,themes,media,extensions,api_v1}/`
- **Acceptance Criteria:**
  - `GET /api/admin/activity` returns paginated, RBAC-filtered items with `Cache-Control: no-store`.
  - Auth (`login`, `login_failed`, `logout`), User UI writes, and Agent `/api/v1/*` + `/mcp` writes are recorded in `activity_logs`.
  - `GET /api/admin/tokens/audit-logs` remains backward-compatible.
- **Rollback:** Revert route instrumentation and `/api/admin/activity` registration.

### Slice S03: Dashboard Activity Card & `#/tools/activity` Page
- **Dependencies:** `S02`
- **File Ownership:** `cms/admin/src/api/activity.ts`, `cms/admin/src/features/dashboard/{DashboardWidgets.tsx,DashboardActivityCard.tsx}`, `cms/admin/src/features/operations/{ActivityHistoryPage.tsx,AdminToolsOutlet.tsx}`, `cms/admin/src/shell/{router.ts,AdminShellMenu.tsx}`, `cms/l10n/{opendash.pot,vi.po}`
- **Acceptance Criteria:**
  - `Recent entries` is replaced by `DashboardActivityCard` on `#/dashboard`.
  - `#/tools/activity` renders full searchable, filterable, paginated history.
  - `npm --prefix cms/admin run typecheck`, `build`, and `node cms/scripts/check-i18n.mjs --strict` pass.
- **Rollback:** Restore `Recent entries` in `DashboardWidgets.tsx` and remove `#/tools/activity` route/menu item.

### Slice S04: Integration Tests & Chrome E2E
- **Dependencies:** `S03`
- **File Ownership:** `cms/crates/opendash-server/tests/ops/` (activity tests), `cms/scripts/activity_history_e2e.py`
- **Acceptance Criteria:**
  - Rust integration tests cover User login/edit, Agent Bearer write, Editor RBAC isolation, and 90d/10k retention.
  - Playwright Chrome E2E verifies Dashboard replacement, filters, and `#/tools/activity`.
- **Rollback:** Remove added test files.

### Verification Plan
- **Tier 0 (between intermediate slices `S01`–`S03`):** `python3 cms/scripts/run-tests.py --check` (and `npm --prefix cms/admin run typecheck` on `S03`).
- **Tier 1 (after `S04`):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `python3 cms/scripts/run-tests.py --changed`
  - `python3 cms/scripts/activity_history_e2e.py`
  - `git diff --check`
