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

## Remote acceptance on disposable sites

Use an existing debug executable and Python with Playwright, Chrome and jsonschema. The operator builds a new ZIP or passes the same previously verified artifact with --kit and --sha256. From the CMS repository run:

```bash
python3 cms/scripts/test_theme_kit_acceptance.py
python3 cms/scripts/remote_theme_e2e.py --binary "$CMS_BINARY"
python3 cms/scripts/remote_theme_e2e.py --binary "$CMS_BINARY" --agents
```

The first E2E command covers both service and shop via REST and HTTP MCP. Narrow with --transport rest or mcp and --case service or shop. The second requires two independent fresh clients, REST service and MCP shop. On a trusted single-user POSIX machine the operator creates a private temporary client directory per trial. Only expose the installed skills, connection helper, test URL and brief. A fresh instruction context is not a filesystem sandbox. Never run an untrusted client with access to the operator's account.

After READY give the client its assigned directory. In that directory use `from connection import request`. Send a relative GET path with request(path) or POST JSON with request(path, body). For MCP use /mcp with tools/list and tools/call. Use the assigned transport only. The helper supplies no credential. The operator sends authentication only to its own fixed loopback site. Do not use external URLs, repository files, Admin, server files or CLI. Discovery must include the active block list. The operator supplies synthetic data. Do not seed, activate or publish. Finish with request("done") or cancel with request("abort"). Close the channel before QA. Timeout is 15 minutes per client. If isolated access or a fresh agent is unavailable mark BLOCKED. Never count the recipe runner as independent evidence.

| Brief | Source → destination | Editable index section |
| --- | --- | --- |
| Appointment process | opendash-starter → demo-service | node ID and CSS class appointment-steps, heading property Appointment steps |
| Product selection advice | opendash-storefront → demo-shop | node ID and CSS class selection-guide, heading property Selection guide |

The agent designs the section and writes the template and block using remote operations. The operator checks four routes at four widths, packs the inactive candidate before edits, saves the same node through the Builder API and checks the editor frame and public page. The operator stops that site before installing identical bytes on a second empty site via Admin. It checks the original heading, provisions data independently and repeats the edit with another value. Keep only redacted digests and results. A failed check stops the run. Clean up only the owned temporary site and session. This procedure does not constitute release approval.
