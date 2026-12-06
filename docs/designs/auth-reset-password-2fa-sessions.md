# Email Password Reset, Session Management & TOTP Two-Factor Authentication

**Author:** Orion / Elephant
**Date:** 2026-12-06
**Status:** Implemented
**Approved By:** Owner (Thien Tran)
**Approval Evidence:** Owner chat approval 2026-12-06 ("Lựa chọn 1" — standalone CMS Email Password Reset, Active Session Management & TOTP 2FA on 2-role `Admin`/`Editor` baseline; 4-role RBAC dropped)
**Baseline:** `origin/main@dbca3dab1`
**Scope / Sequence:** Standalone (`feat/auth-reset-password-2fa-sessions`; 2-role `Admin` | `Editor` baseline)
**Reserved Migration:** `0080_auth_email_sessions_reset_2fa.sql` (`+11` net compiled schema objects: 3 tables + 8 indexes; sequenced after `0076_customer_accounts`, `0077_plugin_jobs`, and PR `#698` `0078`–`0079`)
**Goldfish Review:** 4-reviewer panel (`egm-structural`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · Round 2 · 2026-12-05 · `PASS — 0 Blocker / 0 Major remaining` ([review report](reviews/auth-reset-password-2fa-sessions/goldfish_review_report.md))

---

## Overview

When deploying OpenDash on a production Linux VPS, site owners and editorial teams need three essential security capabilities:

1. **Email Password Reset (Forgot Password):** Self-service password recovery reusing OpenDash's built-in email delivery subsystem ([smtp/service.rs](../../cms/crates/opendash-engine/src/smtp/service.rs)) — supporting **all 6 configured providers** (`SMTP TLS/STARTTLS`, `Resend`, `Brevo`, `Mailgun US/EU`, `SendGrid`, `Postmark` from migration `0073`) — with anti-enumeration protection, Host-header poisoning immunity, rate limiting, and 30-minute single-use SHA-256 reset tokens.
2. **Active Session Tracking & Revocation:** Visibility into active sessions (opaque 128-bit `session_id`, IP address, sanitized User-Agent, created/last-seen/expiry timestamps, `is_current` indicator) with self-service single-session revocation, "Sign out all other devices" across all roles, Admin inspection/revocation per user, and automatic revocation of other credentials when changing or resetting passwords.
3. **TOTP Two-Factor Authentication (2FA, RFC 6238 / RFC 4226) & Admin Policy:** Zero-dependency pure-Rust TOTP (`HMAC-SHA1`, 6 digits, 30s period, `±1` step drift window, atomic anti-replay `totp_last_step`), pure-Rust inline **QR Code SVG** generation (rendered via CSP-safe `<img src="data:image/svg+xml..." />`, 0 third-party calls), ACL-protected secret files in `SecretStore` (`database/secrets/auth/` via `AuthSecretStore`), 10 single-use recovery codes, 2-step challenge login, dynamic site-wide Admin 2FA policy (`optional` | `require_admin` | `require_all`) with Safe Lockout Guard and dynamic `mfa_setup_only` onboarding gate, Backup/Restore `AuthSecret` integration, and offline VPS CLI recovery (`opendash auth reset-2fa` / `reset-password`).

All features ship with **0 new Cargo or npm dependencies** and honor OpenDash layering, `SecretStore` ACL, `check-standards.py` CSRF scanning, `SiteCoordinator`, `< 600` LOC, and `1,024`-object schema budget invariants.

---

## The Problem

1. **No user email column or self-service password reset:**
   - [0002_auth.sql](../../cms/migrations/0002_auth.sql) stores only `id`, `username`, `password_hash`, `role`, `created_at` (plus `version` in `0009`). Only an Administrator can reset another user's password in [routes/users.rs](../../cms/crates/opendash-server/src/routes/users.rs), and [auth_setup](../../cms/crates/opendash-server/src/routes/auth.rs) accepts no `email`.
   - [smtp/service.rs](../../cms/crates/opendash-engine/src/smtp/service.rs) only sends Contact Form notifications and test emails, lacking a generic `send_transactional_email` method.
2. **Opaque sessions & incomplete credential revocation:**
   - [0002_auth.sql](../../cms/migrations/0002_auth.sql) stores only `token_hash`, `user_id`, `csrf_token`, `expires_at`, `created_at`. Users and Admins cannot inspect or selectively revoke active sessions, and `update_own_profile` / `reset_password` ([storage/auth.rs](../../cms/crates/opendash-engine/src/storage/auth.rs)) leave other active sessions, PATs, OAuth tokens, and reset/challenge rows alive on password changes.
3. **Password-only login, missing rate limits, & tight LOC limits:**
   - [routes/auth.rs](../../cms/crates/opendash-server/src/routes/auth.rs) issues a session immediately upon valid password without TOTP verification or `AuthRateLimiter`, and uses naive leftmost `X-Forwarded-For` parsing (`split(',').next()`).
   - `main.rs` (`594/600` LOC), `storage/auth.rs` (`598/600` LOC), `storage/restore.rs` (`591/600` LOC), `app.rs` (`871/883` LOC), and `App.tsx` (`866/879` LOC) sit near [loc-baseline.json](../../cms/scripts/loc-baseline.json) caps, requiring clean modular extraction (`auth/rate_limit.rs`, `cli/auth.rs`, `routes/auth_security/`, `storage/auth_security/`, `storage/restore_auth.rs`, `authSessionHelpers.ts`) plus explicit `check-standards.py` CSRF coverage.

---

## Goals

- Add nullable lowercase-normalized unique `users.email` editable during initial setup (`/auth/setup`), Admin Users CRUD, and self-service Profile (via `PatchField<String>` and `current_password` verification on self-service changes).
- Add `SmtpService::send_transactional_email` reusing all 6 email delivery providers (`SMTP`, `Resend`, `Brevo`, `Mailgun`, `SendGrid`, `Postmark`) and reporting `password_reset_available: false` when unconfigured or in Safe Mode.
- Deliver anti-enumeration, rate-limited `POST /auth/password-reset/request` and atomic `POST /auth/password-reset/confirm` using trusted origin config only, cheap DB token pre-check before Argon2 hashing, and full credential revocation (`revoke_all_user_credentials_in_tx`).
- Track session metadata (`session_id`, `ip_address`, `user_agent`, throttled non-fatal `last_seen_at`), provide self-service & Admin session revocation, and revoke other credentials on own/Admin password changes.
- Implement pure-Rust RFC 6238/4226 TOTP (`opendash_core::totp`), QR SVG (`1..=15` ECC-M with safe clamped `issuer`), `AuthSecretStore` (`database/secrets/auth/`), 10 salted SHA-256 recovery codes, 5-attempt login challenges, dynamic policy enforcement across CookieSessions + PATs + OAuth tokens (`mfa_setup_only`), Safe Lockout Guard on policy escalation, Backup/Restore `BackupFileKind::AuthSecret` parity, and offline VPS CLI recovery.

## Non-Goals

- WebAuthn / Passkeys / FIDO2 hardware keys, SMS / WhatsApp OTP, or email-based OTP fallback for 2FA.
- Mandatory email verification upon Admin user creation (reset links apply when an email is assigned and configured).
- Arbitrary per-request `Host` / `X-Forwarded-Host` origin derivation for reset links.
- Adding new Cargo crates or npm packages or changing `Argon2id` / `SecretStore` ACL models.
- Weakening Bearer PAT / OAuth 2.1 isolation (`forbid_bearer_token` continues blocking PAT/OAuth calls to profile/session/2FA management endpoints, while enforcing `mfa_setup_required` fail-closed on `/api/v1/*` and `/mcp` when a user lacks required 2FA).

---

## Open Questions

None. Every wire DTO, CAS schema, dynamic `mfa_setup_only` allowlist, rate-limit response, IP extraction hop rule, Backup/Restore contract, guest routing flow, and file ownership slice is fixed below.

---

## Critical User Journeys (CUJs)

- **CUJ-1 (Forgot Password & Reset via Configured Email Provider):**
  - **Given** Email Notifications are configured (any of the 6 providers, Safe Mode off) and `alice` has email `alice@example.com`,
  - **When** `alice` clicks **Forgot password?** on Sign In, enters `alice` or `alice@example.com`, submits, opens `/admin/#/reset-password?token=...`, and sets a strong new password,
  - **Then** `POST /auth/password-reset/request` returns a generic anti-enumeration `200`, spawns async email delivery with a 30-min token (link built from trusted origin config without invalidating up to 3 in-flight valid tokens), and `POST /auth/password-reset/confirm` pre-checks token validity, hashes the new password, atomically consumes the token, bumps `users.version`, revokes all sessions/PATs/OAuth/reset/challenge tokens, leaves TOTP 2FA enabled, and scrubs the URL hash.
- **CUJ-2 (Enable TOTP 2FA, QR Scan, Recovery Codes & 2-Step Sign-In):**
  - **Given** a signed-in user opens **My profile -> Security / 2FA** (`#/users/profile?tab=security`),
  - **When** they click **Set up 2FA**, scan the local QR SVG (`<img src="data:image/svg+xml;utf8,..." />`) or enter the Base32 key, verify with a 6-digit code + current password, copy/download the 10 recovery codes, sign out, and sign back in,
  - **Then** `database/secrets/auth/<ref>.json` is stored with strict ACLs, `/auth/login` returns `{ mfa_required: true, challenge_token, expires_in_secs }` without setting a cookie, same-step replay is blocked via `totp_last_step`, and `/auth/login/2fa` validates TOTP or single-use recovery code + captures `ip_address`/`user_agent` before issuing a session.
- **CUJ-3 (Active Sessions Revocation & Safe 2FA Policy Onboarding Gate):**
  - **Given** two active browser sessions exist, OR an enrolled Admin activates `require_admin` / `require_all`,
  - **When** the user revokes Device B (or clicks **Sign out all other devices**), OR another un-enrolled user loads/reloads Admin under mandatory 2FA,
  - **Then** Device B fails immediately with `401`; the un-enrolled account is constrained dynamically (`mfa_setup_only == true`, including live policy changes and PAT/OAuth checks) to the exact allowlist on `#/users/profile?tab=security` with CMS boot loaders skipped until `confirm` completes; and Admins can inspect/revoke any user's sessions or reset another user's 2FA (`id != actor.user.id`).
- **CUJ-4 (Production Backup/Restore & VPS Offline CLI Recovery):**
  - **Given** an Admin loses their phone on a VPS OR restores an encrypted backup onto a fresh site root,
  - **When** `restore_to_new_root` + `validate_and_rebase_copy` restores the site, OR `opendash auth reset-2fa` / `opendash auth reset-password --password-stdin` runs offline,
  - **Then** Backup/Restore archives and disk-verifies confirmed `BackupFileKind::AuthSecret` files (`database/secrets/auth/<ref>.json`) + `user_totp_recovery_codes` while wiping ephemeral `sessions`/`password_reset_tokens`/`auth_login_challenges`/`totp_pending_secret_ref`; CLI recovery acquires `SiteCoordinator::acquire(paths)` by value cleanly without exposing passwords in process arguments.

---

## Technical Plan (Architecture)

### 1. Core TOTP, Base32, Recovery Codes, Email Validation & Pure-Rust QR SVG (`cms/crates/opendash-core/src/totp.rs` & `totp_qr.rs`)

Zero new dependencies (`serde` and `url` only; pure Rust tested against official RFC vectors):

- **SHA-1 (RFC 3174) & HMAC-SHA1 (RFC 2104):** Used strictly for RFC 4226/6238 TOTP interoperability (6 digits, 30s period). *(Session/reset/recovery/challenge tokens continue using `SHA-256`; passwords continue using `Argon2id`.)*
- **Base32 (RFC 4648 uppercase, no padding):** `encode_base32` & `decode_base32` (ignores spaces/case on manual entry) over 20 random bytes (`160` bits -> 32 chars).
- **HOTP / TOTP Verification:**
  - `hotp_code(secret: &[u8], counter: u64) -> u32`.
  - `verify_totp(secret: &[u8], code: &str, unix_secs: i64, last_accepted_step: Option<i64>, skew_steps: i64) -> Option<i64>`: rejects non-6-digit ASCII codes immediately, scans `delta in -skew_steps..=skew_steps` (default `1`, i.e., `±30s`) with constant-time 6-digit compare, and enforces **`candidate_step > last_accepted_step.unwrap_or(i64::MIN)`** to stop replay attacks within the same 30s window.
- **Deterministic Length-Bounded `otpauth://` URI (`build_otpauth_uri`):**
  - `otpauth://totp/{encoded_issuer}:{encoded_account}?secret={base32}&issuer={encoded_issuer}&algorithm=SHA1&digits=6&period=30` encoded via `url::form_urlencoded`.
  - To prevent long or multibyte `site_title` values (up to 120 chars in `0047`) from exceeding QR payload limits when percent-encoded twice, deterministically truncate `issuer` to **at most 32 UTF-8 bytes** on a Unicode scalar boundary (fallback `"OpenDash"`) and `account` cleanly, asserting `uri.len() <= 412`.
- **Pure-Rust QR Code SVG Generator (`render_qr_svg(data: &str) -> Result<String, QrError>` in `totp_qr.rs`):**
  - Deterministic QR Model 2 generator supporting Byte mode + ECC Level `M` (`RS` over `GF(256)` polynomial `0x11d`) across **Versions `1..=15`** (capacity up to `412` UTF-8 bytes, comfortably exceeding bounded `otpauth://` URIs), selecting optimal mask (`0..7`) via standard QR penalty rules and outputting `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 N N" shape-rendering="crispEdges">...</svg>`. Both `totp.rs` and `totp_qr.rs` use typed enums (`TotpError`, `QrError`) cleanly without raw `Err("...")` strings.
- **Recovery Codes (`normalize_recovery_code`, `format_recovery_code`):**
  - `10` codes per user, each `12` chars formatted `XXXX-XXXX-XXXX` (`23456789ABCDEFGHJKLMNPQRSTUVWXYZ`, 60 bits entropy), salted SHA-256 (`(code_salt, sha256("{salt}:{normalized_code}"))`) verified in constant time.
- **Email Normalization & Validation (`opendash_core::totp::normalize_and_validate_email`):**
  - Accepts `raw: &str`, trims ASCII whitespace, lowercases (`to_ascii_lowercase()`), checks length `3..=254`, rejects CR/LF/control chars/spaces/quotes/`<`/`>`, validates single `@` with valid local (`1..=64`) and domain (`<= 253`, label `1..=63`, contains `.`).
- **Backup Enum & Logical Key Arm ([backup.rs](../../cms/crates/opendash-core/src/backup.rs)):**
  - Add `BackupFileKind::AuthSecret` (`#[serde(rename_all = "snake_case")]` -> `"auth_secret"`) **and** extend the exhaustive `match kind` arm in `validate_logical_key` (used by both v1 and `backup_manifest_v2::validate_logical_key_v2`) to validate `secrets/auth/<64-hex>.json`.

---

### 2. SQLite Migration `0080_auth_email_sessions_reset_2fa.sql`

Standard transactional DDL (compatible with `sqlx` default transactions & `PRAGMA foreign_keys = ON`):

```sql
-- 0080: User email, session metadata, password reset tokens, TOTP 2FA + recovery codes (+11 net sqlite_schema objects)

ALTER TABLE users ADD COLUMN email TEXT DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_enabled INTEGER NOT NULL DEFAULT 0 CHECK (totp_enabled IN (0, 1));
ALTER TABLE users ADD COLUMN totp_secret_ref TEXT DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_pending_secret_ref TEXT DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_confirmed_at INTEGER DEFAULT NULL;
ALTER TABLE users ADD COLUMN totp_last_step INTEGER DEFAULT NULL;

CREATE UNIQUE INDEX idx_users_email_unique
    ON users(lower(email))
    WHERE email IS NOT NULL; -- (+1)

ALTER TABLE sessions ADD COLUMN session_id TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN ip_address TEXT DEFAULT NULL;
ALTER TABLE sessions ADD COLUMN user_agent TEXT DEFAULT NULL;
ALTER TABLE sessions ADD COLUMN last_seen_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN mfa_setup_only INTEGER NOT NULL DEFAULT 0 CHECK (mfa_setup_only IN (0, 1));

UPDATE sessions
   SET session_id = lower(hex(randomblob(16))),
       last_seen_at = created_at
 WHERE session_id = '';

CREATE UNIQUE INDEX idx_sessions_session_id
    ON sessions(session_id); -- (+1)

CREATE TABLE password_reset_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL,
    used_at INTEGER DEFAULT NULL,
    requested_ip TEXT DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
); -- (+2: table + sqlite_autoindex for UNIQUE token_hash)

CREATE INDEX idx_password_reset_tokens_user_active
    ON password_reset_tokens(user_id, used_at, expires_at); -- (+1)
CREATE INDEX idx_password_reset_tokens_expires
    ON password_reset_tokens(expires_at); -- (+1)

CREATE TABLE user_totp_recovery_codes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_salt TEXT NOT NULL,
    code_hash TEXT NOT NULL,
    used_at INTEGER DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
); -- (+1: table)

CREATE INDEX idx_user_totp_recovery_codes_user
    ON user_totp_recovery_codes(user_id, used_at); -- (+1)

CREATE TABLE auth_login_challenges (
    challenge_hash TEXT PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_version INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    expires_at INTEGER NOT NULL,
    ip_address TEXT DEFAULT NULL,
    user_agent TEXT DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
); -- (+2: table + pk autoindex)

CREATE INDEX idx_auth_login_challenges_expires
    ON auth_login_challenges(expires_at); -- (+1)
```

*(Note: Using `lower(hex(randomblob(16)))` avoids exposing any `token_hash` prefix on legacy sessions. Net compiled schema growth is `+11` objects, staying well below the `1,024` schema budget.)*

---

### 3. Security Architecture & Server Endpoints (`opendash-server`)

#### A. Router Mounting, `check-standards.py` Coverage & LOC Boundaries
- Mount `routes/auth_security/mod.rs` (`reset_handlers.rs`, `session_handlers.rs`, `totp_handlers.rs`, `admin_security_handlers.rs`) directly inside `app.rs` (moving small route-registration helpers or module declarations cleanly out of `app.rs` / `main.rs` so `app.rs <= 883` LOC and `main.rs <= 600` LOC!).
- Explicitly extend `cms/scripts/check-standards.py` (including `self_test()`) to:
  1. Scan `routes/auth_security/*.rs` alongside `app.rs` for mutating endpoints.
  2. Recognize `require_session_with_csrf_allow_mfa_setup` in `CSRF_GUARD`.
  3. Allow ONLY the 3 unauthenticated public auth endpoints (`auth_login_2fa`, `auth_password_reset_request`, `auth_password_reset_confirm`) alongside `auth_login` / `auth_setup` in `BOOTSTRAP` (these public handlers receive Host/Origin checks via [app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs), `AuthRateLimiter`, and `AdmittedMutation`).
- **LOC extraction in `main.rs`, `app.rs` & `storage/auth.rs`:** Place `rate_limit.rs` under `src/auth/rate_limit.rs` (`pub mod rate_limit;` in `auth.rs`) and `auth.rs` CLI recovery under `src/cli/auth.rs` (`pub mod auth;` in `cli.rs`) so `main.rs` stays unchanged (`594/600` LOC). Mount `.merge(crate::routes::auth_security::router())` cleanly in `app.rs` (`872/883` LOC). Move `update_own_profile` and credential revocation helpers into `storage/auth_security/profile.rs` so `storage/auth.rs` drops well below `600` LOC, and update inline test `login_verified_before_reset_cannot_create_session_after_commit` (`storage/auth.rs`) with `0080` `sessions` columns + `insert_session` signature.
- **Endpoints Overview:**
  - **Public Auth (`2 KiB` body limit):** `POST /auth/login/2fa`, `POST /auth/password-reset/request`, `POST /auth/password-reset/confirm`, plus `GET /api/health` (`routes::health::status`) returning `password_reset_available: bool` (`true` only when active email delivery provider is configured **and** `!safe_mode`).
  - **Profile Sessions & 2FA (`forbid_bearer_token`):**
    - `GET /api/admin/profile/sessions`, `DELETE /api/admin/profile/sessions/{session_id}` (CSRF + `AdmittedMutation`), `POST /api/admin/profile/sessions/revoke-others` (CSRF + `AdmittedMutation`).
    - `GET /api/admin/profile/2fa`, `POST /api/admin/profile/2fa/setup` (CSRF + `AdmittedMutation`, verifies `current_password`, returns `{ secret_base32, otpauth_uri, qr_svg }`), `POST /api/admin/profile/2fa/confirm` (CSRF + `AdmittedMutation`, `{ code }`, atomically promotes `totp_pending_secret_ref -> totp_secret_ref`, clears `mfa_setup_only = 0` on current session, revokes other unverified sessions of user, returns `{ enabled: true, recovery_codes: [String; 10] }`).
    - `POST /api/admin/profile/2fa/disable` (CSRF + `AdmittedMutation`, `{ current_password, code }`; returns `409 policy_requires_2fa` if active policy mandates 2FA for caller's role; requires valid TOTP or recovery code).
    - `POST /api/admin/profile/2fa/recovery-codes/regenerate` (CSRF + `AdmittedMutation`, `{ current_password, code }`; requires a **fresh 6-digit TOTP code**—NOT a recovery code—checks `totp_enabled == 1` (`409` if off), updates `totp_last_step`, and rotates all 10 `user_totp_recovery_codes` atomically inside `BEGIN IMMEDIATE`).
  - **Admin User & Site Auth Security (`require_admin` / `require_admin_with_csrf` + `forbid_bearer_token`):**
    - `GET /api/admin/users/{id}/sessions`, `DELETE /api/admin/users/{id}/sessions/{session_id}`, `POST /api/admin/users/{id}/sessions/revoke-all`.
    - `POST /api/admin/users/{id}/2fa/reset`: requires `If-Match: "vN"` (`users.version`) + `{ admin_current_password }`. Rejects `id == actor.user.id` with `409 cannot_self_reset_2fa`, rejects wrong password with `403 invalid_current_password`, rejects target `totp_enabled == 0` with `409 two_factor_not_enabled`, clears 2FA DB columns + recovery codes + sessions + challenges, increments `users.version`, removes secret file cleanly, and returns `200 OK` + `ETag: "v{next}"` + updated `UserSummary`.
    - `GET /api/admin/settings/auth-security`: returns `200 OK` + `ETag: "v{version}"` + `{ two_factor_policy: "optional" | "require_admin" | "require_all", version }`. Stored as JSON `{"policy":"...","version":1}` under key `"_auth_2fa_policy"` in `site_global_option_values` (isolated from theme option `site_global_option_version`).
    - `PUT /api/admin/settings/auth-security`: requires `If-Match: "vN"` (`428`/`412` on missing/stale ETag), accepts `{ two_factor_policy }`, enforces **Safe Lockout Guard** (when switching to `"require_admin"` or `"require_all"`, acting Admin MUST already have `totp_enabled == 1`, otherwise return `409 admin_2fa_required_before_policy`), updates JSON + increments `version` atomically inside `BEGIN IMMEDIATE`, and returns `200 OK` + `ETag: "v{next}"` + `Cache-Control: no-store`.

#### B. Transactional Email Reset Delivery & Anti-Poisoning (`smtp/service.rs`, `storage/auth_security/reset_tokens.rs`)
- Add `SmtpService::send_transactional_email(&self, to_email: &str, subject: &str, body: &str) -> ApiResult<()>` reusing `settings`, `self.permits`, `SMTP_TOTAL_DEADLINE`, `Safe Mode` guard, and all 6 transport builders.
- **Trusted Origin Authority (Zero Host-Header Poisoning):** Resolve base origin in priority order: (1) `runtime_config.trusted_origin_normalized()`, (2) `storage::settings::get_public(&db).public_origin`, (3) `ExpectedListenerOrigin.0`, normalizing away any trailing `/` before constructing `${origin}/admin/#/reset-password?token=${token}`. **Never** read `Host`, `X-Forwarded-Host`, or `Referer` for reset URLs.
- **Request Security (`POST /auth/password-reset/request`):**
  - Enforce `AuthRateLimiter` before DB lookup (`5` req / 15 min / IP AND `3` req / 15 min / normalized identifier).
  - Always return identical `200 OK { message }` whether identifier exists, lacks email, mailer is unconfigured, or Safe Mode is enabled (log internal failures only). Note: when `trusted_origin` is set, [app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs) enforces matching `Origin`/`Referer` header (same as `/auth/login`).
  - Do **not** invalidate existing valid unexpired tokens on new unauthenticated requests (prevents attacker mail-invalidation DoS); cap active unexpired unused tokens at `3` per user (beyond 3 unexpired unused tokens, suppress sending another mail while still returning `200 OK`).
  - Spawn `tokio::spawn` holding cloned `MutationLease` so HTTP response timing never leaks user existence while shutdown drains gracefully.
- **Confirm Security (`POST /auth/password-reset/confirm`):**
  - Validate 64-hex token format + password policy (`validate_password`).
  - Run a cheap indexed read `SELECT user_id FROM password_reset_tokens WHERE token_hash = ? AND used_at IS NULL AND expires_at > ?` **before** calling `hash_password_blocking` (stops unauthenticated Argon2 CPU DoS).
  - Inside `BEGIN IMMEDIATE`, re-execute `UPDATE password_reset_tokens SET used_at = ? WHERE token_hash = ? AND used_at IS NULL AND expires_at > ? RETURNING user_id`, update `password_hash` + `version = version + 1`, call unified `revoke_all_user_credentials_in_tx(tx, user_id)` (clearing `sessions`, `admin_api_tokens`, `oauth_tokens`, `oauth_auth_codes`, `password_reset_tokens`, and `auth_login_challenges`), log `activity_logs` `"password_reset"`, and **keep `totp_enabled` / `totp_secret_ref` active**.
  - Extract `revoke_all_user_credentials_in_tx` as a single helper used identically by `password_reset::confirm`, Admin `users::reset_password`, and own-profile password changes (`update_own_profile` revokes everything except caller's current session or all other sessions + PATs + OAuth + challenges).

#### C. IP Extraction, Rate Limiting, Login Flow, Dynamic `mfa_setup_only` Gate & Exact DTOs
- **Proxy-Safe Client IP Extraction (`extract_client_ip` in `auth/rate_limit.rs`):**
  - `cms/crates/opendash-server/src/main.rs` already wires `into_make_service_with_connect_info::<SocketAddr>()` for production HTTP serving; auth handlers extract `ConnectInfo<SocketAddr>` (and server integration test routers wire `ConnectInfo` cleanly).
  - Only read `X-Real-IP` or the **rightmost non-loopback valid `IpAddr`** hop in `X-Forwarded-For` when `ConnectInfo<SocketAddr>` peer IP is **loopback** (`127.0.0.1` or `::1`) — never blindly on `trusted_origin.is_some()` and never `.next()` leftmost! Otherwise use `peer.ip()`.
- **`AuthRateLimiter` (`MAX_BUCKETS = 4096`):**
  - Eviction policy: **purge expired window entries first** before evicting oldest active bucket (prevents memory-flood bucket eviction of victim IPs).
  - Limits: `/auth/login` (`10` failures / 15 min / `(ip, username_lower)` and `25` attempts / 15 min / `ip`; cleared for `(ip, username_lower)` upon login / 2FA completion); `/auth/login/2fa` (`10` attempts / 15 min / `ip` + DB `attempts < 5`); `/auth/password-reset/confirm` (`10` attempts / 15 min / `ip`).
  - HTTP `429` contract: Status `429 Too Many Requests`, headers `Retry-After: <secs>` + `Cache-Control: no-store`, body `{ code: "rate_limited", message: "...", retry_after_secs }`.
- **Wire / DTO Contracts & HTTP Status Codes:**
  - `AuthSetupInput`: `{ username: String, password: String, #[serde(default)] email: Option<String> }` (`""` -> `None`, invalid email -> `400`).
  - `AuthUser`: `{ id: i64, username: String, role: Role, email: Option<String>, totp_enabled: bool }`.
  - `AuthResponse`: `{ user: AuthUser, csrf_token: String, site_instance_id: String, unfiltered_html_enabled: bool, unfiltered_html_policy: UnfilteredHtmlPolicy, totp_setup_required: bool, mfa_required: false }`.
  - `LoginOutcome` (`POST /auth/login`): either `{ mfa_required: true, challenge_token: String, expires_in_secs: u64 }` (no cookie issued) OR `{ mfa_required: false, ...AuthResponse }`. `POST /auth/login/2fa` and `GET /auth/me` return `AuthResponse` (`totp_setup_required` computed live on `/auth/me` so page reloads stay gated accurately).
  - `PasswordResetRequestResponse` (`POST /auth/password-reset/request`): `200 OK { message: String }`.
  - `PasswordResetConfirmResponse` (`POST /auth/password-reset/confirm`): `200 OK { message: String }`; malformed/weak password, unknown token, expired token, or already-used token all return uniform `400 Bad Request` (`invalid_or_expired_reset_token:` / password policy error) so attackers cannot probe token state.
  - `SessionSummary` (`created_at`, `last_seen_at`, `expires_at` encoded as ISO-8601 / RFC3339 strings matching `UserSummary.created_at`): `{ session_id: String, ip_address: Option<String>, user_agent: Option<String>, created_at: String, last_seen_at: String, expires_at: String, is_current: bool, mfa_setup_only: bool }`.
  - `SessionListResponse`: `GET /api/admin/profile/sessions` returns `200 OK { current_session_id: String, items: Vec<SessionSummary> }`; `GET /api/admin/users/{id}/sessions` returns `200 OK { items: Vec<SessionSummary> }`.
  - `DELETE /api/admin/profile/sessions/{session_id}` & `DELETE /api/admin/users/{id}/sessions/{session_id}`: `204 No Content` (`404 Not Found` if `session_id` does not exist or belongs to another user).
  - `RevokeSessionsResponse` (`POST .../profile/sessions/revoke-others`, `POST .../users/{id}/sessions/revoke-all`): `200 OK { revoked_count: u64 }`.
  - `TwoFactorStatusResponse` (`GET /api/admin/profile/2fa`): `200 OK { enabled: bool, confirmed_at: Option<String>, recovery_codes_remaining: usize, policy: TwoFactorPolicy, setup_required: bool }`.
  - `TwoFactorSetupResponse` (`POST /api/admin/profile/2fa/setup`): `200 OK { secret_base32: String, otpauth_uri: String, qr_svg: String }` (`403 invalid_current_password` if password wrong; `409 two_factor_already_enabled` if `totp_enabled == 1`).
  - `TwoFactorConfirmResponse` (`POST /api/admin/profile/2fa/confirm`): `200 OK { enabled: true, recovery_codes: [String; 10] }` (`401 invalid_2fa_code` if wrong; `409 two_factor_not_pending` if no setup secret exists).
  - `TwoFactorDisableResponse` (`POST /api/admin/profile/2fa/disable`): `200 OK { enabled: false }` (`409 two_factor_not_enabled` if already off; `409 policy_requires_2fa` if active policy mandates 2FA for caller's role; `403 invalid_current_password` if password wrong; `401 invalid_2fa_code` if TOTP/recovery code invalid).
  - `TwoFactorRecoveryRegenerateResponse` (`POST /api/admin/profile/2fa/recovery-codes/regenerate`): `200 OK { recovery_codes: [String; 10] }` (`409 two_factor_not_enabled` if off; `403 invalid_current_password` if password wrong; `401 invalid_2fa_code` if 6-digit TOTP code invalid/replayed).
  - `AuthSecurityPolicyResponse` (`GET`/`PUT /api/admin/settings/auth-security`): `200 OK` + `ETag: "v{version}"` `{ two_factor_policy: "optional" | "require_admin" | "require_all", version: i64 }`.
  - `PatchUser` / `UpdateProfileInput`: `email: PatchField<String>` (`null` or `""` -> `PatchField::Clear` setting `email = NULL`; `Set(v)` normalizes/validates; `update_own_profile` removes username/password early return so email changes commit, and rejects **any** changing email `Set` or `Clear` without valid `current_password` with `403 invalid_current_password`). `storage/auth.rs::mutation_error` inspects unique constraint violations to return distinct `409 email_already_in_use:` vs `username` conflict. `UserSummary` / `UserProfile` & `auth_users_query::list` expose `email` + `totp_enabled` and filter `?q=` across `username` OR `email`.
- **`POST /auth/login/2fa` Session Creation:** Captures `session_id`, `ip_address = Some(extract_client_ip(...))`, and `user_agent = Some(opendash_core::hooks::sanitize_plain_text(raw_ua, 256))` identically to non-2FA login.
- **`load_session` `last_seen_at` Throttle:** Update `sessions.last_seen_at = now` at most once per `300` seconds non-fatally (ignore transient `SQLITE_BUSY` so read routes never fail with `503`).
- **Dynamic `mfa_setup_only` Enforcement (`auth.rs`, `storage/{auth,api_tokens,oauth}.rs`, `routes/api_v1/mod.rs`, `routes/mcp_http/mod.rs`):**
  - Inside `authenticate_session_or_bearer` (covering CookieSessions via `load_session_by_token_hash`, Bearer PATs via `load_active_bearer_token`, OAuth via `load_active_oauth_access_token`, plus `oauth::rotate_refresh_token`), compute dynamically from live `_auth_2fa_policy` + user's `(role, totp_enabled)`: `needs_setup = policy_requires_2fa(role, policy) && !totp_enabled`.
  - If `needs_setup` is true on a Bearer PAT or OAuth token/refresh, reject immediately with `ApiError::forbidden("mfa_setup_required: ...")`. Update `impl From<ApiError> for ApiV1Error` in `routes/api_v1/mod.rs` so `StatusCode::FORBIDDEN` with message prefix `"mfa_setup_required:"` emits HTTP `403` + JSON `code: "mfa_setup_required"` (instead of generic `"forbidden"`), and ensure `routes/mcp_http/mod.rs` propagates HTTP `403` from `require_api_scope*` directly.
  - On CookieSessions, when `needs_setup` is true, **ONLY** routes wired with `require_session_allow_mfa_setup` / `require_session_with_csrf_allow_mfa_setup` are permitted:
    - **Allowed Allowlist:** `GET /auth/me`, `POST /auth/logout`, `GET /api/admin/profile`, `GET /api/admin/profile/2fa`, `POST /api/admin/profile/2fa/setup`, `POST /api/admin/profile/2fa/confirm`, `GET /api/admin/profile/sessions`, `DELETE /api/admin/profile/sessions/{session_id}`, `POST /api/admin/profile/sessions/revoke-others`.
    - **Strictly Blocked (`403 mfa_setup_required`):** `PUT /api/admin/profile`, `POST /api/admin/profile/2fa/disable`, `POST /api/admin/profile/2fa/recovery-codes/regenerate`, and every other Admin/Content/API route!

#### D. `AuthSecretStore` & Complete Backup/Restore Wiring
- `SitePaths::auth_secrets_dir(&self) -> PathBuf` (`self.secrets_dir().join("auth")`).
- Wrap `SecretStore` in distinct newtype `pub struct AuthSecretStore(pub SecretStore);` (`AppState` / `axum::Extension<AuthSecretStore>`) so it never collides with SMTP's `Extension<SecretStore>`. Add `for_auth_dir`, `write_auth_totp_secret`, `read_auth_totp_secret` (enforcing `verify_file_acl` + JSON schema + Base32 decode validation), and `remove_auth_totp_secret` in `secrets/service.rs` without changing `ensure_private_dir`'s `plugins | themes` rule (because `database/secrets/auth`'s parent is `database/secrets`, matching `database/secrets/smtp`).
- `storage/secret_refs.rs`: `collect_referenced_auth_secret_refs(db)` selects **only** confirmed refs (`SELECT totp_secret_ref FROM users WHERE totp_enabled = 1 AND totp_secret_ref IS NOT NULL`) — never transient `totp_pending_secret_ref` (eliminates backup-vs-confirm race).
- `storage/backup.rs` (`BackupInventory.auth_secret_refs` in `collect_backup_inventory`), `backup_worker/{types.rs,service/snapshot_exec.rs}` (archive `secrets/auth/<ref>.json` with `BackupFileKind::AuthSecret`), `restore.rs` (include `BackupFileKind::AuthSecret` in secret ACL hardening + `verify_file_acl`), `storage/restore.rs` (`verify_restored_db_references` checks disk existence of every `database/secrets/auth/<ref>.json`), and `storage/restore_auth.rs` (wipes `sessions`, `password_reset_tokens`, `auth_login_challenges`, `totp_pending_secret_ref = NULL`, verifies `totp_enabled = 1 => totp_secret_ref IS NOT NULL`, preserves confirmed TOTP + recovery codes).

#### E. VPS Offline CLI Recovery (`cms/crates/opendash-server/src/cli/auth.rs`)
- Register `"auth"` in `cli::try_run_subcommand` ([cli.rs](../../cms/crates/opendash-server/src/cli.rs)) and update `cli_dev.rs` help:
  - `opendash auth reset-2fa --username <user>`: acquires `SiteCoordinator::acquire(paths)` by value (matching `cli.rs` — fails if server holds lock), clears TOTP columns + recovery codes + `sessions` + `auth_login_challenges`, increments `users.version`, removes secret file cleanly.
  - `opendash auth reset-password --username <user> --password-stdin`: acquires `SiteCoordinator::acquire(paths)` by value, reads password from `stdin` (or hidden TTY prompt, never `--password` CLI flag), validates length/policy, hashes with `Argon2`, bumps `version`, and calls `revoke_all_user_credentials_in_tx`.

---

### 4. Admin UI Changes (`cms/admin/src/`)

- **Guest Routes (`shell/router.ts`, `App.tsx`, `AdminShell.tsx`, `AuthPanel.tsx`, `AuthSecurityForms.tsx`, `ResetPasswordPage.tsx`):**
  - Add `'forgot-password'` and `'reset-password'` to `AdminView` in `router.ts`, add `tab?: string` to `ParsedRoute` (`#/users/profile?tab=security|sessions|password|account`), update `App.tsx::navigateHash` so `!user` allows transitions across `#/login`, `#/forgot-password`, `#/reset-password`, and render guest auth security views cleanly inside `AdminShell.tsx` when `!user`.
  - Setup mode in `AuthPanel.tsx` + `api/auth.ts::setupAdmin` accepts optional `Email (optional, for password recovery)`.
  - Forgot Password screen appears when `/api/health` returns `password_reset_available: true` (otherwise shows localized guidance that an Admin must configure Email Notifications).
  - `#/reset-password?token=...`: if user is already signed in, renders explicit notice asking them to sign out before resetting (no silent session overwrite or auto-reset); scrubs `?token=...` from `window.location.hash` via `replaceState` after use or cancel.
  - 2FA Challenge card handles `LoginOutcome` `{ mfa_required: true, challenge_token }` with 6-digit TOTP input + "Use recovery code" toggle -> `POST /auth/login/2fa`.
- **Mandatory 2FA Onboarding Lock (`App.tsx`, `AdminShell.tsx`, `UserProfilePanel.tsx`):**
  - When `user.totp_setup_required` is `true`: skip `loadCptTypes()`, `loadLocales()`, `loadPlugins()`, and `getGeneralSettings()` (and defer mounting `ActivityBellButton` in `AdminShell.tsx` until onboarding completes so DevTools has zero noisy `403`s), lock navigation to `#/users/profile?tab=security`, disable non-profile nav items, display a persistent alert banner, and re-run `getAuthMe()` + boot loaders as soon as `confirm2fa` finishes. `UserProfilePanel.tsx` initializes/syncs `activeTab` from `route.tab` and shows `Account`, `Security / 2FA`, `Active Sessions`, and `Change Password`.
- **Profile Security & Sessions (`UserProfilePanel.tsx`, `ProfileTwoFactorTab.tsx`, `ProfileSessionsTab.tsx`):**
  - Account tab adds optional `Email` input + `current_password` prompt when changed/cleared.
  - Security & 2FA tab renders QR code via `<img src={"data:image/svg+xml;utf8," + encodeURIComponent(qr_svg)} />` (100% XSS-proof & CSP-safe `img-src data:` without `dangerouslySetInnerHTML`), manual Base32 copy, 6-digit verify input, 10 recovery codes copy + `.txt` download modal, Regenerate (fresh 6-digit TOTP + current password), and Disable (disabled cleanly when site policy enforces 2FA).
  - Sessions tab displays `session_id`, current-device badge, browser/OS label, IP, timestamps, single **Revoke**, and **Sign out all other devices**.
- **Users & Settings (`UsersPanel.tsx`, `UserAccountModals.tsx`, `UserSessionsModal.tsx`, `AuthSecurityPolicyCard.tsx`, `GeneralSettingsPanel.tsx`):**
  - `UsersPanel` preserves OpenDash's 2 roles (`admin`/`editor`), adds `Email` column/search/inputs, `2FA` badge, **Sessions** drawer (`UserSessionsModal.tsx`), and **Reset 2FA** (`ConfirmDialog` + `admin_current_password`, disabled on self).
  - `GeneralSettingsPanel.tsx` renders `AuthSecurityPolicyCard.tsx` (`optional` | `require_admin` | `require_all`) with `If-Match` CAS + Safe Lockout notice (`"Enable 2FA on your Admin account before requiring it site-wide."`).
- **L10n (`cms/l10n/{error_codes.json,opendash.pot,vi.po}`):** Register every new Rust error string in `error_codes.json` and maintain complete `en`/`vi` translations verified by `check-i18n.mjs --strict`.

---

## Alternatives Considered

1. **External `totp-rs` / `qrcode` Cargo crates or frontend QR libraries:**
   - *Rejected:* Violates OpenDash's zero-new-dependency security hygiene; standard RFC 6238/4226 TOTP + QR ECC-M SVG fit in ~400 lines of self-contained, auditable pure Rust with RFC test vectors.
2. **Storing TOTP seeds encrypted in SQLite instead of `SecretStore`:**
   - *Rejected:* Reusing `SecretStore` (`database/secrets/auth/` via `AuthSecretStore`) preserves OpenDash's OS ACL boundary (`0700`/`0600` + Windows DACL) and keeps a SQLite-only dump insufficient to forge OTPs.
3. **Deriving Password Reset URLs from request `Host` / `X-Forwarded-Host`:**
   - *Rejected:* Vulnerable to Host-header poisoning/phishing; priority chain `runtime_config.trusted_origin_normalized()` -> `public_origin` -> `ExpectedListenerOrigin` stays immune.

---

## Non-Functional Requirements

- **Security:** Constant anti-enumeration response + async lease-bound send, pre-Argon2 token check, max 3 active unexpired reset tokens per user, loopback-only proxy IP extraction, expired-first rate-limit bucket eviction, atomic `totp_last_step` anti-replay, 5-attempt challenge lock, dynamic `mfa_setup_only` across Cookie + PAT + OAuth, Safe Lockout Guard, zero `dangerouslySetInnerHTML`, never logging passwords/tokens/seeds/recovery codes.
- **Data Preservation & Rollback:** `0080` is strictly additive (`email = NULL`, `totp_enabled = 0`, `session_id = lower(hex(randomblob(16)))`); Backup/Restore archives `AuthSecret` and wipes ephemeral credentials; CLI recovery handles full VPS lockouts cleanly.
- **Performance:** `last_seen_at` writes throttled to `>= 300s` and non-fatal under transient DB lock.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Core (`opendash-core`):**
  - Create `cms/crates/opendash-core/src/totp.rs` & `cms/crates/opendash-core/src/totp_qr.rs`.
  - Modify `cms/crates/opendash-core/src/lib.rs` & `cms/crates/opendash-core/src/backup.rs` (`BackupFileKind::AuthSecret` + `validate_logical_key` arm).
- **Migration, Secrets, Paths & Restore (`opendash-server`):**
  - Create `cms/migrations/0080_auth_email_sessions_reset_2fa.sql`.
  - Modify `cms/crates/opendash-server/src/paths.rs`, `secrets/{service,types}.rs` (`AuthSecretStore` + `auth_secrets_dir`).
  - Modify `cms/crates/opendash-server/src/storage/{mod,secret_refs,backup,restore}.rs`, `storage/restore/budget_tests.rs`, `backup_worker/{types,service/snapshot_exec}.rs`, `restore.rs`.
  - Create `cms/crates/opendash-server/src/storage/restore_auth.rs`.
- **Backend Auth, Rate Limits, Email & CLI (`opendash-server`):**
  - Modify `cms/crates/opendash-server/src/{app,app_setup,auth,cli,cli_dev}.rs`, `smtp/service.rs`.
  - Create `cms/crates/opendash-server/src/auth/rate_limit.rs` & `cms/crates/opendash-server/src/cli/auth.rs`.
  - Create `cms/crates/opendash-server/src/storage/auth_security/{mod,profile,reset_tokens,sessions,totp,policy}.rs`.
  - Modify `cms/crates/opendash-server/src/storage/{auth,auth_users_query,api_tokens,oauth}.rs`.
  - Create `cms/crates/opendash-server/src/routes/auth_security/{mod,reset_handlers,session_handlers,totp_handlers,admin_security_handlers}.rs`.
  - Modify `cms/crates/opendash-server/src/routes/{mod,auth,users,health}.rs`, `routes/api_v1/mod.rs` (`ApiV1Error`), `routes/mcp_http/mod.rs`.
  - Modify `cms/scripts/check-standards.py` (`routes/auth_security/`, `CSRF_GUARD`, `BOOTSTRAP`, `self_test()`).
  - Update `docs/contracts/{CORE_FOUNDATION,M8_WRITER_INVENTORY}.md`.
- **Admin UI & L10n (`cms/admin/src/` & `cms/l10n/`):**
  - Create `cms/admin/src/auth/authSessionHelpers.ts`.
  - Modify `cms/admin/src/{types.ts,App.tsx}`, `api/{auth,users,client}.ts`, `shell/{router.ts,AuthPanel.tsx,AdminShell.tsx}`.
  - Create `cms/admin/src/features/users/{AuthSecurityForms,ResetPasswordPage,ProfileSessionsTab,ProfileTwoFactorTab,UserSessionsModal,AuthSecurityPolicyCard}.tsx`.
  - Modify `cms/admin/src/features/users/{UserProfilePanel,UsersPanel,UserAccountModals}.tsx` & `features/system/GeneralSettingsPanel.tsx`.
  - Update `cms/l10n/{error_codes.json,opendash.pot,vi.po}`.
- **Tests & E2E:**
  - Create `cms/crates/opendash-server/tests/ops/{auth_security_reset_sessions,auth_security_totp_restore_cli}.rs` & register in `tests/ops.rs`.
  - Update `cms/admin/scripts/test-admin-navigation.mjs`.
  - Create `cms/scripts/auth_security_reset_2fa_sessions_e2e.py`.

---

### Slice S01: Core TOTP/QR Primitives, `BackupFileKind::AuthSecret`, Migration `0080` & SecretStore/Restore

- **Dependencies:** None (standalone on `origin/main@dbca3dab1`; migration `0080` sequenced after PR `#698` `0078`–`0079`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/{totp.rs,totp_qr.rs}` (new)
  - `cms/crates/opendash-core/src/{lib.rs,backup.rs}`
  - `cms/migrations/0080_auth_email_sessions_reset_2fa.sql` (new)
  - `cms/crates/opendash-server/src/storage/restore_auth.rs` (new)
  - `cms/crates/opendash-server/src/{paths.rs,secrets/types.rs,secrets/service.rs,backup_worker/types.rs,backup_worker/service/snapshot_exec.rs,restore.rs}`
  - `cms/crates/opendash-server/src/storage/{mod.rs,secret_refs.rs,backup.rs,restore.rs,restore/budget_tests.rs}`
- **Acceptance Criteria:**
  - `opendash_core::totp` & `totp_qr` pass RFC 4226 Appendix D & RFC 6238 Appendix B test vectors, Base32, `±1` skew + `last_accepted_step` replay fencing, clamped `otpauth://` URI, `<= 412`B QR `1..=15` ECC-M SVG generation, and email validation cleanly with typed error enums.
  - Migration `0080` passes in-memory & historical restore tests (`session_id = lower(hex(randomblob(16)))`, `80` in `budget_tests.rs`); `BackupFileKind::AuthSecret` validates keys in `validate_logical_key`, archives confirmed `totp_secret_ref` files only, verifies ACL + disk presence in `verify_restored_db_references`, and wipes transient auth tables on restore.
- **Rollback:** Revert S01 commit.

### Slice S02: Multi-Provider Email Reset Flow, `AuthRateLimiter`, and User Email Support

- **Dependencies:** `S01`
- **File Ownership:**
  - `cms/crates/opendash-server/src/auth/rate_limit.rs` (new)
  - `cms/crates/opendash-server/src/storage/auth_security/{mod.rs,profile.rs,reset_tokens.rs}` (new)
  - `cms/crates/opendash-server/src/routes/auth_security/{mod.rs,reset_handlers.rs}` (new)
  - `cms/crates/opendash-server/src/{app.rs,app_setup.rs,auth.rs,smtp/service.rs}`
  - `cms/crates/opendash-server/src/storage/{auth.rs,auth_users_query.rs}`
  - `cms/crates/opendash-server/src/routes/{mod.rs,auth.rs,users.rs,health.rs}`
  - `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  - `users.email` is optional, lowercase-normalized, uniquely indexed (distinct email conflict vs username error), editable via `/auth/setup`, Admin Users, and Profile (`PatchField<String>` + `current_password` required on Profile email changes).
  - `POST /auth/password-reset/request` obeys rate limits + loopback-only proxy IP logic, enforces max 3 active tokens without invalidating valid ones, uses trusted origin config + async `MutationLease`, and `/api/health` reports `password_reset_available: false` in Safe Mode.
  - `POST /auth/password-reset/confirm` pre-checks token before Argon2, atomically consumes token, calls unified `revoke_all_user_credentials_in_tx` (matching Admin `reset_password`), preserves 2FA, and satisfies `check-standards.py` + `storage/auth.rs < 600` LOC.
- **Rollback:** Revert S02 commits.

### Slice S03: Session Tracking/Revocation, Dynamic 2FA Policy/Gate, & VPS CLI Recovery

- **Dependencies:** `S02`
- **File Ownership:**
  - `cms/crates/opendash-server/src/storage/auth_security/{sessions.rs,totp.rs,policy.rs}` (new)
  - `cms/crates/opendash-server/src/routes/auth_security/{session_handlers.rs,totp_handlers.rs,admin_security_handlers.rs}` (new)
  - `cms/crates/opendash-server/src/cli/auth.rs` (new)
  - `cms/crates/opendash-server/src/{app.rs,app_setup.rs,auth.rs,cli.rs,cli_dev.rs}`
  - `cms/crates/opendash-server/src/storage/{auth.rs,api_tokens.rs,oauth.rs}`
  - `cms/crates/opendash-server/src/routes/{auth.rs,api_v1/mod.rs,mcp_http/mod.rs}`
  - `cms/scripts/check-standards.py`
  - `docs/contracts/{CORE_FOUNDATION.md,M8_WRITER_INVENTORY.md}`
- **Acceptance Criteria:**
  - `authenticate_session_or_bearer` dynamically enforces live 2FA policy across CookieSessions, PATs, and OAuth access/refresh tokens (`403 mfa_setup_required`); `mfa_setup_only` cookie sessions follow the exact allowlist (strictly blocking `PUT /api/admin/profile`, `/2fa/disable`, `/2fa/recovery-codes/regenerate`, and all other endpoints).
  - `/auth/login` -> `LoginOutcome` -> `/auth/login/2fa` (capturing `ip_address` + sanitized `user_agent`), throttled non-fatal `last_seen_at`, session revocation, TOTP setup/confirm/disable/regenerate (6-digit TOTP required), `auth-security` `If-Match` CAS + Safe Lockout Guard, Admin `2fa/reset` (`id != self`, returns `UserSummary`), and `SiteCoordinator::acquire(paths)` CLI recovery all pass cleanly.
- **Rollback:** Revert S03 commits.

### Slice S04: Admin UI (Reset Password, 2FA Challenge & Setup, Sessions, Policy) & L10n

- **Dependencies:** `S03`
- **File Ownership:**
  - `cms/admin/src/auth/authSessionHelpers.ts` (new)
  - `cms/admin/src/features/users/{AuthSecurityForms.tsx,ResetPasswordPage.tsx,ProfileSessionsTab.tsx,ProfileTwoFactorTab.tsx,UserSessionsModal.tsx,AuthSecurityPolicyCard.tsx}` (new)
  - `cms/admin/src/{types.ts,App.tsx,api/auth.ts,api/users.ts,api/client.ts}`
  - `cms/admin/src/shell/{router.ts,AuthPanel.tsx,AdminShell.tsx}`
  - `cms/admin/src/features/users/{UserProfilePanel.tsx,UsersPanel.tsx,UserAccountModals.tsx}`
  - `cms/admin/src/features/system/GeneralSettingsPanel.tsx`
  - `cms/l10n/{error_codes.json,opendash.pot,vi.po}`
- **Acceptance Criteria:**
  - Guest routing supports `#/forgot-password` and `#/reset-password?token=...` (scrubbing hash tokens, protecting signed-in sessions), setup screen supports optional email, and login transitions cleanly on `LoginOutcome.mfa_required`.
  - `router.ts` parses `?tab=` on `#/users/profile`, `App.tsx` skips boot loaders while `totp_setup_required == true`, QR SVG renders via `<img src="data:image/svg+xml;utf8,..." />`, Users Panel keeps `admin`/`editor` + adds Email/2FA/Sessions/Reset-2FA, and `GeneralSettingsPanel` renders `AuthSecurityPolicyCard` within LOC & i18n limits (`error_codes.json` + `check-i18n.mjs --strict`).
- **Rollback:** Revert S04 commits.

### Slice S05: Security Regression Tests, Backup/Restore E2E & Chrome Playwright E2E

- **Dependencies:** `S04`
- **File Ownership:**
  - `cms/crates/opendash-server/tests/ops/{auth_security_reset_sessions.rs,auth_security_totp_restore_cli.rs}` (new, `<= 600` LOC each)
  - `cms/crates/opendash-server/tests/ops.rs`
  - `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/scripts/auth_security_reset_2fa_sessions_e2e.py` (new)
- **Acceptance Criteria:**
  - Rust integration tests verify SMTP/HTTP reset delivery, anti-enumeration, max-3 active tokens, Host-header immunity, pre-Argon2 token fencing, loopback proxy IP rate limits, `429` + `Retry-After`, full credential revocation, dynamic `mfa_setup_only` across Cookie/PAT/OAuth, `totp_last_step` replay fencing, Safe Lockout Guard, Admin self-reset rejection, `AuthSecret` backup/restore preservation, and offline CLI recovery.
  - Chrome Playwright E2E verifies full guest reset, TOTP setup & login, session revocation, onboarding lock, and Admin policy/reset flows with zero console/page errors.
- **Rollback:** Revert S05 commits.

---

### Verification Plan

```bash
# Tier 0 (between S01..S04):
python3 cms/scripts/run-tests.py --check
npm --prefix cms/admin run typecheck

# Tier 1 (once after S05 completes):
python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict
npm --prefix cms/admin run test:nav
cargo test --manifest-path cms/Cargo.toml -p opendash-core totp
cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests -- --nocapture
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/auth_security_reset_2fa_sessions_e2e.py
git diff --check
```
