# Multi-Provider Email Delivery (Package A)

**Author:** Orion / Elephant
**Date:** 2026-12-04
**Status:** Approved
**Approved By:** Owner
**Approval Evidence:** Owner chat on 2026-12-04: “duyệt”
**Baseline:** `02006786a`
**Reserved Migration:** `0073_email_provider_settings.sql` (`+0` compiled schema objects)
**Goldfish Review:** 3-reviewer (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · 2 rounds · 2026-12-04 · `02006786a` (`0 Blocker / 0 Major remaining`; [report](reviews/multi-provider-email-delivery/goldfish_review_report.md))

---

## Overview

Extend OpenDash's built-in email notification subsystem from SMTP-only (`lettre`) to a unified multi-provider delivery architecture supporting **6 built-in providers** in the Core server:

1. **SMTP** (existing TLS/STARTTLS transport via `lettre`, 100% preserved)
2. **Resend** (`POST https://api.resend.com/emails`)
3. **Brevo** (`POST https://api.brevo.com/v3/smtp/email`)
4. **Mailgun** (`POST https://api.mailgun.net/v3/{domain}/messages` or EU `https://api.eu.mailgun.net/v3/{domain}/messages`)
5. **SendGrid** (`POST https://api.sendgrid.com/v3/mail/send`)
6. **Postmark** (`POST https://api.postmarkapp.com/email`)

Many VPS hosts block outbound SMTP ports (`25`, `465`, `587`), and site owners increasingly prefer transactional HTTPS APIs (such as Resend or Brevo) over raw SMTP credentials. This design keeps all SQLite submission persistence, `SecretStore` ACL isolation, Backup/Restore, Safe Mode, CAS (`If-Match`) concurrency, test-email verification, and Contact Inbox attempt/retry history intact while adding **zero new Cargo or npm dependencies** (reusing already-pinned `reqwest = "=0.12.12"` with `rustls-tls` and `url = "=2.5.8"` in [cms/Cargo.toml](../../cms/Cargo.toml#L26-L28)).

Package B (syncing Contact Form submissions to Google Sheets via Google Apps Script Web App and per-form delivery destinations) is intentionally split into a separate design spec and feature PR.

---

## The Problem and Owning Sources

1. **Transport coupling to SMTP fields:** [smtp/mod.rs](../../cms/crates/opendash-engine/src/smtp/mod.rs) (`431` LOC prior to modularization) binds `MailRequest` and `SmtpSender` directly to SMTP parameters (`host`, `port`, `tls_mode`, `username`, `password`) and a single `LettreSmtpSender` implementation.
2. **Database schema lacks a provider discriminator:** [0029_smtp_notifications.sql](../../cms/migrations/0029_smtp_notifications.sql#L1-L32) defines `site_smtp_settings` with `host`, `port`, `tls_mode`, `username`, `secret_ref`, `from_address`, and `recipient_address`, with no `provider` or provider configuration column.
3. **Storage & snapshot types assume SMTP-only:** [storage/smtp/mod.rs](../../cms/crates/opendash-engine/src/storage/smtp/mod.rs) (`545` LOC prior to modularization) exposes `SmtpSettingsPublic`, `SmtpSettingsInternal`, `TransportSnapshot`, and `NotificationAttemptPublic` without provider metadata.
4. **Raw 64-hex scanning & pre-existing restore secret-path mismatch:**
   - [storage/media_refs.rs](../../cms/crates/opendash-engine/src/storage/media_refs.rs#L511-L533) (`598/600` LOC) scans `site_smtp_settings.secret_ref` and `contact_notification_attempts.transport_snapshot_json` using raw `extract_64hex_tokens` instead of structured JSON `"secret_ref"` + `SecretRef::parse`.
   - [restore.rs](../../cms/crates/opendash-engine/src/restore.rs#L136-L148) writes `BackupFileKind::SmtpSecret` to `<stage_root>/secrets/smtp/` (omitting `.join("database")` unlike `ExtensionSecret`) and skips private directory/ACL checks (`#L199,#L253`), while [storage/restore.rs](../../cms/crates/opendash-engine/src/storage/restore.rs#L465-L475) checks `<site_root>/secrets/smtp/{ref}.json` (missing `database/` and `.bin`). Because runtime `SecretStore` reads `<site_root>/database/secrets/smtp/` ([paths.rs](../../cms/crates/opendash-engine/src/paths.rs#L71-L73), [app.rs](../../cms/crates/opendash-server/src/app.rs#L117-L120)), restored secrets cannot be recovered without fixing this mismatch.
5. **Why Core rather than Plugin for primary email delivery:** OpenDash's plugin `AsyncHookQueue` ([hooks/async_queue.rs](../../cms/crates/opendash-engine/src/hooks/async_queue.rs#L9-L108)) is an in-memory bounded channel without persistent per-submission attempt states or duplicate-ack retry guards, and plugin egress ([plugin/egress.rs](../../cms/crates/opendash-engine/src/plugin/egress.rs#L11)) caps outbound HTTP calls at `2s`. Primary site email notifications require persistent `contact_notification_attempts`, secret ACL checks, Safe Mode gating, and `10s` delivery timeouts.

---

## Goals and Non-Goals

### Goals
- Support `smtp`, `resend`, `brevo`, `mailgun` (`us`/`eu`), `sendgrid`, and `postmark` under the existing email settings and contact notification flows.
- Maintain **100% backward compatibility** for existing SMTP sites across migration `0073`, preserving existing API routes (`/api/admin/settings/smtp`, `/api/admin/settings/smtp/test`, `/api/admin/contact/submissions/{id}/notify`), hash route `#/settings/smtp`, `RecoveryStatusResponse.smtp_enabled`, and historical `contact_notification_attempts` rows.
- Reuse `SecretStore` (`database/secrets/smtp/<64-hex>.json`), `AdmittedMutation`, Backup/Restore (fixing the pre-existing `SmtpSecret` restore placement), and Safe Mode automatic shutdown (`enabled = 0` on restore).
- Fail closed against SSRF, header/CRLF injection, client-disconnect `'sending'` wedges, and accidental cross-provider credential leakage.
- Keep every source file under `600` LOC (`check-standards.py`) by modularizing `smtp.rs` and `storage/smtp.rs` cleanly by responsibility (no `part_*` filenames), and localize all new UI and `ApiError` messages (`en` + `vi`).

### Non-Goals
- **Package B (Google Sheets / Google Apps Script Web App / per-form destinations):** Separate design spec, migration, and PR after Package A.
- Arbitrary user-entered HTTP endpoint URLs for email delivery (endpoints are strictly hardcoded per built-in provider).
- Direct AWS SES SigV4 REST integration (users may connect AWS SES via its standard SMTP credentials in V1).
- HTML email templates, attachments, custom headers UI, or per-form recipient overrides.
- Plugin mail-provider ABI hooks or adding new Cargo/npm dependencies.

---

## Open Questions

None. Package A scope and all provider/security/UI contracts are decided below; Package B is explicitly deferred to its own EGM spec.

---

## Critical User Journeys (CUJs)

- **CUJ-1 (Configure & test an HTTP Email API provider):**
  - **Given** an authenticated Admin navigates to `Settings -> Email notifications` (`#/settings/smtp`),
  - **When** they select `Resend` (or `Brevo`, `Mailgun` with domain + region `US`/`EU`, `SendGrid`, or `Postmark`), enter the API key (`Set a new API key` -> `New API key`), `Sender address (From)`, and `Recipient address`, and click `Save & send test`,
  - **Then** the server validates all inputs before writing the secret, persists `provider` and `provider_config_json` via `If-Match` CAS, stores the API key in `database/secrets/smtp/<64-hex>.json` with native ACLs, sends a live test email via that provider's hardcoded HTTPS API endpoint, returns `200 OK` without ever echoing the secret or `secret_ref`, and displays `"Test email sent successfully."`.
- **CUJ-2 (Zero-regression upgrade for existing SMTP sites):**
  - **Given** an existing OpenDash database created before migration `0073` with active SMTP configuration and pre-existing `contact_notification_attempts` snapshots lacking a `"provider"` JSON field,
  - **When** migration `0073` runs and an Admin opens settings, saves SMTP changes, tests email, or inspects historical submissions,
  - **Then** `site_smtp_settings` defaults to `provider = 'smtp'` and `provider_config_json = '{}'`, historical snapshots deserialize as `provider = "smtp"`, and all existing SMTP behaviors (including STARTTLS/Implicit TLS auto-port `587`/`465` and `409` conflict rebase) continue working identically.
- **CUJ-3 (Contact submission delivery, provider tagging & retry):**
  - **Given** email notifications are enabled on any supported provider and a public visitor submits an active Contact Form,
  - **When** `public_submit` persists the submission in SQLite and spawns background notification delivery,
  - **Then** the visitor always receives the immediate `303` redirect even if the provider fails; the Admin Inbox displays the provider on each attempt (`Attempt #1 (Resend): sent | failed | unknown`); deterministic `4xx` rejections (`400`, `401`, `403`, `404`, `422`, `429`) or `3xx` redirects mark the attempt `failed` (allowing immediate manual retry without duplicate-risk confirmation), whereas `5xx`, unexpected statuses, timeouts, or network transport errors mark the attempt `unknown` (requiring `acknowledge_duplicate_risk = true` on manual retry); manual retry finishes cleanly even if the HTTP client disconnects mid-request.
- **CUJ-4 (Cross-provider credential safety):**
  - **Given** a site currently has `provider = "smtp"` with `has_password = true` (or `provider = "resend"` with a stored API key),
  - **When** an Admin switches to another provider and attempts `PUT /api/admin/settings/smtp` with `password_update.mode = "keep"`,
  - **Then** after confirming `If-Match` version parity (`409` on stale version first), the server rejects the request with `400 Bad Request` so an SMTP password is never transmitted to a third-party API (or one provider's API key sent to another provider); the Admin UI proactively switches the credential mode to `replace` when the selected provider differs from the saved provider and a credential already exists (including after `409` `reviewLatest()` rebase).
- **CUJ-5 (Backup, Restore & Safe Mode across providers):**
  - **Given** a site configured with an HTTP email provider (`secret_ref` pointing to `database/secrets/smtp/<ref>.json`),
  - **When** a backup snapshot is created and later restored to a new site root,
  - **Then** the backup archives the secret file and DB columns, restore extracts the secret into `<site_root>/database/secrets/smtp/<ref>.json` with strict ACLs, verifies secret presence, resets `site_smtp_settings.enabled = 0`, marks inflight attempts `unknown`, blocks `test_smtp_settings` and submission notifications in Safe Mode, and allows the Admin after activation to inspect/re-enable notifications with the restored credential still readable.

---

## Technical Plan (Architecture)

### 1. Core Domain Types & Validators (`cms/crates/opendash-core/src/mail.rs`)

Per [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md) and `cms/scripts/check-standards.py`, `opendash-core` must remain pure Rust (`serde`, `serde_json`, `url`) with zero `sqlx`, `reqwest`, `axum`, `tokio`, or `std::{fs,io,net,process,thread}` usage (and unit tests must live inline inside `mail.rs` under `#[cfg(test)] mod tests`).

- **`MailProviderKind`:**
  ```rust
  #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub enum MailProviderKind {
      #[default]
      Smtp,
      Resend,
      Brevo,
      Mailgun,
      Sendgrid,
      Postmark,
  }
  ```
  Methods:
  - `as_str(self) -> &'static str` (`"smtp"`, `"resend"`, `"brevo"`, `"mailgun"`, `"sendgrid"`, `"postmark"`)
  - `parse(raw: &str) -> Result<Self, String>` (error: `"Nhà cung cấp email không hợp lệ."`)
  - `display_label(self) -> &'static str` (`"SMTP"`, `"Resend"`, `"Brevo"`, `"Mailgun"`, `"SendGrid"`, `"Postmark"`)
  - `is_http_api(self) -> bool` (`!matches!(self, Self::Smtp)`)
- **`MailgunRegion`:**
  ```rust
  #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub enum MailgunRegion {
      #[default]
      Us,
      Eu,
  }
  ```
  Methods: `as_str(self) -> &'static str` (`"us"`, `"eu"`), `parse(raw: &str) -> Result<Self, String>`.
- **`MailProviderConfig`:**
  ```rust
  #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
  #[serde(deny_unknown_fields)]
  pub struct MailProviderConfig {
      #[serde(default)]
      pub mailgun_domain: String,
      #[serde(default)]
      pub mailgun_region: MailgunRegion,
  }
  ```
- **Pure Validation Functions:**
  - `validate_http_api_key(raw: &str) -> Result<String, String>`: **Does NOT trim.** Rejects empty strings, strings `> 1024` bytes (matching `MAX_SMTP_PASSWORD_BYTES`), or any byte outside printable non-whitespace ASCII `0x21..=0x7E` (`b.is_ascii_graphic()`), returning `Ok(raw.to_string())` on success or `Err("API key không hợp lệ (1..=1024 ký tự ASCII, không chứa khoảng trắng hoặc ký tự điều khiển).".into())` on failure.
  - `validate_mailgun_domain(raw: &str) -> Result<String, String>`: trims and converts to ASCII lowercase first (`let domain = raw.trim().to_ascii_lowercase()`), checks `1..=253` bytes, rejects schemes/paths/ports/credentials/control chars (`://`, `/`, `\`, `@`, `?`, `#`, `:`, `[`, `]`, whitespace, non-ASCII), splits on `.` requiring `>= 2` non-empty labels each `1..=63` chars `[a-z0-9-]` not starting/ending with `-`, and rejects all-numeric TLD labels (`labels.last().unwrap().bytes().all(|b| b.is_ascii_digit())` — rejecting IPv4 literals cleanly without `std::net`). Returns `Ok(domain)` or `Err("Tên miền Mailgun không hợp lệ.".into())`.
  - `validate_provider_config(provider: MailProviderKind, cfg: &MailProviderConfig, enabled: bool) -> Result<MailProviderConfig, String>`:
    - When `provider == MailProviderKind::Mailgun`: if `enabled || !cfg.mailgun_domain.trim().is_empty()`, validate via `validate_mailgun_domain(&cfg.mailgun_domain)?` and return normalized `{ mailgun_domain, mailgun_region: cfg.mailgun_region }`; when `!enabled && cfg.mailgun_domain.trim().is_empty()`, return `{ mailgun_domain: String::new(), mailgun_region: cfg.mailgun_region }`.
    - When `provider != MailProviderKind::Mailgun`: if `!cfg.mailgun_domain.trim().is_empty()`, return `Err("Cấu hình Mailgun chỉ áp dụng khi chọn nhà cung cấp Mailgun.".into())`; otherwise return `Ok(MailProviderConfig::default())`.

### 2. SQLite Migration (`0073_email_provider_settings.sql`, `+0` Schema Objects)

```sql
ALTER TABLE site_smtp_settings
    ADD COLUMN provider TEXT NOT NULL DEFAULT 'smtp'
    CHECK (provider IN ('smtp', 'resend', 'brevo', 'mailgun', 'sendgrid', 'postmark'));

ALTER TABLE site_smtp_settings
    ADD COLUMN provider_config_json TEXT NOT NULL DEFAULT '{}';
```

- **Schema Budget Impact:** `ALTER TABLE ... ADD COLUMN` adds `0` new rows to `sqlite_schema` (`compiled_schema_budget` remains well under `MAX_SCHEMA_OBJECTS = 1024`).
- **Existing Columns Retained:** `host`, `port`, `tls_mode`, `username`, `secret_ref`, `from_address`, `recipient_address`, `enabled`, `version`, `updated_at` remain intact with identical constraints so downgrade safety, backup/restore SQL ([storage/restore.rs](../../cms/crates/opendash-engine/src/storage/restore.rs#L321-L325)), and existing tests keep working untouched.

### 3. Storage & Secret Inventory (`cms/crates/opendash-server/src/storage/smtp/`)

Split `storage/smtp.rs` (`545` LOC) into a cleanly structured directory module re-exporting all existing public symbols from `storage/smtp/mod.rs` (`< 300` LOC per file):
- `storage/smtp/mod.rs`: DTO definitions (`TlsMode`, `SmtpSettingsPublic`, `SmtpSettingsInternal`, `TransportSnapshot`, `NotificationAttemptPublic`, `NotificationAttemptFull`, `SmtpSettingsUpdate`, `SubmissionMailContext`) and module re-exports (`pub use settings::*; pub use attempts::*;`).
  - `TlsMode`: implements `Default` (`Starttls`).
  - `SmtpSettingsInternal` & `SmtpSettingsUpdate`: implement custom `std::fmt::Debug` (redacting `secret_ref` metadata safely; note `SmtpSettingsUpdate` contains only `secret_ref`, never raw secrets, and implements `Default` / explicit construction across `provider` + `provider_config`).
  - `SmtpSettingsPublic` adds:
    - `pub provider: MailProviderKind`
    - `pub provider_config: MailProviderConfig`
    *(Note: `has_password: bool` keeps its JSON field name for wire compatibility across existing tests and API clients.)*
  - `TransportSnapshot` adds with `#[serde(default)]`:
    - `#[serde(default)] pub provider: MailProviderKind`
    - `#[serde(default)] pub provider_config: MailProviderConfig`
    *(Pre-0073 snapshots in `contact_notification_attempts` automatically deserialize as `provider = MailProviderKind::Smtp` and `MailProviderConfig::default()`.)*
  - `NotificationAttemptPublic` adds:
    - `pub provider: MailProviderKind`
    *(Decoded in `list_attempts_for_submission` and `finish_attempt` from `transport_snapshot_json` via `serde_json::from_str::<TransportSnapshot>` fallback to `MailProviderKind::Smtp` — both SQL `SELECT` in `list_attempts_for_submission` and SQL `RETURNING` in `finish_attempt` include `transport_snapshot_json`, requiring no extra DB column.)*
- `storage/smtp/settings.rs`: `get_smtp_settings`, `get_smtp_settings_in_conn`, `put_smtp_settings_cas`, row mapper reading `provider` (via `MailProviderKind::parse`) and `provider_config_json` (via `serde_json::from_str::<MailProviderConfig>`).
- `storage/smtp/attempts.rs`: `create_initial_attempt_in_conn`, `claim_pending_attempt`, `finish_attempt`, `claim_or_create_manual_attempt` (updating `contact_submissions.notification_state = 'sending'` in BOTH the `'pending'` claim branch and the new-attempt branch for parity with `claim_pending_attempt`), `list_attempts_for_submission`, `recover_inflight_notifications`, `get_submission_mail_context`.
- **Backup Secret Inventory (`storage/media_refs.rs`):** Currently `598/600` LOC ([media_refs.rs](../../cms/crates/opendash-engine/src/storage/media_refs.rs#L511-L533)). Update `collect_referenced_secret_refs` to parse `site_smtp_settings.secret_ref` via `crate::secrets::SecretRef::parse(raw.trim())` and parse `contact_notification_attempts.transport_snapshot_json` via `serde_json::from_str::<serde_json::Value>` -> `val.get("secret_ref").and_then(Value::as_str)` -> `SecretRef::parse` (mirroring `collect_referenced_extension_secret_refs` at `#L565-L570`), and delete the now-unused `extract_64hex_tokens` helper (`#L432-L448`), freeing ~25 LOC below the `600` LOC ceiling.

### 4. Multi-Provider Transport & Delivery Service (`cms/crates/opendash-server/src/smtp/`)

Split `smtp.rs` (`431` LOC) into a directory module `smtp/` re-exporting `crate::smtp::*` cleanly (`< 350` LOC per file; note `smtp_tests.rs` and `http_tests.rs` must not invoke `sqlx::query*` directly per `check-standards.py#L658-L683`):

- `smtp/mod.rs`: Core transport contracts, validation exports (`validate_smtp_host`, `validate_mailbox`), error classification, and module wiring:
  - `MailMessage`: `{ pub from: Mailbox, pub to: Mailbox, pub reply_to: Option<Mailbox>, pub subject: String, pub body: String }`
  - `MailTransport` enum (with custom `std::fmt::Debug` redacting `password` and `api_key` as `"[REDACTED]"`):
    - `Smtp { host: String, port: u16, tls_mode: TlsMode, username: String, password: Option<String> }`
    - `Resend { api_key: String }`
    - `Brevo { api_key: String }`
    - `Mailgun { api_key: String, domain: String, region: MailgunRegion }`
    - `Sendgrid { api_key: String }`
    - `Postmark { api_key: String }`
  - `MailDeliveryRequest`: `{ pub transport: MailTransport, pub message: MailMessage }`
  - `MailFailureKind`: `{ Failed, Unknown }`
  - `MailDeliveryError`: `{ pub kind: MailFailureKind, pub diagnostic_code: &'static str, pub detail: String }`
  - `MailSender` trait:
    ```rust
    pub trait MailSender: Send + Sync {
        fn send_mail<'a>(
            &'a self,
            req: &'a MailDeliveryRequest,
        ) -> Pin<Box<dyn Future<Output = Result<(), MailDeliveryError>> + Send + 'a>>;
    }
    ```
  - `CompositeMailSender`: delegates `MailTransport::Smtp` to `LettreSmtpSender` and all HTTP variants to `HttpMailSender`.
- `smtp/smtp_transport.rs`: `LettreSmtpSender` implementing SMTP delivery (`#[cfg(test)] with_test_ca_pem` preserved). SMTP transport/timeout errors map to `MailFailureKind::Unknown` with `diagnostic_code: "transport_error_or_timeout"`; invalid local message construction maps to `MailFailureKind::Failed` with `"invalid_message"`.
- `smtp/http_transport.rs`: `HttpMailSender` holding one shared `reqwest::Client` configured at startup with `.timeout(SMTP_TOTAL_DEADLINE)` (`10s`), `.redirect(reqwest::redirect::Policy::none())`, `.no_proxy()`, `rustls-tls`, and `#[cfg(not(test))] .https_only(true)`.
  - **Shared Mailbox Formatting Helpers:**
    - `mailbox_string(mb: &Mailbox) -> String`: returns `mb.to_string()`.
    - `EmailContact`: `{ email: String, #[serde(skip_serializing_if = "Option::is_none")] name: Option<String> }` constructed by `email_contact(mb: &Mailbox)`: `email = mb.email.to_string()`, `name = mb.name.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)` — shared identically by Brevo and SendGrid so blank/empty display names (`"" <a@b.com>`) are never serialized.
    - All optional `reply_to` / `replyTo` / `ReplyTo` JSON struct fields carry `#[serde(skip_serializing_if = "Option::is_none")]`, and Mailgun omits `"h:Reply-To"` when `reply_to.is_none()`.
  - **Endpoint & Wire Formats (hardcoded HTTPS URLs; zero user-supplied URLs):**
    1. **Resend:** `POST https://api.resend.com/emails`
       - Headers: `Authorization: Bearer <api_key>`, `Content-Type: application/json`
       - JSON body: `{ "from": mailbox_string(from), "to": [mailbox_string(to)], "reply_to"?: mailbox_string(rt), "subject": subject, "text": body }`
    2. **Brevo:** `POST https://api.brevo.com/v3/smtp/email`
       - Headers: `api-key: <api_key>`, `Accept: application/json`, `Content-Type: application/json`
       - JSON body: `{ "sender": email_contact(from), "to": [email_contact(to)], "replyTo"?: email_contact(rt), "subject": subject, "textContent": body }`
    3. **Mailgun:** `POST https://api.mailgun.net/v3/{domain}/messages` (`Us`) or `POST https://api.eu.mailgun.net/v3/{domain}/messages` (`Eu`)
       - Auth: `.basic_auth("api", Some(api_key))`
       - Header: `Content-Type: application/x-www-form-urlencoded`
       - Body encoded using `url::form_urlencoded::Serializer` (since `reqwest` `form` feature is intentionally absent in `Cargo.toml`): `from = mailbox_string(from)`, `to = mailbox_string(to)`, `subject`, `text = body`, and optional `h:Reply-To = mailbox_string(rt)`.
    4. **SendGrid:** `POST https://api.sendgrid.com/v3/mail/send`
       - Headers: `Authorization: Bearer <api_key>`, `Content-Type: application/json`
       - JSON body: `{ "personalizations": [{ "to": [email_contact(to)] }], "from": email_contact(from), "reply_to"?: email_contact(rt), "subject": subject, "content": [{ "type": "text/plain", "value": body }] }`
    5. **Postmark:** `POST https://api.postmarkapp.com/email`
       - Headers: `X-Postmark-Server-Token: <api_key>`, `Accept: application/json`, `Content-Type: application/json`
       - JSON body: `{ "From": mailbox_string(from), "To": mailbox_string(to), "ReplyTo"?: mailbox_string(rt), "Subject": subject, "TextBody": body }`
  - **Response Status & Error Classification (zero response-body buffering or secret leakage):**
    - Inspect only `resp.status().as_u16()` and drop `resp` immediately without reading upstream response bytes.
    - `200..=299` -> `Ok(())`
    - `401 | 403` -> `MailFailureKind::Failed`, `diagnostic_code: "provider_auth_failed"`
    - `400 | 404 | 422` -> `MailFailureKind::Failed`, `diagnostic_code: "provider_rejected_request"`
    - `429` -> `MailFailureKind::Failed`, `diagnostic_code: "provider_rate_limited"`
    - `300..=399` -> `MailFailureKind::Failed`, `diagnostic_code: "provider_unexpected_redirect"`
    - `500..=599` -> `MailFailureKind::Unknown`, `diagnostic_code: "provider_server_error"`
    - Other `4xx` -> `MailFailureKind::Failed`, `diagnostic_code: "provider_client_error"`
    - Any other status -> `MailFailureKind::Unknown`, `diagnostic_code: "provider_unexpected_status"`
    - Network / TLS / timeout error -> `MailFailureKind::Unknown`, `diagnostic_code: "transport_error_or_timeout"`
  - **Test Harness Hook (`#[cfg(test)]` only):** `HttpMailSender::with_base_url_override(base_url: String)` gated strictly behind `#[cfg(test)]` overrides **only scheme + authority** while preserving exact request paths (`/emails`, `/v3/smtp/email`, `/v3/{domain}/messages`, `/v3/mail/send`, `/email`), paired with an additional unit test on `endpoint_url(transport, override)` verifying exact `https://api.mailgun.net` (`Us`) vs `https://api.eu.mailgun.net` (`Eu`) host selection.
- `smtp/service.rs`: `SmtpService` (retaining `SMTP_MAX_CONCURRENT_SENDS = 4`, `SMTP_TOTAL_DEADLINE = 10s`, `RecoveryState::is_safe_mode()`, `spawn_initial_attempt`, `execute_claimed_attempt`, `send_test_email`, `send_test_email_to`, `#[cfg(test)] with_sender`):
  - `build_transport_from_snapshot` & `build_transport_from_settings`: constructs the appropriate `MailTransport` variant based on `provider`:
    - `Smtp`: validates `host`, `port != 0`, optionally reads `secret_ref`.
    - `Resend | Brevo | Sendgrid | Postmark`: requires `secret_ref` (`"secret_missing"` / `400 Bad Request` on test) and validates API key via `validate_http_api_key` (`"invalid_api_key"`). Note: if `secret_ref` is `Some(_)` and `secrets.read_smtp_secret(r)` fails with an I/O/ACL error, `send_test_email_to` propagates that `500 Internal Server Error` (matching existing SMTP behavior), while `secret_ref.is_none()` returns `400 Bad Request`.
    - `Mailgun`: same secret check plus `validate_mailgun_domain(&provider_config.mailgun_domain)` (`"invalid_provider_config"` in attempt execution; in `send_test_email_to`, missing/empty domain maps to `"Cấu hình nhà cung cấp email chưa hợp lệ để gửi thử."` and invalid domain string propagates `"Tên miền Mailgun không hợp lệ."`, both registered in `error_codes.json`).
  - `execute_claimed_attempt`: maps `MailFailureKind::Failed` -> DB attempt state `"failed"`, `MailFailureKind::Unknown` -> DB attempt state `"unknown"`, storing `err.diagnostic_code`; outer `tokio::time::timeout` expiration and semaphore acquisition failure map to `"unknown"` with `Some("transport_error_or_timeout")`.
  - `send_test_email_to`: continues working even when `settings.enabled == false` (preserving `admin_ops_tests::smtp_test_override_changes_delivery_only_not_saved_recipient`), uses fixed ASCII subject `"OpenDash email test"` and body `"This is a test email from OpenDash Admin."`. On failure:
    - When `settings.provider == MailProviderKind::Smtp`: preserves existing `502` error messages (`"Không thể gửi email kiểm tra qua máy chủ SMTP."` / `"Hết thời gian chờ kết nối SMTP (10s)."`).
    - When `settings.provider.is_http_api()`: returns `502 Bad Gateway` using template `"Không thể gửi email kiểm tra qua {provider_label} ({code})."` (e.g., `provider_auth_failed`, or `transport_error_or_timeout` on outer timeout), never leaking API keys or raw HTTP payloads.

### 5. Admin HTTP Routes, `error_codes.json` & Client-Disconnect Resilience (`cms/crates/opendash-server/src/routes/smtp.rs`)

Keep the existing endpoints (`GET /api/admin/settings/smtp`, `PUT /api/admin/settings/smtp`, `POST /api/admin/settings/smtp/test`, `POST /api/admin/contact/submissions/{id}/notify`) and all existing security guards (`require_admin` / `require_admin_with_csrf`, `forbid_bearer_token`, `AdmittedMutation`, `parse_if_match`, `DefaultBodyLimit`).

- **`SmtpSettingsPutBody` (backward-compatible extension with `#[serde(deny_unknown_fields)]`):**
  - `pub enabled: bool`
  - `#[serde(default)] pub provider: MailProviderKind`
  - `#[serde(default)] pub provider_config: MailProviderConfig`
  - `#[serde(default)] pub host: String`
  - `#[serde(default = "default_smtp_port")] pub port: u16` (`587`)
  - `#[serde(default = "default_tls_mode")] pub tls_mode: TlsMode` (`Starttls`)
  - `#[serde(default)] pub username: String`
  - `pub from_address: String`
  - `pub recipient_address: String`
  - `pub password_update: PasswordUpdate`
- **Strict Validation & Persistence Order on `PUT /api/admin/settings/smtp`:**
  1. Enforce `require_admin_with_csrf`, `forbid_bearer_token`, `AdmittedMutation`, `parse_if_match`, and `parse_json(payload)`.
  2. Load `current = smtp_store::get_smtp_settings(&db).await?`.
  3. **Early CAS check before cross-provider guard or secret write:** If `current.version != expected_version`, immediately return `409 Conflict` (`"Cấu hình SMTP đã thay đổi (If-Match không khớp)."`), ensuring stale concurrent saves always trigger `409` rebase rather than spurious `400`.
  4. **Cross-provider credential guard:** If `body.provider != current.provider && current.secret_ref.is_some()` and `matches!(body.password_update.mode, PasswordUpdateMode::Keep)`, return `400 Bad Request` (`"Không thể giữ lại thông tin xác thực cũ khi chuyển nhà cung cấp email; hãy nhập khóa mới hoặc xóa thông tin xác thực."`).
  5. **Validate ALL inputs & ACLs BEFORE writing any secret blob (zero orphan secrets on validation error):**
     - If `PasswordUpdateMode::Replace`: check `raw_secret` exists; if `body.provider.is_http_api()`, validate `validate_http_api_key(raw_secret)` (`400 Bad Request`); if `body.provider == MailProviderKind::Smtp`, enforce `raw_secret.len() <= MAX_SMTP_PASSWORD_BYTES` (`1024`, reusing `"Mật khẩu SMTP vượt quá giới hạn 1024 byte UTF-8."` from `secrets/service.rs#L142`).
     - If `body.provider == MailProviderKind::Smtp`: validate `port` (`1..=65535`), `username` (`<= 256`, no control/CRLF), `host` (`body.enabled || !body.host.trim().is_empty()`), `validate_provider_config(Smtp, &body.provider_config, body.enabled)`.
     - If `body.provider.is_http_api()`: skip SMTP `port`/`host`/`username` checks and preserve `current.host`/`current.port`/`current.tls_mode`/`current.username` on the persisted row; validate `validate_provider_config(body.provider, &body.provider_config, body.enabled)`; compute `will_have_secret = match mode { Keep => current.secret_ref.is_some(), Clear => false, Replace => true }` and if `body.enabled && !will_have_secret`, return `400 Bad Request` (`"Cần nhập API key để bật nhà cung cấp email đã chọn."`).
     - Validate `from_address` and `recipient_address` with `validate_mailbox` whenever `body.enabled || !raw.trim().is_empty()`.
     - When `body.enabled`, call `secrets.verify_native_acl()?`.
  6. **Write secret blob & commit CAS:** Only after Step 5 succeeds, call `secrets.write_smtp_secret(raw_secret)?` when `Replace`, then `put_smtp_settings_cas(&db, expected_version, ...)`; on CAS/DB error, delete `newly_written_ref` via `secrets.remove_secret_blob(&ref_str)`.
- **Client-Disconnect Resilience in `notify_submission`:**
  - Extract `AdmittedMutation(lease)` instead of discarding `_lease`, spawn `tokio::spawn(async move { let _lease = lease; svc.execute_claimed_attempt(claimed).await })`, and `.await` the `JoinHandle` (mapping `JoinError` to `ApiError::internal(...)`). If the HTTP client drops the connection mid-request, the spawned task retains `MutationLease` and completes `finish_attempt`, preventing `'sending'` deadlocks.
- **Error Catalog Localization (`cms/l10n/error_codes.json`):**
  Register every new server `ApiError` string with exact `vi` / `en` translations so English Admin sessions never see `server.unknown` or raw Vietnamese:

  | Kind | Code | `vi` | `en` |
  | --- | --- | --- | --- |
  | `exact` | `smtp.invalid_provider` | `Nhà cung cấp email không hợp lệ.` | `Invalid email provider.` |
  | `exact` | `smtp.invalid_api_key` | `API key không hợp lệ (1..=1024 ký tự ASCII, không chứa khoảng trắng hoặc ký tự điều khiển).` | `Invalid API key (1..=1024 printable ASCII characters without whitespace or control characters).` |
  | `exact` | `smtp.invalid_mailgun_domain` | `Tên miền Mailgun không hợp lệ.` | `Invalid Mailgun domain.` |
  | `exact` | `smtp.unexpected_mailgun_config` | `Cấu hình Mailgun chỉ áp dụng khi chọn nhà cung cấp Mailgun.` | `Mailgun configuration is only valid when Mailgun is selected.` |
  | `exact` | `smtp.provider_switch_keep_forbidden` | `Không thể giữ lại thông tin xác thực cũ khi chuyển nhà cung cấp email; hãy nhập khóa mới hoặc xóa thông tin xác thực.` | `Cannot reuse saved credentials when switching email providers; enter a new credential or clear the existing one.` |
  | `exact` | `smtp.api_key_required_to_enable` | `Cần nhập API key để bật nhà cung cấp email đã chọn.` | `An API key is required to enable the selected email provider.` |
  | `exact` | `smtp.secret_missing_for_test` | `Chưa cấu hình API key cho nhà cung cấp email hiện tại.` | `No API key is configured for the selected email provider.` |
  | `exact` | `smtp.invalid_provider_config_for_test` | `Cấu hình nhà cung cấp email chưa hợp lệ để gửi thử.` | `Email provider configuration is incomplete or invalid for testing.` |
  | `templates` | `smtp.provider_test_failed` | `["Không thể gửi email kiểm tra qua ", " (", ")."]` | `["Could not send test email via ", " (", ")."]` |

### 6. Admin UI, Navigation & i18n (`cms/admin/src/`)

- **`cms/admin/src/api/smtp.ts`:**
  - Add `export type MailProviderKind = 'smtp' | 'resend' | 'brevo' | 'mailgun' | 'sendgrid' | 'postmark';`
  - Add `export type MailgunRegion = 'us' | 'eu';`
  - Add `export interface MailProviderConfig { mailgun_domain: string; mailgun_region: MailgunRegion; }`
  - Extend `SmtpSettingsPublic`, `SmtpSettingsPutPayload`, and `NotificationAttemptPublic` (`provider: MailProviderKind`).
  - Update default error messages (`"Could not load email settings."`, `"Could not save email settings."`, `"Could not send the test email."`, `"Could not resend the email notification."`).
- **`cms/admin/src/features/contact/EmailProviderFields.tsx` (new, `< 200` LOC) & `SmtpSettingsPanel.tsx` (`< 300` LOC):**
  - Export clean props contract from `EmailProviderFields.tsx`:
    ```ts
    export interface EmailProviderFieldsProps {
      provider: MailProviderKind;
      host: string; onHostChange: (v: string) => void;
      portInput: string; onPortInputChange: (v: string) => void;
      tlsMode: TlsMode; onTlsModeChange: (v: TlsMode) => void;
      username: string; onUsernameChange: (v: string) => void;
      mailgunDomain: string; onMailgunDomainChange: (v: string) => void;
      mailgunRegion: MailgunRegion; onMailgunRegionChange: (v: MailgunRegion) => void;
      hasPassword: boolean;
      credentialMode: PasswordUpdateMode; onCredentialModeChange: (v: PasswordUpdateMode) => void;
      credentialValue: string; onCredentialValueChange: (v: string) => void;
      crossProviderWarning: boolean;
    }
    ```
  - **Exact Pinned UI Copy & Controls:**
    - Sidebar / Breadcrumb / Contact link: `"Email notifications"` (`AdminShellMenu.tsx#L291`, `AdminShell.tsx#L218`, `ContactPanel.tsx#L180`), keeping hash `#/settings/smtp`.
    - `App.tsx#L758`: fallback error `"Email settings failed."`.
    - `RestorePanel.tsx#L140,#L168`: update copy to `"Unlocked safe mode for generation {{value1}}. Email notifications remain {{value2}} until reconfigured."` and `"Public pages are noindex; contact, plugins and email notifications are temporarily disabled"`.
    - `SmtpSettingsPanel.tsx`:
      - Heading: `"Email notifications"`
      - Subtitle: `"Configure SMTP or an Email API provider (Resend, Brevo, Mailgun, SendGrid, Postmark) to send notifications for new contact messages. Credentials are stored separately and are never displayed again."`
      - Enable checkbox: `"Enable email notifications"`
      - Provider `<select>`: `"Email provider"` with options `SMTP`, `Resend`, `Brevo`, `Mailgun`, `SendGrid`, `Postmark`.
      - When `provider === 'smtp'`: `"SMTP host"`, `"Port"`, `"TLS mode"` (`"Required STARTTLS (port 587)"` / `"Implicit TLS (port 465)"` auto-port preserved), `"Username"`, credential select `"SMTP password ({{status}})"` (`"Keep current password"` / `"Set a new password"` / `"Clear password"`), and `"New password"`.
      - When `provider === 'mailgun'`: `"Mailgun domain"` (placeholder `"mg.example.com"`), `"Mailgun region"` (`"US (api.mailgun.net)"`, `"EU (api.eu.mailgun.net)"`), credential select `"API key ({{status}})"` (`"Keep current API key"` / `"Set a new API key"` / `"Clear API key"`), and `"New API key"`.
      - When `provider` is `resend` / `brevo` / `sendgrid` / `postmark`: concise endpoint info text + `"API key ({{status}})"` + `"New API key"`.
      - Cross-provider auto-switch & guidance: when user switches `nextProvider !== settings.provider` while `settings.has_password` is `true`, automatically set `passwordMode` to `'replace'` (tracking `autoSwitchedCredential` so if user switches back to `settings.provider` while `passwordValue === ''` and `autoSwitchedCredential === true`, `passwordMode` cleanly resets to `'keep'`; `applySettings()` resets `autoSwitchedCredential` to `false`). Show inline note when `provider !== settings.provider && settings.has_password`: `"Provider changed. Enter a new credential for the selected provider or clear the saved credential before saving."`.
      - Primary & secondary buttons: `"Save email settings"` and `"Save & send test"`; notices: `"Email settings saved."` and `"Test email sent successfully."`.
  - **Dirty State, Submission Guard & 409 Rebase:**
    - `formDirty`: compares `enabled`, `provider`, `fromAddress`, `recipientAddress`, `passwordMode !== 'keep'`, `Boolean(passwordValue)`, PLUS when `provider === 'smtp'` (`host`, `portInput`, `tlsMode`, `username`), PLUS when `provider === 'mailgun'` (`mailgunDomain`, `mailgunRegion`).
    - `handleSave`: validate `portInput` (`1..=65535`) **only** when `provider === 'smtp'` (submit `port: settings.port` when `provider !== 'smtp'`); when `provider !== 'mailgun'`, submit `provider_config: { mailgun_domain: '', mailgun_region: 'us' }` so hidden Mailgun state never triggers a `400`.
    - `reviewLatest()`: rebase `{ enabled, provider, host, portInput, tlsMode, username, mailgunDomain, mailgunRegion, fromAddress, recipientAddress }`, reset `autoSwitchedCredential` to `false`, and afterwards if `merged.provider !== latest.provider && latest.has_password && passwordMode === 'keep'`, auto-switch `passwordMode` to `'replace'` (setting `autoSwitchedCredential` to `true`).
  - **`ContactMessageDetails.tsx`:**
    - Map `att.provider` through a helper (`smtp -> "SMTP"`, `resend -> "Resend"`, `brevo -> "Brevo"`, `mailgun -> "Mailgun"`, `sendgrid -> "SendGrid"`, `postmark -> "Postmark"`).
    - Labels: `"Email notification history"`, `Attempt #{{attempt}} ({{provider}}): {{state}}`, `"Resend email notification"`, fallback error `"Could not resend email notification."`.

### 7. Backup/Restore Fix & M8 Writer Inventory

- Fix `cms/crates/opendash-server/src/restore.rs` (`resolve_logical_dest` `#L136-L142` prefixes `stage_root.join("database")`; `#L199,#L253` create private dir tree & verify symlink/ACL for `BackupFileKind::SmtpSecret`) and `cms/crates/opendash-server/src/storage/restore.rs` (`verify_restored_db_references` `#L465-L475` checks `site_root.join("database").join("secrets").join("smtp")` for `.json` or `.bin`; `validate_and_rebase_copy` `#L291-L326` validates `site_smtp_settings.provider` + `provider_config_json`, while keeping `enabled = 0` reset).
- Update [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md#L11,#L38) to link to `smtp/service.rs` and document multi-provider `site_smtp_settings` columns (`provider`, `provider_config_json`) and `notify_submission` `MutationLease` spawn under `AdmittedMutation`.

---

## Alternatives Considered

1. **Implementing email providers as a JS/Wasm plugin subscribing to `contact/after_submit`:**
   - *Rejected.* `AsyncHookQueue` drops jobs on shutdown/maintenance without persistent state tracking or retry limits, and `plugin/egress.rs` enforces a hard `2s` HTTP timeout unsuitable for external mail APIs under transient latency. Plugins remain appropriate for secondary webhooks/chat alerts, while primary site email belongs in Core.
2. **Allowing Admins to input arbitrary custom HTTP endpoint URLs for email:**
   - *Rejected.* Arbitrary URLs expose SSRF risks (requiring complex IP-pinning, redirect, and DNS-rebinding policies for email settings) and create fragile payload templating UX. Hardcoding the 5 audited HTTPS endpoints (`Resend`, `Brevo`, `Mailgun US/EU`, `SendGrid`, `Postmark`) eliminates SSRF from email delivery and provides crisp form UX. (Generic webhooks belong to Package B / separate feature.)
3. **Integrating AWS SES via custom SigV4 request signing in Core:**
   - *Deferred.* AWS SES already provides first-class SMTP credentials compatible with `LettreSmtpSender`, whereas SigV4 adds significant canonical-request surface and testing complexity for minimal V1 gain.
4. **Silently keeping `secret_ref` when switching between providers:**
   - *Rejected.* Silently leaving `secret_ref` active while changing `provider` from `smtp` to `resend` would transmit the Admin's SMTP password to `api.resend.com` in an `Authorization: Bearer` header. Failing closed with `400 Bad Request` on `mode = "keep"` during a provider change prevents credential exfiltration.

---

## Non-Functional Requirements

- **Security:**
  - Hardcoded HTTPS endpoints per built-in provider; `.https_only(true)` (`#[cfg(not(test))]`), `reqwest::redirect::Policy::none()`, and `.no_proxy()` disable protocol downgrade, open redirects, and proxy hijacking.
  - Strict CRLF/whitespace rejection in `validate_http_api_key` (no trimming), `validate_mailbox`, `validate_smtp_host`, and `validate_mailgun_domain`.
  - Secrets remain stored exclusively in `database/secrets/smtp/<64-hex>.json` with native file ACLs (`0600` Unix / restricted DACL Windows), redacted in `Debug` impls, never returned in any `GET`/`PUT`/`POST` JSON response, and never written to logs or `diagnostic_code`.
  - Upstream HTTP response bodies are never buffered or echoed back to Admin UI or stored in `diagnostic_code` (only bounded internal classification codes).
  - `forbid_bearer_token` and `require_admin` / `require_admin_with_csrf` remain enforced on all email configuration and manual notify routes.
- **Performance & Concurrency:**
  - Single reusable `reqwest::Client` inside `HttpMailSender`; `SMTP_MAX_CONCURRENT_SENDS = 4` semaphore and `SMTP_TOTAL_DEADLINE = 10s` apply uniformly to all providers so slow upstreams cannot exhaust Tokio worker threads or block `SiteCoordinator` maintenance indefinitely.
- **Data Preservation & Rollback:**
  - Additive SQLite migration (`ALTER TABLE ... ADD COLUMN` with defaults); existing `site_smtp_settings` row, `contact_notification_attempts`, and `secrets/smtp/*` remain valid. Switching to an HTTP provider preserves stored SMTP `host`/`port`/`tls_mode`/`username` columns in SQLite.
- **Code Quality & Modularity:**
  - Zero new files or modified files exceed `600` LOC (`check-standards.py`). Zero new Cargo crates or npm packages.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Create:**
  - `cms/crates/opendash-core/src/mail.rs`: `MailProviderKind`, `MailgunRegion`, `MailProviderConfig`, `validate_http_api_key`, `validate_mailgun_domain`, `validate_provider_config`, and inline unit tests.
  - `cms/migrations/0073_email_provider_settings.sql`: `ALTER TABLE site_smtp_settings` adding `provider` and `provider_config_json` (`+0` schema objects).
  - `cms/crates/opendash-server/src/storage/smtp/mod.rs`: DTOs (`TlsMode`, `SmtpSettingsPublic`, `SmtpSettingsInternal`, `TransportSnapshot`, `NotificationAttemptPublic`, `NotificationAttemptFull`, `SmtpSettingsUpdate`, `SubmissionMailContext`) and module exports.
  - `cms/crates/opendash-server/src/storage/smtp/settings.rs`: `get_smtp_settings`, `get_smtp_settings_in_conn`, `put_smtp_settings_cas`.
  - `cms/crates/opendash-server/src/storage/smtp/attempts.rs`: attempt lifecycle, snapshot provider decoding, startup recovery, mail context query.
  - `cms/crates/opendash-server/src/smtp/mod.rs`: `MailMessage`, `MailTransport`, `MailDeliveryRequest`, `MailFailureKind`, `MailDeliveryError`, `MailSender`, `CompositeMailSender`, `validate_smtp_host`, `validate_mailbox`.
  - `cms/crates/opendash-server/src/smtp/smtp_transport.rs`: `LettreSmtpSender` implementation + `with_test_ca_pem` (`#[cfg(test)]`).
  - `cms/crates/opendash-server/src/smtp/http_transport.rs`: `HttpMailSender` implementation for Resend, Brevo, Mailgun, SendGrid, Postmark + `#[cfg(test)] with_base_url_override`.
  - `cms/crates/opendash-server/src/smtp/service.rs`: `SmtpService` execution, snapshot/settings transport construction, test email, attempt state mapping.
  - `cms/crates/opendash-server/src/smtp/http_tests.rs`: `#[cfg(test)]` local TCP wire tests for all 5 HTTP providers, headers/Basic Auth, Mailgun US/EU endpoint URL selection, `EmailContact` empty-name omission, status classification (`401`/`422`/`429`/`302`/`500`/unexpected), and timeout behavior.
  - `cms/admin/src/features/contact/EmailProviderFields.tsx`: modular conditional provider settings form component.
- **Move / Replace:**
  - `cms/crates/opendash-server/src/storage/smtp.rs` -> `cms/crates/opendash-server/src/storage/smtp/{mod,settings,attempts}.rs`.
  - `cms/crates/opendash-server/src/smtp.rs` and `cms/crates/opendash-server/src/smtp_tests.rs` -> `cms/crates/opendash-server/src/smtp/{mod,smtp_transport,http_transport,service,smtp_tests,http_tests}.rs`.
- **Modify:**
  - `cms/crates/opendash-core/src/lib.rs`: export `pub mod mail;`.
  - `cms/crates/opendash-server/src/storage/media_refs.rs`: parse `site_smtp_settings.secret_ref` & `transport_snapshot_json` via `SecretRef::parse` / JSON `"secret_ref"` and remove unused `extract_64hex_tokens`.
  - `cms/crates/opendash-server/src/storage/admin_ops_tests.rs`: adapt `Recorder` test helper to `MailDeliveryRequest` / `MailSender` / `MailDeliveryError` and add coverage for HTTP provider test overrides.
  - `cms/crates/opendash-server/src/routes/smtp.rs`: minimal compatibility defaults in S01; full `SmtpSettingsPutBody`, early `409` CAS check, cross-provider credential guard, validation-before-secret-write ordering, `notify_submission` spawned `MutationLease`, and safe error messaging in S03.
  - `cms/crates/opendash-server/src/restore.rs` & `cms/crates/opendash-server/src/storage/restore.rs`: fix `SmtpSecret` destination (`database/secrets/smtp/`), enforce directory/file ACL verification on restore, accept `.json`/`.bin` in reference check, and validate `site_smtp_settings` provider fields during restore rebase.
  - `cms/crates/opendash-server/tests/ops/writer_barrier.rs`: update `#L375` path from `src/smtp.rs` to `src/smtp/service.rs`.
  - `cms/crates/opendash-server/tests/ops/backup_restore_e2e.rs` & `cms/crates/opendash-server/tests/site_media_seo/smtp_notifications.rs`: verify HTTP provider persistence, cross-provider guard, missing secret guard, CAS cleanup, `NotificationAttemptPublic.provider`, and end-to-end backup -> restore -> activate -> `secret_ref` recovery.
  - `cms/l10n/{error_codes.json,opendash.pot,vi.po}`: register all new `ApiError` and Admin UI translations (`en` + `vi`).
  - `cms/admin/src/api/smtp.ts`, `cms/admin/src/features/contact/{SmtpSettingsPanel,ContactMessageDetails,ContactPanel}.tsx`, `cms/admin/src/features/operations/RestorePanel.tsx`, `cms/admin/src/shell/{AdminShellMenu,AdminShell}.tsx`, `cms/admin/src/App.tsx`.
  - `cms/admin/scripts/test-admin-navigation.mjs`, `cms/scripts/{run-tests.py,admin_ops_ux_e2e.py,admin_ops_ux_journeys.py}`.
  - `cms/crates/opendash-server/README.md`, `cms/crates/opendash-server/src/routes/README.md`, `cms/crates/opendash-server/src/storage/README.md`, `docs/contracts/M8_WRITER_INVENTORY.md`, and `docs/designs/multi-provider-email-delivery.md` (update moved source links in Problem section when `smtp.rs`/`storage/smtp.rs` move).

---

### Slice S01: Core Mail Contract, Migration 0073, and Storage Refactor

- **Dependencies:** None (starts from clean `origin/main` worktree `feat/multi-provider-email`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/lib.rs`
  - `cms/crates/opendash-core/src/mail.rs`
  - `cms/migrations/0073_email_provider_settings.sql`
  - `cms/crates/opendash-server/src/storage/smtp/{mod,settings,attempts}.rs` (replacing `storage/smtp.rs`)
  - `cms/crates/opendash-server/src/storage/media_refs.rs`
  - `cms/crates/opendash-server/src/routes/smtp.rs` *(minimal `SmtpSettingsUpdate` `provider`/`provider_config` default wiring so S01 compiles cleanly)*
  - `cms/crates/opendash-server/src/storage/README.md`
  - `cms/scripts/run-tests.py`
  - `docs/designs/multi-provider-email-delivery.md` *(update Problem link to `storage/smtp/mod.rs` upon file move)*
- **Acceptance Criteria:**
  - [ ] `opendash_core::mail` defines `MailProviderKind`, `MailgunRegion`, `MailProviderConfig`, `validate_http_api_key`, `validate_mailgun_domain`, and `validate_provider_config` with inline unit tests and passes `check-standards.py` pure-core checks (zero `std::net`/I/O).
  - [ ] `0073_email_provider_settings.sql` alters `site_smtp_settings` cleanly on both fresh and existing databases with `+0` compiled schema objects.
  - [ ] `storage::smtp` is split into `< 300`-LOC modules preserving existing public signatures plus `provider`/`provider_config` fields, with `TransportSnapshot` backward-compatible deserialization for pre-0073 JSON rows, `NotificationAttemptPublic.provider` decoding in both `finish_attempt` and `list_attempts_for_submission`, and `contact_submissions.notification_state = 'sending'` updated in both branches of `claim_or_create_manual_attempt`.
  - [ ] `collect_referenced_secret_refs` parses `site_smtp_settings.secret_ref` and `transport_snapshot_json` strictly via `SecretRef::parse` / JSON `"secret_ref"`, removing unused `extract_64hex_tokens` (`< 600` LOC).
  - [ ] `storage/README.md` and `run-tests.py` (`mail.rs`, `storage/smtp/`) are updated; Tier 0 compile check (`python3 cms/scripts/run-tests.py --check`) and `check-plans.py` pass.
- **Rollback:** Revert the S01 commit in the feature worktree.

### Slice S02: Multi-Provider Transport Abstraction and Service Layer

- **Dependencies:** S01
- **File Ownership:**
  - `cms/crates/opendash-server/src/smtp/{mod,smtp_transport,http_transport,service,smtp_tests,http_tests}.rs` (replacing `smtp.rs` and `smtp_tests.rs`)
  - `cms/crates/opendash-server/src/storage/admin_ops_tests.rs`
  - `cms/crates/opendash-server/tests/ops/writer_barrier.rs`
  - `cms/crates/opendash-server/README.md`
  - `cms/crates/opendash-server/src/routes/README.md`
  - `cms/scripts/run-tests.py` *(add `smtp/` mapping)*
  - `docs/contracts/M8_WRITER_INVENTORY.md` *(update `#L11` link from `smtp.rs` to `smtp/service.rs` so `check-plans.py` stays green after S02)*
  - `docs/designs/multi-provider-email-delivery.md` *(update Problem link to `smtp/mod.rs` upon file move)*
- **Acceptance Criteria:**
  - [ ] `MailSender` and `CompositeMailSender` dispatch `MailTransport::Smtp` to `LettreSmtpSender` and all 5 HTTP providers (`Resend`, `Brevo`, `Mailgun`, `Sendgrid`, `Postmark`) to `HttpMailSender` using one shared `reqwest::Client` (`10s` timeout, `Policy::none()`, `no_proxy()`, `rustls-tls`, `#[cfg(not(test))] .https_only(true)`), redacting secrets in `Debug`.
  - [ ] `HttpMailSender` formats exact endpoints, headers/Basic Auth, `EmailContact` (omitting blank/missing `name`), and JSON or `url::form_urlencoded` bodies, discards response bodies unread, and classifies `4xx`/`3xx` as `Failed` vs `5xx`/unexpected statuses/timeout/network errors as `Unknown` without leaking secrets.
  - [ ] `SmtpService` enforces `SMTP_MAX_CONCURRENT_SENDS`, `SMTP_TOTAL_DEADLINE`, `RecoveryState::is_safe_mode()`, and records provider-aware outcomes; `http_tests.rs` verifies all 5 providers + Mailgun US/EU URL builder without `sqlx`.
  - [ ] `writer_barrier.rs#L375` reads `src/smtp/service.rs`; `opendash-server/README.md`, `routes/README.md`, and `M8_WRITER_INVENTORY.md#L11` point to `smtp/mod.rs` / `smtp/service.rs`; every module under `smtp/` is `< 350` LOC and Tier 0 (`python3 cms/scripts/run-tests.py --check`) + `check-plans.py` pass.
- **Rollback:** Revert the S02 commit in the feature worktree.

### Slice S03: Admin HTTP Routes, Restore Fix, Error L10n, and Server Integration Tests

- **Dependencies:** S02
- **File Ownership:**
  - `cms/crates/opendash-server/src/routes/smtp.rs`
  - `cms/crates/opendash-server/src/restore.rs`
  - `cms/crates/opendash-server/src/storage/restore.rs`
  - `cms/crates/opendash-server/tests/site_media_seo/smtp_notifications.rs`
  - `cms/crates/opendash-server/tests/ops/backup_restore_e2e.rs`
  - `cms/l10n/error_codes.json`
  - `cms/scripts/run-tests.py` *(map `storage/restore.rs` to `{"ops", "site-media-seo"}`)*
  - `docs/contracts/M8_WRITER_INVENTORY.md` *(update `#L38` description for multi-provider routes & `MutationLease`)*
- **Acceptance Criteria:**
  - [ ] `PUT /api/admin/settings/smtp` remains backward-compatible for legacy SMTP JSON payloads, runs early `409` CAS check before cross-provider guard, validates all inputs and `verify_native_acl()` BEFORE calling `write_smtp_secret`, preserves SMTP `host`/`port`/`tls_mode`/`username` when switching to an HTTP provider, and cleans up newly written secret blobs on CAS error.
  - [ ] `notify_submission` executes `execute_claimed_attempt` inside `tokio::spawn` holding cloned `MutationLease` and awaits the handle so client disconnects never wedge attempts in `'sending'`.
  - [ ] `restore.rs` and `storage/restore.rs` restore `SmtpSecret` to `database/secrets/smtp/` with ACL verification (`.json`/`.bin`) and validate `provider`/`provider_config_json` during restore.
  - [ ] `cms/l10n/error_codes.json` registers all new `ApiError` messages + template; `M8_WRITER_INVENTORY.md` (`#L38`) is updated; integration tests in `smtp_notifications.rs` and `backup_restore_e2e.rs` pass alongside Tier 0 compile check.
- **Rollback:** Revert the S03 commit in the feature worktree.

### Slice S04: Admin UI, Navigation/i18n Sync, and Playwright E2E

- **Dependencies:** S03
- **File Ownership:**
  - `cms/admin/src/api/smtp.ts`
  - `cms/admin/src/features/contact/EmailProviderFields.tsx`
  - `cms/admin/src/features/contact/SmtpSettingsPanel.tsx`
  - `cms/admin/src/features/contact/ContactMessageDetails.tsx`
  - `cms/admin/src/features/contact/ContactPanel.tsx`
  - `cms/admin/src/features/operations/RestorePanel.tsx`
  - `cms/admin/src/shell/AdminShellMenu.tsx`
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/App.tsx`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/scripts/admin_ops_ux_e2e.py`
  - `cms/scripts/admin_ops_ux_journeys.py`
- **Acceptance Criteria:**
  - [ ] Admin Settings (`#/settings/smtp`) displays the `Email provider` dropdown (`SMTP`, `Resend`, `Brevo`, `Mailgun`, `SendGrid`, `Postmark`), renders conditional fields via `EmailProviderFields.tsx` (`< 600` LOC per file), ignores hidden `portInput`/`mailgunDomain` during non-matching saves, and tracks all active provider fields in `formDirty`.
  - [ ] Switching provider while `has_password` is true auto-selects `replace` (and resets to `keep` if reverted with empty input); `reviewLatest()` rebases `provider`, `mailgunDomain`, and `mailgunRegion` on `409` and enforces post-rebase cross-provider `replace`.
  - [ ] `ContactMessageDetails` renders `Attempt #{{attempt}} ({{provider}}): {{state}}`; leftover SMTP-only labels in `RestorePanel.tsx`, `ContactPanel.tsx`, `AdminShellMenu.tsx`, `AdminShell.tsx`, `App.tsx`, and `api/smtp.ts` are updated.
  - [ ] `cms/l10n/{opendash.pot,vi.po}`, `test-admin-navigation.mjs`, `admin_ops_ux_e2e.py` (`objects <= 1024`), and `admin_ops_ux_journeys.py` (including SMTP + HTTP provider switching & Mailgun E2E assertions) pass `check-i18n.mjs --strict`, `test:nav`, and live Playwright Chromium E2E.
- **Rollback:** Revert the S04 commit in the feature worktree.

---

### Verification Plan

Between intermediate slices (`S01`–`S03`), run **Tier 0 only** (`python3 cms/scripts/run-tests.py --check`, plus `npm --prefix cms/admin run typecheck` on Admin changes). After `S04` completes, run **one consolidated Tier 1 pass** before Owner reporting:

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
3. Compiled schema budget & Rust test suites:
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server smtp`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server i18n`
   - `python3 cms/scripts/run-tests.py --changed`
   - Targeted integration verification: `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test site_media_seo smtp_notifications` and `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test ops backup_restore_e2e` and `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test ops restore_admin_safe_mode`
4. End-to-End Browser Verification (isolated temporary site root & ephemeral port):
   - `cargo build --manifest-path cms/Cargo.toml -p opendash-server`
   - `python3 cms/scripts/admin_ops_ux_e2e.py`
5. Hygiene & Shift-Left Drift Check:
   - `git diff --check`
   - Scoped drift audit on `feat/multi-provider-email` before opening the single Feature PR.
