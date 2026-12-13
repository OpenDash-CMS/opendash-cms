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

## Project installation and updates

**1.4.0 is a candidate. Download URLs below are templates pending publication.** A theme author needs Python 3.11+, an existing writable project and a host that discovers project skills under `.agents/skills/`. No CMS checkout, Git, server shell or admin login is needed to install. The helper runs locally with standard library modules only. Use a trusted single-user workspace, close other writers and back up before updating.

1. Obtain the version, full source commit, helper SHA-256 and metadata SHA-256 via an independently trusted Owner announcement. Stop if any pin is missing. Download into a new directory outside your project. Replace the placeholders before running.
2. Download the helper from that commit. Compare its checksum with the trusted helper pin **before** running Python. Do not use a checksum supplied only by the downloaded files.

```bash
COMMIT='<full 40-character commit>'
HELPER_SHA='<trusted helper sha256>'
PIN='<trusted metadata sha256>'
VERSION=1.4.0
PROJECT='/absolute/path/to/project'
curl -fLO "https://raw.githubusercontent.com/OpenDash-CMS/opendash-cms/$COMMIT/cms/packages/opendash-theme-kit/distribution.py"
shasum -a 256 distribution.py
```

On Windows use `Get-FileHash -Algorithm SHA256 .\distribution.py` and compare the hexadecimal digest. On Linux use `sha256sum distribution.py`. If the digest differs from HELPER_SHA, discard the download. Use a native path without symlinks or junctions. Python may be invoked with `py -3.11` on Windows.

3. Download all three assets from the pinned tag. Verify the archive offline. Confirm the reported source commit matches COMMIT. The SHA256SUMS file alone does not authenticate the release.

```bash
URL="https://github.com/OpenDash-CMS/opendash-cms/releases/download/theme-kit-v$VERSION"
META="opendash-theme-kit-$VERSION.json"
curl -fLO "$URL/$META"
curl -fLO "$URL/opendash-theme-kit-$VERSION.zip"
curl -fLO "$URL/SHA256SUMS"
python3 -I distribution.py verify --metadata "$META" --sha256 "$PIN"
```

4. Only after verification succeeds, run the following commands. Every operation returns zero on success. Stop on a nonzero exit.

```bash
python3 -I distribution.py install --project "$PROJECT" --metadata "$META" --sha256 "$PIN"
python3 -I distribution.py status --project "$PROJECT"
```

The installer copies only the seven skill folders. It leaves project instructions and other skills alone. Keep the private receipt, transaction files and one previous set in `.agents/opendash-theme-kit/` out of Git. Restart the host or reload skills. In a fresh session request `$opendash-theme List available blocks and field types on my staging site, read only, then stop.` Check live capabilities before writing. Stop if discovery, scope or a required feature is unavailable.

### Updating and recovery

- For manual 1.3.0 installs, first back up your work. Move only the seven matching skill folders you own out of the project. Preserve local edits separately. Disable conflicting global copies in the host. The installer refuses to adopt unmanaged folders. Repeating the identical install is safe.
- For a managed installation repeat steps 1–3 with a newer release and its own pins, then run `python3 -I distribution.py update --project "$PROJECT" --metadata "$META" --sha256 "$PIN"`. Same-version replacements and implicit downgrades are rejected.
- Run `python3 -I distribution.py rollback --project "$PROJECT"` to restore the previous managed set offline. Only one previous version is retained. Verify status, reload and repeat discovery.
- If interrupted, stop other writers. Run status to recover the last committed receipt or retry the first install if no receipt exists. A held lock means another operation is active. Never delete a lock or journal to force an update. If unexpected files, local edits or inconsistent state block recovery, preserve the entire project and restore from a known backup or reconcile manually. Receipt hashes detect drift, not malicious control of the local account.

### Compatibility and evidence

| Component | Evidence and limits |
| --- | --- |
| 1.3.0 K11 | Main debug binary SHA-256 d780621b259181891fcdea45fca4f5f654fc924c1e1313f01918831aa4322c16. Theme V1 service and Commerce shop, scripted REST and HTTP MCP, independent REST service and MCP shop on loopback. |
| 1.4.0 candidate | Same Theme V1 skills plus managed distribution. See the K12 verification record in the source repository for the exact tested archive and binary. No independent author retest implied. |
| Tagged CMS v0.4.0 and other builds | Compatibility unverified. Server version alone is insufficient. Discover live schemas and permissions. Commerce must be enabled for the shop. |
| Tooling | Python 3.11+ for installation. Project discovery is host dependent. Playwright with Chrome and jsonschema are only required for the full browser acceptance harness. |

### Maintainer checklist

Use a clean reviewed commit on Linux or macOS with CPython 3.11, Git and K10 dependencies. Run `python3.11 cms/packages/opendash-theme-kit/distribution.py build --out /absolute/new-directory` outside the checkout as the output target. K10 checks run automatically. Only inventory-listed Git blobs are used. Normalize working files to Git LF bytes. Only .DS_Store and Python bytecode under __pycache__ are skipped in public trees. The release contains a deterministic stored ZIP, format 1 metadata with file hashes and SHA256SUMS. Maximum sizes are 1 MiB metadata, 65 MiB ZIP, 256 entries, 16 MiB per file and 64 MiB total payload.

Build twice on the same host, compare bytes, verify the exact assets and complete the installed-kit trials. Record the source SHA and trusted pins including distribution.py. Keep release artifacts separate from the legacy exports below.

After explicit Owner approval only, record the CMS Latest tag. Use the exact tested commit and a new tag matching `theme-kit-v` plus plugin.json version. Create a separate release with Latest disabled (`--latest=false`), attach exactly the three verified files and never overwrite a tag or asset. Verify the tag target, re-download and verify assets, confirm CMS Latest is unchanged and publish the pins through the trusted channel. Stop and notify the Owner on mismatch. Do not run the CMS binary release workflow for a kit.


## Legacy export for development

Directory export replaces its destination. Only use new empty paths. Do not point this tool at installed skills.

Inside the OpenDash repository, the bundled skills are already active via `.agents/skills/`. To export a standalone, zero-dependency plugin directory (for `~/.gemini/config/plugins/opendash-theme-kit` or external projects) or a distributable `.zip`:

```bash
# Export for inspection in a new path:
python3 cms/packages/opendash-theme-kit/pack-plugin.py --out ./dist/new-kit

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
