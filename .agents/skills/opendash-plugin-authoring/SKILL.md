---
name: opendash-plugin-authoring
description: Guides authoring, customizing, and validating OpenDash CMS Plugin V1-V4 packages, isolated SQLite databases, custom routes, jobs, admin pages, metaboxes, and JS/WASM handlers.
---

# OpenDash Plugin Authoring (`opendash-plugin-authoring`)

Use this skill whenever designing, writing, porting, or validating an **OpenDash CMS Plugin** (`plugins/<slug>/`) locally on disk or remotely via `/mcp` / `/api/v1/plugins/*`.

## Step 0 — Runtime Contract Probe (Zero-Drift Guard)

Before authoring a plugin, probe the target OpenDash host's live contract:
1. **Local CLI Mode:** Run `opendash docs --ai` and `opendash schema plugin` (if an `opendash` binary is available).
2. **Remote MCP Mode:** Read `opendash://docs/ai` and `opendash://schemas/plugin`.
3. **Precedence Note:** Live `PluginManifest` and `PluginPermissions` allow additional top-level keys (`text_domain`, `hook_priority`, `render_cache`, `declarations`, `field_groups`, `settings_schema`, `cron`) and stricter `id` rules (`validate_package_id`: lowercase `[a-z0-9-]`, **no** underscores `_`) than older JSON Schema summaries — always treat [plugin-manifest-and-packaging.md](./references/plugin-manifest-and-packaging.md) as canonical.
4. **In-Repo Maintainer Check:** Run `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift` inside the OpenDash repo to verify zero drift against `cms/crates/`.

---

## Modular Reference Map (Load Only What You Need)

- Package layout, ceilings, `manifest.json` (`23` keys), `permissions` (`27` keys), `manifest_schema` `3..=4` gates & `public_assets`: [plugin-manifest-and-packaging.md](./references/plugin-manifest-and-packaging.md)
- Warm Worker Pool, Boa JS runtime signatures, `od.db.*` SQLite, `od.jobs.*`, `od.emit`/`applyFilters`, `od.customer.*`, `od.commerce.*` + `filter:commerce/checkout_redirect`, `od.media.*`, `od.taxonomy.*`, `od.crypto.*`, `od.mail.send`, `od.http.request`: [js-runtime-db-and-jobs.md](./references/js-runtime-db-and-jobs.md)
- HTTP `routes` (`mount: root|scoped`, `accepts_multipart`, cookies/redirects), `31` action vs `28` route capabilities, 3-tier `templates/*.html`, `admin_extensions.admin_pages` & `editor_panels` metaboxes: [routes-templates-and-admin-ui.md](./references/routes-templates-and-admin-ui.md)

---

## Standard Authoring Workflows

### A. Local Filesystem, CLI & `@opendash/sdk` Workflow (Supports Binaries & WASM)
1. Scaffold or author `plugins/<slug>/` (`opendash new plugin <slug>` when binary is built). Keep `<slug>` `validate_package_id`-clean (`3..=64` `[a-z0-9-]`, no `_`); tighten to **`<= 32` chars** whenever shipping custom `blocks/`.
2. Choose **zero-build JS (`entrypoint: "plugin.js"`, Boa script mode — `manifest_schema: 3` or `4`)** unless native Wasm (`plugin.wasm`) is specifically required. Always set `manifest_schema` (`3` or `4`) and `min_host_version` cleanly.
3. Author `plugin.js` (top-level handler registration only; **no** ES `export`/`import`, **no** top-level `od.kv`/`od.db` calls), `templates/*.html`, optional `assets/*` (`public_assets` requires `manifest_schema: 4`), `blocks/` (`max 32` trusted declarative blocks, no `<helper>.html` partials), and `languages/*.{pot,po,mo}`.
4. Optionally test JS handlers offline with the `@opendash/sdk` test harness (`cms/packages/opendash-sdk/`).
5. Validate statically (supports both runtime folders and `.zip` archives) and against OpenDash CLI before packing:
   ```bash
   python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py <plugin_dir_or_zip>
   ```
   Pass `--opendash-bin <path_to_opendash>` when available. If authoring a compiled WASM plugin workspace (`Cargo.toml`, `asconfig.json`, `target/`, `node_modules/`), compile `plugin.wasm` and stage runtime ABI files or run `opendash pack plugin <src_dir>` into a `.zip` before validating/installing (keep ZIP `<= 5 MiB`, total decoded `<= 10 MiB`, files `<= 104`).

### B. Remote Live CMS Workflow (`/mcp` `plugin_code:write` or REST `/api/v1/plugins/*`)
Requires `Role::Admin` + matching scope (`full_stack_developer` preset recommended; `Editor` receives `403`).
1. Call `list_plugins` first, then `create_plugin` (or inspect files with `list_plugin_files` / `read_plugin_file`). Pass `?encoding=base64` / `encoding: "base64"` only on valid Schema-4 `assets/*` files (`plugin.wasm` and raw `.mo` remote reads/writes are blocked).
2. **Remote Upload Rules (`content` & Schema-4 `assets/*` `content_base64`):**
   - `manifest.json`, `plugin.js`, `templates/*.html`, `blocks/*`, and `languages/*.{pot,po}` take UTF-8 `content` (`<= 512 KiB` single text file; `<= 50` files / `<= 4 MiB` MCP batch). Writing or deleting `languages/*.po` or calling `reload_plugin` automatically compiles & syncs sibling `.mo` catalogs (`<= 256 KiB` `.mo` / `MAX_PLUGIN_FILES = 104`).
   - Schema-4 `assets/*` additionally support `content_base64` (`<= 2.5 MiB` decoded via MCP, `<= 8 MiB` binary / `12 MiB` HTTP body via REST `PUT /api/v1/plugins/{slug}/files/{*path}`, `<= 6 MiB` REST batch) across the `14` `public_asset_mime` extensions with magic-byte + anti-polyglot validation. **`assets/*.svg`, `assets/*.html`, `assets/*.sql`, `assets/*.txt`, `plugin.wasm`, and direct `.mo` writes remain forbidden remotely** (`plugin.wasm` still requires local folder / ZIP upload).
3. Write `manifest.json`, `plugin.js`, `templates/*.html`, `blocks/*`, `languages/*.po`, and Schema-4 `assets/*` via `write_plugin_files` / `write_plugin_file`.
4. Run `validate_plugin`, fix any reported errors, call `reload_plugin` (evicts warm worker pool, syncs `.po` → `.mo` & re-syncs registry), and obtain owner confirmation before `toggle_plugin` (never leave unapproved plugins enabled on production sites).
5. **Day-2 Runtime Operations (`settings`, `logs`, `jobs`, `actions`):** Inspect settings (`get_plugin_settings` with redacted secrets) and update with explicit `version >= 1` / `If-Match` (`update_plugin_settings`), query `list_plugin_logs` & `list_plugin_jobs`, retry failed jobs (`retry_plugin_job`), or trigger safe admin actions (`run_plugin_action`; actions with `content_restore`/`content_purge` capabilities are blocked `403`, and Safe Mode returns `503`).
