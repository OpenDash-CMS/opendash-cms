# OpenDash Theme & Stitch Conversion Kit (`opendash-theme-kit`)

Portable **Antigravity Plugin** & Agent Skills bundle for converting **Google Stitch** designs into production-ready **OpenDash CMS** themes, authoring Theme Format V1 packages, and running multi-viewport Playwright + Studio QA.

## Included Skills

- **`opendash-stitch-to-theme`** — 6-phase Stitch MCP extraction, prototype sanitization (`audit_stitch_html.py`), IA/block reuse mapping, and end-to-end conversion workflow.
- **`opendash-theme-authoring`** — Canonical `theme.json` (including `"tailwind": "runtime"`), 54 `core/*` Token-First blocks (and low-token MCP `list_blocks` digest + `get_block_schema`), custom `BlockSchema` V1, HTML5 `<!-- od:layout {"key":"main"} -->` & pure MiniJinja query helpers, `functions.js`, l10n, `blueprint.json`, static validator (`check_theme_quality.py`), and contract sync checker (`sync_contract_check.py`).
- **`opendash-theme-qa`** — Isolated temporary-site browser QA across `1440×900`, `1024×768`, `390×844`, and `320×568` (`visual_qa_runner.py`) plus OpenDash Studio Mode 1 & Mode 2 verification.

## Files in This Source Package

- Manifest: [plugin.json](./plugin.json)
- Routing rules: [AGENTS.md](./rules/AGENTS.md)
- Standalone bundler: [pack-plugin.py](./pack-plugin.py)

## Exporting & Installing Locally

Inside the OpenDash repository, the 3 skills are already active via `.agents/skills/`. To export a standalone, zero-dependency plugin directory (for `~/.gemini/config/plugins/opendash-theme-kit` or external projects) or a distributable `.zip`:

```bash
# Export directly into your global Antigravity plugins folder:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ~/.gemini/config/plugins/opendash-theme-kit

# Or build a distributable ZIP archive:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ./dist/opendash-theme-kit.zip

# Verify bundle integrity and self-contained relative links:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
```
