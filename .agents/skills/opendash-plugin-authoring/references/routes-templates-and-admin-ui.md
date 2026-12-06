# Plugin HTTP Routes, Capabilities, 3-Tier Templates & Admin Extensions

## 1. Custom HTTP Routes (`manifest.routes`)

Plugins may declare up to **`32`** `ExtensionRouteDecl` items (`manifest_schema >= 3`, `min_host_version` required):

| Field | Rules & Allowed Values |
| --- | --- |
| `id` | Unique `kebab-case` (`1..=64` chars), bound in JS via `od.addRoute(id, handler)` |
| `method` | `"GET"`, `"POST"`, `"PUT"`, `"PATCH"`, `"DELETE"` (`"GET"` + `"webhook"` is forbidden) |
| `path` | Starts with `/`, `<= 128` chars, `<= 8` segments, `:param` segments (`1..=32` `[A-Za-z_][A-Za-z0-9_-]*`) unique per path |
| `access` | `"public"` (`/p/{pkg}/*` or `/api/public/p/{pkg}/*`), `"session"` (editor/admin), `"admin"` (admin-only `/api/p/{pkg}/*`), `"webhook"` (raw body + `signature_headers`) |
| `mount` | `"scoped"` (default prefix) or `"root"` (clean site URLs like `/cart`, `/shop/:slug`; **cannot** bind `"/"` or reserved system roots `api`, `admin`, `auth`, `oauth`, `mcp`, `assets`, `themes`, `plugins`, `uploads`, etc.) |
| `accepts_multipart` | Boolean (`manifest_schema >= 4`): only allowed on `"POST"\|"PUT"\|"PATCH"` when `access != "webhook"`; streams up to `16 MiB` (`8` files, `8 MiB`/file, `64` text fields) exposing `payload.files[].upload_token` for `od.media.upload` |
| `capabilities` | Explicit per-route capability array (strongly recommended for least privilege; see allowlist differences below) |
| `cache` | `"by_route"` (default), `"global"`, or `"none"` |

### Request Isolation & `OdRouteResponse`
- **Auth Cookie Redaction:** Core session/CSRF cookies (`session`, `od_session`, `opendash_session`, `od_csrf`, `od_customer_session` and `__Host-`/`__Secure-` variants) are unconditionally stripped from `payload.cookies` and `payload.headers["cookie"]`, and cannot be forged via response `cookies`. Use `payload.customer` (`OdCustomerView | null`) to identify logged-in storefront customers.
- **Response Fields:** `{ status?, content_type?, layout?: "standalone" | "theme", headers?, cookies?, redirect?, body?, body_base64?, template?, data?, json?, title? }`:
  - Returning `{ template: "cart.html", data: {...}, title: "Cart" }` on public/root HTML routes defaults `layout` to `"theme"`; `/api/p/*` authenticated admin iframe routes strictly enforce `"standalone"` framing (`frame-ancestors 'self'`, `X-Frame-Options: SAMEORIGIN`, injecting `window.__OD_ADMIN__ = { pluginId, csrfToken, role, apiBase, adminApiBase }`).
  - Binary responses support `body_base64` up to `4 MiB`.

---

## 2. Capability Allowlists (`31` Action vs `28` Route) & Empty-Array Semantics

| Surface | Allowed Capability Tokens | Empty `capabilities: []` Behavior |
| --- | --- | --- |
| **Actions (`31`)** | `kv_read`, `kv_list`, `kv_write`, `kv_delete`, `db_read`, `db_write`, `db_migrate`, `http`, `mail_send`, `taxonomy_read`, `taxonomy_write`, `media_read`, `media_write`, `site_options_read`, `plugin_settings_read`, `plugin_secrets_read`, `customer_read`, `customer_write`, `commerce_read`, `commerce_write`, `custom_hooks`, `jobs`, `log`, `content_read`, `content_read_private`, `content_write`, `content_write_private`, `content_delete`, **`content_trash_read`**, **`content_restore`**, **`content_purge`** | `actions.rs` passes `Some(&[])` — **denies every capability-scoped op**. Always list every needed capability! |
| **Routes (`28`)** | Same `28` tokens **excluding** `content_trash_read`, `content_restore`, `content_purge` (lifecycle admin actions only) | `lifecycle.rs` passes `None`: **denies all Package 4 ops** (`custom_hooks`, `media_write`, `taxonomy_write`, `jobs`, `commerce_read`, `commerce_write`), while falling back to manifest `permissions` for pre-P4 ops. Always declare explicit `capabilities` for least privilege! |

- **Additional Constraints:**
  - `content_read_private` / `content_write_private` capabilities require both `content_read` / `content_write` capabilities AND non-empty matching `permissions.content_*_private`.
  - Any action declaring `content_restore` or `content_purge` cannot combine them with each other or with `kv_write`/`kv_delete`, `db_write`/`db_migrate`, `content_write`, `content_delete`, `commerce_write`, `http`, or `mail_send` — and is blocked (`403`) over remote `/api/v1/plugins/{slug}/actions/{action}` and MCP `run_plugin_action`.

### Remote Plugin Runtime Operations (`/mcp` & `/api/v1/plugins/{slug}/*`)
Installed plugins expose day-2 operational endpoints (`Role::Admin`, Safe Mode returns `503` on mutations/actions/retries):
- **Settings CAS + Redacted Secrets:** `GET /api/v1/plugins/{slug}/settings` (`get_plugin_settings`) masks `type: "secret"` values and returns `ETag: "vN"` / `version`; `PUT .../settings` (`If-Match`) and `update_plugin_settings` require explicit `version >= 1`.
- **Logs & Persistent Jobs:** `GET /api/v1/plugins/{slug}/logs` (`list_plugin_logs`), `GET .../jobs` (`list_plugin_jobs`), and `POST .../jobs/{job_id}/retry` (`retry_plugin_job`).
- **Actions:** `POST /api/v1/plugins/{slug}/actions/{action}` (`run_plugin_action` blocking `content_restore` / `content_purge`).

---

## 3. 3-Tier Theme-Overridable Plugin Templates (`templates/**/*.html`)

- **Resolution Chain (`storage/plugin_templates.rs`):**
  1. **Tier 1:** Active Theme `templates/plugins/<plugin_id>/<rel>.html`
  2. **Tier 2:** Plugin default `plugins/<slug>/templates/<rel>.html` (`rel` must be safe relative `.html`, `<= 256 KiB` in package)
  3. **Tier 3:** Core / generic theme fallback
- Render from route HTML outputs (`{ template, data, title, layout: "theme" }`) or programmatically inside JS/Wasm via `od.renderTemplate(name, data?)` (`{ html, tier, template }`).
- **Custom Post Types Owned by Plugin (`TemplateResolution::PluginFallback`):** If a plugin declares CPT `product` and ships `templates/single-product.html` or `templates/archive-product.html`, those render automatically whenever the active theme lacks a CPT-specific `single-product.html` override (before falling back to generic `single.html`/`archive.html`).

---

## 4. Admin Extensions (`admin_extensions`) & Editor Metaboxes (`editor_panels`)

### `admin_extensions` (`schema_version: 1`, `manifest_schema >= 2`; `admin_pages >= 3`)
- **`columns` (`<= 16`):** Add custom entry-list columns (`local_key`, `label`, `type_keys`, `field_key`, `format`: `"text"|"badge"|"link"`, `order`, optional `action_id`). `local_key` must be unique `snake_case` and never occupy `core*`, `layout*`, `title`, `slug`, `status`, `version`, `id`, `author`, `comments`, `trash`, `quick_edit`, `post`, `page`, `category`, or `tag`.
- **`dashboard_widgets` (`<= 8`):** `{ local_key, title, description?, kind: "stat"|"list"|"status"|"action", route_id?, action_id?, order, required_role: "admin"|"editor" }`. Any `action_id` must exist in `manifest.actions`.
- **`admin_pages` (`<= 16`, plugin-only):**
  - Register custom sidebar pages (`AdminPageDecl`: `render_mode: "declarative" | "iframe"`, optional `parent_menu`: `"top_level"|"content"|"appearance"|"site-tools"|"system"|"settings"|"plugin:<parent_key>"` with max 1-level nesting; reference example in `cms/examples/plugins/vietqr-webhook-plugin/`).
  - `render_mode: "iframe"` **requires** `route_id`; whenever `route_id` is set, the route **must** be `mount: "scoped"`, `method: "GET"`, `access: "admin" | "session"`, with **no** `:param` segments.
  - **Role Consistency:** `required_role: "editor"` cannot point to a route with `access: "admin"`.

### `editor_panels` (`<= 16`, `manifest_schema >= 2`; `mode: "metabox"` requires `>= 3` + `min_host_version`)
- **`local_key`:** Must be unique across both `editor_panels` and `declarations.field_groups` (cannot start with `core:`/`layout:`).
- **`mode: "action"`:** Requires non-empty `action_id` (existing in `manifest.actions`) and `button_label`; `min_edit_role` cannot be lower than the action's `required_role`.
- **`mode: "metabox"`:**
  - Must declare `fields` (`1..=32` declarative items) and/or `render_route_id` (`height` optional `120..=2000` px).
  - Declarative `fields[]` support types `"text"`, `"textarea"`, `"number"`, `"checkbox"`, and `"select"` (`1..=100` options with `value` `<= 64` chars).
  - Cross-validation: `render_route_id` must be a parameterless `Scoped` `GET` route (`admin` or `session`), `min_view_role: "editor"` cannot reference an `admin` route, `save_action_id` must exist in `manifest.actions`, and `min_edit_role` cannot be lower than `save_action_id`'s `required_role`.
