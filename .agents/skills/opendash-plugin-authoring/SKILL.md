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

- Package layout, ceilings, `manifest.json` (`23` keys), `permissions` (`25` keys), `manifest_schema` `1..=4` gates & `public_assets`: [plugin-manifest-and-packaging.md](./references/plugin-manifest-and-packaging.md)
- Warm Worker Pool, Boa JS runtime signatures, `od.db.*` SQLite, `od.jobs.*`, `od.emit`/`applyFilters`, `od.customer.*`, `od.media.*`, `od.taxonomy.*`, `od.crypto.*`, `od.mail.send`, `od.http.request`: [js-runtime-db-and-jobs.md](./references/js-runtime-db-and-jobs.md)
- HTTP `routes` (`mount: root|scoped`, `accepts_multipart`, cookies/redirects), `29` action vs `26` route capabilities, 3-tier `templates/*.html`, `admin_extensions.admin_pages` & `editor_panels` metaboxes: [routes-templates-and-admin-ui.md](./references/routes-templates-and-admin-ui.md)

---

## Standard Authoring Workflows

### A. Local Filesystem, CLI & `@opendash/sdk` Workflow (Supports Binaries & WASM)
1. Scaffold or author `plugins/<slug>/` (`opendash new plugin <slug>` when binary is built). Keep `<slug>` `validate_package_id`-clean (`3..=64` `[a-z0-9-]`, no `_`); tighten to **`<= 32` chars** whenever shipping custom `blocks/`.
2. Choose **zero-build JS (`entrypoint: "plugin.js"`, Boa script mode — `manifest_schema >= 3`)** unless native Wasm (`plugin.wasm`) is specifically required. Set `manifest_schema` (`1..=4`) and `min_host_version` cleanly.
3. Author `plugin.js` (top-level handler registration only; **no** ES `export`/`import`, **no** top-level `od.kv`/`od.db` calls), `templates/*.html`, optional `assets/*` (`public_assets` requires `manifest_schema: 4`), `blocks/` (`max 32` `csec` blocks, no `<helper>.html` partials), and `languages/*.{pot,po,mo}`.
4. Optionally test JS handlers offline with the `@opendash/sdk` test harness (`cms/packages/opendash-sdk/`).
5. Validate statically (supports both runtime folders and `.zip` archives) and against OpenDash CLI before packing:
   ```bash
   python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py <plugin_dir_or_zip>
   ```
   Pass `--opendash-bin <path_to_opendash>` when available. If authoring a compiled WASM plugin workspace (`Cargo.toml`, `asconfig.json`, `target/`, `node_modules/`), compile `plugin.wasm` and stage runtime ABI files or run `opendash pack plugin <src_dir>` into a `.zip` before validating/installing (keep ZIP `<= 5 MiB`, total decoded `<= 10 MiB`, files `<= 104`).

### B. Remote Live CMS Workflow (`/mcp` `plugin_code:write` or REST `/api/v1/plugins/*`)
1. Call `list_plugins` first, then `create_plugin` (or inspect files with `list_plugin_files` / `read_plugin_file`).
2. **Critical Remote Upload Constraint (Text-Only UTF-8):** Unlike Themes, remote plugin editing (`write_plugin_file`, `write_plugin_files`, and `/api/v1/plugins/{slug}/files/*`) accepts **UTF-8 `content` strings only** — **no `content_base64`** is supported (`<= 512 KiB` per text file; `<= 50` files / `<= 4 MiB` per batch). Author `plugin.wasm` or binary `public_assets` (`.png`, `.woff2`, etc.) via Local Folder / ZIP install instead.
3. Write `manifest.json`, `plugin.js`, `templates/*.html`, `blocks/*`, and UTF-8 `public_assets` (`assets/*.{css,js,mjs}`) via `write_plugin_files` / `write_plugin_file`.
4. Run `validate_plugin`, fix any reported errors, call `reload_plugin` (evicts warm worker pool & re-syncs registry), and obtain owner confirmation before `toggle_plugin` (never leave unapproved plugins enabled on production sites).
