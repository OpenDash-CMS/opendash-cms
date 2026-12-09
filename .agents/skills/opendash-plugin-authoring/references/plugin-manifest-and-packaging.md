# OpenDash Plugin Package, Manifest & Schema Gates (`manifest.json`)

## 1. Canonical Folder Layout (`plugins/<slug>/`) & Package Ceilings

```text
<slug>/
├── manifest.json                      # Required: PluginManifest V1..V4 (<= 64 KiB)
├── plugin.js                          # Boa ES2024 script entrypoint (XOR plugin.wasm; <= 2 MiB; schema >= 3)
├── plugin.wasm                        # OR isolated Wasmi Wasm binary (<= 2 MiB; opendash_run () -> i32)
├── README.md                          # Optional documentation (<= 10 MiB)
├── templates/
│   └── <view>.html                    # Optional Tier-2 plugin HTML templates (<= 256 KiB/file)
├── blocks/                            # Max 32 declarative blocks (no helper partials; manifest.id <= 32)
│   └── <kebab-slug>/
│       ├── block.json                 # BlockSchema V1 (schema_version: 1, id: "<plugin_id>/<slug>", render: "render.html")
│       └── render.html                # Trusted MiniJinja template (<= 256 KiB)
├── assets/                            # Schema 4 ONLY (declared in "public_assets", <= 5 segments; remote content_base64 allowed except plugin.wasm/.svg/.html)
│   ├── store.css                      # <= 2 MiB for css/js/mjs
│   └── badge.png                      # <= 8 MiB REST / 2.5 MiB MCP for magic-byte verified raster/font binaries (NO .svg/.html/.sql/.txt!)
└── languages/
    ├── <text_domain>.pot
    ├── <text_domain>-<locale>.po      # <= 256 KiB/file; remote write/delete/reload auto-compiles sibling .mo
    └── <text_domain>-<locale>.mo      # Synced automatically from .po (remote raw .mo uploads blocked)
```

### Hard Package & ID Constraints (`plugin/package.rs`, `id.rs`)
- **Package Ceilings:** Max `5 MiB` ZIP (`MAX_PLUGIN_ZIP_BYTES`), max `10 MiB` decoded (`MAX_UNCOMPRESSED_TOTAL_BYTES`), max **`104` total files** in package (`MAX_PLUGIN_FILES`; note `128` is the runtime bounded read cap in `read_templates_dir_bounded`), max directory depth `4`, zero symlinks, zero hidden `.` files/dirs, zero ASCII case-folding collisions (`consistent_package_paths`), and **never** include both `plugin.js` and `plugin.wasm`. When writing/deleting/reloading `languages/<stem>.po` remotely, sibling `.mo` files count toward `MAX_PLUGIN_FILES = 104` and the `10 MiB` package ceiling pre-write; `assets/*` are strictly limited to the `14` `public_asset_mime` extensions (`css|js|mjs|png|jpg|jpeg|webp|gif|avif|ico|woff2|woff|ttf|otf`, **no `.svg`/`.html`/`.sql`/`.txt`**) with magic-byte + anti-polyglot verification.
- **Runtime-Only ABI Files:** Runtime folders and `.zip` packages allow only ABI files (`manifest.json`, `plugin.js` XOR `plugin.wasm`, optional `README.md`, `blocks/`, `templates/*.html`, `languages/*.{pot,po,mo}`, and schema-4 `assets/`). Never ship Rust/AssemblyScript build trees (`Cargo.toml`, `Cargo.lock`, `target/`, `node_modules/`, `package.json`, `src/`, `assembly/`); run `opendash pack plugin <dir>` to strip build artifacts into a validated `.zip`.
- **`manifest.id` Rule (`validate_package_id`):** Must be `3..=64` chars, `[a-z0-9-]` only (**no underscores `_`**), cannot start or end with `-`, and cannot be `"core"` or `"legacy"`.
- **Plugin Custom Blocks Rule (`PackageBlockOptions::for_plugin`):** Whenever `blocks/` is non-empty:
  1. **Both `manifest.id` and every `<kebab-slug>` must be `<= 32` `[a-z0-9-]` chars** (`valid_kebab_segment_with_limit(..., 32)`).
  2. Max **`32`** custom blocks per plugin.
  3. Valid `category` values (`BlockCategory`): `"layout"`, `"media"`, `"interactive"`, `"content"`, `"marketing"`, `"template"`, `"plugin"`.
  4. Plugin blocks use trusted MiniJinja validation (`AutoEscape::Html`, inline `<style>`/`<script>` allowed; only unclosed `<style>`/`</style`, NUL bytes, and `OD_*` internal nonce markers are blocked), while `blocks/<slug>/<helper>.html` helper partials remain **forbidden** in plugin packages.
- **`plugin.wasm` Contract:** Must export `opendash_run () -> i32` and `memory`, and import only `opendash_v1:{host_get_input_len,host_read_input,host_write_output,host_call,host_last_resp_len,host_read_last_resp}` plus optional `env:abort` (zero WASI).

---

## 2. Top-Level `manifest.json` Keys (`23` Canonical Keys)

`PluginManifest` uses `#[serde(deny_unknown_fields)]` — unknown top-level keys fail immediately.

<!-- contract:plugin-manifest-fields:start -->
| Field | Required | Schema & Validation Rules |
| --- | --- | --- |
| `id` | Yes | Package ID (`3..=64` `[a-z0-9-]`, no `_`, not `core`/`legacy`; **`<= 32`** if `blocks/` is non-empty) |
| `version` | Yes | SemVer 2.0.0 string (`"1.0.0"`) |
| `api_version` | Yes | Integer `1` |
| `manifest_schema` | No* | Integer `1..=4` (defaults `1`; required `2`/`3`/`4` per capability gate below) |
| `min_host_version` | Conditional | SemVer minimum host (`>= "0.1.0"`, or `>= "0.1.1"` for trash/restore/purge); **required** for schema `4`, v3 features, and private field grants |
| `text_domain` | No | Extension translation domain matching l10n catalog files |
| `name` | Yes | Human display name (`1..=100` chars) |
| `description` | No | Summary string (`<= 500` chars) |
| `entrypoint` | No | `"plugin.js"` (schema `>= 3`) or `"plugin.wasm"` (defaults `"plugin.wasm"`) |
| `permissions` | No | `PluginPermissions` object (27 allowlisted permission keys) |
| `hooks` | No | Array of `HookEvent` strings or `{ "event": "...", "priority": 10 }` (`manifest_schema >= 4` for priority or custom `<ns>/<ev>`) |
| `filters` | No | Array of `FilterEvent` strings (`filter:...`) or `{ "event": "...", "priority": 10 }` (requires `manifest_schema >= 3`; `4` for priority/custom) |
| `hook_priority` | No | Integer default priority (`0` default) |
| `actions` | No | Array of `{ id, title, required_role?: "admin"\|"editor", capabilities? }` |
| `routes` | No | Up to `32` `ExtensionRouteDecl` entries (requires `manifest_schema >= 3`; `accepts_multipart` requires `4`) |
| `render_cache` | No | `"by_route"` (default), `"global"`, or `"none"` (`!= "by_route"` requires `manifest_schema >= 3`) |
| `declarations` | No | `{ content_types, taxonomy_definitions, field_groups, options_pages }` (preserves site data on disable/uninstall) |
| `editor_panels` | No | Up to `16` `action` or `metabox` panels (requires `manifest_schema >= 2`; `mode: "metabox"` requires `>= 3`) |
| `settings_schema` | No | Array of Unified `FieldSpec` items (`type: "secret"` masks secrets; requires `manifest_schema >= 3`) |
| `cron` | No | Up to `8` scheduled declarations `{ id, schedule, description? }` (requires `manifest_schema >= 3`) |
| `public_assets` | No | Schema **`4` ONLY**: allowlisted `assets/...` public paths served at `/plugins/<slug>/assets/...` (`<= 5` segments, 14 MIME exts, no `.svg`) |
| `admin_extensions` | No | Requires `manifest_schema >= 2`: `{ schema_version: 1, columns?, dashboard_widgets?, admin_pages? }` (`admin_pages` requires `>= 3`) |
| `field_groups` | No | Top-level sugar merged into `declarations.field_groups` (requires `>= 2`; **cannot** coexist with `declarations.field_groups`) |
<!-- contract:plugin-manifest-fields:end -->

---

## 3. `PluginPermissions` (`27` Canonical Keys)

<!-- contract:plugin-permissions-fields:start -->
| Field | Type & Allowed Values |
| --- | --- |
| `sqlite` | Array of `"kv_read"`, `"kv_write"`, `"db_read"`, `"db_write"`, `"db_migrate"`, `"db"` (all `db*` -> isolated `database/plugins/<id>.db`) |
| `http` | Array of allowed `http://` / `https://` endpoint URLs or `"*"` / `"https://*"` (`manifest_schema >= 4`, ports `80`/`443` only, SSRF-guarded) |
| `network` | Array of structured grants `{ scheme?: "http"\|"https", host, port?, methods?, path_prefix? }` |
| `content_read` | Array of CPT keys or `["*"]` (empty forbids private/draft reads unless `content_read_all_public` grants public reads) |
| `content_read_all_public` | Boolean (`manifest_schema >= 3`): grants reading published public entries across types |
| `content_write` | Array of CPT keys or `["*"]` for `od.content.save` |
| `content_read_private` | Array of `{ content_type, field_keys }` (`manifest_schema >= 2` + `min_host_version`; `"*"` forbidden; requires base `content_read`) |
| `content_write_private` | Array of `{ content_type, field_keys }` (`manifest_schema >= 2` + `min_host_version`; `"*"` forbidden; requires base `content_write`) |
| `taxonomy_read` | Boolean (`manifest_schema >= 3`) for `od.taxonomy.list` |
| `taxonomy_write` | Boolean (`manifest_schema >= 4`) for `od.taxonomy.{create,update,delete}` |
| `media_read` | Boolean (`manifest_schema >= 3`) for `od.media.get` |
| `media_write` | Boolean (`manifest_schema >= 4`) for `od.media.{upload,delete}` |
| `site_options_read` | Boolean (`manifest_schema >= 3`) for `od.site.options` |
| `plugin_settings_read` | Boolean (`manifest_schema >= 3`) for `od.settings.get` |
| `plugin_secrets_read` | Array of `snake_case` keys matching `type: "secret"` in `settings_schema` (`manifest_schema >= 3`, `"*"` forbidden) |
| `content_delete` | Array of CPT keys or `["*"]` for soft-trashing entries (`manifest_schema >= 3`) |
| `content_trash_read` | Array of CPT keys or `["*"]` (`manifest_schema >= 3` + `min_host_version >= "0.1.1"`) |
| `content_restore` | Array of CPT keys or `["*"]` (`manifest_schema >= 3` + `min_host_version >= "0.1.1"`; admin action isolated) |
| `content_purge` | Array of CPT keys or `["*"]` (`manifest_schema >= 3` + `min_host_version >= "0.1.1"`; admin action isolated) |
| `mail_send` | Boolean for `od.mail.send` (blocked in Recovery Safe Mode) |
| `customer_read` | Boolean (`manifest_schema >= 3`) for `od.customer.{get,getByEmail,list,verifyPassword}` |
| `customer_write` | Boolean (`manifest_schema >= 3`) for `od.customer.{create,update,updateMeta}` |
| `commerce_read` | Boolean (`manifest_schema >= 4` + `min_host_version >= "0.2.0"`) for `od.commerce.getOrder` |
| `commerce_write` | Boolean (`manifest_schema >= 4` + `min_host_version >= "0.2.0"`) for `od.commerce.{markOrderPaid,updateFulfillment,addOrderNote}` (also satisfies `commerce_read`) |
| `jobs_enqueue` | Boolean (`manifest_schema >= 4`) for persistent `od.jobs.{enqueue,status}` |
| `custom_hooks_emit` | Up to `64` valid custom hook/filter patterns (`<ns>/<event>`, `<ns>/*`, `filter:<ns>/<event>`, `filter:<ns>/*`; `manifest_schema >= 4`) |
| `render_trusted_html` | Boolean (default `true`; affects rendered template/fragment trust behavior) |
<!-- contract:plugin-permissions-fields:end -->

---

## 4. `manifest_schema` & `min_host_version` Upgrade Gates

| Gate Level | Triggered When Declaring Any Of These | Mandatory Fields |
| --- | --- | --- |
| **Schema `>= 2`** | `field_groups`, `editor_panels` (`action`), `admin_extensions` (`columns`/`dashboard_widgets`), `content_read_private`, `content_write_private` | `manifest_schema >= 2` (plus `min_host_version` required for `content_*_private`; root `field_groups` cannot duplicate `declarations.field_groups`) |
| **Schema `>= 3`** | `admin_extensions.admin_pages` (checks `>= 3`), **plus with `min_host_version` required:** `entrypoint: "plugin.js"`, `filters`, `routes`, `settings_schema`, `cron`, `render_cache != "by_route"`, `content_read_all_public`, `taxonomy_read`, `media_read`, `site_options_read`, `plugin_settings_read`, `customer_read`/`customer_write`, `plugin_secrets_read`, `content_delete`, `declarations.options_pages`, `editor_panels` `mode: "metabox"`, any hook other than `page/after_save`, `content/before_save`, `content/after_save` | `manifest_schema >= 3` + `min_host_version` (and `min_host_version >= "0.1.1"` whenever `content_trash_read`, `content_restore`, or `content_purge` is used) |
| **Schema `4`** | `public_assets` (accepted **only** when `manifest_schema == 4`), `permissions.commerce_read`, `permissions.commerce_write`, `permissions.custom_hooks_emit`, `permissions.media_write`, `permissions.taxonomy_write`, `permissions.jobs_enqueue`, `permissions.http` wildcard `"*"`/`"https://*"`, `HookSubscriptionDecl` `priority` or custom `<ns>/<ev>` / `filter:<ns>/<ev>` (incl. `filter:commerce/checkout_redirect`), `routes[].accepts_multipart`, capability `"custom_hooks"`, `"media_write"`, `"taxonomy_write"`, `"jobs"`, `"commerce_read"`, `"commerce_write"` | `manifest_schema: 4` + `min_host_version` unconditionally (`>= "0.2.0"` for Commerce Host ABI); forbids legacy `blocks.json`/`admin-extensions.json` files; requires `consistent_package_paths` & existing `public_assets` files (`<= 5` segments, 14 extensions `css\|js\|mjs\|png\|jpg\|jpeg\|webp\|gif\|avif\|ico\|woff2\|woff\|ttf\|otf`, **no `.svg`**) |
