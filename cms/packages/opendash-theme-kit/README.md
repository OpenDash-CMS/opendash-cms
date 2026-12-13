# OpenDash Theme Development Kit

Start with `$opendash-theme`, your site URL, a configured MCP or REST connection and a goal. Keep tokens out of prompts. No CMS checkout is needed for remote authoring. Browser checks and local scripts require their respective tools.

## Example requests

- `$opendash-theme Dựng theme cửa hàng gốm qua MCP trên staging, dùng sản phẩm hiện có. Dừng để mình duyệt trang chủ.`
- `$opendash-theme Kiểm tra theme hiện tại qua REST ở chế độ chỉ đọc. Báo section nào chưa sửa được trong Builder.`
- `$opendash-theme Chỉ đổi màu chữ hero sang màu primary trên theme thử nghiệm, giữ nguyên các chỉnh sửa Studio.`

## Included Skills

- **opendash-theme-release** — check the exact candidate, approval and recovery path. Use the QA verification matrix before handing off a ZIP or deploying a site.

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

## Maintaining the offline reference in the CMS checkout

The Core example uses the embedded registry and the same field discovery and expansion code as the site. It reads no site data. Run from the repository root after schema changes. Review the diff before committing. End users only need the installed kit and a connection.

```bash
cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --write
cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --check
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py
python3 cms/packages/opendash-theme-kit/pack-plugin.py --self-test
```

## Contract checks

From the CMS checkout run `python3 cms/packages/opendash-theme-kit/check_contract.py --check`. This is the local Tier 1 and Linux governance gate. Windows runs the portable package tests. Rust and locked dependencies are required for the full check. Run the same command with `--write` to regenerate only core-catalog.json, then review the diff. Rust owns expanded field defaults and nested sets. Fix prose and recipes manually. For icon drift review the output of `python3 cms/scripts/generate-icons.py` separately.

| Input | Checks |
| --- | --- |
| Core catalog | Exact exporter bytes, embedded IDs, manifests, expanded schemas, sets, variants and packaged copy |
| service and shop recipe.json | source_slug, new_slug, heading, blueprint_version, case data, media, menus, form and nested builder_blocks |
| blueprint-and-seed, commerce-remote, remote-operations | JSON shape, nested Core block_id, block_ids, use_field_set, props keys and literal options. The duplicate node example must remain a negative example. |
| theme-layout, templates-and-helpers, remote-site-assembly, continuity, verification-matrix | Partial JSON examples with required top-level keys. Delivery tests also exercise checkpoint normalization. |

The EXAMPLES table classifies JSON fences by filename and order. Register new examples explicitly. Dynamic media and form references, custom blocks, runtime permissions and host-only extensions require live verification. Static checks do not certify a complete blueprint import.
