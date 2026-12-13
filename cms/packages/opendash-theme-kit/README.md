# OpenDash Theme Development Kit

Start with `$opendash-theme`, your site URL, a configured MCP or REST connection and a goal. Keep tokens out of prompts. No CMS checkout is needed for remote authoring. Browser checks and local scripts require their respective tools.

## Included Skills

- **opendash-theme** — choose a route, discover capabilities, manage approvals, verify and hand off.
- **opendash-theme-design** — turn briefs, sites, HTML, screenshots, Figma and Stitch into editable sections.
- **opendash-stitch-to-theme** — compatibility entry for Stitch extraction.
- **opendash-theme-authoring** — implement Theme V1 using live schemas, blocks, templates, assets and site operations.
- **`opendash-plugin-authoring`** — Canonical `manifest.json` (`manifest_schema` `1..=4`, `min_host_version`, `23` manifest & `27` permission keys), `od.commerce.*` & `filter:commerce/checkout_redirect` Payment Gateway ABI (`cms/examples/plugins/vietqr-webhook-plugin/`), Schema-4 remote binary `assets/*` (`content_base64` with magic-byte & anti-polyglot validation), auto `.po` → `.mo`, runtime ops (`settings`, `logs`, `jobs`, `actions`), `od.db`, `od.jobs`, `od.emit`/`applyFilters`, `29` action vs `26` route caps, `admin_pages`, `metabox`, `templates/`, and static validator (`check_plugin_quality.py`).
- **`opendash-theme-qa`** — Isolated temporary-site & remote non-active preview browser QA (`--preview-theme` via `OPENDASH_TOKEN` + `page.route` keeping origin & CSP intact) across `1440×900`, `1024×768`, `390×844`, and `320×568` (`visual_qa_runner.py`), `PluginFallback` / `templates/plugins/` override checks, plus OpenDash Studio Mode 1 & Mode 2 verification.

## Files in This Source Package

- Manifest: [plugin.json](./plugin.json)
- Routing rules: [AGENTS.md](./rules/AGENTS.md)
- Standalone bundler: [pack-plugin.py](./pack-plugin.py)

## Exporting & Installing Locally

Inside the OpenDash repository, the bundled skills are already active via `.agents/skills/`. To export a standalone, zero-dependency plugin directory (for `~/.gemini/config/plugins/opendash-theme-kit` or external projects) or a distributable `.zip`:

```bash
# Export directly into your global Antigravity plugins folder:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ~/.gemini/config/plugins/opendash-theme-kit

# Or build a distributable ZIP archive:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ./dist/opendash-theme-kit.zip

# Verify bundle integrity and self-contained relative links:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
```
