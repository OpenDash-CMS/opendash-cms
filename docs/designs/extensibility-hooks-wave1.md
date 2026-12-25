# Wave 1 — Declarative Admin & Login UI Slots, Auth/User/Customer Lifecycle & Outbound Mail Hooks

- **Document ID:** extensibility-hooks-wave1
- **Parent Master Plan:** [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md)
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat ("kéo code mới về đi. mình duyệt rồi đấy", 2026-12-25)
- **Reserved Migration:** None (0 SQL migrations)
- **Scope:** Core, Engine, Server, Admin, Plugin SDK, JS SDK, Contracts, L10n
- **Goldfish Review:** Round 1 & Round 2 (`egm-structural`, `egm-style`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · 2026-12-25 · baseline `c052c0ba` · Resolved mail split-brain & `with_recovery_state` `SmtpService` replacement, full `mail_hook_depth` IPC chain (`manager/runtime_exec.rs`, `worker_pool.rs`, `host_read_ext.rs`), un-leased SQLite write suppression in `FilterAuthGuard`/`FilterMailBeforeSend` & failed-login activity logs, 5 `AppState` test literals, `contact.rs`/`storage/contact.rs` attempt wiring, `AdminShell` `siteInstanceId`, and `GuestAuthCard` form-external `after_form` slot (`0 Blockers, 0 Majors` remaining).

---

## Overview

Wave 1 implements three cohesive extensibility groups from [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md) (`19` new `HookEvent` variants: `7` synchronous filters + `12` async post-commit hooks, `0` SQL migrations):

1. **Declarative Admin & Login UI Slots (`4` core filters):** `filter:admin/login_slot`, `filter:admin/notices`, `filter:admin/shell_slot`, and `filter:admin/row_actions`. Enables plugins and active theme `functions.js` to attach structured Style A callouts, playground demo credentials (copy + quick-fill on login), SSO link buttons, shell status badges, dismissible admin banners, and batch table row actions inside React Admin without permitting raw HTML, CSS, or JS injection.
2. **Auth, Admin Users & Storefront Customers (`2` core filters + `10` async hooks):** `filter:auth/before_login`, `auth/after_login`, `auth/login_failed`, `auth/after_logout`, `user/after_create`, `user/after_update`, `user/after_delete`, `filter:customer/before_register`, `customer/after_register`, `customer/after_login`, `customer/after_update`, and `customer/after_delete`.
3. **Outbound Mail Pipeline (`1` core filter + `2` async hooks):** `filter:mail/before_send`, `mail/after_send`, and `mail/send_failed`, supporting playground mail capture/suppression even when SMTP is disabled, recipient/content overrides for non-reset messages, and strict body redaction for password-reset emails.

---

## The Problem

### Codebase Audit Findings on `main` (`c052c0ba`)

| Component | Current Implementation | Gap for Wave 1 |
| --- | --- | --- |
| Hook registry & JS dispatch | [`hooks.rs`](../../cms/crates/opendash-core/src/hooks.rs#L72-L190) (`18` `HookEvent`, `10` `HookExecutionMode`) & [`bootstrap_js.rs`](../../cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs#L106-L116) | Missing Admin UI, Auth/User/Customer, and Mail hooks; `_CORE_FILTERS` must include all 7 new filter names so `od.addFilter(...)` receives `(env)` uniformly instead of falling into the custom `(value, context, env)` branch. |
| Policy & worker log caps | [`policy.rs`](../../cms/crates/opendash-engine/src/plugin/host_ops/policy.rs) (`594 / 600` LOC), [`registration.rs`](../../cms/crates/opendash-engine/src/plugin/manager/subscriptions/registration.rs) (`724 / 730` LOC), [`runtime_exec.rs`](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_exec.rs#L425-L437) | `policy.rs` and `registration.rs` each have `6` LOC remaining; `runtime_exec.rs` and `registration.rs` only skip SQLite `plugin_logs` writes on `FilterRender \| RouteGet`, and `customer_ops.rs` / `commerce_ops.rs` / `job_ops.rs` lack allowlist guards for read-only UI/Auth/Mail modes. |
| Admin login, shell & lists | [`AuthSecurityForms.tsx`](../../cms/admin/src/features/users/AuthSecurityForms.tsx#L39-L116), [`AuthPanel.tsx`](../../cms/admin/src/shell/AuthPanel.tsx#L33-L144), [`AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx#L323-L436), [`EntryListPage.tsx`](../../cms/admin/src/features/content/EntryListPage.tsx#L1471-L1655) (`1718 / 1740`), [`EntryListMobileCards.tsx`](../../cms/admin/src/features/content/EntryListMobileCards.tsx#L1-L142) | Fixed login/shell/mobile/table markup with zero declarative slots; `App.tsx` (`858 / 868`) omits `csrfToken` prop on `<AdminShell>`; `EntryListPage` delegates provider actions to `POST /api/admin/content-types/{type_key}/entries/{id}/admin-actions/{plugin_id}/{action_id}` (`provider_action.rs#L39-L51`), which currently checks `admin_extensions.columns` only. |
| Auth, Users & Customers | [`auth.rs`](../../cms/crates/opendash-server/src/routes/auth.rs#L29-L303), [`totp_handlers.rs`](../../cms/crates/opendash-server/src/routes/auth_security/totp_handlers.rs#L80-L185), [`reset_handlers.rs`](../../cms/crates/opendash-server/src/routes/auth_security/reset_handlers.rs#L74-L245), [`users.rs`](../../cms/crates/opendash-server/src/routes/users.rs#L147-L323), [`customer_auth.rs`](../../cms/crates/opendash-server/src/routes/customer_auth.rs#L220-L510) | Zero auth/user/customer hooks; `auth_login` skips a dummy Argon2 verify on unknown users; `setup_initial_admin_with_email` returns `()`; `ConsumedResetUser` omits `role`/`email`; `auth_login` / `customer_register` hold `AdmittedMutation` before preflight checks. |
| Mail service & attempts | [`smtp/service.rs`](../../cms/crates/opendash-engine/src/smtp/service.rs#L25-L591) (`591 / 600` LOC), [`attempts.rs`](../../cms/crates/opendash-engine/src/storage/smtp/attempts.rs#L30-L60), [`lifecycle.rs`](../../cms/crates/opendash-engine/src/plugin/manager/lifecycle.rs#L58-L73,L439-L457), [`app_setup.rs`](../../cms/crates/opendash-server/src/app_setup.rs#L25-L46) | `PluginManager` constructs separate `SmtpService` instances without `HookDispatcher` or `SiteCoordinator`; `attempts.rs` and `service.rs` abort when `!settings.enabled` or transport unconfigured, blocking playground mail capture. |

---

## Goals

1. **Declarative, XSS-Free Admin & Login Slots:** Support `filter:admin/login_slot`, `filter:admin/notices`, `filter:admin/shell_slot`, and `filter:admin/row_actions` for Plugins (`manifest_schema: 4`) and Active Themes (`theme.json -> functions`) rendered via React Admin Style A primitives with strict URL, button-variant, and length sanitization.
2. **Epoch-Cached, Non-Blocking UI Endpoints:** Serve `GET /api/auth/login-slots` and `GET /api/admin/ui-slots` from dedicated bounded LRU caches (`LoginSlotCache`, `AdminUiSlotCache`) invalidated by `SiteCacheEpoch::global().current()` (bypassed in Dev Mode), execute `filter:admin/row_actions` once per visible entry batch at `GET /api/admin/content-types/{type_key}/row-actions`, and prevent all `FilterAdminUi` SQLite log writes.
3. **Hardened Auth, User & Customer Lifecycle:** Run `filter:auth/before_login` only post-password-check (with `DUMMY_AUTH_TIMING_HASH` on unknown usernames) and never in Safe Mode; emit `auth/after_login` strictly upon completed login (including post-2FA); isolate `auth/login_failed` backpressure from `MutationLease` and critical async queues; emit `user/after_*` and `customer/*` hooks without exposing credentials, hashes, TOTP secrets, or tokens.
4. **Unified, Loop-Safe Mail Hooks:** Wire `Weak<HookDispatcher>` and `Weak<SiteCoordinator>` into all `SmtpService` instances; bypass all mail hooks on `smtp_test`; redact `auth_password_reset` email bodies and forbid mutating or falsely marking them handled; permit `{ decision: "suppress", handled: true }` on unconfigured playground sites; prevent infinite loops via explicit `mail_hook_depth: u8` propagation.
5. **SDK, Diagnostics & Style A Parity:** Add `wave1_hooks` module to `opendash-plugin-sdk`, update `cms/sdk/js/opendash.d.ts`, `PLUGIN_ABI.md`, `GET /api/admin/system/diagnostics`, `cms/l10n/`, and `node --test` Admin test scripts while complying with every `loc-baseline.json` and `600`-LOC cap.

---

## Non-Goals

- **No Wave 2 / Wave 3 Hooks:** Media, taxonomy, content trash/restore, `filter:content/render_html`, `filter:nav/menu_items`, `filter:seo/{robots_txt,sitemap_entries}`, `filter:public/not_found`, 16 standard `od_hook` template slots, and extended Commerce hooks belong to Waves 2 and 3.
- **No Raw HTML/CSS/JS Injection in Admin SPA:** Rich extension views stay in `admin_extensions.admin_pages` (`iframe`) and `editor_panels` (`metabox`).
- **No SQLite Migrations:** Wave 1 adds zero SQL files.
- **No Unauthenticated DB Writes on Slot Reads:** All 3 new slot endpoints are `GET`-only with `Cache-Control: no-store` and skip `plugin_logs` SQLite inserts.

---

## Open Questions

None.

---

## Critical User Journeys (CUJs)

### CUJ-1: Playground Demo Credentials & Quick-Fill on `/admin`
- **Given** an enabled plugin subscribing to `filter:admin/login_slot`.
- **When** an unauthenticated visitor loads `/admin` (`mode = "login"`), `GuestAuthCard` fetches `GET /api/auth/login-slots?mode=login`.
- **Then** the server returns `LoginSlotItemView[]` (cached in `LoginSlotCache` when not in Dev Mode), and `<LoginExtensionSlots />` renders a Style A `AdminAlert` callout above the login form with Copy and Quick-Fill buttons (`type="button"`). Clicking Quick-Fill populates `authUsername` and `authPassword` in React state without auto-submitting; Copy buttons remain usable on `setup`/`mfa`/`forgot_password`/`reset_password`, where Quick-Fill is hidden.
- **And When** `--safe-mode` is active, `GET /api/auth/login-slots` returns `{ "items": [] }` without spawning any worker.

### CUJ-2: Admin Notices, Shell Badges & Batch Row Actions (Desktop & Mobile)
- **Given** a signed-in Admin or Editor (`totpSetupRequired === false`).
- **When** `AdminShell` mounts for `route.view`, `<AdminShellSlots />` fetches `GET /api/admin/ui-slots?view=<view>&type_key=<optional>` once; when `EntryListPage` loads visible rows `ids=10,11,12`, `<EntryRowActionsCell />` / `useEntryRowActions` makes one batch request `GET /api/admin/content-types/{type_key}/row-actions?ids=10,11,12`.
- **Then** `AdminShellSlots` displays topbar/sidebar badges (`AdminBadge`) and dismissible `AdminAlert` notices (clicking a notice action executes `runPluginAction(ownerId, actionId, { source: "admin_notice", notice_id, view }, csrfToken)` with `409 confirmation_required` support), while both `EntryListPage` desktop rows and `EntryListMobileCards` mobile cards render per-row `link` or declared `action` buttons (`POST /api/admin/content-types/{type_key}/entries/{id}/admin-actions/{plugin_id}/{action_id}` with `If-Match` CAS).

### CUJ-3: Hardened Auth Guard & 2FA-Accurate Lifecycle Hooks
- **Given** a security plugin subscribing to `filter:auth/before_login`, `auth/after_login`, and `auth/login_failed`.
- **When** an invalid login arrives, `auth_login` performs Argon2 verification (or `DUMMY_AUTH_TIMING_HASH` when username is missing) without calling `filter:auth/before_login`, and emits bounded best-effort `auth/login_failed` (`reason: "invalid_credentials"`).
- **When** password verification succeeds on a 2FA account, `filter:auth/before_login` executes before creating the TOTP challenge; `auth/after_login` (`method: "totp"`) fires only after `POST /api/auth/login/2fa` succeeds inside `complete_cookie_session_login`.
- **And When** `--safe-mode` is active, `filter:auth/before_login` is skipped so extensions never block recovery login.

### CUJ-4: Playground Mail Suppression & Password Reset Protection
- **Given** a Playground site with `smtp.enabled == false` and a plugin subscribing to `filter:mail/before_send` and `mail/after_send`.
- **When** a contact submission or order confirmation runs, `filter:mail/before_send` receives the mail metadata/preview and returns `{ "decision": "suppress", "handled": true, "reason": "playground_capture" }`.
- **Then** `SmtpService` completes delivery without failing on disabled/unconfigured SMTP (`finish_attempt(..., "sent", None)` for contact submissions) and emits `mail/after_send` (`suppressed: true`, truncated preview `text`/`html`), allowing the plugin to store the captured email asynchronously in KV/DB under `AsyncPostCommit`.
- **And When** `auth_password_reset_request` sends a reset email (`MailCategory::AuthPasswordReset`), `filter:mail/before_send` and `mail/after_send`/`mail/send_failed` receive `body_redacted: true`, `text: null`, `html: null`, and host rejects `handled: true` or any content/recipient override, failing open to unmodified delivery on invalid outputs.

---

## Technical Plan (Architecture)

### Architecture Overview

```mermaid
flowchart TB
    subgraph Core["opendash-core (Pure Rust)"]
        H1["hooks.rs: +19 HookEvent + ALL + 3 HookExecutionMode"]
        A1["admin_ui_slots.rs: Declarative UI, Auth, Mail DTOs + URL/Bounds Validators"]
    end

    subgraph Engine["opendash-engine"]
        C1["cache.rs: LoginSlotCache + AdminUiSlotCache (SiteCacheEpoch)"]
        P1["host_ops/{wave1_policy,policy,kv_ops,content_ops,crypto_ops,customer_ops,commerce_ops,job_ops}.rs"]
        JS1["bootstrap_js.rs (_CORE_FILTERS) + runtime_exec.rs + subscriptions/{registration,wave1_queries}.rs"]
        D1["hooks/types/{dispatch_admin_slots,dispatch_auth_mail}.rs + async_queue.rs"]
        M1["smtp/{mod,mail_hooks,service}.rs + storage/smtp/attempts.rs"]
    end

    subgraph Server["opendash-server"]
        R1["routes/admin_slots.rs (merged in routes/mod.rs -> 0 lines in app.rs)"]
        R2["routes/{auth,users,customer_auth}.rs + auth_security/{totp_handlers,reset_handlers}.rs"]
        R3["routes/entries/provider_action.rs + operations/diagnostics.rs"]
    end

    subgraph Admin["cms/admin/src (React Style A)"]
        U1["LoginExtensionSlots.tsx + AuthSecurityForms.tsx + AuthPanel.tsx"]
        U2["AdminShellSlots.tsx + AdminShell.tsx (+ props in App.tsx)"]
        U3["EntryRowActionsCell.tsx + EntryListPage.tsx + EntryListMobileCards.tsx"]
    end

    Core --> Engine --> Server --> Admin
```

### 1. Core Hook Events, Execution Modes & Policy Matrix (`opendash-core`, `opendash-engine`)

#### 1.1 New `HookEvent` Variants & `HookEvent::ALL` (`cms/crates/opendash-core/src/hooks.rs`)

| Variant | Wire Name (`as_str`) | Kind | `is_filter()` | `is_async_hook()` | Allowed Owners |
| --- | --- | --- | --- | --- | --- |
| `FilterAdminLoginSlot` | `filter:admin/login_slot` | Core Filter | `true` | `false` | Plugin, Theme |
| `FilterAdminNotices` | `filter:admin/notices` | Core Filter | `true` | `false` | Plugin, Theme |
| `FilterAdminShellSlot` | `filter:admin/shell_slot` | Core Filter | `true` | `false` | Plugin, Theme |
| `FilterAdminRowActions` | `filter:admin/row_actions` | Core Filter | `true` | `false` | Plugin, Theme |
| `FilterAuthBeforeLogin` | `filter:auth/before_login` | Core Filter | `true` | `false` | Plugin, Theme |
| `FilterCustomerBeforeRegister` | `filter:customer/before_register` | Core Filter | `true` | `false` | Plugin, Theme |
| `FilterMailBeforeSend` | `filter:mail/before_send` | Core Filter | `true` | `false` | Plugin, Theme |
| `AuthAfterLogin` | `auth/after_login` | Async Hook | `false` | `true` | Plugin, Theme |
| `AuthLoginFailed` | `auth/login_failed` | Async Hook | `false` | `true` | Plugin, Theme |
| `AuthAfterLogout` | `auth/after_logout` | Async Hook | `false` | `true` | Plugin, Theme |
| `UserAfterCreate` | `user/after_create` | Async Hook | `false` | `true` | Plugin, Theme |
| `UserAfterUpdate` | `user/after_update` | Async Hook | `false` | `true` | Plugin, Theme |
| `UserAfterDelete` | `user/after_delete` | Async Hook | `false` | `true` | Plugin, Theme |
| `CustomerAfterRegister` | `customer/after_register` | Async Hook | `false` | `true` | Plugin, Theme |
| `CustomerAfterLogin` | `customer/after_login` | Async Hook | `false` | `true` | Plugin, Theme |
| `CustomerAfterUpdate` | `customer/after_update` | Async Hook | `false` | `true` | Plugin, Theme |
| `CustomerAfterDelete` | `customer/after_delete` | Async Hook | `false` | `true` | Plugin, Theme |
| `MailAfterSend` | `mail/after_send` | Async Hook | `false` | `true` | Plugin, Theme |
| `MailSendFailed` | `mail/send_failed` | Async Hook | `false` | `true` | Plugin, Theme |

- Expose `pub const ALL: &'static [HookEvent]` on `HookEvent` covering all `37` variants (`18` existing + `19` new) so `diagnostics.rs` iterates exhaustively without duplication.
- **Manifest Version Gate (`permissions_validate.rs`, `routes_actions.rs`, `theme/enqueue.rs`, `theme/manifest.rs`):**
  - Keep existing unconditional `manifest_schema == 4 && min_host_version.is_some()` check in `permissions_validate.rs`. Plugins subscribing to any Wave 1 hook/filter require `min_host_version >= "0.7.1"` (checked via `host_satisfies_min_version(min_ver, "0.7.1")` like `uses_lifecycle_v011`).
  - `ThemeManifest::to_runtime_manifest` (`theme/enqueue.rs#L258`) promotes `manifest_schema: 4` whenever `hooks`/`filters` subscribe to Wave 1 events (and `ThemeFunctionsSpec::validate` allows Wave 1 hooks/filters cleanly, enforcing `min_host_version >= "0.7.1"` when `min_host_version` is specified).
- **RBAC Helper (`routes_actions.rs`):** Add `PluginManifest::action_allowed_for_role(&self, action_id: &str, role: crate::content::FieldRole) -> Option<&PluginActionDeclaration>` checking `self.actions.iter().find(|a| a.id == action_id && (role == FieldRole::Admin || a.required_role == "editor"))` (avoiding lexicographical `String` comparison bugs).
- **JS Runtime Sync (`bootstrap_js.rs`):** Add all 7 new filter names to `_CORE_FILTERS` in `OD_BOOTSTRAP_JS`.

#### 1.2 New `HookExecutionMode` Variants & `HostPolicy` Allowlist Matrix (`wave1_policy.rs`)

Because `policy.rs` (`594 / 600` LOC) and `registration.rs` (`724 / 730` LOC) are within 6 lines of `check-standards.py` LOC limits, Wave 1 policy rules live in `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs`, and `owner_batch_content_filter_subscriptions` + `cached_healthy_plugin_manifest` live in `cms/crates/opendash-engine/src/plugin/manager/subscriptions/wave1_queries.rs`.

| `HookExecutionMode` | Semaphore & Principals | Quotas & Budgets | Strict Op Allowlist | Explicitly Blocked Ops |
| --- | --- | --- | --- | --- |
| `FilterAdminUi` | `public_render_semaphore` (`Public` for `login_slot`); `admin_semaphore` (`Admin`/`Editor` for `ui-slots`, `row_actions`) | `128` host calls · `800ms`/call · `1500ms`/phase · max `8` subscribers · `staged_logs` & DB log writes skipped (no SQLite writer on reads) | `kv_get`, `kv_list` (clamp `1..=50`), `content_get`, `content_list`, `taxonomy_list`, `media_get`, `site_options_get`, `plugin_settings_get`, `db_query`, `l10n_translate*`, non-Argon2 `crypto_*` | `plugin_secret_get`, `http_request`, `mail_send`, `crypto_hash_password`, `crypto_verify_password`, `customer_*`, `commerce_*`, `job_*`, `template_render`, `custom_hook_*`, all KV/DB/Content/Media/Taxonomy writes |
| `FilterAuthGuard` | `background_public_semaphore` (`filter:auth/before_login` principal `Admin`/`Editor`; `filter:customer/before_register` principal `Public`) | `512` host calls · `1` `http_request` · `800ms`/call · `1500ms`/phase · max `4` subscribers · `staged_logs` & DB log writes skipped (no un-leased SQLite writer) | `kv_get`, `plugin_settings_get`, `plugin_secret_get`, `site_options_get`, `db_query`, `customer_get`, `customer_list`, `l10n_translate*`, non-Argon2 `crypto_*`, `http_request` (`<= 1`) | `crypto_hash_password`, `crypto_verify_password`, `customer_verify_password`, `customer_create`, `customer_update`, `commerce_*`, `job_*`, `mail_send`, `template_render`, `custom_hook_*`, all KV/DB/Content/Media/Taxonomy writes |
| `FilterMailBeforeSend` | `background_public_semaphore` / `admin_semaphore` (`System` or caller principal) | `512` host calls · `2` `http_request` · `3s`/phase · max `4` subscribers · `staged_logs` & DB log writes skipped | `kv_get`, `plugin_settings_get`, `plugin_secret_get`, `site_options_get`, `db_query`, `l10n_translate*`, non-Argon2 `crypto_*`, `http_request` (`<= 2`) | `mail_send`, `crypto_hash_password`, `crypto_verify_password`, `customer_*`, `commerce_*`, `job_*`, `template_render`, `custom_hook_*`, all KV/DB/Content/Media/Taxonomy writes |

- Update `policy.rs` `KvList`, `PluginSecretGet`, and `HttpRequest` branches by delegating directly to `wave1_policy` helpers (keeping `policy.rs <= 600` LOC).
- Update `runtime_exec.rs#L425` (`HookExecutionMode::FilterAdminUi | FilterAuthGuard | FilterMailBeforeSend | FilterRender | RouteGet` skips `staged_logs` DB flush) and `registration.rs` / `custom_hooks.rs` (same 5 modes skip `record_*_execution_result` SQLite log inserts so slot reads and pre-`admit_mutation` filters never take an un-leased SQLite write lock). Errors/timeouts in `FilterAuthGuard` and `FilterMailBeforeSend` emit `eprintln!` diagnostics (or record via `record_owner_hook_failure` only when holding a `MutationLease`).
- Update `customer_ops.rs`, `commerce_ops.rs`, `job_ops.rs`, `crypto_ops.rs`, `kv_ops.rs`, `content_ops.rs`, `template_ops.rs`, `custom_hook_ops.rs` to invoke `wave1_policy::check_mode_op_allowed` cleanly.
- **JS `null` Coercion:** All 7 new filter dispatchers treat `Value::Null` (from JS handlers returning `undefined` or omitting a return) as no-op (`[]` for Admin UI slots, `{ decision: "allow" }` for Auth/Customer/Mail guards), matching `filter:content/prepare_save`.

---

### 2. Declarative Admin & Login UI Contracts (`cms/crates/opendash-core/src/admin_ui_slots.rs`)

#### 2.1 Safe URL & Text Sanitization (`validate_safe_admin_slot_url`)
- Reject empty, control characters (`\r`, `\n`, `\0`, tabs), backslashes (`\`), or strings `> 2048` chars.
- **`allow_hash = false` (`filter:admin/login_slot`):** Allow only same-origin paths starting with `/` (rejecting `//`) OR `https://` URLs parsed via `url::Url::parse` with non-empty host and empty `username()`/`password().is_none()`. External `https://` targets on `link_button` / `callout.link` expose `external_host` in the API response so UI renders the destination domain badge + `rel="noopener noreferrer"`.
- **`allow_hash = true` (`filter:admin/notices`, `filter:admin/shell_slot`, `filter:admin/row_actions`):** Restrict strictly to same-origin relative paths `/` (without `//`) OR internal Admin hash routes `#/...` (matching `safeAdminProviderLink` in `AdminContributionRenderer.tsx#L22-L33`). External URLs are rejected so zero-network plugins cannot exfiltrate internal Admin paths or entry slugs via link clicks. For `href_template`, `{id}` and `{slug}` values are percent-encoded before substituting and running `validate_safe_admin_slot_url(..., true)`.
- Reject `http://`, `javascript:`, `data:`, `vbscript:`, `file:`, `blob:`, `//`.

#### 2.2 `filter:admin/login_slot` (`GET /api/auth/login-slots`)
- **Query Params:** `mode`: `"login" | "setup" | "forgot_password" | "reset_password" | "mfa"` (validated strict 5-value enum, default `"login"`; `400 Bad Request` on invalid mode).
- **Locale Resolution:** Resolved server-side via `storage::settings::get_cms_locale_in_conn` (never trusting arbitrary client `?locale=` strings to avoid cache key thrashing).
- **Input Payload (`ExecutionPrincipal::Public`):**
  ```json
  {
    "mode": "login",
    "locale": "vi",
    "setup_required": false,
    "password_reset_available": true,
    "site": { "title": "My Site", "tagline": "..." }
  }
  ```
- **Extension Output (`Vec<AdminLoginSlotItem>`, `<= 4` items/owner, `<= 8` total):**
  - `callout`: `{ kind: "callout", position: "before_form"|"after_form"|"footer" (default "before_form"), tone: "info"|"success"|"warning"|"error" (default "info"), title? (<=120), message? (<=500), credentials: [{ label (<=64), username (<=64), password? (<=128), role_badge? (<=32), allow_copy: bool (default true), allow_quick_fill: bool (default true) }] (<=4), facts: [{ label (<=64), value (<=160), copyable: bool (default false) }] (<=6), link?: { label (<=80), href } }`
  - `link_button`: `{ kind: "link_button", position (default "after_form"), label (<=80), href, variant: "secondary"|"ghost" (default "secondary") }` *(Note: `inside_form` is forbidden and `"primary"` variant is rejected with a warning so extensions cannot inject inside `<form id="guest-panel">` or spoof the Sign In CTA).*
  - `text`: `{ kind: "text", position (default "footer"), text (<=300) }`
- **HTTP Response (`LoginSlotsResponse`):**
  ```json
  {
    "items": [
      {
        "owner_kind": "plugin",
        "owner_id": "playground-helper",
        "external_host": null,
        "kind": "callout",
        "position": "before_form",
        "tone": "info",
        "title": "Playground Demo Access",
        "message": "Site resets hourly.",
        "credentials": [
          { "label": "Admin Demo", "username": "demo_admin", "password": "DemoPassword123!", "role_badge": "Admin", "allow_copy": true, "allow_quick_fill": true }
        ],
        "facts": [],
        "link": null
      }
    ]
  }
  ```
- Returns `{ "items": [] }` immediately when `state.recovery.is_safe_mode()` is `true`.

#### 2.3 `filter:admin/notices` & `filter:admin/shell_slot` (`GET /api/admin/ui-slots`)
- **Auth Guard:** `require_session(&headers, &state.db).await?`. Returns `{ "notices": [], "shell_slots": [] }` when `session.mfa_setup_only` is `true` or `state.recovery.is_safe_mode()` is `true`.
- **Query Params:** `view`: validated against canonical `AdminView` allowlist (`dashboard`, `posts`, `pages`, `cpt`, `media`, `contact`, `taxonomy`, `themes`, `patterns`, `commerce`, `plugins`, `users`, `profile`, `tools`, `system`, `content-structure`, `options-page`, `plugin-page`, `settings`); optional `type_key`: validated `valid_content_type_key` existing in `content_registry` (`400 Bad Request` otherwise).
- **Input Payload (`ExecutionPrincipal` = `Admin` or `Editor`):**
  `{ "view": "posts", "type_key": "post", "role": "admin", "locale": "vi" }`.
- **Notice Schema (`AdminNoticeItem` -> serialized `AdminNoticeView`, `<= 4`/owner, `<= 8` total):**
  - `{ id (snake_key <=64), tone ("info"|"success"|"warning"|"error" -> AdminAlert), title? (<=120), message (<=500), views?: string[] (None matches all; Some([]) rejected; Some(list) filtered server-side to require "*" or view), dismissible: bool (default true), link?: { label (<=80), href (allow_hash: true) }, action_id?, action_label? (<=60) }`.
  - Serialized `AdminNoticeView` adds `owner_kind: "plugin"|"theme"` and `owner_id: string`.
  - `action_id` is authorized only for `Plugin` owners declaring `manifest.action_allowed_for_role(action_id, actor_role).is_some()`; otherwise `action_id` and `action_label` are stripped by the host.
- **Shell Slot Schema (`AdminShellSlotItem` -> serialized `AdminShellSlotView`, `<= 2`/owner, `<= 4` total):**
  - `{ id (optional snake_key <=64; defaults to index-based "{idx}"), position ("topbar_start"|"topbar_end"|"sidebar_footer"), tone ("neutral"|"success"|"warning"|"danger" -> AdminBadge), label (<=48), tooltip? (<=200), href?: string (allow_hash: true) }`.
  - Serialized `AdminShellSlotView` adds `owner_kind` and `owner_id`.

#### 2.4 `filter:admin/row_actions` (`GET /api/admin/content-types/{type_key}/row-actions`)
- **Auth Guard:** `require_session(&headers, &state.db).await?` (returns `{ "items_by_entry_id": {} }` in Safe Mode or `mfa_setup_only`).
- **Query Params:** `locale?`, `ids`: required comma-separated list of `1..=100` positive `i64` entry IDs (`400 Bad Request` on missing/empty/non-numeric/`> 100` IDs).
- **Storage Query (`storage::admin_extensions::load_entry_row_action_summaries`):** Queries `content_entries` (`WHERE type_key = ? AND trashed_at IS NULL AND id IN (...)`) returning `Vec<EntryRowActionSummary>` (`{ id, slug, status, version }`).
- **Input Payload Sent Once Per Batch to Each Authorized Subscriber:**
  Only healthy (`last_error IS NULL` for DB plugins) owners subscribing to `filter:admin/row_actions` AND passing `manifest.can_read_content_type(&type_key)` are invoked once per batch with:
  ```json
  {
    "type_key": "post",
    "locale": "vi",
    "role": "admin",
    "entries": [
      { "id": 10, "slug": "hello-world", "status": "published", "version": 3 }
    ]
  }
  ```
- **Extension Output (`Vec<AdminRowActionDecl>`, `<= 4` templates/owner) -> Resolved Host Response (`items_by_entry_id`):**
  - Extension output item: `{ id (snake_key <=64), label (<=40), kind ("action"|"link"), action_id?, href_template? (supports "{id}" and "{slug}"), tone ("accent"|"muted"|"danger", default "accent" -> AdminLinkButton), confirm_message? (<=240), applies_to_ids?: i64[], when_status?: ("draft"|"published")[] }`.
  - Host constructs `items_by_entry_id: BTreeMap<i64, Vec<AdminRowActionView>>` (`<= 8` items/entry), filtering by `applies_to_ids` / `when_status`, percent-encoding `{id}`/`{slug}` in `href_template` and validating via `validate_safe_admin_slot_url(..., true)` into resolved `href: Option<String>`, and attaching `owner_kind`, `owner_id`, and `entry_version` (`kind: "action"` permitted only for `Plugin` owners whose `action_allowed_for_role` succeeds and whose action includes `"content_read"` capability).
- **Execution Authorization (`routes/entries/provider_action.rs`):**
  `POST /api/admin/content-types/{type_key}/entries/{id}/admin-actions/{plugin_id}/{action_id}` authorizes an action if EITHER:
  1. `admin_extensions::effective_list` contains a matching plugin column, OR
  2. `type_key` is active in `content_registry`, plugin `plugin_id` is enabled and healthy (`last_error IS NULL`), `manifest.has_core_filter(HookEvent::FilterAdminRowActions)`, `manifest.can_read_content_type(&type_key)`, `manifest.action_allowed_for_role(&action_id, role)` succeeds with `"content_read"` capability, AND invoking `filter:admin/row_actions` for that single `[record]` confirms `plugin_id` emits `action_id` for `id`. (Prevents invoking arbitrary unrelated plugin actions via row-action endpoints.)

#### 2.5 Dual Bounded Caches (`LoginSlotCache` & `AdminUiSlotCache` in `cms/crates/opendash-engine/src/cache.rs`)
- Define `AdminSlotCaches` holding two separate bounded LRU caches (`max_entries = 128`, `max_entry_bytes = 64 * 1024` each) on `AppState` (`pub admin_ui_slot_cache: Arc<AdminSlotCaches>`), preventing unauthenticated `/api/auth/login-slots` permutations from evicting authenticated `/api/admin/ui-slots` entries.
- **Cache Keys (both include `site_data_epoch = SiteCacheEpoch::global().current()`):**
  - `LoginSlotCache`: `(mode, server_locale, setup_required, password_reset_available, origin_host, site_data_epoch)`.
  - `AdminUiSlotCache`: `(view, validated_type_key, server_locale, role, site_data_epoch)`.
- **`SiteCacheEpoch` Bumps & Dev-Mode Bypass:**
  - Bypass both caches completely when `crate::dev_mode::DevOverlayConfig::global().is_some()`.
  - Clear both caches in `system_cache_clear` (`routes/operations/diagnostics.rs#L117-L141`).
  - Call `SiteCacheEpoch::global().bump()` in `setup_initial_admin_with_email` (`storage/auth.rs`), `put_smtp_settings_cas` (`storage/smtp/`), and `od.db.exec`/`db_batch` commits (`storage/plugin_db/`).
- **`filter:admin/row_actions` Caching:** Uncached per visible entry batch (each request queries live `version`/`status` and invokes subscribed owners once per page).

---

### 3. Auth, User & Storefront Customer Lifecycle (`Domain 3`)

#### 3.1 Security, Timing & Backpressure Rules
- **Absolute Secret Exclusion:** Payloads omit `password`, `password_hash`, `totp_secret`, `recovery_codes`, `challenge_token`, `reset_token`, `session_token`, `token_hash`, and `csrf_token`.
- **Safe Mode Escape Hatch:** `filter:auth/before_login` is skipped whenever `state.recovery.is_safe_mode()` is `true`.
- **Dummy Timing Guard (`routes/auth.rs`):** Add `DUMMY_AUTH_TIMING_HASH: LazyLock<String>` and verify against it when `find_user_for_login` returns `None`, eliminating the 1ms vs 100ms username-enumeration oracle.
- **Post-Preflight `MutationLease` Acquisition:** In `auth_login` and `customer_register`, replace the eager `AdmittedMutation` route extractor with explicit `state.coordinator.admit_mutation()` acquired **after** rate-limit, origin, password/input validation, and `FilterAuthGuard` (`filter:auth/before_login` / `filter:customer/before_register`) pass, preventing unauthenticated external HTTP filter calls from retaining SQLite writer leases (`check-standards.py` already exempts `auth_login` and `customer_register` under `BOOTSTRAP` / `CUSTOMER_BOOTSTRAP`).
- **Non-Starving `auth/login_failed` Telemetry:** Give `AsyncHookJob.lease` type `Option<crate::operations::MutationLease>` (`None` only for unauthenticated `AuthLoginFailed`; `Some(lease)` for all DB-backed post-commit hooks) and cap pending `AuthLoginFailed` items in `AsyncHookQueue` (`max 8` in-flight failed-login events using a separate atomic counter) so brute-force traffic never blocks `SiteCoordinator` maintenance drain and never drops `content/*`, `user/*`, `customer/*`, or `mail/*` jobs.
- **Non-Leased Telemetry Guard on Failed Logins (`routes/auth.rs`):** Failed `record_auth_activity` calls in `auth_login` (`None` / wrong password / rejected by filter) and `auth_login_2fa` acquire a best-effort non-blocking `state.coordinator.try_admit_mutation()` (dropping the activity insert if maintenance is active) so no SQLite write runs without a `MutationLease`.
- **Fail-Open Filter Semantics:** Plugin errors, timeouts (`1500ms`), concurrency limits, or invalid JSON in `filter:auth/before_login` or `filter:customer/before_register` log via `eprintln!` (no un-leased SQLite write) and fail open (`Allow`). Only an explicit `{ "decision": "reject", "code"?: string, "message"?: string }` returns HTTP `403` (`filter:auth/before_login`) or HTTP `422` (`filter:customer/before_register`) using sanitized `ApiError`.

#### 3.2 Exact Dispatch Points & Schemas

| Event | Dispatch Site | Timing / Guard | Canonical Payload (`Option` fields serialized as JSON `null` when absent) |
| --- | --- | --- | --- |
| `filter:auth/before_login` | `routes/auth.rs::auth_login` | Post-`AuthRateLimiter` + post-Argon2 password verify, pre-`admit_mutation`, skipped in Safe Mode. Output: `{ "decision": "allow" }` or `{ "decision": "reject", "code"?: <=64, "message"?: <=256 }`. On reject, skips `rate_limiter.clear_key` and emits `auth/login_failed`. | `{ user_id, username, role, totp_enabled, ip_address: string\|null, user_agent: string\|null }` |
| `auth/after_login` | `routes/auth.rs::complete_cookie_session_login` | Post session DB insert (accepts `method: "password" \| "totp"` and `MutationLease`), covering password logins and completed 2FA logins (`auth_login_2fa`). | `{ user_id, username, role, totp_enabled, totp_setup_required, method, ip_address: string\|null, user_agent: string\|null }` |
| `auth/login_failed` | `routes/auth.rs::auth_login` & `totp_handlers.rs::auth_login_2fa` | Best-effort bounded queue (`lease: None`). For `auth_login_2fa`: `totp_challenges::verify_and_consume_login_challenge` captures and returns `Option<String>` challenged `username` inside its failure path (including attempt #5 deletion), or `null` if challenge token unknown/malformed. | `{ username_attempted: string\|null, reason: "invalid_credentials" \| "rejected_by_filter" \| "invalid_2fa", ip_address: string\|null, user_agent: string\|null }` |
| `auth/after_logout` | `routes/auth.rs::auth_logout` | Post `auth::delete_session` commit (cookie sessions only; bearer tokens return `204`). | `{ user_id, username, role }` |
| `user/after_create` | `routes/users.rs::user_create` & `routes/auth.rs::auth_setup` | Post-commit (`setup_initial_admin_with_email` updated to return `ApiResult<i64>` `user_id`; `actor_user_id: null` on initial setup). | `{ user_id, username, role, email: string\|null, actor_user_id: number\|null }` |
| `user/after_update` | `routes/users.rs::{user_patch,user_reset_password,profile_put}` & `reset_handlers.rs::auth_password_reset_confirm` | Post-commit; storage returns changed `updated_fields` (`["username"\|"role"\|"email"\|"password"]`) and skips hook if empty; `ConsumedResetUser` expanded with `role`, `email`. | `{ user_id, username, role, email: string\|null, updated_fields: string[], actor_user_id: number\|null }` |
| `user/after_delete` | `routes/users.rs::user_delete` | Post-commit deletion. | `{ user_id, actor_user_id }` |
| `filter:customer/before_register` | `routes/customer_auth.rs::customer_register` | After origin, rate-limit, email, password, `display_name`, and `meta` validation, pre-Argon2 hash & pre-`admit_mutation`. Output: `{ "decision": "allow" }` or `{ "decision": "reject", "code"?, "message"? }` (`422`). | `{ email, display_name, meta: object\|null, ip_address: string\|null }` |
| `customer/after_register` | `routes/customer_auth.rs::customer_register` | Post-commit customer creation + session issuance. | `{ customer_id, email, display_name, status, email_verified, meta }` |
| `customer/after_login` | `routes/customer_auth.rs::customer_login` | Post-password verify + session issuance. | `{ customer_id, email, display_name, ip_address: string\|null }` |
| `customer/after_update` | `routes/customer_auth.rs::{customer_patch_me,customer_admin_patch}` | Post-commit profile, status, or password update. | `{ customer_id, email, display_name, status, email_verified, password_changed: bool, actor_kind: "customer"\|"admin" }` |
| `customer/after_delete` | `routes/customer_auth.rs::customer_admin_delete` | Captures `actor` from `require_admin_with_csrf`; post-commit delete. | `{ customer_id, actor_user_id }` |

---

### 4. Outbound Mail Pipeline (`Domain 6A` — `smtp/mail_hooks.rs`)

#### 4.1 Unified `SmtpService` Dispatcher & Coordinator Wiring
- Store `dispatcher: Arc<OnceLock<Weak<HookDispatcher>>>` and `coordinator: Arc<OnceLock<Weak<SiteCoordinator>>>` inside `SmtpService`, initialized across all 4 constructors (`new`, `with_recovery_state`, `with_sender`, `with_sender_and_recovery`).
- Add `attach_dispatcher(&self, dispatcher: &Arc<HookDispatcher>)` and `attach_coordinator(&self, coordinator: &Arc<SiteCoordinator>)`.
- Expose `attach_smtp_dispatcher` & `attach_smtp_coordinator` on `PluginRuntime` (`runtime_lifecycle.rs`):
  - `PluginRuntime::with_smtp_service` (`runtime_lifecycle.rs#L13-L16`) automatically propagates `self.coordinator` and `self.hook_dispatcher` (when present) onto the incoming `SmtpService`, so calling `PluginManager::with_recovery_state` (`lifecycle.rs#L434-L450`) or `PluginManager::with_smtp_service` after `with_media_services` never discards `coordinator` or `dispatcher`.
  - `PluginManager::attach_dispatcher` (`subscriptions/custom_hooks.rs`) propagates `&Arc<HookDispatcher>` into `self.runtime`'s `SmtpService`.
  - `PluginManager::with_media_services` (`lifecycle.rs`) propagates `&Arc<SiteCoordinator>` into `self.runtime`'s `SmtpService`.
  - `app_setup::build_contact_delivery_services(state)` calls `smtp_service.attach_dispatcher(&state.hooks)` and `smtp_service.attach_coordinator(&state.coordinator)`.

#### 4.2 `MailCategory` & Policy Matrix

| `MailCategory` | Wire Value | Trigger Sites | `filter:mail/before_send` & Async Hooks | `body_redacted` | Allowed Overrides & `suppress` Semantics |
| --- | --- | --- | --- | --- | --- |
| `SmtpTest` | `"smtp_test"` | `send_test_email_to` | **Bypassed** (skips `before_send`, `after_send`, `send_failed`) | N/A | Tests real Admin SMTP transport directly. |
| `AuthPasswordReset` | `"auth_password_reset"` | `reset_handlers.rs` (`send_transactional_email_with_category`) | **Yes** | **`true`** (`text: null`, `html: null`) | Only `{ decision: "allow" }` or `{ decision: "suppress", reason? }`. Host rejects `handled: true` and any `to`/`reply_to`/`subject`/`text`/`html` edits (fail-open to unmodified `Allow` + error log without token). |
| `ContactNotification` | `"contact_notification"` | `opendash_engine::contact::submit` -> `storage::contact::record_submission_in_tx` -> `attempts.rs` (`'pending'` when `settings.enabled \|\| hooks.has_core_filter_subscribers(FilterMailBeforeSend).await`) -> `execute_claimed_attempt` | **Yes** | `false` | `to?`, `reply_to?`, `subject?`, `text?`, `html?`, or `{ decision: "suppress", handled?: bool (default false), reason? }`. |
| `CommerceOrder` | `"commerce_order"` | `spawn_commerce_order_email` -> `mail_hooks::send_commerce_order_email` (enters when `settings.enabled \|\| hooks.has_core_filter_subscribers(FilterMailBeforeSend).await`) | **Yes** | `false` | Same as `ContactNotification` (`order_id: Some(job.order_id)`). |
| `PluginMail` | `"plugin_mail"` | `mail_ops::execute_plugin_mail_send` & default `send_transactional_email` | **Yes** | `false` | Same as `ContactNotification`. |

#### 4.3 `filter:mail/before_send` Input/Output Schemas & Explicit `mail_hook_depth` Anti-Recursion Guard
- **Anti-Recursion Guard:** Propagate `mail_hook_depth: u8` end-to-end across every execution and IPC hop: `AsyncHookJob` (`hooks/types/definitions.rs`, `content_hooks.rs` passing `1` for `MailAfterSend | MailSendFailed`) -> `PluginManager::run_owner_dispatch` (`manager/runtime_exec.rs`) -> `RuntimeExecExtras` (`store_limits/types.rs`) -> `WorkerExecParams` (`store_limits/runtime_exec.rs`, `worker_pool.rs`) -> `HostReadExtras` (`store_limits/types.rs`, `worker_pool.rs`) -> `HostReadRequest::MailSend` handled directly inside `host_read_ext.rs` (plus `HostContext::mail_hook_depth` in `host_ops/types.rs` for direct in-process `mail_ops::handle_mail_send`) -> `SmtpService`. Whenever `mail_hook_depth >= 1`, `SmtpService` bypasses `filter:mail/before_send` and skips `mail/after_send` / `mail/send_failed` emission.
- **Filter Input Payload:**
  ```json
  {
    "category": "contact_notification",
    "provider": "smtp",
    "from": "noreply@example.com",
    "to": "owner@example.com",
    "reply_to": null,
    "subject": "OpenDash contact #12",
    "text": "...",
    "html": null,
    "body_redacted": false,
    "submission_id": 12,
    "order_id": null,
    "plugin_id": null
  }
  ```
- **Filter Output Decision (`MailBeforeSendDecision`):**
  - `Allow`: `{ "decision": "allow", "to"?: string, "reply_to"?: string, "subject"?: string, "text"?: string, "html"?: string }` (overrides ignored on `AuthPasswordReset`; validated via `validate_mailbox` and byte/length limits on other categories; multiple subscribers chain valid overrides sequentially; plugin errors/timeouts fail open to current payload).
  - `Suppress`: `{ "decision": "suppress", "handled"?: bool, "reason"?: string }` (`handled` defaults to `false`; short-circuits subsequent subscribers).
- **Pre-Transport Hook Execution & Async Outcomes:**
  1. Engine Safe Mode check returns `ApiError::service_unavailable(...)` (mapped to HTTP `503` in `opendash-server`) without invoking hooks.
  2. For non-`SmtpTest` categories with `mail_hook_depth == 0`, build the candidate message first (using `settings.from_address` if valid or `None` when unconfigured) **before** validating `settings.enabled` or calling `build_attempt_transport`.
  3. If decision is `Suppress`:
     - `handled == true` (forbidden for `AuthPasswordReset`): return `Ok(())` (for `execute_claimed_attempt`, `finish_attempt(..., "sent", None)` on `contact_notification_attempts.state`), and enqueue `mail/after_send` `{ category, provider: "suppressed_handled", to, subject, suppressed: true, reason: string|null, body_redacted: bool, text: string|null, html: string|null }` (with `text`/`html` clamped `<= 4 KiB` / `8 KiB` for non-reset categories so playground plugins capture previews in `mail/after_send`).
     - `handled == false`: return `ApiError` (`finish_attempt(..., "failed", Some("suppressed_by_filter"))` for contacts) and enqueue `mail/send_failed` `{ category, provider: "suppressed", to, subject, diagnostic_code: "suppressed_by_filter", error: sanitized_reason }`.
  4. If decision is `Allow`: enforce `require_enabled => settings.enabled`, validate `from_address` + `build_attempt_transport`, send via `self.sender.send_mail`, and emit `mail/after_send` (`suppressed: false`) or `mail/send_failed` (`{ category, provider, to, subject, diagnostic_code: string|null, error: string }`, omitting all credentials, reset URLs, and mail bodies).

---

## Alternatives Considered

| Alternative | Why Rejected |
| --- | --- |
| **Allow raw HTML/JS fragments in Admin Login & Notices** | Breaks [`ADMIN_UI_STYLE_A.md`](../contracts/ADMIN_UI_STYLE_A.md) and introduces XSS inside Admin authentication & session UI. |
| **Invoke `filter:admin/row_actions` per individual entry row** | Multiplies worker IPC spawns (`20–100` calls per table load); batching visible entry IDs reduces IPC invocations from `N` to `1` per subscriber per page load. |
| **Use `tokio::task_local!` for `IN_MAIL_HOOK` recursion protection** | Fails across `AsyncHookQueue` mpsc channels and `PluginRuntime` OS worker threads, risking infinite mail amplification loops. |
| **Pass reset email body into `filter:mail/before_send` or allow `handled: true` on resets** | Leaks single-use admin reset tokens (`?token=...`) to plugins or silently drops password resets. |

---

## Non-Functional Requirements

- **LOC & Architecture Compliance:**
  - `cms/crates/opendash-server/src/app.rs` (`869 / 873` LOC): **0 lines added** (`admin_slots::router()` merges into `routes/mod.rs::merged_extension_routers()`).
  - `cms/admin/src/App.tsx` (`858 / 868` LOC): **0 lines added** (add `csrfToken={csrfToken}`, `siteInstanceId={siteInstanceId}`, and `onApiError={handleApiError}` onto existing `<AdminShell ... />` prop line `#L610`).
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_core.rs` (`799 / 828` LOC): **0 lines added** (use new `dispatch_admin_slots.rs` and `dispatch_auth_mail.rs`).
  - `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs` (`594 / 600` LOC): delegates `KvList`, `PluginSecretGet`, `HttpRequest`, and `MAX_RENDER_HOST_CALLS` directly to `wave1_policy.rs` (`<= 200` LOC).
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/registration.rs` (`724 / 730` LOC): only 2-line `FilterAdminUi` DB log-suppression updates; new queries live in `wave1_queries.rs`.
  - `cms/admin/src/features/content/EntryListPage.tsx` (`1718 / 1740` LOC): `useEntryRowActions` and row-action rendering live in `EntryRowActionsCell.tsx` so `EntryListPage.tsx` remains below its `1740` LOC ratchet in `loc-baseline.json`.
  - `cms/crates/opendash-engine/src/smtp/service.rs` (`591 / 600` LOC): hook orchestration lives in `smtp/mail_hooks.rs` so both files stay `< 580` LOC.
  - Every new `.rs`, `.ts`, `.tsx`, `.mjs` file stays strictly `<= 600` LOC.
- **Style A & i18n Compliance:** All new Admin components avoid `rounded-xl border` nested containers in `features/extensions/` (`check_admin_style_a.py`) and strictly use `AdminAlert`, `AdminSubPanel`, `AdminBadge`, `AdminButton`, `AdminLinkButton`, `useAdminConfirm()`, `zinc-*` + `od-accent` tokens, `__() / _x()`, and `node cms/scripts/check-i18n.mjs --strict`.
- **Diagnostics Parity:** `GET /api/admin/system/diagnostics` (`routes/operations/diagnostics.rs#L155`) iterates `HookEvent::ALL` cleanly without duplicate discovery rows.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Responsibility / Exact Target Mapping |
| --- | --- | --- |
| `cms/crates/opendash-core/src/hooks.rs` | Modify | Add 19 `HookEvent` variants, `HookEvent::ALL`, and 3 `HookExecutionMode` variants |
| `cms/crates/opendash-core/src/admin_ui_slots.rs` | Create | Pure Rust declarative UI, Auth, Customer, and Mail DTOs + URL/bounds validators |
| `cms/crates/opendash-core/src/lib.rs` | Modify | Export `pub mod admin_ui_slots;` |
| `cms/crates/opendash-core/src/plugin/routes_actions.rs` | Modify | Add `PluginManifest::action_allowed_for_role` and Wave 1 `min_host_version >= "0.7.1"` check in `validate_v4_manifest_gate` |
| `cms/crates/opendash-core/src/plugin/permissions_validate.rs` | Modify | Invoke Wave 1 min-host-version gate cleanly when Wave 1 hooks/filters are declared |
| `cms/crates/opendash-core/src/theme/manifest.rs` | Modify | Validate `min_host_version >= "0.7.1"` when `ThemeFunctionsSpec` declares it alongside Wave 1 hooks/filters |
| `cms/crates/opendash-core/src/theme/enqueue.rs` | Modify | Promote `ThemeManifest::to_runtime_manifest` `manifest_schema` to `4` when Wave 1 hooks/filters are declared |
| `cms/crates/opendash-core/src/hooks_tests.rs` | Modify | Unit tests for `HookEvent::ALL`, new round-trips, RBAC helper, and URL/bounds validators |
| `cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs` | Modify | Add all 7 new core filters to `_CORE_FILTERS` in `OD_BOOTSTRAP_JS` |
| `cms/crates/opendash-engine/src/plugin/host_ops/mod.rs` | Modify | Declare `mod wave1_policy;` |
| `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs` | Create | Enforce `FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend` allowlists & quotas without breaching `policy.rs` LOC cap |
| `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs` | Modify | Delegate `FilterAdminUi`/`FilterAuthGuard`/`FilterMailBeforeSend` checks and `MAX_RENDER_HOST_CALLS` to `wave1_policy` |
| `cms/crates/opendash-engine/src/plugin/host_ops/kv_ops.rs` | Modify | Clamp `kv_list` to `1..=50` in `FilterAdminUi` |
| `cms/crates/opendash-engine/src/plugin/host_ops/content_ops.rs` | Modify | Enforce HTTP caps (`1` in `FilterAuthGuard`, `2` in `FilterMailBeforeSend`) |
| `cms/crates/opendash-engine/src/plugin/host_ops/crypto_ops.rs` | Modify | Forbid Argon2 `hash_password`/`verify_password` in `FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend` |
| `cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs` | Modify | Block `Customer*` ops in `FilterAdminUi`/`FilterMailBeforeSend` and `CustomerVerifyPassword`/`Create`/`Update` in `FilterAuthGuard` |
| `cms/crates/opendash-engine/src/plugin/host_ops/commerce_ops.rs` | Modify | Block `Commerce*` ops in `FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend` |
| `cms/crates/opendash-engine/src/plugin/host_ops/job_ops.rs` | Modify | Block `JobEnqueue`/`JobStatus` in `FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend` |
| `cms/crates/opendash-engine/src/plugin/host_ops/template_ops.rs` | Modify | Block `template_render` in `FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend` |
| `cms/crates/opendash-engine/src/plugin/host_ops/custom_hook_ops.rs` | Modify | Block `custom_hook_*` in `FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend` |
| `cms/crates/opendash-engine/src/plugin/host_ops/mail_ops.rs` | Modify | Pass `ctx.mail_hook_depth` into `execute_plugin_mail_send_with_depth` |
| `cms/crates/opendash-engine/src/plugin/host_ops/types.rs` | Modify | Add `pub mail_hook_depth: u8` on `HostContext` for in-process invocations |
| `cms/crates/opendash-engine/src/plugin/host_ops/tests/egress_quota_tests.rs` | Modify | Update `HostReadExtras` struct literal for `mail_hook_depth` field |
| `cms/crates/opendash-engine/src/plugin/manager/runtime_exec.rs` | Modify | Forward `RuntimeExecExtras.mail_hook_depth` from `run_owner_dispatch` into `run_owner_action_with_extras` |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/types.rs` | Modify | Add `pub mail_hook_depth: u8` on `RuntimeExecExtras` and `HostReadExtras`; host `WorkerExecParams` |
| `cms/crates/opendash-engine/src/plugin/runtime/worker_pool.rs` | Modify | Forward `mail_hook_depth` from `RuntimeExecExtras` -> `WorkerExecParams` -> `HostReadExtras` |
| `cms/crates/opendash-engine/src/plugin/worker.rs` | Modify | Carry `mail_hook_depth: u8` over persistent/oneshot worker IPC (`WorkerInvocationRequest` -> `HostContext`) |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs` | Modify | Map new modes to semaphores; preserve `coordinator`/`dispatcher` inside `with_smtp_service`; add `attach_smtp_*` |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_exec.rs` | Modify | Skip `staged_logs` SQLite write in `FilterAdminUi \| FilterAuthGuard \| FilterMailBeforeSend`; pass `mail_hook_depth` into `WorkerExecParams` |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/host_read_ext.rs` | Modify | Handle `HostReadRequest::MailSend` directly using `extras.mail_hook_depth` |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/mod.rs` | Modify | Declare `mod wave1_queries;` |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/wave1_queries.rs` | Create | `owner_batch_content_filter_subscriptions` & `cached_healthy_plugin_manifest` (`last_error IS NULL` check) |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/registration.rs` | Modify | Skip `record_*_execution_result` DB log writes in `FilterAdminUi \| FilterAuthGuard \| FilterMailBeforeSend` |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/custom_hooks.rs` | Modify | Skip DB info-log in `FilterAdminUi \| FilterAuthGuard \| FilterMailBeforeSend`; propagate `dispatcher` to `runtime.attach_smtp_dispatcher` |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/lifecycle.rs` | Modify | Preserve `with_mail_depth` propagation in subscription lifecycle paths |
| `cms/crates/opendash-engine/src/plugin/manager/lifecycle.rs` | Modify | Preserve `coordinator` & `dispatcher` on replacement `SmtpService` in `with_media_services`, `with_recovery_state`, `with_smtp_service` |
| `cms/crates/opendash-engine/src/cache.rs` | Modify | Add `LoginSlotCache` + `AdminUiSlotCache` (`AdminSlotCaches`, `SiteCacheEpoch` invalidation) |
| `cms/crates/opendash-engine/src/state.rs` | Modify | Add `pub admin_ui_slot_cache: Arc<AdminSlotCaches>` (+ `FromRef<AppState>`) |
| `cms/crates/opendash-engine/src/hooks/async_queue.rs` | Modify | Bounded non-starving admission cap for `AuthLoginFailed` (`lease: None` permitted) |
| `cms/crates/opendash-engine/src/hooks/content_hooks.rs` | Modify | Pass `mail_hook_depth` (and `1` when `MailAfterSend`/`MailSendFailed`) into `run_owner_dispatch` |
| `cms/crates/opendash-engine/src/hooks/types/mod.rs` | Modify | Declare `mod admin_slot_sanitize;`, `mod dispatch_admin_slots;`, `mod dispatch_auth_mail;`, and `mod dispatch_mail;` |
| `cms/crates/opendash-engine/src/hooks/types/definitions.rs` | Modify | Add Wave 1 timeout/budget constants and `Option<MutationLease>` / `mail_hook_depth` on `AsyncHookJob` |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_core.rs` | Modify | Wire Wave 1 compatibility on `HookDispatcher` constructors / filters |
| `cms/crates/opendash-engine/src/hooks/types/admin_slot_sanitize.rs` | Create | Sanitize & clamp `login_slot`, `notices`, `shell_slot`, and `row_actions` (`<= 600` LOC split from `dispatch_admin_slots.rs`) |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_admin_slots.rs` | Create | Dispatch `filter:admin/{login_slot,notices,shell_slot,row_actions}` with `AdminSlotCaches`, URL/bounds sanitization, Dev-Mode bypass & Safe Mode guard |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_auth_mail.rs` | Create | Dispatch `filter:auth/before_login`, `filter:customer/before_register`, `try_enqueue_unleased`, and Auth/User/Customer async hooks |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_mail.rs` | Create | Dispatch `filter:mail/before_send`, `has_core_filter_subscribers`, and `enqueue_mail_outcome` (`<= 600` LOC split) |
| `cms/crates/opendash-engine/src/storage/admin_extensions.rs` | Modify | Add `load_entry_row_action_summaries` SQL query |
| `cms/crates/opendash-engine/src/storage/auth.rs` | Modify | Return `user_id` (`ApiResult<i64>`) and bump `SiteCacheEpoch` in `setup_initial_admin_with_email` |
| `cms/crates/opendash-engine/src/storage/auth_security/account_admin.rs` | Modify | Return changed `updated_fields` alongside `UserSummary` from `patch_user` / `reset_password` |
| `cms/crates/opendash-engine/src/storage/auth_security/profile.rs` | Modify | Return changed `updated_fields` from `update_own_profile` |
| `cms/crates/opendash-engine/src/storage/auth_security/reset_tokens.rs` | Modify | Expand `ConsumedResetUser` with `role` and `email` |
| `cms/crates/opendash-engine/src/storage/auth_security/totp_challenges.rs` | Modify | Return `Option<String>` challenged `username` inside `verify_and_consume_login_challenge` failure path (including attempt #5) |
| `cms/crates/opendash-engine/src/storage/smtp/mod.rs` | Modify | Expose/forward `allow_mail_hook_attempt` on contact notification attempt types |
| `cms/crates/opendash-engine/src/storage/smtp/settings.rs` | Modify | Call `SiteCacheEpoch::global().bump()` after SMTP settings update |
| `cms/crates/opendash-engine/src/storage/smtp/attempts.rs` | Modify | Accept `allow_mail_hook_attempt` so contact attempts run `filter:mail/before_send` when `smtp.enabled == false` |
| `cms/crates/opendash-engine/src/storage/contact.rs` | Modify | Forward `allow_mail_hook_attempt` from `record_submission_in_tx` into `create_initial_attempt_in_conn` |
| `cms/crates/opendash-engine/src/contact.rs` | Modify | Query `hooks.has_core_filter_subscribers(FilterMailBeforeSend).await` before `BEGIN IMMEDIATE` and pass to `record_submission_in_tx` |
| `cms/crates/opendash-engine/src/storage/plugin_db/exec.rs` | Modify | Bump `SiteCacheEpoch::global().bump()` on `exec` and on `exec_batch` commit only when `WriteDml \| MigrateDdl` ran |
| `cms/crates/opendash-engine/src/data_import/tests.rs` | Modify | Initialize `admin_ui_slot_cache` in `engine_test_state` `AppState` literal |
| `cms/crates/opendash-engine/src/smtp/mod.rs` | Modify | Declare `mod contact_mail_hooks;` + `pub mod mail_hooks;` and re-export `MailCategory` |
| `cms/crates/opendash-engine/src/smtp/mail_hooks.rs` | Create | Categorized `filter:mail/before_send`, `send_commerce_order_email`, `auth_password_reset` redaction, `mail_hook_depth` check, and `mail/*` emission |
| `cms/crates/opendash-engine/src/smtp/contact_mail_hooks.rs` | Create | Contact notification attempt execution via `filter:mail/before_send` & outcome hooks (`<= 600` LOC split from `mail_hooks.rs`) |
| `cms/crates/opendash-engine/src/smtp/service.rs` | Modify | Hold `dispatcher` + `coordinator` (`OnceLock<Weak<...>>`), add `send_transactional_email_with_category`, and delegate hooks to `mail_hooks.rs` |
| `cms/crates/opendash-server/src/app_setup.rs` | Modify | Call `smtp_service.attach_dispatcher(&state.hooks)` and `attach_coordinator(&state.coordinator)` |
| `cms/crates/opendash-server/src/cli_main.rs` | Modify | Initialize `admin_ui_slot_cache` in `AppState` |
| `cms/crates/opendash-server/src/routes/updates/scheduler_tests.rs` | Modify | Initialize `admin_ui_slot_cache` in `build_state` `AppState` literal |
| `cms/crates/opendash-server/src/routes/auth_security/test_support.rs` | Modify | Initialize `admin_ui_slot_cache` in test `AppState` fixture |
| `cms/crates/opendash-server/src/metadata_middleware_benchmark_tests.rs` | Modify | Initialize `admin_ui_slot_cache` in benchmark test `AppState` literal |
| `cms/crates/opendash-server/src/routes/operations/tests/tests.rs` | Modify | Initialize `admin_ui_slot_cache` in operations test `AppState` literal |
| `cms/crates/opendash-server/src/routes/plugin/tests/declarative_ui_tests.rs` | Modify | Initialize `admin_ui_slot_cache` in plugin UI test `AppState` literal |
| `cms/crates/opendash-server/src/routes/fields.rs` | Modify | Initialize `admin_ui_slot_cache` in fields unit test `AppState` literal |
| `cms/crates/opendash-server/tests/ops/legacy_theme_assets.rs` | Modify | Initialize `admin_ui_slot_cache` in test `AppState` literal |
| `cms/crates/opendash-server/tests/ops/data_import_wxr.rs` | Modify | Initialize `admin_ui_slot_cache` in `InProcessHarness::start` `AppState` literal |
| `cms/crates/opendash-server/tests/ops/blueprint_v1_2.rs` | Modify | Initialize `admin_ui_slot_cache` in blueprint test `AppState` literal |
| `cms/crates/opendash-server/tests/ops/data_import_commerce.rs` | Modify | Initialize `admin_ui_slot_cache` in commerce import test `AppState` literal |
| `cms/crates/opendash-server/tests/ops/data_import_shopify.rs` | Modify | Initialize `admin_ui_slot_cache` in shopify import test `AppState` literal |
| `cms/crates/opendash-server/tests/site_media_seo/sitemap_privacy_ingress.rs` | Modify | Initialize `admin_ui_slot_cache` in test `AppState` literal |
| `cms/crates/opendash-server/src/routes/mod.rs` | Modify | Register `pub mod admin_slots;` and merge `admin_slots::router()` in `merged_extension_routers()` |
| `cms/crates/opendash-server/src/routes/admin_slots.rs` | Create | Read-only `GET /api/auth/login-slots`, `GET /api/admin/ui-slots`, `GET /api/admin/content-types/{type_key}/row-actions` |
| `cms/crates/opendash-server/src/routes/entries/provider_action.rs` | Modify | Authorize `filter:admin/row_actions` plugin actions (`last_error IS NULL`, active schema, `content_read`, `action_allowed_for_role`, single-entry verification) |
| `cms/crates/opendash-server/src/routes/operations/diagnostics.rs` | Modify | Clear `admin_ui_slot_cache` in `system_cache_clear` and iterate `HookEvent::ALL` cleanly in `system_diagnostics` |
| `cms/crates/opendash-server/src/routes/auth.rs` | Modify | Wire `DUMMY_AUTH_TIMING_HASH`, post-password `filter:auth/before_login`, `auth/after_login`, `auth/login_failed`, `auth/after_logout`, `user/after_create`, and post-preflight `admit_mutation` + leased failed-login telemetry |
| `cms/crates/opendash-server/src/routes/auth_security/totp_handlers.rs` | Modify | Emit `auth/login_failed` with resolved challenge username on failed 2FA (behind `try_admit_mutation` for activity insert) |
| `cms/crates/opendash-server/src/routes/auth_security/reset_handlers.rs` | Modify | Use `MailCategory::AuthPasswordReset` and emit `user/after_update` on reset confirm |
| `cms/crates/opendash-server/src/routes/users.rs` | Modify | Extract `State(hooks)` and emit `user/after_{create,update,delete}` |
| `cms/crates/opendash-server/src/routes/customer_auth.rs` | Modify | Wire `filter:customer/before_register` (pre-hash, post-preflight `admit_mutation`) and `customer/after_{register,login,update,delete}` |
| `cms/crates/opendash-server/tests/ops/writer_barrier.rs` | Modify | Audit `auth.rs::auth_login` and `customer_auth.rs::customer_register` under M8 two-phase coordinator admission |
| `cms/crates/opendash-plugin-sdk/src/wave1_hooks.rs` | Create | Rust guest DTOs for declarative Admin slots, Auth/Customer guards, and Mail hooks (`<= 350` LOC) |
| `cms/crates/opendash-plugin-sdk/src/lib.rs` | Modify | Re-export `wave1_hooks` module |
| `cms/sdk/js/opendash.d.ts` | Modify | Add TS signatures & payload/result types for all 19 Wave 1 hooks/filters |
| `cms/packages/opendash-sdk/index.d.ts` | Modify | Keep byte-for-byte parity with `cms/sdk/js/opendash.d.ts` for `@opendash/sdk` test gate |
| `cms/admin/src/api/auth.ts` | Modify | Add `getAuthLoginSlots` and `getAdminUiSlots` typed helpers |
| `cms/admin/src/api/content.ts` | Modify | Add `getAdminRowActions` typed helper |
| `cms/admin/src/App.tsx` | Modify | Pass `csrfToken`, `siteInstanceId`, and `onApiError` on existing `<AdminShell ... />` prop line (0 lines added) |
| `cms/admin/src/features/extensions/LoginExtensionSlots.tsx` | Create | Style A declarative renderer for `before_form`/`after_form`/`footer` login slots (copy, quick-fill on `mode === "login"`, `type="button"`, hostname badge on external links) |
| `cms/admin/src/features/extensions/AdminShellSlots.tsx` | Create | Style A declarative renderer for `notices` (scoped dismissal key, flat `runPluginAction`, `409` confirmation support) and `shell_slot` badges |
| `cms/admin/src/features/content/EntryRowActionsCell.tsx` | Create | `useEntryRowActions` batch fetch hook + Style A row-action links/actions shared by desktop table and mobile cards |
| `cms/admin/src/features/users/AuthSecurityForms.tsx` | Modify | Derive exact auth `mode`, mount `<LoginExtensionSlots />` (`before_form`, `after_form`, `footer`) outside form tags, bind `onQuickFill` only when `mode === "login"` |
| `cms/admin/src/shell/AdminShell.tsx` | Modify | Accept optional `csrfToken`, `siteInstanceId`, `onApiError` and mount `<AdminShellSlots />` (gated on `user && !totpSetupRequired`) |
| `cms/admin/src/features/content/EntryListPage.tsx` | Modify | Wire `useEntryRowActions` + `<EntryRowActionsCell />` cleanly under `loc-baseline.json` |
| `cms/admin/src/features/content/EntryListMobileCards.tsx` | Modify | Render `<EntryRowActionsCell />` on mobile entry cards |
| `cms/l10n/opendash.pot` | Modify | Extract new UI strings |
| `cms/l10n/vi.po` | Modify | Translate new UI strings for `--strict` l10n gate |
| `cms/scripts/check-i18n-inventory.json` | Modify | Classify Wave 1 Admin/API inventory items for `check-i18n.mjs --strict` |
| `docs/contracts/M8_WRITER_INVENTORY.md` | Modify | Document two-phase coordinator admission for `auth_login` and `customer_register` |
| `docs/contracts/PLUGIN_ABI.md` | Modify | Document all 19 Wave 1 hooks/filters, 3 execution modes, declarative UI contracts, and mail redaction rules |
| `cms/crates/opendash-engine/src/plugin/tests/mod.rs` | Modify | Register `mod wave1_hooks;` |
| `cms/crates/opendash-engine/src/plugin/tests/wave1_hooks/mod.rs` | Create | Shared test harness (`Wave1TestHarness`, `MockMailSender`, zip helper) for Wave 1 integration tests |
| `cms/crates/opendash-engine/src/plugin/tests/wave1_hooks/slots_tests.rs` | Create | Rust integration tests for Admin UI slots, Safe Mode, URL/`primary`-button clamping, and batch row actions + RBAC |
| `cms/crates/opendash-engine/src/plugin/tests/wave1_hooks/auth_mail_tests.rs` | Create | Rust integration tests for Auth/Customer guards, bounded `login_failed` queue, Mail capture/redaction, and `mail_hook_depth` anti-recursion |
| `cms/admin/scripts/test-admin-slots.mjs` | Create | Node `--test` suite verifying login quick-fill, copy buttons, notice dismissal, shell badges, and batch row actions |

### Slice S01: Core Contracts, `HookEvent` Variants, `HookExecutionMode` & Policy Guards

- **Goal:** Define the 19 `HookEvent` variants, `HookEvent::ALL`, 3 `HookExecutionMode` variants, `admin_ui_slots.rs` DTOs + validators, manifest & theme schema gating, JS `_CORE_FILTERS`, and allowlist-based `wave1_policy.rs` + DB-log suppression.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-core/src/hooks.rs`
  - `cms/crates/opendash-core/src/admin_ui_slots.rs`
  - `cms/crates/opendash-core/src/lib.rs`
  - `cms/crates/opendash-core/src/plugin/routes_actions.rs`
  - `cms/crates/opendash-core/src/plugin/permissions_validate.rs`
  - `cms/crates/opendash-core/src/theme/manifest.rs`
  - `cms/crates/opendash-core/src/theme/enqueue.rs`
  - `cms/crates/opendash-core/src/hooks_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/kv_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/content_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/crypto_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/commerce_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/job_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/template_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/custom_hook_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_exec.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/registration.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/custom_hooks.rs`
- **Acceptance Criteria:**
  - [x] All 19 `HookEvent` variants round-trip via `as_str`, `from_str`, `is_filter`, `is_async_hook`, `HookEvent::ALL`, and `action_allowed_for_role` enforces explicit role matching without string ordering bugs.
  - [x] `admin_ui_slots.rs` rejects `inside_form`, `"primary"` login buttons, `http://`/`javascript:`/`data:`/`//`, and external URLs when `allow_hash == true`.
  - [x] `FilterAdminUi`, `FilterAuthGuard`, and `FilterMailBeforeSend` enforce strict allowlists across all `host_ops/*.rs` handlers, suppress `staged_logs` and `record_*_execution_result` SQLite writes, and sync `_CORE_FILTERS` in `bootstrap_js.rs`.
  - [x] All touched `.rs` files remain within `check-standards.py` LOC limits; Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert Slice S01 commit on `feat/extensibility-hooks-wave1`.

### Slice S02: Engine Dispatchers, `AdminSlotCaches`, Storage & Read-Only Slot Routes

- **Goal:** Implement `LoginSlotCache` / `AdminUiSlotCache`, `dispatch_admin_slots.rs`, `wave1_queries.rs`, `load_entry_row_action_summaries`, `routes/admin_slots.rs`, `provider_action.rs` authorization parity, `diagnostics.rs` updates, and all `AppState` test literal updates.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/cache.rs`
  - `cms/crates/opendash-engine/src/state.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/wave1_queries.rs`
  - `cms/crates/opendash-engine/src/hooks/types/mod.rs`
  - `cms/crates/opendash-engine/src/hooks/types/definitions.rs`
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_core.rs`
  - `cms/crates/opendash-engine/src/hooks/types/admin_slot_sanitize.rs`
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_admin_slots.rs`
  - `cms/crates/opendash-engine/src/storage/admin_extensions.rs`
  - `cms/crates/opendash-engine/src/storage/plugin_db/exec.rs`
  - `cms/crates/opendash-engine/src/data_import/tests.rs`
  - `cms/crates/opendash-server/src/cli_main.rs`
  - `cms/crates/opendash-server/src/routes/updates/scheduler_tests.rs`
  - `cms/crates/opendash-server/src/routes/auth_security/test_support.rs`
  - `cms/crates/opendash-server/src/metadata_middleware_benchmark_tests.rs`
  - `cms/crates/opendash-server/src/routes/operations/tests/tests.rs`
  - `cms/crates/opendash-server/src/routes/plugin/tests/declarative_ui_tests.rs`
  - `cms/crates/opendash-server/src/routes/fields.rs`
  - `cms/crates/opendash-server/tests/ops/legacy_theme_assets.rs`
  - `cms/crates/opendash-server/tests/ops/data_import_wxr.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_v1_2.rs`
  - `cms/crates/opendash-server/tests/ops/data_import_commerce.rs`
  - `cms/crates/opendash-server/tests/ops/data_import_shopify.rs`
  - `cms/crates/opendash-server/tests/site_media_seo/sitemap_privacy_ingress.rs`
  - `cms/crates/opendash-server/src/routes/mod.rs`
  - `cms/crates/opendash-server/src/routes/admin_slots.rs`
  - `cms/crates/opendash-server/src/routes/entries/provider_action.rs`
  - `cms/crates/opendash-server/src/routes/operations/diagnostics.rs`
- **Acceptance Criteria:**
  - [x] `GET /api/auth/login-slots`, `GET /api/admin/ui-slots`, and `GET /api/admin/content-types/{type_key}/row-actions` validate `mode`/`view`/`type_key`/`ids`, return `Cache-Control: no-store`, return empty payloads in Safe Mode or `mfa_setup_only`, and keep all SQL inside `opendash-engine/src/storage/`.
  - [x] `LoginSlotCache` & `AdminUiSlotCache` bypass Dev Mode, include all key dimensions (`setup_required`, `password_reset_available`, `origin_host`, `site_data_epoch`), clear on `system_cache_clear`, and bump `SiteCacheEpoch` on setup, SMTP settings, and `WriteDml | MigrateDdl` plugin-DB commits.
  - [x] `provider_action.rs` verifies healthy plugin (`last_error IS NULL`), active schema, `"content_read"`, `action_allowed_for_role`, and active `filter:admin/row_actions` emission for the target entry ID before invoking `execute_plugin_action`.
  - [x] All `AppState` test literals compile cleanly; Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert Slice S02 commit on `feat/extensibility-hooks-wave1`.

### Slice S03: Auth, Admin Users & Storefront Customer Lifecycle Hooks

- **Goal:** Wire `filter:auth/before_login`, `auth/*`, `user/*`, `filter:customer/before_register`, and `customer/*` hooks with timing protection, 2FA accuracy, leased telemetry & non-starving `auth/login_failed` backpressure, and updated storage receipts.
- **Dependencies:** `Slice S02`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/hooks/async_queue.rs`
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_auth_mail.rs`
  - `cms/crates/opendash-engine/src/storage/auth.rs`
  - `cms/crates/opendash-engine/src/storage/auth_security/account_admin.rs`
  - `cms/crates/opendash-engine/src/storage/auth_security/profile.rs`
  - `cms/crates/opendash-engine/src/storage/auth_security/reset_tokens.rs`
  - `cms/crates/opendash-engine/src/storage/auth_security/totp_challenges.rs`
  - `cms/crates/opendash-server/src/routes/auth.rs`
  - `cms/crates/opendash-server/src/routes/auth_security/totp_handlers.rs`
  - `cms/crates/opendash-server/src/routes/users.rs`
  - `cms/crates/opendash-server/src/routes/customer_auth.rs`
  - `cms/crates/opendash-server/tests/ops/writer_barrier.rs`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
- **Acceptance Criteria:**
  - [x] `auth_login` runs `DUMMY_AUTH_TIMING_HASH` when username is missing, executes `filter:auth/before_login` only post-password-check and skips it in `--safe-mode`, acquires `MutationLease` post-preflight, and guards failed-login activity logs behind `state.coordinator.admit_mutation()` (audited in `writer_barrier.rs` & `M8_WRITER_INVENTORY.md`).
  - [x] `auth/after_login` fires inside `complete_cookie_session_login` (only after 2FA succeeds for TOTP accounts); `auth/login_failed` emits `username_attempted` with bounded queue admission (`lease: None`, capturing username inside `totp_challenges.rs` even on attempt #5).
  - [x] `user/after_{create,update,delete}` and `customer/*` hooks emit accurate post-commit metadata (skipping no-op updates) and `filter:customer/before_register` rejects ineligible registrations with `422` pre-hash (`reset_handlers.rs` `user/after_update` + `MailCategory::AuthPasswordReset` wire together in S04).
  - [x] Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert Slice S03 commit on `feat/extensibility-hooks-wave1`.

### Slice S04: Outbound Mail Pipeline (`filter:mail/before_send`, `mail/after_send`, `mail/send_failed`)

- **Goal:** Implement `smtp/mail_hooks.rs`, preserve `HookDispatcher` + `SiteCoordinator` across all `SmtpService` constructions (`with_recovery_state` / `with_smtp_service`), propagate `mail_hook_depth` across every IPC hop, support playground suppression/capture when `smtp.enabled == false`, enforce `AuthPasswordReset` redaction, and hook `reset_handlers.rs` and `contact.rs`.
- **Dependencies:** `Slice S03`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/plugin/host_ops/mail_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/types.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/tests/egress_quota_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/runtime_exec.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/types.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/worker_pool.rs`
  - `cms/crates/opendash-engine/src/plugin/worker.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/host_read_ext.rs`
  - `cms/crates/opendash-engine/src/hooks/content_hooks.rs`
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_mail.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/lifecycle.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/lifecycle.rs`
  - `cms/crates/opendash-engine/src/storage/smtp/mod.rs`
  - `cms/crates/opendash-engine/src/storage/smtp/settings.rs`
  - `cms/crates/opendash-engine/src/storage/smtp/attempts.rs`
  - `cms/crates/opendash-engine/src/storage/contact.rs`
  - `cms/crates/opendash-engine/src/contact.rs`
  - `cms/crates/opendash-engine/src/smtp/mod.rs`
  - `cms/crates/opendash-engine/src/smtp/mail_hooks.rs`
  - `cms/crates/opendash-engine/src/smtp/contact_mail_hooks.rs`
  - `cms/crates/opendash-engine/src/smtp/service.rs`
  - `cms/crates/opendash-server/src/app_setup.rs`
  - `cms/crates/opendash-server/src/routes/auth_security/reset_handlers.rs`
- **Acceptance Criteria:**
  - [x] `smtp_test` bypasses `filter:mail/before_send`, `mail/after_send`, and `mail/send_failed`; `auth_password_reset` redacts `text`/`html` (`body_redacted: true`) and rejects `handled: true` or payload overrides (failing open to unmodified delivery); `reset_handlers.rs` also emits `user/after_update` on reset confirm.
  - [x] Contact (`engine::contact::submit` -> `storage::contact::record_submission_in_tx`), commerce (`send_commerce_order_email`), and plugin emails run `filter:mail/before_send` even when `smtp.enabled == false` if a subscriber exists, succeeding on `{ decision: "suppress", handled: true }` and emitting truncated previews in `mail/after_send`.
  - [x] `mail_hook_depth` travels end-to-end across `AsyncHookJob -> manager/runtime_exec -> RuntimeExecExtras -> WorkerExecParams -> worker.rs -> HostReadExtras -> host_read_ext -> SmtpService` (and `HostContext` in-process), stopping nested `mail_hook_depth >= 1` loops; `smtp/service.rs` stays `< 580` LOC.
  - [x] Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert Slice S04 commit on `feat/extensibility-hooks-wave1`.

### Slice S05: React Admin UI Components, API Clients, Style A & L10n

- **Goal:** Add API helpers (`auth.ts`, `content.ts`), create Style A slot components (`LoginExtensionSlots.tsx`, `AdminShellSlots.tsx`, `EntryRowActionsCell.tsx`), mount all 3 guest positions (`before_form`, `after_form`, `footer`) directly in `GuestAuthCard` (`AuthSecurityForms.tsx`) outside form tags, pass `csrfToken`/`siteInstanceId`/`onApiError` via existing `<AdminShell ... />` prop line in `App.tsx`, wire `EntryRowActionsCell` into `EntryListPage` + `EntryListMobileCards`, and sync `cms/l10n/`.
- **Dependencies:** `Slice S02`.
- **File Ownership:**
  - `cms/admin/src/api/auth.ts`
  - `cms/admin/src/api/content.ts`
  - `cms/admin/src/App.tsx`
  - `cms/admin/src/features/extensions/LoginExtensionSlots.tsx`
  - `cms/admin/src/features/extensions/AdminShellSlots.tsx`
  - `cms/admin/src/features/content/EntryRowActionsCell.tsx`
  - `cms/admin/src/features/users/AuthSecurityForms.tsx`
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/features/content/EntryListPage.tsx`
  - `cms/admin/src/features/content/EntryListMobileCards.tsx`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/scripts/check-i18n-inventory.json`
- **Acceptance Criteria:**
  - [x] `LoginExtensionSlots` mounts `before_form`, `after_form`, and `footer` across guest auth modes, restricts Quick-Fill to `mode === "login"`, labels external `https://` links with destination host, uses `type="button"`, and fails silently without calling `handleApiError`.
  - [x] `AdminShellSlots` fetches only when `user && !totpSetupRequired`, persists dismissals under `(siteInstanceId, user.id, ownerKind, ownerId, noticeId)`, executes flat `runPluginAction` calls with `409 confirmation_required` support, and renders topbar/sidebar badges cleanly.
  - [x] `EntryListPage` (desktop `<table>`) and `EntryListMobileCards` (mobile `< 640px`) render batch row actions using `useAdminConfirm()` and `pendingProviderConfirmation`; `EntryListPage.tsx` stays `<= 1740` LOC and `App.tsx` stays `<= 868` LOC.
  - [x] `npm --prefix cms/admin run typecheck`, `check_admin_style_a.py`, and `node cms/scripts/check-i18n.mjs --strict` pass.
- **Rollback:** Revert Slice S05 commit on `feat/extensibility-hooks-wave1`.

### Slice S06: SDK Parity, Contracts (`PLUGIN_ABI.md`) & End-to-End Test Suites

- **Goal:** Add `opendash-plugin-sdk/src/wave1_hooks.rs`, update `cms/sdk/js/opendash.d.ts` and `docs/contracts/PLUGIN_ABI.md`, and add comprehensive Rust and `node --test` suites verifying every Wave 1 invariant.
- **Dependencies:** `Slice S04`, `Slice S05`.
- **File Ownership:**
  - `cms/crates/opendash-plugin-sdk/src/wave1_hooks.rs`
  - `cms/crates/opendash-plugin-sdk/src/lib.rs`
  - `cms/sdk/js/opendash.d.ts`
  - `cms/packages/opendash-sdk/index.d.ts`
  - `docs/contracts/PLUGIN_ABI.md`
  - `cms/crates/opendash-engine/src/plugin/tests/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave1_hooks/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave1_hooks/slots_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave1_hooks/auth_mail_tests.rs`
  - `cms/admin/scripts/test-admin-slots.mjs`
- **Acceptance Criteria:**
  - [x] `opendash-plugin-sdk/src/wave1_hooks.rs` (`298` LOC) and `cms/sdk/js/opendash.d.ts` expose typed contracts matching `admin_ui_slots.rs`; `cms/packages/opendash-sdk/index.d.ts` keeps byte-for-byte parity (`@opendash/sdk` 4/4 passed).
  - [x] `wave1_hooks/{mod.rs, slots_tests.rs, auth_mail_tests.rs}` verifies Playground login slots, Safe Mode bypass, URL/`primary`-button clamping, batch row actions + RBAC, `filter:auth/before_login`, `filter:customer/before_register`, bounded `auth/login_failed`, and `filter:mail/before_send` suppression/capture + `auth_password_reset` redaction + `mail_hook_depth` anti-recursion (`7/7` passed).
  - [x] `cms/admin/scripts/test-admin-slots.mjs` passes under `node --test` (`4/4` passed) covering login quick-fill, Admin UI slots, notice dismissal, shell badges, and batch row actions.
  - [x] Full Tier 1 (`check-tier1-fast.py` 19/19, `npm --prefix cms/admin run build`, `run-tests.py --changed` 1355/1355) passed cleanly, plus isolated live binary HTTP + headless Playwright E2E verified Login Quick-Fill, Notice Slot, and Shell Badge (`Playground Demo Credentials`, `Wave 1 Active`, `Playground Sandbox`); `390×844` mobile layout and contact capture were verified via component/integration tests rather than a mobile Chromium pass.
- **Rollback:** Revert Slice S06 commit on `feat/extensibility-hooks-wave1`.

---

### Verification Plan

| Target | Commands | Pass Criteria |
| --- | --- | --- |
| Intermediate Slices (`S01..S05`) | `python3 cms/scripts/run-tests.py --check` (`+ npm --prefix cms/admin run typecheck` after S05) | Zero compilation or TypeScript errors; zero builds/tests run mid-feature. |
| Final Feature Gate (`S06`) | `python3 cms/scripts/check-tier1-fast.py` ; `npm --prefix cms/admin run build` ; `python3 cms/scripts/run-tests.py --changed` ; `git diff --check` | All 19 CI gates (including `check-standards.py`, `check_admin_style_a.py`, `check-plans.py`, `rustfmt --check`, `check-i18n.mjs --strict`, `node --test` Admin suites including `test-admin-slots.mjs`), built Admin bundle, and all affected Rust integration suites (`wave1_hooks_tests`, `auth*`, `smtp*`, `plugin*`) pass. |
| Browser E2E (Playwright) | Headless Chrome / Playwright against isolated `--site` binary with sample Playground JS plugin | Playground demo callout renders on `/admin`, Quick-Fill signs in without auto-submitting, shell badge & notice render on desktop and `390×844` mobile without overflow or console errors, and mail capture stores contact notification while SMTP is disabled. |
