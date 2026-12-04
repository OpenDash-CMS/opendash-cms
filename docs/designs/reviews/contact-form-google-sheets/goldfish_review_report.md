# Goldfish Review Report — Contact Form Sync to Google Sheets (Package B)

- **Design Document:** [`docs/designs/contact-form-google-sheets.md`](../../contact-form-google-sheets.md)
- **Baseline:** `db9bde351` (`feat/contact-google-sheets`)
- **Reviewers (Round 1, 2026-12-04):**
  - `egm-design` (Goldfish Design Critic)
  - `egm-codebase-details` (Goldfish Codebase Auditor)
  - `egm-implementation-readiness` (Goldfish Readiness Lead)
- **Outcome:** **0 Blocker / 0 Major remaining** after Round 1 resolutions applied cleanly to [`contact-form-google-sheets.md`](../../contact-form-google-sheets.md).

---

## Consolidated Findings & Resolutions

### Blockers (All Resolved)

1. **Non-existent `src/lib.rs` in binary-only `opendash-server` crate (`egm-codebase-details`, `egm-implementation-readiness`)**
   - **Finding:** `opendash-server` has only `[[bin]] name = "opendash" path = "src/main.rs"`; assigning `src/lib.rs` in S02 while keeping `src/main.rs` in S03 would leave `contact_sheets/` uncompiled in S02.
   - **Resolution:** Replaced `src/lib.rs` with `src/main.rs` (`mod contact_sheets;`) in S02, and specified `#[cfg(test)] mod http_tests;` inside `contact_sheets/mod.rs`.

2. **Cross-slice S01 -> S03 compile breakage (`storage/contact.rs` vs `src/contact.rs`) & missed migration assertions (`egm-codebase-details`, `egm-implementation-readiness`)**
   - **Finding:** Changing `record_submission_in_tx` to a 4-tuple in S01 breaks `src/contact.rs#L199` when deferred to S03, and `storage/search/tests/migration_and_restore.rs` asserts version `73` in 4 places.
   - **Resolution:** Moved `cms/crates/opendash-server/src/contact.rs` (`Receipt.initial_sheet_attempt_id`) into S01 File Ownership alongside `storage/search/tests/migration_and_restore.rs` (`73 -> 74`). Kept `storage::contact::delete_form` return-only `ApiResult<Option<String>>` so `routes/contact.rs` remains unbroken until S03.

3. **`check-standards.py` LOC ceilings/ratchets on `main.rs`, `app.rs`, `storage/restore.rs`, `storage/contact.rs`, `routes/settings.rs` (`egm-codebase-details`, `egm-implementation-readiness`)**
   - **Finding:** `main.rs` (`597/600`), `app.rs` (`877/883`), `storage/restore.rs` (`575/600`), `storage/contact.rs` (`560/600`), and `routes/settings.rs` (`587/600`) would overflow if edited inline, while moving mutating routes out of `app.rs` would bypass `check-standards.py`'s CSRF scanner.
   - **Resolution:** Extracted `app_setup::build_contact_delivery_services` (keeping all mutating `.route(...)` directly in `app.rs`), `storage::contact_sheets::recover_inflight_contact_deliveries` (`main.rs` stays `<= 598`), `storage::contact_sheets::sanitize_restored_sheets_in_conn` (`restore.rs` stays `<= 580`), secret-cleanup/sheet-detail helpers in `storage::contact_sheets`, and shared `parse_if_match_min` in `routes/settings.rs`.

4. **Contradictory E2E mock delivery vs zero runtime SSRF bypass (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`)**
   - **Finding:** Target Files (`L431`) and S04 AC (`L508`) referenced a mock local Apps Script responder via `--allow-loopback` / env hook against the production binary, contradicting Verification Plan §4's zero-SSRF-bypass rule.
   - **Resolution:** Removed `--allow-loopback` / env hooks cleanly; scoped Playwright Chrome E2E (`contact_google_sheets_e2e.py`) strictly to Admin UI, Setup Guide/Copy `Code.gs`, Generate secret, `400` validation rejections, `If-Match`, persistence, and Inbox/mock UI feedback (`page.route`), while verifying real local TCP `302 -> script.googleusercontent.com -> JSON`, Checkbox payloads, and formula neutralization inside `#[cfg(test)]` Rust tests (`contact_sheets/http_tests.rs` & `SheetSyncService::with_sender`).

### Majors & Minors (All Resolved)

- **Shutdown drain & Semaphore permit classification (`egm-design`):** Reduced `SHEET_TOTAL_DEADLINE` from `15s` to `10s` (`SHEET_CONNECT_TIMEOUT = 4s`, fits safely within `main.rs` `15s` `drain_for_shutdown`) and acquired `Semaphore` separately under `SHEET_QUEUE_WAIT_TIMEOUT = 3s` so queued timeouts classify as `Failed("queue_timeout")` instead of `Unknown`.
- **Hop-1 / Hop-2 HTTP client hardening & error precedence (`egm-design`, `egm-implementation-readiness`):** Applied identical hardening (`.redirect(Policy::none())`, `.no_proxy()`, `#[cfg(not(test))] .https_only(true)`, `.pool_max_idle_per_host(0)`, `.connect_timeout`, `.timeout(remaining)`, `.dns_resolver`) on both hops; added `fragment().is_none()` to redirect validation; parameterized `dns_timeout` in `resolve_and_pin_addrs_async`; checked `err.is_connect()` before `err.is_timeout()` on Hop 1; classified **all** Hop-2 pre-`200`/network/redirect/oversize errors as `Unknown("redirect_followup_unknown")`; validated canonical URLs before `#[cfg(test)]` test-URL rewrite.
- **Large payload cap & `FormKind::Checkbox` serialization (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`):** Raised `MAX_SHEET_REQUEST_BYTES` from `64 KiB` to `256 KiB` (`Failed("payload_too_large")`), stringified `Value::Bool` -> `"true"`/`"false"`, `Value::Number` -> `.to_string()`, `Null`/missing -> `""`, neutralized `field.label` in `row_headers`, and added `skip_serializing_if = "Option::is_none"` on `"secret"`.
- **Storage, Retry, Restore & Reconcile gaps (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`):** Enforced `404` form check before `v0` CAS on `PUT .../sheet` & `POST .../sheet/test`; checked non-empty `webhook_url` on ALL retry branches in `claim_or_create_manual_attempt`; used `BEGIN IMMEDIATE` + `UPDATE ... RETURNING submission_id` for idempotent startup/restore state transitions; validated `secret_ref` & `transport_snapshot_json` on restore; added new tables to `count_reconcile_records_bounded` and `storage/contact_triage.rs#L51`; updated `cms/scripts/run-tests.py` (`unit_filters` + `routes/contact_sheets.rs` mapping).
- **Minors:** Forbidden sheet tab characters (`\`, `/`, `?`, `*`, `[`, `]`, `:`), `forbid_bearer_token` on `admin_delete_form`, `8 KiB` / `4096` body limits, `bytes: Bytes` for `POST .../sheet/test`, `error_codes.json` `"templates"` entry, fixed line citations & SQLite timestamp format, `OPENDASH_SECRET = ''` when no secret is set, `key={selectedId}` outside `<form>`, `PUT` state commit before `test`, separated `sheetBusy`/`ackSheetDupRisk` + `AbortController`, and `--bin opendash contact_sheets`.
