# OpenDash Theme, Plugin & Stitch Conversion Kit (`opendash-theme-kit`)

Portable **Antigravity Plugin** & Agent Skills V3 bundle (`v1.3.0`) for converting **Google Stitch** designs into production-ready **OpenDash CMS** themes & live sites over MCP / REST v1, authoring Theme Format V1 & Open Plugin V1–V4 packages, and running multi-viewport Playwright + non-active `--preview-theme` QA.

## Included Skills

- **`opendash-stitch-to-theme`** — 6-phase Stitch MCP extraction, prototype sanitization (`audit_stitch_html.py`), IA/block reuse mapping (`blocks/<slug>/`), singular `--od-*` design tokens, and remote website conversion (`remote-site-assembly.md` + `--preview-theme` QA).
- **`opendash-theme-authoring`** — Canonical `theme.json` (`tailwind: "runtime"`), singular `--od-{color,font,radius,spacing,shadow}-*` + `--od-token-*`, 69 `core/*` blocks & 20 `core/*` `use_field_set` presets (`core/icon` + 9 Commerce storefront blocks, props, global `/assets/opendash-commerce.{css,js}` shell & 9 Core Commerce pages; reference built-in `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`), automatic server `.po` → `.mo` compilation, `remote-site-assembly.md`, `od_query`/`od_customer()`, `functions.js`, `blueprint.json` (`/api/v1/blueprint/apply` + `media[].{media_id,data_base64}` + Contact Forms CRUD), static validator (`check_theme_quality.py`), and contract sync checker (`sync_contract_check.py`).
- **`opendash-plugin-authoring`** — Canonical `manifest.json` (`manifest_schema` `1..=4`, `min_host_version`, `23` manifest & `27` permission keys), `od.commerce.*` & `filter:commerce/checkout_redirect` Payment Gateway ABI (`cms/examples/plugins/vietqr-webhook-plugin/`), Schema-4 remote binary `assets/*` (`content_base64` with magic-byte & anti-polyglot validation), auto `.po` → `.mo`, runtime ops (`settings`, `logs`, `jobs`, `actions`), `od.db`, `od.jobs`, `od.emit`/`applyFilters`, `29` action vs `26` route caps, `admin_pages`, `metabox`, `templates/`, and static validator (`check_plugin_quality.py`).
- **`opendash-theme-qa`** — Isolated temporary-site & remote non-active preview browser QA (`--preview-theme` via `OPENDASH_TOKEN` + `page.route` keeping origin & CSP intact) across `1440×900`, `1024×768`, `390×844`, and `320×568` (`visual_qa_runner.py`), `PluginFallback` / `templates/plugins/` override checks, plus OpenDash Studio Mode 1 & Mode 2 verification.

## Files in This Source Package

- Manifest: [plugin.json](./plugin.json)
- Routing rules: [AGENTS.md](./rules/AGENTS.md)
- Standalone bundler: [pack-plugin.py](./pack-plugin.py)

## Exporting & Installing Locally

Inside the OpenDash repository, the 4 skills are already active via `.agents/skills/`. To export a standalone, zero-dependency plugin directory (for `~/.gemini/config/plugins/opendash-theme-kit` or external projects) or a distributable `.zip`:

```bash
# Export directly into your global Antigravity plugins folder:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ~/.gemini/config/plugins/opendash-theme-kit

# Or build a distributable ZIP archive:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ./dist/opendash-theme-kit.zip

# Verify bundle integrity and self-contained relative links:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
```
