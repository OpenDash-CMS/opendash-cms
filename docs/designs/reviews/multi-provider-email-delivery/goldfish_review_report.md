# Goldfish Design Review Report — `multi-provider-email-delivery.md`

- **Design Spec:** [multi-provider-email-delivery.md](../../multi-provider-email-delivery.md)
- **Worktree Baseline:** `02006786a` (`feat/multi-provider-email`)
- **Review Date:** 2026-12-04

---

## Round 1 — 3-Reviewer Audit (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`)

### Summary Counts (Round 1)
- **Blockers:** 5 unique issues (merged across overlapping reports)
- **Majors:** 6 unique issues
- **Minors:** 9 unique improvements

### Round 1 Findings & Resolutions

#### Blockers
1. **[Blocker-1] Restored `SmtpSecret` path mismatch (`restore.rs` & `storage/restore.rs`) breaks CUJ-5 (`egm-design` Blocker 1, `egm-codebase-details` Major 3):**
   - *Evidence:* `cms/crates/opendash-server/src/restore.rs:136-142,199,253-256` extracts `BackupFileKind::SmtpSecret` to `<stage_root>/secrets/smtp/` without `.join("database")` and skips symlink/ACL verification; `cms/crates/opendash-server/src/storage/restore.rs:465-475` checks `<site_root>/secrets/smtp/{ref}.json` only (missing `database/` and `.bin`), while runtime `SecretStore` reads `<site_root>/database/secrets/smtp/`.
   - *Resolution:* Added `cms/crates/opendash-server/src/restore.rs` and `cms/crates/opendash-server/src/storage/restore.rs` to Slice S03 File Ownership; specified updating `resolve_logical_dest` to prefix `database`, enforcing private directory + symlink/ACL verification on `SmtpSecret`, verifying `.json`/`.bin` under `database/secrets/smtp/`, validating `site_smtp_settings.provider` + `provider_config_json` in `validate_and_rebase_copy`, and adding an end-to-end backup -> restore -> activate -> `secret_ref` test in `tests/ops/backup_restore_e2e.rs`.
2. **[Blocker-2] S01 & S02 Tier 0 compile break on `SmtpSettingsUpdate` in `routes/smtp.rs` (`egm-implementation-readiness` Blocker 1):**
   - *Evidence:* `cms/crates/opendash-server/src/routes/smtp.rs:144-153` constructs `SmtpSettingsUpdate` via explicit struct literal without `provider`/`provider_config`.
   - *Resolution:* Added `cms/crates/opendash-server/src/routes/smtp.rs` minimal compatibility wiring (`provider: current.provider, provider_config: current.provider_config`) to Slice S01 so Tier 0 `run-tests.py --check` succeeds after S01 and S02, before full route logic lands in S03.
3. **[Blocker-3] Splitting `src/smtp.rs` into `src/smtp/` breaks `tests/ops/writer_barrier.rs` (`egm-implementation-readiness` Blocker 2, `egm-design` Blocker 2, `egm-codebase-details` Finding 1):**
   - *Evidence:* `cms/crates/opendash-server/tests/ops/writer_barrier.rs:374-388` reads `src/smtp.rs` directly for `pub fn spawn_initial_attempt(`.
   - *Resolution:* Added `cms/crates/opendash-server/tests/ops/writer_barrier.rs` to Slice S02 File Ownership to point at `src/smtp/service.rs`.
4. **[Blocker-4] Broken relative Markdown links fail `check-plans.py` across `cms/` and `docs/` (`egm-implementation-readiness` Blocker 3, `egm-codebase-details` Finding 2):**
   - *Evidence:* `cms/crates/opendash-server/README.md:23`, `cms/crates/opendash-server/src/routes/README.md:54`, `cms/crates/opendash-server/src/storage/README.md:39`, `docs/contracts/M8_WRITER_INVENTORY.md:11,38`, and `docs/designs/multi-provider-email-delivery.md:31,33` link to `src/smtp.rs` / `storage/smtp.rs`.
   - *Resolution:* Added the 3 `README.md` files and `docs/designs/multi-provider-email-delivery.md` link updates into Slices S01/S02 File Ownership and included `M8_WRITER_INVENTORY.md#L11` + `#L38` in S03.
5. **[Blocker-5] `cms/scripts/admin_ops_ux_e2e.py` fails on obsolete `assert objects <= 256` & debug binary requirement (`egm-implementation-readiness` Blocker 4):**
   - *Evidence:* `cms/scripts/admin_ops_ux_e2e.py:45-46,108` still asserts `objects <= 256` while `MAX_SCHEMA_OBJECTS = 1024`, and runs `cms/target/debug/opendash`.
   - *Resolution:* Added `cms/scripts/admin_ops_ux_e2e.py` to Slice S04 (`assert objects <= 1024`) and added explicit `cargo build --manifest-path cms/Cargo.toml -p opendash-server` before step 4 in Verification Plan.

#### Majors
1. **[Major-1] Stale `If-Match` vs cross-provider guard ordering & secret write before validation (`egm-design` Major 3, `egm-implementation-readiness` Major 1, `egm-codebase-details` Finding 5):**
   - *Resolution:* Reordered `PUT /api/admin/settings/smtp`: (a) load `current` and enforce `current.version != expected_version` -> `409 Conflict` first; (b) enforce cross-provider `mode=keep` guard (`400`); (c) validate ALL provider config, API key, SMTP fields, mailboxes, and `verify_native_acl` BEFORE calling `secrets.write_smtp_secret`; (d) keep `put_smtp_settings_cas` atomic `WHERE id = 1 AND version = ?` with orphan secret cleanup on `Err`.
2. **[Major-2] `notify_submission` client disconnect leaves `'sending'` attempts stuck & `claim_or_create_manual_attempt` sync (`egm-design` Major 5):**
   - *Resolution:* Specified spawning `execute_claimed_attempt` inside `tokio::spawn` owning cloned `MutationLease` inside `routes/smtp.rs::notify_submission` and awaiting the `JoinHandle`; also specified updating `contact_submissions.notification_state = 'sending'` inside both `'pending'` and new-attempt branches of `claim_or_create_manual_attempt`.
3. **[Major-3] Missing `cms/l10n/error_codes.json` entries & `send_test_email_to` error contract (`egm-implementation-readiness` Major 4, `egm-design` Major 4, `egm-codebase-details` Finding 4):**
   - *Resolution:* Added exact Vietnamese/English error string table + `templates` entry `"Không thể gửi email kiểm tra qua {0} ({1})."` -> `"Could not send test email via {0} ({1})."`, added `cms/l10n/error_codes.json` to S03 File Ownership, clarified `secret_ref.is_none()` (`400`) vs `read_smtp_secret` I/O failure (`500`), preserved existing SMTP `502` strings for zero regression, and added `cargo test ... i18n` to Verification Plan.
4. **[Major-4] Ambiguous SendGrid/Brevo `EmailContact` & `Mailbox` formatting (`egm-implementation-readiness` Major 3, `egm-design` Minor 6):**
   - *Resolution:* Defined `mailbox_string(mb) -> mb.to_string()`, shared `EmailContact { email, #[serde(skip_serializing_if = "Option::is_none")] name }` (trimming/filtering empty `mb.name`), and explicit `skip_serializing_if = "Option::is_none"` on optional `reply_to` / `replyTo` / `ReplyTo` and omitted `h:Reply-To` in Mailgun.
5. **[Major-5] `validate_http_api_key` no-trim ambiguity (`egm-implementation-readiness` Major 6, `egm-design` Minor 7):**
   - *Resolution:* Explicitly specified no trimming (`!raw.is_empty() && raw.len() <= 1024 && raw.bytes().all(|b| b.is_ascii_graphic())`) in `validate_http_api_key`, and lowercasing before character checks in `validate_mailgun_domain`.
6. **[Major-6] Admin UI state (`formDirty`, hidden `portInput` / `mailgunDomain` on switch, `409` rebase, exact labels & `RestorePanel.tsx` copy) (`egm-implementation-readiness` Major 2 & 5, `egm-codebase-details` Finding 6, `egm-design` Minor 9):**
   - *Resolution:* Defined `EmailProviderFieldsProps`, pinned every UI string unambiguously (using provider-specific `"SMTP password ({{status}})"` / `"New password"` for `smtp` and `"API key ({{status}})"` / `"New API key"` for HTTP providers), gated `portInput` validation on `provider === 'smtp'`, cleared `provider_config` when saving non-Mailgun providers, updated `formDirty` + revert-to-saved-provider + `reviewLatest()` post-rebase cross-provider credential auto-switch, removed incorrect `App.tsx` sidebar claim while updating `App.tsx#L758`, `api/smtp.ts`, `RestorePanel.tsx#L140,168`, `ContactMessageDetails.tsx`, `ContactPanel.tsx`, `AdminShellMenu.tsx`, and `AdminShell.tsx`.

#### Minors Incorporated
- Updated `cms/scripts/run-tests.py` mappings (`smtp/`, `storage/smtp/`, `mail.rs`, `storage/restore.rs`) in S01/S02/S03.
- Replaced both `extract_64hex_tokens` calls in `storage/media_refs.rs` with `SecretRef::parse` + JSON `"secret_ref"` extraction and removed unused `extract_64hex_tokens` (`432-448`) to keep file safely below `600` LOC (`598/600` baseline).
- Added custom secret-redacting `Debug` impls on `MailTransport`, `SmtpSettingsInternal`, `SmtpSettingsUpdate`.
- Added `.https_only(true)` (`#[cfg(not(test))]`), immediate response-body discard, exhaustive status catch-all (`"provider_unexpected_status"`), scheme+authority override clarification for `with_base_url_override`, and Mailgun US/EU endpoint URL unit test.
- Added `transport_snapshot_json` to `finish_attempt` `RETURNING` and `list_attempts_for_submission` `SELECT`.
- Pinned `MailProviderKind::display_label()` values + TypeScript label helper in `ContactMessageDetails.tsx`, and fixed ASCII test-email copy.

---

## Round 2 — Targeted Recheck

- **Reviewers Re-invoked:** `egm-design`, `egm-codebase-details`, `egm-implementation-readiness` (all Round 1 Blocker/Major owners, scoped strictly to revised sections of `multi-provider-email-delivery.md`).
- **Results:**
  - `egm-design`: **0 Blocker / 0 Major remaining.** Verified closures of Blocker 1 (`restore.rs` + `storage/restore.rs` `SmtpSecret` path/ACL/validation), Blocker 2 (`writer_barrier.rs` + `run-tests.py`), Major 3 (`PUT` CAS -> cross-provider -> validation-before-secret ordering + `reviewLatest()`), Major 4 (`error_codes.json` + `i18n` tests), Major 5 (`notify_submission` spawned `MutationLease` + `notification_state = 'sending'` sync), and Minors 6–10.
  - `egm-codebase-details`: **0 Blocker / 0 Major remaining.** Verified all 6 Round 1 codebase discrepancies and Minors 7–9 against `restore.rs`, `writer_barrier.rs`, `error_catalog.rs`, `operations.rs#L443`, `media_refs.rs`, `README.md` links, and Admin components; flagged 3 non-blocking Minor implementation notes (`admin_ops_ux_e2e.py#L46` current `<= 256` vs `1024`, `MAX_SMTP_PASSWORD_BYTES` exact reuse, and `autoSwitchedCredential` reset in `applySettings`/`reviewLatest`).
  - `egm-implementation-readiness`: **0 Blocker / 0 Major remaining.** Verified all 4 Blockers, 6 Majors, and 4 Minors resolved cleanly; flagged 1 Minor slice bookkeeping item (`M8_WRITER_INVENTORY.md#L11` link update moved to Slice S02 so `check-plans.py` passes cleanly after S02).
- **Final Closure Status:** **0 Blocker / 0 Major remaining** across all 3 Goldfish reviewers (4 Minor polish notes incorporated directly into `multi-provider-email-delivery.md`). Ready for Owner Step 4 review/approval.
