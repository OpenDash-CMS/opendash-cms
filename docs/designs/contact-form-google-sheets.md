# Contact Form Sync to Google Sheets via Google Apps Script Web App (Package B)

**Author:** Orion / Elephant
**Date:** 2026-12-04
**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner chat on 2026-12-04: “duyệt”
**Baseline:** `db9bde351` (after Package A [PR #675](https://github.com/thientran2359/opendash-cms/pull/675))
**Reserved Migration:** `0074_contact_form_google_sheets.sql` (`+3` net compiled schema objects)
**Goldfish Review:** 3-reviewer (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · Round 1 · 2026-12-04 · `db9bde351` (`0 Blocker / 0 Major remaining`; [report](reviews/contact-form-google-sheets/goldfish_review_report.md))

---

## Overview

Extend OpenDash's built-in Contact Form subsystem so each Contact Form can optionally sync every accepted submission to a **Google Sheet** using the simplest **Google Apps Script Web App (`doPost(e)`)** integration—zero Google Cloud Console project, zero OAuth consent screen, zero Service Account JSON keys, and zero new Cargo or npm dependencies.

Site owners deploy a small 1-file Google Apps Script attached to their spreadsheet, copy-paste its Web App `/exec` URL (plus an optional sheet tab name and shared secret) into OpenDash Admin (`Contact -> Forms`), verify connectivity with one click (**Save & test connection**), and inspect/retry Google Sheets sync status directly in **Contact Inbox** alongside Email Notification delivery (delivered separately in Package A [`multi-provider-email-delivery.md`](multi-provider-email-delivery.md)).

All SQLite submission persistence, `SecretStore` file ACL protection, Backup/Restore portability, Safe Mode protection, `SiteCoordinator` maintenance barrier, CSRF enforcement, and `< 600` LOC modularity (plus `app.rs <= 883` ratchet) remain intact.

---

## The Problem and Owning Sources

1. **Email-only outbound delivery on Contact Forms:** [storage/contact.rs](../../cms/crates/opendash-server/src/storage/contact.rs#L496-L560) and [routes/contact.rs](../../cms/crates/opendash-server/src/routes/contact.rs#L349-L385) persist submissions into `contact_submissions` and spawn only email notifications via [smtp/service.rs](../../cms/crates/opendash-server/src/smtp/service.rs#L63-L118). Site owners who track leads, quote requests, or registrations in Google Sheets currently must manually click **Export CSV** in Contact Inbox.
2. **Plugin HTTP egress is not suitable for built-in core form sync:** [plugin/egress.rs](../../cms/crates/opendash-server/src/plugin/egress.rs#L11) enforces a `2s` total timeout, synchronous `block_on` DNS lookup ([plugin/egress.rs](../../cms/crates/opendash-server/src/plugin/egress.rs#L191-L204)) unsafe to call directly inside async Tokio tasks, and lacks persistent per-submission attempt states, `If-Match` concurrency, or Google Apps Script `script.google.com` -> `script.googleusercontent.com` `302`/`303` follow-up semantics.
3. **Google Apps Script Web App protocol specifics require explicit handling:**
   - Google Apps Script `doPost(e)` does **not** expose custom HTTP request headers (`e.headers` does not exist; only `e.postData.contents` and URL parameters exist). Relying on custom `Authorization` / `X-Secret` headers would silently break secret verification in `Code.gs`, whereas sending the shared secret in URL query parameters would risk leaking credentials into logs and proxies. Therefore, the shared secret must travel exclusively inside the HTTPS POST JSON body.
   - A successful `POST https://script.google.com/macros/s/<deployment_id>/exec` executes `doPost(e)` and responds with `302 Found` redirecting to `https://script.googleusercontent.com/macros/echo?...` where `ContentService` returns the JSON response (`{"ok": true}` or `{"ok": false, ...}`), whereas a misconfigured Web App deployment (`Who has access: Only myself`) redirects to `accounts.google.com`. Standard blind redirect-following would forward POST credentials across origins or hide real errors; disabling all redirects would miss `ContentService` JSON results (`invalid_secret`, script errors).
4. **Tight file LOC ceilings on core files:** [storage/media_refs.rs](../../cms/crates/opendash-server/src/storage/media_refs.rs#L465-L590) (`590/600` LOC), [storage/restore.rs](../../cms/crates/opendash-server/src/storage/restore.rs#L306-L345) (`575/600`), [storage/contact.rs](../../cms/crates/opendash-server/src/storage/contact.rs) (`560/600`), [routes/settings.rs](../../cms/crates/opendash-server/src/routes/settings.rs#L46-L58) (`587/600`), [main.rs](../../cms/crates/opendash-server/src/main.rs) (`597/600`), and [app.rs](../../cms/crates/opendash-server/src/app.rs) (`877/883` ratchet in `loc-baseline.json`) have narrow headroom in [check-standards.py](../../cms/scripts/check-standards.py), requiring clean modular delegation.
5. **Pre-existing Contact Inbox deletion guard only checks email attempts:** [storage/contact.rs](../../cms/crates/opendash-server/src/storage/contact.rs#L362-L384) and [storage/contact_triage.rs](../../cms/crates/opendash-server/src/storage/contact_triage.rs#L102-L108) only check `contact_notification_attempts WHERE state = 'sending'`; deleting a submission while Google Sheets sync is `sending` could race with background completion.

---

## Goals and Non-Goals

### Goals
- Support **per-form** Google Sheets Web App configuration (`enabled`, `webhook_url`, optional `sheet_name`, optional shared `secret`) stored cleanly in SQLite migration `0074` + `SecretStore`.
- Provide an ultra-simple **Copy-Paste Apps Script (`Code.gs`) Template & Setup Guide** directly in the Contact Form editor UI (verifies `body.secret`, auto-creates header row on an empty sheet, appends sanitized row values `[submitted_at, submission_id, form_slug, ...fields]`, returns JSON `{"ok": true}` / `{"ok": false, "error": "..."}`), plus a 1-click **Generate secret** helper and **Save & test connection** button.
- Fail closed against SSRF, open redirects, DNS rebinding, and spreadsheet formula injection:
  - Strict URL allowlist `https://script.google.com/macros/s/<deployment_id>/exec` (rejecting arbitrary domains, private IPs, query/fragment/userinfo/custom ports).
  - Asynchronous `PinnedDnsResolver` (`resolve_and_pin_addrs_async`) validating all resolved IPs against `is_forbidden_ip` before connecting.
  - Controlled **1-hop** `GET` follow-up strictly to `https://script.googleusercontent.com/...` (with fresh DNS pinning, `<= 16 KiB` body cap, zero secret/cookie forwarding, identical client hardening), plus deterministic `accounts.google.com` permission diagnosis (`apps_script_auth_required`).
  - Neutralize spreadsheet formula triggers (`=`, `+`, `-`, `@`, `\t`, `\r`, `\n`) on exported string values (including field labels in `row_headers`) using leading `'`, while stringifying all non-string field types (`FormKind::Checkbox` `Bool`, etc.).
- Preserve submission receipt `303` even if Google Sheets is slow, rate-limited, or unreachable; record persistent attempt history (`contact_sheet_delivery_attempts`, max 3 attempts, pre-send `failed` vs post-send `unknown`, manual sync/retry with `acknowledge_duplicate_risk` on `unknown`).
- Integrate cleanly with Backup/Restore (`SecretStore` + `BackupFileKind::SmtpSecret`, `restore` auto-disables `enabled = 0`, marks inflight attempts `'unknown'`, validates secret existence) and Safe Mode (`503` on test/manual sync; idempotent startup recovery transitions orphaned inflight attempts cleanly).
- Enforce Admin cookie session + CSRF + `forbid_bearer_token` + `AdmittedMutation` + `MutationLease` barrier invariants and satisfy every `check-standards.py` LOC limit/ratchet and CSRF audit (`en` + `vi` localized).

### Non-Goals
- Google OAuth 2.0 interactive sign-in, Google Workspace Service Account JSON/JWT signing, or direct Google Sheets REST API (`sheets.googleapis.com`).
- Generic/arbitrary user-supplied webhook URLs (domain is intentionally locked to `https://script.google.com/macros/s/<id>/exec` for V1; legacy `/a/macros/<domain>/s/<id>/exec` URLs are excluded—Workspace users can deploy standard `/macros/s/<id>/exec` Web Apps or request a separate expansion later).
- Bi-directional sync (editing rows in Google Sheets updating OpenDash Inbox), bulk retroactive "Sync all past submissions" batch jobs, or automatic background retry queues / cron daemons (manual 1-click Sync/Retry per submission handles retries safely).
- Modifying `BackupManifestV1` format version or adding `BackupFileKind` variants, adding runtime SSRF-bypass flags/env hooks into release binaries, or adding new Cargo crates / npm packages.

---

## Open Questions

None. Package B scope, migration `0074`, Google Apps Script JSON + 1-hop protocol, security boundaries, LOC-safe module layout, backup/restore rules, and Admin UI placement are fully specified below.

---

## Critical User Journeys (CUJs)

- **CUJ-1 (Per-form Google Sheets Web App setup & 1-click Copy Script):**
  - **Given** an authenticated Admin opens **Contact -> Forms** (`#/contact`) and selects an existing saved Contact Form,
  - **When** they open the **Google Sheets sync** panel, expand **Setup guide & Apps Script code**, copy the ready-to-paste `Code.gs` snippet (optionally click **Generate secret**, paste their `/exec` URL, and click **Save & test connection**),
  - **Then** the server verifies the form exists (`404` otherwise), checks `If-Match` (`"v0"` on initial creation, `"vN"` on updates), validates the Web App URL (`https://script.google.com/macros/s/<id>/exec`), sheet tab name, and shared secret before writing to `SecretStore`; `POST .../sheet/test` sends a signed `event = "test"` payload (`{"secret": ..., "event": "test", ...}`), follows at most 1 hop to `script.googleusercontent.com`, verifies JSON `{"ok": true}` without saving any secret or HTML in `diagnostic_code`, and displays `"Google Sheets connection succeeded."` (or clear actionable diagnostics such as `invalid_secret` or `apps_script_auth_required`).
- **CUJ-2 (Non-blocking submission persistence & Google Sheets sync):**
  - **Given** a Contact Form is `active` and its Google Sheets config is `enabled = true`,
  - **When** a public visitor submits the form (valid payload, non-honeypot, non-deduplicated),
  - **Then** `record_submission_in_tx` atomically persists the submission and—whenever Google Sheets is enabled for that form—inserts an initial `'pending'` attempt in `contact_sheet_delivery_attempts` (`sheet_sync_state = 'pending'`; when disabled, `sheet_sync_state = 'disabled'` and no attempt row is inserted), immediately returns `303 See Other` to the visitor even if Google Apps Script fails or times out, and spawns `SheetSyncService::spawn_initial_attempt` holding a cloned `MutationLease` to append `[submitted_at, submission_id, form_slug, ...ordered values]` with formula neutralization applied across all 5 field kinds (including Checkbox `Bool`).
- **CUJ-3 (Inbox visibility & bounded manual sync/retry):**
  - **Given** an Admin opens **Contact -> Inbox** (`#/contact/inbox`) and inspects a submission,
  - **When** Google Sheets sync previously `failed` (wrong secret `invalid_secret`, Apps Script rejected `apps_script_rejected`, `4xx`, `queue_timeout`, or pre-send connect error), timed out post-send / hop-2 (`unknown`), or has 0 attempts yet (`disabled`, e.g., when configured after receiving the submission),
  - **Then** Contact Inbox displays the submission's `sheet_sync_state` and `sheet_delivery_attempts` history; clicking **Sync to Google Sheets** / **Retry Google Sheets sync** (requiring **Acknowledge duplicate delivery risk** checkbox if latest state is `unknown`) invokes `POST /api/admin/contact/submissions/{id}/sync-sheet` with `If-Match` CAS (`"v0"` when 0 attempts exist) and updates `sheet_sync_state` + attempt history cleanly (capped at 3 attempts, checking non-empty `webhook_url` up front so missing config never wastes an attempt).
- **CUJ-4 (Secret redaction, SSRF block, & Backup/Restore/Safe Mode safety):**
  - **Given** a site has one or more Contact Forms configured with Google Sheets shared secrets,
  - **When** an Admin reads form config (`GET .../sheet`), invokes Bearer PAT API routes, creates an encrypted backup, restores into a new site root, or restarts after a crash,
  - **Then** secrets and `secret_ref` hashes are never returned in JSON or logs, Bearer PATs are rejected (`403` via `forbid_bearer_token`), backup archives all referenced secret files via `collect_referenced_secret_refs` -> `BackupFileKind::SmtpSecret`, restore verifies secret files + resets `contact_form_sheet_configs.enabled = 0` + marks inflight attempts `'unknown'` (`contact_submissions.sheet_sync_state = 'unknown'`), and Safe Mode blocks live sync/test (`503`) until Admin recovery activation completes.

---

## Technical Plan (Architecture)

### 1. Core Domain Validation & Payload Sanitization (`cms/crates/opendash-core/src/sheets.rs`)

Per [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), `opendash_core::sheets` must remain pure Rust (`serde`, `serde_json`, `url`, zero `tokio`/`sqlx`/`reqwest`/`std::{fs,net}`):

- Constants:
  - `pub const MAX_APPS_SCRIPT_URL_BYTES: usize = 512;`
  - `pub const MAX_SHEET_NAME_CHARS: usize = 100;`
  - `pub const MAX_SHEET_SHARED_SECRET_BYTES: usize = 1024;` (matches `MAX_SMTP_PASSWORD_BYTES` for `SecretStore` reuse)
  - `pub const MAX_SHEET_ATTEMPTS: i64 = 3;`
- **`AppsScriptRedirectTarget` & `AppsScriptResponseClass`:**
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum AppsScriptRedirectTarget {
      ContentEcho(String),
      AuthWall,
  }

  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum AppsScriptResponseClass {
      Ok,
      InvalidSecret,
      Rejected,
      HtmlOrNonJsonError,
  }
  ```
- **Pure Functions:**
  - `validate_apps_script_webhook_url(raw: &str) -> Result<String, String>`:
    - Trims `raw`, rejects empty, `> MAX_APPS_SCRIPT_URL_BYTES`, whitespace, or control chars.
    - Parses via `url::Url::parse`. Requires `scheme() == "https"`, `username().is_empty()`, `password().is_none()`, `port().is_none()`, `query().is_none()`, `fragment().is_none()`.
    - Requires `host_str()` case-insensitively equal to `"script.google.com"`.
    - Requires exact path segments `["", "macros", "s", deployment_id, "exec"]` where `deployment_id` is `20..=200` ASCII bytes matching `[A-Za-z0-9_-]`.
    - Returns canonical `format!("https://script.google.com/macros/s/{deployment_id}/exec")`.
  - `validate_apps_script_redirect_url(raw: &str) -> Result<AppsScriptRedirectTarget, String>`:
    - Trims `raw`, rejects empty, `> 4096` bytes, whitespace/control chars.
    - Parses via `url::Url::parse`; requires `scheme() == "https"`, `username().is_empty()`, `password().is_none()`, `port().is_none()`, `fragment().is_none()`.
    - If `host_str()` case-insensitively equals `"script.googleusercontent.com"` -> `Ok(ContentEcho(parsed.into()))`.
    - If `host_str()` case-insensitively equals `"accounts.google.com"` -> `Ok(AuthWall)`.
    - Otherwise returns `Err("Host chuyển hướng của Google Apps Script không hợp lệ.".into())`.
  - `validate_sheet_name(raw: &str) -> Result<String, String>`:
    - Trims `raw`; rejects `> MAX_SHEET_NAME_CHARS` chars, control chars (`c.is_control()`), and Google Sheets forbidden tab characters (`'\\'`, `'/'`, `'?'`, `'*'`, `'['`, `']'`, `':'`). Allows empty string `""` (meaning use first/active sheet). Returns trimmed `String`.
  - `validate_sheet_shared_secret(raw: &str) -> Result<String, String>`:
    - **Does NOT trim.** Rejects empty strings, `> MAX_SHEET_SHARED_SECRET_BYTES` bytes, or NUL/control bytes (`b < 0x20 || b == 0x7f`). Returns `Ok(raw.to_string())`.
  - `needs_formula_prefix(val: &str) -> bool` & `neutralize_spreadsheet_cell(val: &str) -> String`:
    - Share `needs_formula_prefix` across [redirects/csv.rs](../../cms/crates/opendash-core/src/redirects/csv.rs#L307-L315) and `sheets.rs`: returns `true` if `val.starts_with(['\t', '\r', '\n'])` or `val.trim_start().starts_with(['=', '+', '-', '@', '\t', '\r', '\n'])`. `neutralize_spreadsheet_cell` prepends `'\''` when `true` (without CSV quote wrapping).
  - `parse_apps_script_json_outcome(body: &[u8]) -> AppsScriptResponseClass`:
    - Parses `serde_json::from_slice::<serde_json::Value>(body)`:
      - If JSON fails to parse or root is not a JSON object -> `HtmlOrNonJsonError` (detecting Google HTML permission/error pages cleanly).
      - Checks `.get("ok").and_then(Value::as_bool)`:
        - `Some(true)` -> `Ok`
        - `Some(false)` -> if `.get("error").and_then(Value::as_str)` is `Some("unauthorized" | "invalid_secret")` -> `InvalidSecret`; else `Rejected`.
        - Missing or non-boolean `"ok"` in JSON object -> `Rejected`.

### 2. SQLite Migration (`0074_contact_form_google_sheets.sql`, `+3` Schema Objects)

```sql
CREATE TABLE IF NOT EXISTS contact_form_sheet_configs (
    form_id INTEGER PRIMARY KEY REFERENCES contact_forms(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    webhook_url TEXT NOT NULL DEFAULT '',
    sheet_name TEXT NOT NULL DEFAULT '',
    secret_ref TEXT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS contact_sheet_delivery_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    submission_id INTEGER NOT NULL REFERENCES contact_submissions(id) ON DELETE CASCADE,
    attempt_number INTEGER NOT NULL CHECK (attempt_number BETWEEN 1 AND 3),
    state TEXT NOT NULL CHECK (state IN ('pending', 'sending', 'sent', 'failed', 'unknown')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    diagnostic_code TEXT NULL,
    transport_snapshot_json TEXT NOT NULL,
    started_at TEXT NULL,
    finished_at TEXT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(submission_id, attempt_number)
);

ALTER TABLE contact_submissions
    ADD COLUMN sheet_sync_state TEXT NOT NULL DEFAULT 'disabled'
    CHECK (sheet_sync_state IN ('disabled', 'pending', 'sending', 'sent', 'failed', 'unknown'));
```

- **Schema Budget Impact:** Adds **3** objects to `sqlite_schema` (`contact_form_sheet_configs`, `contact_sheet_delivery_attempts`, and `sqlite_autoindex_contact_sheet_delivery_attempts_1`), bringing total `384 -> 387 / 1024` (well below `768` warning). Omitting a separate secondary index avoids redundant schema objects because `UNIQUE(submission_id, attempt_number)` already provides the exact leftmost-prefix index.
- **Migration Version Test Updates (S01):** Update hard assertions from `73 -> 74` in [storage/search/tests/migration_and_restore.rs](../../cms/crates/opendash-server/src/storage/search/tests/migration_and_restore.rs#L21) (`L21, L87, L131, L136`), [tests/content/provider_taxonomy_and_routes.rs](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs#L2022), and [storage/restore/budget_tests.rs](../../cms/crates/opendash-server/src/storage/restore/budget_tests.rs#L177) (`[33, 69, 72, 73, 74]`).

### 3. Storage Layer, Secret Inventory & LOC-Safe Extraction (`cms/crates/opendash-server/src/storage/`)

1. **`storage/contact_sheets/` (`mod.rs`, `config.rs`, `attempts.rs`, `< 300` LOC each):**
   - **DTOs:** `ContactFormSheetConfigPublic`, `ContactFormSheetConfigInternal`, `SheetTransportSnapshot` (`{ webhook_url, sheet_name, secret_ref }`), `SheetDeliveryAttemptPublic`, `SheetAttemptFull`, `SubmissionSheetContext` (`values_json`, `schema_json`, `reply_to_email`, `created_at`, `form_slug`, `form_title`).
   - **Form Config CRUD (`BEGIN IMMEDIATE` CAS with `If-Match: "vN"` where `N >= 0`):**
     - `get_sheet_config(db, form_id)`: verifies `contact_forms WHERE id = ?` exists (`404 Not Found` if missing); returns row from `contact_form_sheet_configs` or default `{ form_id, enabled: false, webhook_url: "", sheet_name: "", has_secret: false, version: 0, updated_at: None }` (`ETag: "v0"` via `no_store_headers(Some(0))`).
     - `put_sheet_config_cas(db, form_id, expected_version, ...)`: inside `BEGIN IMMEDIATE`, verifies form exists (`404`), checks existing row in `contact_form_sheet_configs`:
       - If missing and `expected_version == 0`: `INSERT` with `version = 1` (mapping FK violation if concurrently deleted to `404 Not Found`).
       - If missing and `expected_version != 0`: return `409 Conflict`.
       - If present and `current.version != expected_version`: return `409 Conflict`.
       - Otherwise `UPDATE ... WHERE form_id = ? AND version = ?` incrementing `version = version + 1` and updating `updated_at = datetime('now')`.
   - **Submission Lifecycle Integration (`storage/contact.rs`, `src/contact.rs`, `storage/contact_triage.rs`):**
     - Move `src/contact.rs` (`Receipt { ..., pub initial_sheet_attempt_id: Option<i64> }`) into **S01** alongside `storage/contact.rs::record_submission_in_tx` returning `(submission_id, deduplicated, initial_email_attempt_id, initial_sheet_attempt_id)` so S01 compiles cleanly on its own!
     - Inside `record_submission_in_tx`: calls `storage::contact_sheets::create_initial_attempt_in_conn(&mut *conn, form_id, submission_id)`. When `contact_form_sheet_configs` exists with `enabled = 1` and non-empty `webhook_url`, inserts attempt `#1` (`state = 'pending'`) and updates `contact_submissions.sheet_sync_state = 'pending'`; otherwise leaves `sheet_sync_state = 'disabled'` and inserts no attempt row (`None`). Deduplicated submissions return `(prev_sub_id, true, None, None)`.
     - Extend `ContactSubmissionSummary` ([storage/contact.rs#L64-L70](../../cms/crates/opendash-server/src/storage/contact.rs#L64-L70), `SummaryRow` + `list_submissions` `#L298-L340`), `InboxItem` ([storage/contact_triage.rs#L7-L17,L51](../../cms/crates/opendash-server/src/storage/contact_triage.rs#L7-L17)), and `ContactSubmissionDetail` ([storage/contact.rs#L73-L119,L344-L360](../../cms/crates/opendash-server/src/storage/contact.rs#L73-L119)) with `sheet_sync_state` and `sheet_delivery_attempts`.
     - Extend deletion guards in both `storage/contact.rs#L362` (`delete_submission`) and `storage/contact_triage.rs#L102` (`bulk` delete) to reject (`409 Conflict`) if `contact_sheet_delivery_attempts` has `state = 'sending'` for that submission.
     - Keep `storage/contact.rs#L259` (`delete_form`) compact: fetch `SELECT secret_ref FROM contact_form_sheet_configs WHERE form_id = ?1` before `DELETE FROM contact_forms` (already blocked if `sub_count > 0`) and return `ApiResult<Option<String>>`; `routes::contact::admin_delete_form` (with `forbid_bearer_token` + `Extension(secrets): Extension<SecretStore>`) calls `storage::contact_sheets::cleanup_unused_secret_blob(&db, &secrets, old_ref)` post-commit (so `collect_referenced_secret_refs` verifies the hash is unused before unlinking).
   - **Manual Sync / Retry (`claim_or_create_manual_attempt`):**
     - Inside `BEGIN IMMEDIATE`: verifies submission exists (`404`), reads current form's `contact_form_sheet_configs` and validates non-empty `webhook_url` (`400 Bad Request` if missing/empty—on **all** paths so retrying without a URL never burns one of the 3 max attempts!).
     - Queries latest `contact_sheet_delivery_attempts` row:
       - If `None`: requires `expected_attempt_version == 0` (`409` on mismatch), inserts `attempt_number = 1`, `state = 'sending'`, updates `contact_submissions.sheet_sync_state = 'sending'`.
       - If `Some(latest)`: checks `latest.version == expected_attempt_version` (`409`), rejects `sending`/`sent` (`409`), requires `acknowledge_duplicate_risk` when `latest.state == 'unknown'` (`409`), if `latest.state == 'pending'` transitions that attempt to `'sending'` with fresh snapshot, otherwise checks `latest.attempt_number < 3` (`409`) and inserts `attempt_number + 1` in `'sending'` with fresh snapshot; always updates `contact_submissions.sheet_sync_state = 'sending'`.
   - **Idempotent Startup Crash Recovery (`recover_inflight_contact_deliveries`):**
     - Extracted in `storage/contact_sheets/attempts.rs` so [main.rs](../../cms/crates/opendash-server/src/main.rs#L389) (`597/600` LOC!) replaces `recover_inflight_notifications(&db)` with `storage::contact_sheets::recover_inflight_contact_deliveries(&db)` (`+0` net lines in `main.rs`, keeping `main.rs` at `598/600` LOC even after `mod contact_sheets;`).
     - Uses `BEGIN IMMEDIATE` and `UPDATE contact_sheet_delivery_attempts ... WHERE state = 'sending' RETURNING submission_id` -> `'unknown'` (`diagnostic_code = 'interrupted_on_startup'`), and `UPDATE contact_sheet_delivery_attempts ... WHERE state = 'pending' RETURNING submission_id` -> `'failed'` (`diagnostic_code = 'interrupted_before_send'`), updating only those returned `submission_id`s in `contact_submissions` (idempotent across subsequent restarts, never clobbering later `'sent'` submissions).
   - **Restore Sanitization (`sanitize_restored_sheets_in_conn`):**
     - Called in 2 lines from [storage/restore.rs](../../cms/crates/opendash-server/src/storage/restore.rs#L343) (`575/600` LOC ceiling preserved!):
       1. Validates every row in `contact_form_sheet_configs` (`webhook_url` if non-empty, `sheet_name`, and `secret_ref` via `SecretRef::parse`).
       2. Validates every `contact_sheet_delivery_attempts.transport_snapshot_json` parses as `SheetTransportSnapshot` with valid `secret_ref` when `Some`.
       3. Runs `UPDATE contact_form_sheet_configs SET enabled = 0, version = version + 1, updated_at = datetime('now') WHERE enabled != 0`.
       4. Transitions `contact_sheet_delivery_attempts WHERE state IN ('pending', 'sending')` -> `'unknown'` (`COALESCE(diagnostic_code, 'restored_unknown')`) with `RETURNING submission_id` and updates only those `contact_submissions.sheet_sync_state = 'unknown'`.

2. **`storage/secret_refs.rs` & Reconcile / Backup (`media_refs.rs` stays `< 520/600` LOC):**
   - Move `collect_referenced_secret_refs`, `collect_referenced_extension_secret_refs`, and `ExtensionSecretInventoryItem` from [storage/media_refs.rs](../../cms/crates/opendash-server/src/storage/media_refs.rs#L493-L576) into `storage/secret_refs.rs`, and re-export them from `media_refs.rs`.
   - Union `contact_form_sheet_configs.secret_ref` and `contact_sheet_delivery_attempts.transport_snapshot_json -> "secret_ref"` via `SecretRef::parse`.
   - Extend `count_reconcile_records_bounded` in `storage/media_refs.rs#L480-L484` to include `contact_form_sheet_configs` and `contact_sheet_delivery_attempts` counts within `max_records`.
   - Reusing `SecretStore` (`database/secrets/smtp/<64-hex>.json`) + `BackupFileKind::SmtpSecret` requires zero changes to `BackupManifestV1`, `snapshot_exec.rs`, or `restore.rs` ([restore.rs#L136-L142,L199-L202,L256-L262](../../cms/crates/opendash-server/src/restore.rs#L136-L142)).

### 4. SSRF-Safe Asynchronous Transport & Service (`cms/crates/opendash-server/src/contact_sheets/`)

Split cleanly into `< 350`-LOC modules (`mod.rs` declares `#[cfg(test)] mod http_tests;`; `src/main.rs` declares `mod contact_sheets;` in S02):

- **Constants:**
  - `SHEET_MAX_CONCURRENT_SENDS: usize = 4;`
  - `SHEET_TOTAL_DEADLINE: Duration = Duration::from_secs(10);` (fits comfortably inside `main.rs#L561` `drain_for_shutdown(15s)` with >=5s margin for `finish_attempt`!)
  - `SHEET_QUEUE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);`
  - `SHEET_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);`
  - `MAX_SHEET_REQUEST_BYTES: usize = 256 * 1024;` (handles maximum `32 KiB` public form submissions duplicated across `fields[]` and `row_values[]` plus JSON escapes & secret)
  - `MAX_SHEET_RESPONSE_BYTES: usize = 16 * 1024;`
- **`plugin/egress.rs` Async DNS Pinning:**
  - Add `pub async fn resolve_and_pin_addrs_async(clean_host: &str, port: u16, allow_loopback: bool, dns_timeout: Duration) -> Result<Vec<SocketAddr>, String>` (parameterized `dns_timeout`, e.g., `min(SHEET_CONNECT_TIMEOUT, remaining)`), awaiting `tokio::net::lookup_host` directly without `block_on` and reusing `verify_resolved_addrs` / `is_forbidden_ip` / `PinnedDnsResolver`.
- **`contact_sheets/http_transport.rs` (`AppsScriptSheetSender` implementing `SheetDeliverySender`):**
  1. Validates canonical `webhook_url` via `validate_apps_script_webhook_url` **before** applying any `#[cfg(test)]` base-URL rewrite (`with_test_base_urls(post_origin, echo_origin, allow_loopback)`).
  2. **Shared hardened client builder for BOTH Hop 1 and Hop 2:**
     - Resolves & pins target host via `resolve_and_pin_addrs_async(host, port, allow_loopback, dns_timeout)`. Pre-send DNS/SSRF error -> `Failed("ssrf_blocked")` / `Failed("dns_or_connect_failed")`.
     - Builds `reqwest::Client` with `.redirect(Policy::none())`, `.no_proxy()`, `#[cfg(not(test))] .https_only(true)`, `.pool_max_idle_per_host(0)`, `.connect_timeout(SHEET_CONNECT_TIMEOUT)`, `.timeout(remaining)`, `.dns_resolver(Arc::new(PinnedDnsResolver::new(pinned_addrs)))`.
  3. **Hop 1 (`POST` JSON body `<= MAX_SHEET_REQUEST_BYTES`):**
     - `#[serde(skip_serializing_if = "Option::is_none")] secret: Option<String>` in JSON body (`Debug` redacted!). Oversize request -> `Failed("payload_too_large")`.
     - Transport error precedence: check `err.is_connect()` **before** `err.is_timeout()` -> `is_connect()` returns `Failed("dns_or_connect_failed")`; post-connect timeout/reset returns `Unknown("transport_error_or_timeout")`.
     - `200 OK`: read bounded `<= 16 KiB`; oversize/invalid UTF-8/HTML -> `Failed("apps_script_html_response")`; classify JSON via `parse_apps_script_json_outcome`.
     - `302 | 303`: missing or non-ASCII `Location` -> `Failed("unexpected_redirect_host")`. Parse `Location` via `validate_apps_script_redirect_url`:
       - `AuthWall` (`accounts.google.com`) -> `Failed("apps_script_auth_required")`.
       - `Err(_)` -> `Failed("unexpected_redirect_host")`.
       - `ContentEcho(redirect_url)` -> proceed to Hop 2 (applying `#[cfg(test)]` `echo_origin` rewrite only after `validate_apps_script_redirect_url` succeeds).
     - `4xx` -> `Failed("http_4xx")`; `5xx` or other status -> `Unknown("http_5xx")`.
  4. **Hop 2 (`GET` to pinned `script.googleusercontent.com` with ZERO secret/cookie headers):**
     - Because Hop-1 `POST` already returned `302/303` (meaning `doPost(e)` already executed on Google Apps Script!), **every** Hop-2 failure before a parsed JSON `200` (`DNS`, `SSRF`, `connect`, `3xx` loop, `4xx`, `5xx`, `timeout`, `> 16 KiB` body, non-UTF8) MUST return `Unknown("redirect_followup_unknown")`!
     - On Hop-2 `200 OK`, classify JSON via `parse_apps_script_json_outcome` (`Ok` -> `Ok(())`, `InvalidSecret` -> `Failed("invalid_secret")`, `Rejected` -> `Failed("apps_script_rejected")`, `HtmlOrNonJsonError` -> `Failed("apps_script_html_response")`).
- **`contact_sheets/service.rs` (`SheetSyncService`):**
  - **Permit acquisition vs HTTP timeout:** Acquire `self.permits.acquire()` inside `tokio::time::timeout(SHEET_QUEUE_WAIT_TIMEOUT, ...)` **before** starting the `SHEET_TOTAL_DEADLINE` HTTP transfer. Permit timeout or closed semaphore returns `Failed("queue_timeout")` (zero duplicate risk!).
  - **All-`FormKind` JSON Cell Normalization:** When building `submission.fields` and `submission.row_values` (matching `submission.row_headers`):
    - Neutralize every `field.label` in `row_headers` via `neutralize_spreadsheet_cell`.
    - Convert every `serde_json::Value` in `values`: `Value::String(s)` -> `neutralize_spreadsheet_cell(s)`, `Value::Bool(b)` -> `if *b { "true" } else { "false" }`, `Value::Number(n)` -> `neutralize_spreadsheet_cell(&n.to_string())`, `Value::Null` / missing optional field -> `""`, guaranteeing `row_values.len() == row_headers.len()`.
    - Sample JSON schema (`created_at` uses SQLite `datetime('now')` format `"2026-12-04 09:00:00"`):
      ```json
      {
        "event": "contact_submission",
        "secret": "optional_shared_secret",
        "sheet_name": "",
        "submission": {
          "id": 42,
          "form_id": 1,
          "form_slug": "contact",
          "form_title": "Contact",
          "created_at": "2026-12-04 09:00:00",
          "reply_to_email": "alice@example.com",
          "fields": [
            { "key": "name", "label": "Full name", "value": "Alice" },
            { "key": "consent", "label": "Consent", "value": "true" }
          ],
          "row_headers": ["Submitted At", "Submission ID", "Form", "Full name", "Consent"],
          "row_values": ["2026-12-04 09:00:00", 42, "contact", "Alice", "true"]
        }
      }
      ```

### 5. Admin HTTP Routes, `app.rs` Ratchet Safety, & `check-standards.py` (`cms/crates/opendash-server/src/`)

- **`app_setup.rs` extraction (keeps `app.rs <= 883` LOC and `main.rs <= 600` LOC):**
  - Extract `smtp_secrets_dir` + `SecretStore` + `SmtpService` + `SheetSyncService` construction from `app.rs#L117-L125` into `app_setup::build_contact_delivery_services(state: &AppState) -> (SecretStore, SmtpService, SheetSyncService)`.
  - Keep all mutating `.route(...)` registrations directly inside `app.rs` so `check-standards.py`'s static CSRF route scanner audits every POST/PUT endpoint!
- **Routes (`cms/crates/opendash-server/src/routes/contact_sheets.rs`):**
  - Dedicated body caps: `pub const MAX_SHEET_CONFIG_JSON_BYTES: usize = 8 * 1024;` for `PUT /api/admin/contact/forms/{id}/sheet`, and `4096` bytes for `/sheet/test` & `/sync-sheet`.
  - `GET /api/admin/contact/forms/{id}/sheet` (`admin_get_form_sheet`): `require_admin` + `forbid_bearer_token`.
  - `PUT /api/admin/contact/forms/{id}/sheet` (`admin_put_form_sheet`): `AdmittedMutation(_lease)` + `require_admin_with_csrf` + `forbid_bearer_token` + `parse_if_match_allow_zero` (using shared `parse_if_match_min` in `routes/settings.rs` so `settings.rs` stays `<= 595/600` LOC). Validates form existence (`404`) + CAS version (`409`) BEFORE validating `webhook_url`/`sheet_name`/`secret` (`400 Bad Request` via `ApiError::bad_request`) and BEFORE calling `secrets.verify_native_acl()` / `write_smtp_secret`. Cleans up newly written secret blob on DB/CAS error.
  - `POST /api/admin/contact/forms/{id}/sheet/test` (`admin_test_form_sheet`): `AdmittedMutation(_lease)` + `require_admin_with_csrf` + `forbid_bearer_token`, accepts empty body OR `{}` via `bytes: Bytes` (`deny_unknown_fields`), checks Safe Mode (`503`), returns `200 OK { "ok": true }` or `502` localized error (`"Không thể kết nối Google Sheets ({})."` in `error_codes.json` `"templates"`).
  - `POST /api/admin/contact/submissions/{id}/sync-sheet` (`admin_sync_submission_sheet`): `AdmittedMutation(lease)` + `require_admin_with_csrf` + `forbid_bearer_token` + `parse_if_match_allow_zero`, checks Safe Mode (`503`), claims/creates attempt, runs `tokio::spawn` holding `lease` and `.await`s the JoinHandle so client disconnect never wedges `'sending'`.
  - Add `forbid_bearer_token(&actor)?;` and `Extension(secrets): Extension<SecretStore>` to `routes::contact::admin_delete_form`, plus `Extension(sheet_sync_service): Extension<SheetSyncService>` to `routes::contact::public_submit`.

### 6. Copy-Paste Apps Script (`Code.gs`) Template & Admin UI (`cms/admin/src/`)

- **`cms/admin/src/features/contact/ContactFormSheetPanel.tsx` (`<= 350` LOC):**
  - Rendered **outside** `<form onSubmit={handleSaveForm}>` in [ContactPanel.tsx](../../cms/admin/src/features/contact/ContactPanel.tsx) (avoiding nested HTML forms) with `<ContactFormSheetPanel key={selectedId} ... />` when editing a saved form, propagating `sheetDirty` into `onDirtyChange?.(formDirty || sheetDirty)`.
  - Controls: Enable toggle, Web App URL, optional Sheet tab name, Secret mode (`keep` / `replace` / `clear`) + input + **Generate secret** button (auto-switches mode to `'replace'` and shows the newly generated token visibly so the Admin can paste it into `Code.gs`), **Save Google Sheets settings** and **Save & test connection** (enabled whenever `webhookUrl.trim()` is non-empty; persists `PUT` response into state and resets `secretMode = 'keep'` **before** calling `POST .../sheet/test` so a failed test never leaves a stale ETag version!).
  - **Zero-secret footgun avoided in `Code.gs`:** Interpolate `const OPENDASH_SECRET = ${secretMode === 'replace' && secretInput ? JSON.stringify(secretInput) : (config.has_secret && secretMode === 'keep' ? "'PASTE_YOUR_SECRET_HERE'" : "''")};` so if no secret is set, `Code.gs` immediately works out of the box with `OPENDASH_SECRET = ''`!
- **`ContactInboxPanel.tsx` & `ContactMessageDetails.tsx`:**
  - Use `AbortController` on `getContactFormSheet(selectedSub.form_id, controller.signal)` if checking whether manual initial sync is available when `sheet_delivery_attempts.length === 0`.
  - Maintain independent `sheetBusy` / `ackSheetDupRisk` state separate from Email's `busy` / `ackDupRisk`.
  - Pass `ifMatchVersion: latest?.version ?? 0` (`"v0"` when zero attempts exist).

---

## Alternatives Considered

1. **Google OAuth 2.0 / Service Account (`sheets.googleapis.com`):** Rejected for V1 because GCP project setup, OAuth consent, and RS256 Service Account keys create steep setup friction compared to a 60-second Apps Script Web App (`"làm kiểu Google Apps Script Web App dễ nhất đi"`).
2. **Allowing arbitrary webhook URLs:** Rejected for V1 to keep SSRF surface tightly restricted to `script.google.com` -> 1-hop `script.googleusercontent.com`.
3. **Secret in HTTP headers or URL query params:** Rejected because Apps Script `doPost(e)` cannot read HTTP headers and query strings leak secrets into URL logs.
4. **Runtime SSRF-bypass env var / CLI flag in release binary for E2E:** Rejected because exposing loopback webhook bypasses at runtime weakens SSRF security; mock Apps Script wire + redirect tests run cleanly in `#[cfg(test)]` Rust tests while Playwright tests UI/API/CAS/Inbox behavior against the real release binary.

---

## Non-Functional Requirements

- **Security:** Strictly locked `https://script.google.com/macros/s/<id>/exec` + 1-hop `https://script.googleusercontent.com/...` GET (`Policy::none()`, `.no_proxy()`, `#[cfg(not(test))] .https_only(true)`, `.pool_max_idle_per_host(0)`, async `PinnedDnsResolver` + `is_forbidden_ip`), `SecretStore` ACL storage (`database/secrets/smtp/<64-hex>.json`), `<= 16 KiB` response cap, formula neutralization across all fields/headers, `forbid_bearer_token` + CSRF + `AdmittedMutation` + `If-Match`.
- **Concurrency & Shutdown Safety:** `SHEET_MAX_CONCURRENT_SENDS = 4`, bounded `SHEET_QUEUE_WAIT_TIMEOUT = 3s`, `SHEET_TOTAL_DEADLINE = 10s` (< `15s` `main.rs::drain_for_shutdown`), and idempotent `UPDATE ... RETURNING submission_id` crash/restore recovery.
- **Data Preservation & Compliance:** `+3` schema objects (`387/1024`), Backup v1 format compatibility, all files within `check-standards.py` LOC limits/ratchets (`app.rs <= 883`, all `.rs`/`.ts`/`.tsx` `<= 600`), complete `en` + `vi` l10n.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Create:**
  - `cms/crates/opendash-core/src/sheets.rs`
  - `cms/migrations/0074_contact_form_google_sheets.sql`
  - `cms/crates/opendash-server/src/storage/secret_refs.rs`
  - `cms/crates/opendash-server/src/storage/contact_sheets/{mod,config,attempts}.rs`
  - `cms/crates/opendash-server/src/contact_sheets/{mod,http_transport,service,http_tests}.rs`
  - `cms/crates/opendash-server/src/routes/contact_sheets.rs`
  - `cms/crates/opendash-server/tests/site_media_seo/contact_google_sheets.rs` *(real binary HTTP contract, auth/CSRF/PAT/CAS/Safe Mode/deletion guard/secret cleanup tests)*
  - `cms/crates/opendash-server/tests/ops/contact_sheets_backup_restore.rs`
  - `cms/admin/src/api/contactSheets.ts`
  - `cms/admin/src/features/contact/ContactFormSheetPanel.tsx`
  - `cms/scripts/contact_google_sheets_e2e.py` *(real binary Admin/Inbox/Public Chrome Playwright E2E — zero runtime SSRF bypass flags; uses `page.route` for mock `/sheet/test` & `/sync-sheet` UI feedback)*
- **Modify:**
  - `cms/crates/opendash-core/src/{lib.rs,redirects/csv.rs}`
  - `cms/crates/opendash-server/src/plugin/egress.rs`
  - `cms/crates/opendash-server/src/storage/{mod.rs,media_refs.rs,contact.rs,contact_triage.rs,restore.rs,restore/budget_tests.rs,search/tests/migration_and_restore.rs}`
  - `cms/crates/opendash-server/src/{contact.rs,app_setup.rs,app.rs,main.rs,secrets/service.rs,routes/{mod.rs,contact.rs,settings.rs}}`
  - `cms/crates/opendash-server/tests/{site_media_seo.rs,ops.rs,content/provider_taxonomy_and_routes.rs,ops/writer_barrier.rs}`
  - `cms/l10n/{error_codes.json,opendash.pot,vi.po}`
  - `cms/admin/src/api/contact.ts`, `cms/admin/src/features/contact/{ContactPanel,ContactInboxPanel,ContactMessageDetails}.tsx`
  - `cms/scripts/run-tests.py`, `cms/crates/opendash-server/README.md`, `cms/crates/opendash-server/src/{storage,routes}/README.md`, `docs/contracts/M8_WRITER_INVENTORY.md`

### Slice S01: Core Sheets Validation, Migration 0074, and Storage Foundations

- **Dependencies:** None (starts cleanly from `origin/main @ db9bde351` inside worktree `feat/contact-google-sheets`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/{lib.rs,sheets.rs,redirects/csv.rs}`
  - `cms/migrations/0074_contact_form_google_sheets.sql`
  - `cms/crates/opendash-server/src/contact.rs` *(add `initial_sheet_attempt_id` to `Receipt` and destructure 4-tuple from `record_submission_in_tx` so S01 compiles cleanly)*
  - `cms/crates/opendash-server/src/storage/{mod.rs,secret_refs.rs,media_refs.rs}`
  - `cms/crates/opendash-server/src/storage/contact_sheets/{mod.rs,config.rs,attempts.rs}`
  - `cms/crates/opendash-server/src/storage/{contact.rs,contact_triage.rs,restore.rs,restore/budget_tests.rs,search/tests/migration_and_restore.rs}`
  - `cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs` *(bump migration `73 -> 74`)*
  - `cms/scripts/run-tests.py` *(add `sheets.rs`, `storage/contact_sheets/`, `storage/secret_refs.rs` mappings + `"storage::contact_sheets::"` / `"storage::secret_refs::"` in `GROUPS["site-media-seo"].unit_filters`)*
  - `cms/crates/opendash-server/src/storage/README.md`
- **Acceptance Criteria:**
  - [ ] `opendash_core::sheets` passes pure-core checks with unit tests covering webhook URLs, 1-hop redirect host + fragment rejection, tab name forbidden chars, untrimmed secrets (`<= 1024` bytes), formula neutralization (`needs_formula_prefix` shared with `redirects/csv.rs`), and Apps Script JSON/HTML classification.
  - [ ] `0074_contact_form_google_sheets.sql` (`+3` objects -> `387/1024`) passes `compiled_schema_budget`, `migration_and_restore` (4 assertions -> `74`), and `provider_taxonomy_and_routes` (`74`).
  - [ ] `storage/secret_refs.rs` (`< 150` LOC) keeps `media_refs.rs` `< 520` LOC and adds new tables to `count_reconcile_records_bounded`; `storage/contact_sheets::sanitize_restored_sheets_in_conn` keeps `storage/restore.rs` `<= 585` LOC while validating configs/snapshots, forcing `enabled = 0`, and marking inflight rows `'unknown'`.
  - [ ] `storage::contact_sheets`, `storage/contact.rs` (`<= 595` LOC), `storage/contact_triage.rs` (`#L51`), and `src/contact.rs` compile cleanly with `delete_form` returning `ApiResult<Option<String>>`, deletion guards checking `'sending'` sheet attempts, and Tier 0 (`run-tests.py --check`) passing.
- **Rollback:** Revert the S01 commit in `feat/contact-google-sheets`.

### Slice S02: SSRF-Safe Asynchronous Transport and `SheetSyncService`

- **Dependencies:** S01
- **File Ownership:**
  - `cms/crates/opendash-server/src/plugin/egress.rs` *(add `resolve_and_pin_addrs_async` with parameterized `dns_timeout`)*
  - `cms/crates/opendash-server/src/contact_sheets/{mod.rs,http_transport.rs,service.rs,http_tests.rs}`
  - `cms/crates/opendash-server/src/main.rs` *(declare `mod contact_sheets;`; stays `<= 600` LOC alongside S03 swap to `recover_inflight_contact_deliveries`)*
  - `cms/scripts/run-tests.py` *(map `contact_sheets/` -> `{"site-media-seo", "ops"}` + add `"contact_sheets::"` to `GROUPS["site-media-seo"].unit_filters`)*
  - `cms/crates/opendash-server/README.md`
- **Acceptance Criteria:**
  - [ ] `resolve_and_pin_addrs_async` uses async `tokio::net::lookup_host` + `verify_resolved_addrs` + `PinnedDnsResolver`.
  - [ ] `AppsScriptSheetSender` validates canonical URLs prior to any `#[cfg(test)] with_test_base_urls` rewrite, applies identical hardening on both Hop 1 & Hop 2 clients, checks `is_connect()` before `is_timeout()`, enforces `MAX_SHEET_REQUEST_BYTES = 256 KiB` & `MAX_SHEET_RESPONSE_BYTES = 16 KiB`, classifies all Hop-2 non-`200`/network/timeout/oversize failures as `Unknown("redirect_followup_unknown")`, and surfaces `accounts.google.com` as `Failed("apps_script_auth_required")`.
  - [ ] `SheetSyncService` uses `SHEET_QUEUE_WAIT_TIMEOUT = 3s` (`Failed("queue_timeout")`), `SHEET_TOTAL_DEADLINE = 10s`, `RecoveryState::is_safe_mode()`, and all-`FormKind` cell normalization (Checkbox `Bool` -> `"true"`/`"false"`, missing optional -> `""`, `row_values.len() == row_headers.len()`).
  - [ ] `contact_sheets/http_tests.rs` (wired via `#[cfg(test)] mod http_tests;` in `contact_sheets/mod.rs`) tests every success, redirect, Checkbox payload, formula neutralization, and failure classification against local TCP wire responders; every file `< 350` LOC; Tier 0 passes.
- **Rollback:** Revert the S02 commit in `feat/contact-google-sheets`.

### Slice S03: HTTP Routes, Wiring, Backup/Restore Tests, and L10n Errors

- **Dependencies:** S02
- **File Ownership:**
  - `cms/crates/opendash-server/src/routes/{mod.rs,contact.rs,contact_sheets.rs,settings.rs}` *(shared `parse_if_match_min` in `settings.rs` keeping `settings.rs <= 595` LOC; `forbid_bearer_token` + `SecretStore` in `routes/contact.rs::admin_delete_form`; `bytes: Bytes` in `admin_test_form_sheet`)*
  - `cms/crates/opendash-server/src/{app_setup.rs,app.rs,main.rs,secrets/service.rs}` *(extract contact service setup into `app_setup.rs` so `app.rs` stays `<= 883` LOC with mutating `.route(...)` directly in `app.rs`; call `recover_inflight_contact_deliveries` in `main.rs` so `main.rs` stays `<= 600` LOC)*
  - `cms/crates/opendash-server/tests/{site_media_seo.rs,ops.rs}`
  - `cms/crates/opendash-server/tests/site_media_seo/contact_google_sheets.rs`
  - `cms/crates/opendash-server/tests/ops/{contact_sheets_backup_restore.rs,writer_barrier.rs}`
  - `cms/l10n/error_codes.json` *(all exact errors + `"Không thể kết nối Google Sheets ({})."` template)*
  - `cms/scripts/run-tests.py` *(map `routes/contact_sheets.rs` -> `{"site-media-seo"}`, `app_setup.rs`)*
  - `cms/crates/opendash-server/src/routes/README.md`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
- **Acceptance Criteria:**
  - [ ] `routes/contact_sheets.rs` passes `check-standards.py` CSRF audit (`100%`) and LOC checks (`app.rs <= 883`, `main.rs <= 600`, `routes/settings.rs <= 600`), checks `404` form existence before `v0` CAS, validates before writing secrets, rejects Bearer tokens (`403`), enforces Safe Mode (`503`), and holds `MutationLease` inside `tokio::spawn` on `sync_submission_sheet`.
  - [ ] `public_submit` spawns `sheet_sync_service.spawn_initial_attempt` when configured (`enabled = 1`) while returning `303` immediately; `main.rs` invokes idempotent `recover_inflight_contact_deliveries`.
  - [ ] `writer_barrier.rs` checks `AdmittedMutation` on `admin_put_form_sheet`, `admin_test_form_sheet`, `admin_sync_submission_sheet`, and `MutationLease` on `SheetSyncService::spawn_initial_attempt`; integration tests verify routes, CAS, `forbid_bearer_token`, Safe Mode, deletion guard, secret cleanup, and Backup/Restore (`enabled = 0` + inflight `'unknown'`); Tier 0 passes.
- **Rollback:** Revert the S03 commit in `feat/contact-google-sheets`.

### Slice S04: Admin UI, Copy-Paste Apps Script UX, i18n, and Browser E2E

- **Dependencies:** S03
- **File Ownership:**
  - `cms/admin/src/api/{contact.ts,contactSheets.ts}`
  - `cms/admin/src/features/contact/{ContactFormSheetPanel.tsx,ContactPanel.tsx,ContactInboxPanel.tsx,ContactMessageDetails.tsx}`
  - `cms/l10n/{opendash.pot,vi.po}`
  - `cms/scripts/contact_google_sheets_e2e.py`
- **Acceptance Criteria:**
  - [ ] `<ContactFormSheetPanel key={selectedId} ... />` (`<= 350` LOC) renders outside `<form>` in `ContactPanel.tsx`, propagates `sheetDirty` to `onDirtyChange`, supports Enable/URL/TabName/Secret (`keep`/`replace`/`clear`) + **Generate secret** + **Save** / **Save & test connection** (updating state with `PUT` result before `POST .../test`), and renders collapsible Setup Guide + **Copy Apps Script** (`OPENDASH_SECRET = ''` when unset).
  - [ ] `ContactInboxPanel.tsx` displays `sheet_sync_state`; `ContactMessageDetails.tsx` keeps independent `sheetBusy`/`ackSheetDupRisk` state, uses `AbortController` on `getContactFormSheet`, shows attempt history, and dispatches manual Sync/Retry with `If-Match` (`"v0"` or `"vN"`).
  - [ ] Full `en` + `vi` i18n passes `check-i18n.mjs --strict`; all TS/TSX files pass `typecheck` & `build` (`<= 600` LOC each).
  - [ ] Playwright Chrome E2E (`contact_google_sheets_e2e.py`) passes against the real release binary for Admin UI, Setup Guide/Copy `Code.gs`, Generate secret, client/server `400` validation rejections, `If-Match` save/`keep`/`clear`, public submission persistence, Inbox `sheet_sync_state` display, and mocked `/sheet/test` & `/sync-sheet` UI feedback (`page.route`).
- **Rollback:** Revert the S04 commit in `feat/contact-google-sheets`.

---

### Verification Plan

Between intermediate slices (`S01`–`S03`), run **Tier 0 only** (`python3 cms/scripts/run-tests.py --check`, plus `npm --prefix cms/admin run typecheck` when touching `cms/admin/`). After `S04` completes, run **one consolidated Tier 1 pass** before Owner reporting:

1. Standards, plans & formatting:
   - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
   - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
   - `python3 .agents/scripts/check-agent-artifacts.py`
   - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
2. Admin build, i18n & unit tests:
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run build`
   - `node cms/scripts/check-i18n.mjs --strict`
   - `npm --prefix cms/admin run test:nav`
3. Compiled schema budget, Unit Tests & Integration Tests:
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash contact_sheets` *(in-binary unit/wire/redirect/payload tests via `AppsScriptSheetSender::with_test_base_urls` and `SheetSyncService::with_sender`)*
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash i18n`
   - `python3 cms/scripts/run-tests.py --changed`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test site_media_seo contact_google_sheets`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test ops contact_sheets_backup_restore`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test ops writer_barrier`
4. End-to-End Browser Verification (isolated temporary site root & ephemeral port):
   - Zero SSRF-bypass flags/env hooks in production `opendash` binary (all local HTTP + `302 -> script.googleusercontent.com` wire tests stay strictly `#[cfg(test)]`).
   - `cargo build --manifest-path cms/Cargo.toml -p opendash-server`
   - `python3 cms/scripts/contact_google_sheets_e2e.py`
5. Hygiene & Shift-Left Drift Check:
   - `git diff --check`
   - Scoped drift audit on `feat/contact-google-sheets` before opening the single Feature PR.
