# Strategic Extensibility Hooks & Standard UI Slots Master Plan

- **Document ID:** extensibility-hooks-master-plan
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat ("kéo code mới về đi. mình duyệt rồi đấy", 2026-12-25)
- **Reserved Migration:** None (0 SQL migrations across Waves 1–3)
- **Scope:** Core, Engine, Server, Admin, Template Sec, Built-in Themes, Commerce, SDKs, Contracts, L10n
- **Goldfish Review:** Round 1 & Round 2 (`egm-structural`, `egm-style`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · 2026-12-25 · baseline `c052c0ba` · Approved for Step 4 Owner review (`0 Blockers, 0 Majors` after Round 2 resolution of mail wiring/IPC depth, un-leased SQLite write suppression, 5 `AppState` test literals, and `AdminShell` `siteInstanceId`).

---

## Overview

OpenDash CMS v0.7.1 executes plugins and theme `functions.js` inside isolated `--plugin-worker` processes (`wasmi = "=2.0.0"` and `boa_engine = "=0.22.0"`), exposing 18 core lifecycle/render/projection `HookEvent` variants (`cms/crates/opendash-core/src/hooks.rs`) and 7 commerce custom hooks/filters (`commerce/*` and `filter:commerce/*`). Compared with WordPress + WooCommerce, three structural gaps restrict real-world plugin and theme customization:

1. **Zero Admin & Login Extensibility Surfaces:** Authentication views (`AuthPanel.tsx`, `AuthSecurityForms.tsx`), Admin shell notices/badges (`AdminShell.tsx`), and per-row table actions (`EntryListPage.tsx`, `EntryListMobileCards.tsx`) are hardcoded. Adding demo credentials with one-click copy/quick-fill on `/admin` for playground sites, adding SSO link buttons, or displaying staging banners currently requires modifying CMS core files.
2. **Missing Non-Content System Lifecycles:** Outbound mail (`SmtpService`), Admin authentication and user management (`auth.rs`, `users.rs`), storefront customer accounts (`customer_auth.rs`), content trash/restore transitions, media uploads, taxonomy mutations, dynamic navigation menus, `robots.txt`/sitemap extensions, and 404 edge handling expose no extension hooks.
3. **Unwired Public & Storefront Template Convention Slots:** Although `opendash-template-sec` implements `{{ od_hook("slot", args?) }}`, the built-in themes (`opendash-starter`, `opendash-storefront`) and built-in `commerce/*.html` templates do not place standard convention slots, forcing theme users to edit templates manually before plugins can inject storefront widgets.

This Master Plan defines a **3-Wave architecture** expanding OpenDash from **25** hooks/filters to **62 boundary hooks/filters + 16 pre-wired `od_hook` convention slots** across 7 domains with **zero SQLite migrations**.

---

## The Problem

### Codebase Gap Summary on `main` (`c052c0ba`)

| Domain | Existing Capability on `main` | Architectural Constraint / Missing Surface |
| --- | --- | --- |
| Admin Login, Shell & Table Actions | Fixed React Admin JSX (`AuthPanel.tsx`, `AuthSecurityForms.tsx`, `AdminShell.tsx`, `EntryListPage.tsx`) + column-bound `admin_extensions` | Zero declarative slots on unauthenticated login/setup/2FA/reset screens, zero shell notices/badges, and no batch row-action filter independent of table columns. |
| Auth, Users & Storefront Customers | `auth.rs`, `totp_handlers.rs`, `users.rs`, `customer_auth.rs` with rate limiting & Argon2id | Zero login guards, zero post-login/2FA/logout events, zero user/customer CRUD hooks. |
| Outbound Mail | `SmtpService` (`smtp/service.rs`) supporting SMTP & HTTP providers | Holds no `HookDispatcher`; `attempts.rs` and `service.rs` abort early when `smtp.enabled == false`, preventing playground mail capture/suppression. |
| Content, Media, Taxonomy & Edge | `content/*` save/publish/delete hooks, `filter:render/{head,footer,slot}`, `sitemap_index_worker` | Missing `content/after_{trash,restore}`, cached `filter:content/render_html`, `filter:nav/menu_items`, `media/*`, `taxonomy/*`, `filter:seo/{robots_txt,sitemap_entries}`, and `filter:public/not_found`. |
| Storefront Slots & Commerce | `7` custom hooks/filters in `commerce/*` and `filter:commerce/*` + `od_hook()` engine | Zero pre-placed `od_hook` slots in built-in themes / `commerce/*.html`; missing `filter:commerce/cart_validation`, `order_refunded`, `low_stock`, and review hooks. |

---

## Goals

1. **Cover Common WordPress Customization Patterns with 62 Boundary Hooks + 16 Slots:** Place hooks at coarse-grained lifecycle, batch, or page boundaries suited to `--plugin-worker` IPC rather than replicating 2,500+ fine-grained PHP loop hooks.
2. **Preserve Zero-XSS React Admin SPA Integrity:** Keep all Admin/Login UI extensions strictly declarative (validated structured JSON rendered via Style A primitives; zero raw HTML/CSS/JS).
3. **Preserve Safe Mode & Secret Isolation:** Ensure Safe Mode bypasses extension auth/UI hooks so Admin recovery remains accessible, never pass plaintext passwords/hashes/TOTP secrets/session tokens to extensions, and redact password-reset email bodies.
4. **Ship Incrementally with Zero Schema Risk:** Deliver all 3 Waves across [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md), Wave 2, and Wave 3 with **zero SQLite migrations**.

---

## Non-Goals

- **No Per-Item Loop Filters:** Hooks like WP's `the_title`, `gettext`, or `post_class` inside tight N-item render loops are excluded because per-item worker IPC multiplies latency; extensions use batch hooks (`filter:nav/menu_items`, `filter:admin/row_actions`), write-time projections (`filter:entry/view`), or `od.i18n` `.po`/`.mo` domains instead.
- **No Imperative Registration Hooks:** `init`, `admin_menu`, `add_meta_boxes`, and `wp_enqueue_scripts` remain declarative in `manifest.json` / `theme.json`.
- **No Raw HTML Injection in Admin SPA:** Rich custom Admin views remain isolated in `admin_extensions.admin_pages` (`iframe`) and `editor_panels` (`metabox`).
- **No SQLite Migrations:** No tables or columns are added across Waves 1–3.

---

## Open Questions

None.

---

## Critical User Journeys (CUJs)

### CUJ-1: Playground Site Customizations via Wave 1 Hooks
- **Given** a Playground plugin installed on an OpenDash site without external SMTP configured.
- **When** a visitor opens `/admin`, `filter:admin/login_slot` renders a declarative demo-credentials box with Copy and Quick-Fill buttons; when signed in, `filter:admin/shell_slot` and `filter:admin/notices` show a reset badge and banner; when a user submits a contact form, `filter:mail/before_send` suppresses real delivery (`handled: true`) and `mail/after_send` logs the captured email.
- **Then** the entire playground experience runs as an ordinary plugin without modifying CMS core source code.

### CUJ-2: Media, Taxonomy & Edge Customization via Wave 2 Hooks
- **Given** a CDN/SEO plugin installed on a production editorial site.
- **When** media uploads occur, `filter:media/before_upload` checks filename/quota rules from metadata (without transferring multi-MB file bytes over IPC) and `media/after_upload` triggers CDN sync; when `sitemap_index_worker` rebuilds sitemaps, `filter:seo/sitemap_entries` appends plugin routes asynchronously; and when a legacy URL 404s, `filter:public/not_found` resolves a smart redirect.
- **Then** public GET throughput stays fast via cached projections and materialized sitemap/render caches.

### CUJ-3: Zero-Template-Edit Storefront Plugins via Wave 3 Slots & Commerce Hooks
- **Given** a loyalty/reviews or stock-alert plugin installed alongside `opendash-storefront` or `opendash-starter`.
- **When** storefront visitors browse products, cart, and checkout, `filter:render/slot` attaches to pre-wired `{{ od_hook(...) }}` positions (`product_after_price`, `checkout_before_submit`, `order_received_after`, etc.), while `filter:commerce/cart_validation` and `commerce/low_stock` enforce rules and emit alerts.
- **Then** site owners add storefront features by installing a plugin without editing theme templates.

---

## Technical Plan (Architecture)

### Architectural Rationale: 62 Boundary Hooks and 16 Standard Slots

1. **Process-Boundary & IPC Economics:** WordPress executes PHP hooks in shared process memory. OpenDash isolates plugins and theme `functions.js` inside `--plugin-worker` over binary IPC (`\x00ODIPC2\x00` / `\x00ODIPC3\x00`). Placing hooks at **coarse-grained lifecycle, batch, or page boundaries** alongside write-time projections (`filter:entry/view`, `filter:seo/head`) and `SiteCacheEpoch`-invalidated LRU caches avoids N+1 IPC serialization overhead.
2. **Declarative Manifests Replace Historical WP Registration Hooks:** CPTs, taxonomies, field groups, Studio blocks, routes, cron jobs, admin pages, metaboxes, columns, dashboard widgets, and assets stay declarative in `manifest.json` / `theme.json`.
3. **Parameterized Context + Pre-Wired Convention Slots:** Canonical hook identifiers pass structured context (`type_key`, `slot`, `view`, `mode`, `category`) instead of generating thousands of combinatorial hook names, while 16 pre-wired `od_hook` slots give plugins uniform storefront/theme placement.

### 7-Domain Strategic Catalog (`25 -> 62 Hooks/Filters + 16 Standard Slots`)

#### Summary by Wave and Domain

| Domain | Wave | Filter Hooks | Async Hooks | Standard Slots | Primary Capabilities |
| --- | --- | --- | --- | --- | --- |
| **1. Declarative Admin & Login UI Slots** | **Wave 1** | 4 | 0 | — | Login slots (`before_form`/`after_form`/`footer`), Admin notices, shell badges, batch table row actions |
| **3. Auth, Admin Users & Customer Lifecycles** | **Wave 1** | 2 | 10 | — | Post-password login guard, 2FA-accurate login/logout events, user/customer CRUD & registration guard |
| **6A. Outbound Mail Pipeline** | **Wave 1** | 1 | 2 | — | Playground mail capture/suppression, custom mail routing, delivery status auditing |
| **4. Content Trash/Restore, Render & Navigation** | **Wave 2** | 2 | 2 | — | Trash/restore events, epoch-cached per-entry HTML transform, batch nav menu filter |
| **5. Media & Taxonomy Lifecycles** | **Wave 2** | 2 | 4 | — | Metadata-only upload validation, post-upload CDN/job triggers, term save/delete hooks |
| **6B. SEO & Public Edge Interception** | **Wave 2** | 3 | 0 | — | `robots.txt` filter, async `sitemap_index_worker` entry injection, smart 404 interception |
| **2. Standard Public & Storefront `od_hook` Slots** | **Wave 3** | 0 | 0 | 16 | Pre-wired template slots in `opendash-starter`, `opendash-storefront`, and `commerce/*.html` |
| **7. Extended Commerce Lifecycle & Cart Validation** | **Wave 3** | 1 | 4 | — | Add-to-cart validation filter, refund/low-stock/review async hooks in `commerce` namespace |
| **Total New** | **Waves 1–3** | **15** | **22** | **16** | **37 new hooks/filters + 16 convention slots (`62` total hooks/filters)** |

#### Domain 1 — Declarative Admin & Login UI Slots (Wave 1 · 4 Core Filters)
- `filter:admin/login_slot` (`before_form` | `after_form` | `footer`), `filter:admin/notices`, `filter:admin/shell_slot` (`topbar_start` | `topbar_end` | `sidebar_footer`), and `filter:admin/row_actions` (single-IPC batch per visible table page). Specified completely in [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md).

#### Domain 2 — Standard Public & Storefront `od_hook` Convention Slots (Wave 3 · 16 Slots)
- **Editorial / Global Templates (`6`):** `body_open`, `header_after`, `footer_before`, `entry_before_content`, `entry_after_content`, `archive_before_loop` in `opendash-starter` and `opendash-storefront`.
- **Storefront & Commerce Templates (`10`):** `shop_before_loop`, `shop_after_loop`, `product_before_summary`, `product_after_price`, `product_after_add_to_cart`, `product_after_summary`, `cart_before_items`, `cart_after_totals`, `checkout_before_submit`, `order_received_after` in `cms/crates/opendash-server/src/builtin_themes/commerce/*.html` and `opendash-storefront`.

#### Domain 3 — Auth, Admin Users & Storefront Customers (Wave 1 · 2 Core Filters + 10 Async Hooks)
- `filter:auth/before_login`, `auth/after_login`, `auth/login_failed`, `auth/after_logout`, `user/after_create`, `user/after_update`, `user/after_delete`, `filter:customer/before_register`, `customer/after_register`, `customer/after_login`, `customer/after_update`, `customer/after_delete`. Specified completely in [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md).

#### Domain 4 — Content Trash/Restore, Body Render & Navigation (Wave 2 · 2 Async Hooks + 2 Core Filters)
- `content/after_trash`, `content/after_restore`, `filter:content/render_html` (per-entry HTML transform cached in `ExtensionRenderCache` under `SiteCacheEpoch` and sanitized via `document`), and `filter:nav/menu_items` (batch menu tree filter cached by `(SiteCacheEpoch, menu_key, locale, is_customer_logged_in)`).

#### Domain 5 — Media & Taxonomy Lifecycles (Wave 2 · 2 Core Filters + 4 Async Hooks)
- `filter:media/before_upload` (metadata-only preflight—filename, mime, size, sha256, uploader role—without streaming binary bytes over IPC), `media/after_upload`, `media/after_delete`, `filter:taxonomy/prepare_save`, `taxonomy/after_save`, `taxonomy/after_delete`.

#### Domain 6A & 6B — Outbound Mail (Wave 1) + SEO & Public Edge (Wave 2) (4 Core Filters + 2 Async Hooks)
- **Wave 1 (`6A`):** `filter:mail/before_send`, `mail/after_send`, `mail/send_failed` (detailed in [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md)).
- **Wave 2 (`6B`):** `filter:seo/robots_txt` (cached per `SiteCacheEpoch`), `filter:seo/sitemap_entries` (integrated inside `sitemap_index_worker` during asynchronous `sitemap_index_rows` materialization—never running live worker IPC on `GET /sitemaps/{part}`), and `filter:public/not_found` (smart redirect/shortlink check on 404 fallback).

#### Domain 7 — Extended Commerce Lifecycle & Validation (Wave 3 · 1 Custom Filter + 4 Custom Async Hooks)
- Emitted on the existing `commerce` custom bus (`commerce/*` hooks and `filter:commerce/*` filters): `filter:commerce/cart_validation`, `commerce/order_refunded`, `commerce/low_stock`, `commerce/review_submitted`, `commerce/review_approved`.

### Locked Architectural Decisions

| Decision Area | Locked Choice | Rationale |
| --- | --- | --- |
| **Admin SPA UI Rendering** | **Strict Declarative JSON Blocks Only** | Eliminates XSS and credential exfiltration inside React Admin (`AdminContributionRenderer` invariant) and enforces Style A consistency. |
| **Safe Mode Isolation** | **Safe Mode Skips Auth/UI/Mail Extensions** | Locks out all plugins/theme scripts so administrators can recover `/admin` login; `smtp_test` bypasses mail hooks in normal mode (Safe Mode itself disables outbound SMTP with `503`). |
| **Secret Redaction** | **Zero Credentials / Reset Tokens in Payloads** | Passwords, Argon2 hashes, TOTP secrets, session/CSRF tokens, and `auth_password_reset` mail bodies are redacted or omitted from extension payloads. |
| **Batch vs Loop Dispatch** | **Page / Batch / Entry Boundaries Only** | Prevents N+1 IPC saturation of `--plugin-worker` semaphore pools. |
| **Database Schema** | **Zero SQL Migrations Across Waves 1–3** | Subscriptions live in existing manifest JSON (`plugins`, `runtime_theme_revisions`); caches live in memory keyed by `SiteCacheEpoch`. |

---

## Alternatives Considered

| Alternative | Why Rejected |
| --- | --- |
| **Port 500–2,500 fine-grained WP-style hooks (`the_title`, `gettext`, per-field filters)** | Worker IPC per loop item multiplies latency and saturates `--plugin-worker` pools; coarse boundary hooks + projections + `.mo` l10n achieve equivalent flexibility without runtime bottlenecks. |
| **Allow arbitrary HTML/JS injection in Admin Login & Shell slots** | Violates [`ADMIN_UI_STYLE_A.md`](../contracts/ADMIN_UI_STYLE_A.md) and introduces credential-harvesting XSS inside `/admin`. |
| **Combine Waves 1–3 into one monolithic PR** | Touches Core, Engine, Server, Admin, Mail, Media, Taxonomy, Sitemap, Built-in Themes, and Commerce simultaneously; splitting into 3 cohesive waves keeps each PR auditable and independently rollback-safe. |

---

## Non-Functional Requirements

- **Security:** Declarative Admin URLs pass strict allowlist checks (same-origin `/` or `#/` inside Admin; `filter:admin/login_slot` permits `/` and parsed `https://` with hostname labeling and clamps button variants away from `primary`). `filter:auth/before_login` executes only after password verification to prevent enumeration timing oracles and worker-pool DoS.
- **Performance:** Dedicated bounded LRU caches (`LoginSlotCache`, `AdminUiSlotCache`, `ExtensionRenderCache`) keyed by `SiteCacheEpoch::global().current()` eliminate repeated IPC on warm reads (`Bypass` active in Dev Mode). `FilterAdminUi` enforces `800ms`/call and `1500ms`/phase deadlines and fails open.
- **Backward Compatibility:** Existing plugins and themes continue running without manifest edits; all new hooks are opt-in under `manifest_schema: 4` and `ThemeFunctionsSpec`.

---

## Detailed Implementation Plan

*(This Master Plan is the umbrella roadmap for 3 implementation waves; exact per-file target tables for Wave 2 and Wave 3 reside in their dedicated child design specifications.)*

### Target Files to Create/Modify

- **Wave 1 (`extensibility-hooks-wave1`):** Complete 91-file target inventory and `Slice S01..S06` contracts defined in [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md).
- **Wave 2 (`extensibility-hooks-wave2`, planned):** Dedicated Wave 2 spec (`docs/designs/extensibility-hooks-wave2.md`) covering `opendash-core::hooks`, `opendash-engine::{cache,hooks,media,storage}`, `opendash-server::routes`, `cms/sdk/js/opendash.d.ts`, and `docs/contracts/PLUGIN_ABI.md`.
- **Wave 3 (`extensibility-hooks-wave3`, planned):** Dedicated Wave 3 spec (`docs/designs/extensibility-hooks-wave3.md`) covering `cms/crates/opendash-server/src/builtin_themes/`, `cms/crates/opendash-engine/src/storage/commerce/`, `cms/crates/opendash-server/src/routes/commerce/`, and `docs/contracts/PLUGIN_ABI.md`.

### Slice W1: Wave 1 — Declarative Admin & Login UI Slots, Auth/User/Customer Lifecycle & Outbound Mail Hooks

- **Goal:** Ship Domain 1 (`4` Admin UI filters), Domain 3 (`2` auth/customer filters + `10` async hooks), and Domain 6A (`filter:mail/before_send`, `mail/after_send`, `mail/send_failed`) as specified in [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md).
- **Dependencies:** None (baseline `c052c0ba` on `main`).
- **File Ownership:** Full 91-file inventory across `cms/crates/{opendash-core,opendash-engine,opendash-server,opendash-plugin-sdk}`, `cms/sdk/js`, `cms/admin`, `cms/l10n`, and `docs/contracts/PLUGIN_ABI.md` owned by Slices `S01..S06` in [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md).
- **Acceptance Criteria:**
  - [ ] `filter:admin/login_slot`, `filter:admin/notices`, `filter:admin/shell_slot`, and `filter:admin/row_actions` render via Style A primitives, return empty payloads in `--safe-mode`, and pass `check_admin_style_a.py` + `check-i18n.mjs --strict`.
  - [ ] Auth/User/Customer hooks omit credentials/tokens, fire `auth/after_login` strictly after 2FA completion, and skip `filter:auth/before_login` in `--safe-mode`.
  - [ ] `filter:mail/before_send` handles all mail categories, redacts `auth_password_reset` bodies, stops `mail_hook_depth >= 1` recursion, and supports `{ decision: "suppress", handled: true }` even when SMTP is disabled.
- **Rollback:** Revert the single Wave 1 merge commit on `main`; zero SQL migrations exist.

### Slice W2: Wave 2 — Content Trash/Restore, Media/Taxonomy Lifecycles, Navigation & Public Edge Filters

- **Goal:** Author `docs/designs/extensibility-hooks-wave2.md` and implement Domain 4 (`content/after_{trash,restore}`, `filter:content/render_html`, `filter:nav/menu_items`), Domain 5 (`filter:media/before_upload`, `media/after_{upload,delete}`, `filter:taxonomy/prepare_save`, `taxonomy/after_{save,delete}`), and Domain 6B (`filter:seo/robots_txt`, `filter:seo/sitemap_entries`, `filter:public/not_found`).
- **Dependencies:** `Slice W1` (reuses `HookExecutionMode` patterns, `SiteCacheEpoch` invalidation, and `OD_BOOTSTRAP_JS` `_CORE_FILTERS` dispatch).
- **File Ownership:** `docs/designs/extensibility-hooks-wave2.md` (plus Wave 2 implementation files in `opendash-core`, `opendash-engine`, `opendash-server`, `opendash-plugin-sdk`, `cms/sdk/js`, and `docs/contracts/PLUGIN_ABI.md` scoped in that spec).
- **Acceptance Criteria:**
  - [ ] `filter:media/before_upload` receives upload metadata only without transferring binary file payloads over IPC.
  - [ ] `filter:content/render_html`, `filter:nav/menu_items`, and `filter:seo/robots_txt` invalidate on `SiteCacheEpoch::global().bump()`; `filter:seo/sitemap_entries` executes inside `sitemap_index_worker` rather than public HTTP GET requests.
  - [ ] `filter:public/not_found` runs with Safe Mode fail-open and bounded latency.
- **Rollback:** Revert the single Wave 2 merge commit on `main`; zero SQL migrations exist.

### Slice W3: Wave 3 — Standard Theme/Storefront `od_hook` Convention Slots & Extended Commerce Hooks

- **Goal:** Author `docs/designs/extensibility-hooks-wave3.md`, place the `16` standard `{{ od_hook("...") }}` convention slots across `opendash-starter`, `opendash-storefront`, and built-in `commerce/*.html`, and implement the `5` Domain 7 extensions (`filter:commerce/cart_validation`, `commerce/order_refunded`, `commerce/low_stock`, `commerce/review_submitted`, `commerce/review_approved`).
- **Dependencies:** `Slice W2` (completes core hook infrastructure before standardizing storefront templates).
- **File Ownership:** `docs/designs/extensibility-hooks-wave3.md` (plus Wave 3 built-in theme templates, commerce engine/server handlers, SDK types, and `docs/contracts/PLUGIN_ABI.md` scoped in that spec).
- **Acceptance Criteria:**
  - [ ] All 16 standard `od_hook` slots render an empty string without spawning worker IPC when no handler is subscribed, and inject sanitized fragments when subscribed via `filter:render/slot`.
  - [ ] All 5 Commerce hooks/filters uphold existing validation, concurrency, and post-commit `MutationLease` guarantees.
- **Rollback:** Revert the single Wave 3 merge commit on `main`; zero SQL migrations exist.

---

### Verification Plan

| Stage | Verification Commands | Required Pass Criteria |
| --- | --- | --- |
| Design Docs | `python3 cms/scripts/check-plans.py --self-test && python3 cms/scripts/check-plans.py` ; `git diff --check` | Valid relative Markdown links, EGM slice contracts, zero unresolved placeholders or open questions. |
| Wave 1 | `python3 cms/scripts/check-tier1-fast.py` ; `npm --prefix cms/admin run build` ; `python3 cms/scripts/run-tests.py --changed` ; Playwright E2E | All 19 CI gates (including `node --test "cms/admin/scripts/test-*.mjs"`, `check_admin_style_a.py`, `check-i18n.mjs --strict`), Rust crates, and Playground login/mail/row-action E2E pass. |
| Wave 2 | `python3 cms/scripts/check-tier1-fast.py` ; `python3 cms/scripts/run-tests.py --changed` | Media/taxonomy/nav/content/edge hook integration suites pass without IPC budget regressions. |
| Wave 3 | `python3 cms/scripts/check-tier1-fast.py` ; `python3 cms/scripts/run-tests.py --changed` | Built-in theme & storefront template slot coverage + Commerce cart/refund/stock/review hook tests pass. |

**Reference Links:** [`extensibility-hooks-wave1.md`](extensibility-hooks-wave1.md) · [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md) · [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md) · [`ADMIN_UI_STYLE_A.md`](../contracts/ADMIN_UI_STYLE_A.md) · [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md) · [`SITEMAP.md`](SITEMAP.md)
