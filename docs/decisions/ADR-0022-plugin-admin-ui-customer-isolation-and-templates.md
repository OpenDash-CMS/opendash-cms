# ADR-0022 — Plugin Admin Sidebar Pages, Editor Metaboxes, Isolated Customer Accounts & Theme-Overridable Plugin Templates

**Owner:** Owner / Orion · **Date:** 2026-12-05 · **Status:** ACCEPTED (Autonomous Package 3 of 3 per Owner Directive 2026-12-05; [Spec](../designs/open-plugin-ui-metabox-customer-templates.md)).

## Context

Following Package 1 (`#690`, opening themes, Page Builder, global MiniJinja query helpers, Tailwind v4 runtime, and RichText HTML) and Package 2 (`#691`, delivering Warm Worker Pool, isolated per-plugin SQLite `od.db`, full HTTP routes with root mounting, cookies/redirects/binary, `od.crypto`, `od.mail.send`, and Plugin Code authoring), four platform capabilities identified in [ADR-0020 Amendment](../decisions/ADR-0020-open-by-default-trusted-extensions.md#amendment-2026-12-05--complete-open-extension--content-freedom-3-package-roadmap) and Package 2 Non-Goals remain missing to build WooCommerce-scale commerce, membership, and SaaS plugins:

1. **Public Customer Accounts & Sessions:** Plugins currently have CMS `users` (`admin`/`editor`) and stateless storefront cookies, but no standard first-class customer identity layer with strict privilege separation from `/admin`.
2. **Theme-Overridable Plugin Templates:** Plugins render raw HTML strings from JS/Wasm (`{ body, layout: "theme" }`), whereas themes cannot selectively override individual plugin storefront/checkout/product templates cleanly via filesystem conventions.
3. **Custom Admin Sidebar Pages & Rich Plugin Admin UI:** Plugins can declare dashboard widgets and action-generated `ui-schema` forms, but cannot register top-level or nested Admin sidebar menu entries nor mount rich custom interactive UI screens (same-origin iframe views or route-backed declarative screens).
4. **Entry & CPT Editor Metaboxes:** While `editor_panels` supports simple single-button `PanelKind::Action` cards in the entry editor, plugins cannot render structured custom metabox fields or interactive metabox panels inside the Post/Page/CPT editor and synchronize custom saves cleanly with the CMS entry lifecycle.

## Decision

Adopt a four-pillar extension backwards-compatible with `manifest_schema` `1`–`4`:

1. **Isolated Public Customer Identity Layer (`0076_customer_accounts.sql`, `od_customer_session`):**
   - Add `customers` and `customer_sessions` tables (`+7` core schema objects: 2 tables, 2 PK/UNIQUE autoindexes, 3 explicit indexes; total remains well below the 768 warning threshold / 1024 compiled schema budget).
   - Serve storefront auth endpoints under `/api/customer/{register,login,me,logout}` using a dedicated `HttpOnly` cookie (`od_customer_session`) and CSRF header (`X-Customer-CSRF`), plus Admin management under `/api/admin/customers`.
   - Enforce bidirectional strict session separation: `od_customer_session` is rejected (`401`) on all `/auth/*` and `/api/admin/*` routes, while CMS admin `opendash_session` does not authenticate as a customer on `/api/customer/me`. Restore runs `DELETE FROM customer_sessions` after migrations to revoke stale customer sessions while preserving `customers`.
   - Unconditionally redact auth cookies (`session`, `od_session`, `opendash_session`, `od_csrf`, `od_customer_session` including `__Host-`/`__Secure-` variants) from `request.cookies` and `request.headers["cookie"]` across all route access modes (`Public`, `Webhook`, `Session`, `Admin`) and forbid forging them via `Set-Cookie`; inject verified `request.customer` (`CustomerView | null`) on public routes and expose `od.customer.*` host ops + MiniJinja `od_customer()` global helper (bypassing shared `ExtensionRenderCache` whenever `current_customer.is_some()`).

2. **Three-Tier Theme-Overridable Plugin Templates:**
   - Extend plugins (`manifest_schema` `1`–`4`) with `templates/**/*.html` (persisted across folder installs, `accepted_files`, and revision metadata) and active themes with `templates/plugins/<plugin_id>/**/*.html`.
   - Resolve in deterministic order: **Tier 1 Active Theme Override (`templates/plugins/<plugin_id>/<name>.html`) -> Tier 2 Plugin Default (`plugins/<slug>/templates/<name>.html`) -> Tier 3 Core Fallback**.
   - Support `{ template, data, title, layout }` route outputs on public routes (defaulting omitted `layout` to `"theme"`, while keeping `/api/p/{pkg}/*` strictly `"standalone"` and forbidding `layout: "theme"` inside `/api/p/*` admin frames), `od.renderTemplate(name, data)` host calls (threading `themes_root`/`plugins_root` through `WorkerExecParams`), and dedicated `TemplateResolution::PluginFallback` for plugin-owned Custom Post Types (`single-{type}.html` / `archive-{type}.html`) evaluated after CPT-specific theme overrides and before generic `single`/`archive`/`index` theme fallbacks.

3. **Plugin Admin Sidebar Pages (`admin_extensions.admin_pages`) & Framed Admin UI:**
   - Extend `admin_extensions` (existing `admin_extensions` registry table; 0 extra migrations) with `admin_pages` (`manifest_schema >= 3`, `render_mode: "declarative" | "iframe"`, role gating `admin` | `editor`, top-level or `plugin:<parent>` submenu placement, cross-validated against `Scoped`, `GET`, parameterless `manifest.routes`).
   - Serve authenticated `/api/p/{pkg}/*` HTML responses with a fixed strict admin-frame CSP (`frame-ancestors 'self'` + `X-Frame-Options: SAMEORIGIN`, independent of `PublicCspMode`) plus `window.__OD_ADMIN__` CSRF bootstrap (`only` when `require_session` succeeds; public `/p/` and root routes keep `frame-ancestors 'none'` and receive zero admin bootstrap data).
   - Optionally back declarative screens via `GET /api/admin/plugins/{id}/ui-schema?route_id=<id>` with strict role enforcement (`RouteAccess::Admin -> Role::Admin` + `AdminPageDecl.required_role`).

4. **Entry/CPT Editor Metaboxes (`editor_panels` `mode: "metabox"`):**
   - Extend `ManifestActionPanelInput` and `PanelKind::PluginMetabox` cleanly while preserving existing `PanelKind::Action` panels.
   - Support declarative metabox fields (`text`, `textarea`, `number`, `checkbox`, `select`), optional framed custom HTML panel (`render_route_id`), and `save_action_id` invoked post-entry-save (`createEntryComposite` / `updateEntryComposite`) with the persisted `entry_id`, `values`, and `metabox_data`.

## Consequences

- **Positive:** Developers and AI Agents can build complete WooCommerce/Shopify-class plugins (product pricing/SKU metaboxes, orders/analytics sidebar dashboards, customer login & account portals, and theme-customizable storefront templates) on single-binary OpenDash CMS with zero external crates/packages.
- **Trade-offs:** Reserving migration `0076_customer_accounts.sql` adds 5 schema objects to core `opendash.sqlite` (verified well below 75% warning threshold) and requires backup restore session invalidation for `customer_sessions`; `/api/p/` iframe support relies on `require_session` auth boundary to keep `window.__OD_ADMIN__` and `frame-ancestors 'self'` strictly scoped to authenticated Admin SPA framing.
- **Compatibility:** Existing plugins (`manifest_schema` `1`–`4`), `PanelKind::Action`, declarative UI, and Admin sessions remain 100% compatible.
