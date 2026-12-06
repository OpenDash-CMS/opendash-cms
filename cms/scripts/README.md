# Build, Standards, CodeGraph & Test Scripts (`cms/scripts/`)

## Overview

`cms/scripts/` contains operational scripts covering workspace builds, grouped fast Rust testing, release packaging, architecture/documentation/i18n gates, CodeGraph indexing/querying, shared E2E/benchmark helpers, canonical lifecycle benchmarks, and current Playwright live-browser E2E suites. See also the root [workspace verification commands](../../README.md#kiểm-chứng-tại-workspace).

## Interface

### Build, Packaging, Test Runner & Health

| Script | Purpose & CLI Interface |
| --- | --- |
| [`run-tests.py`](run-tests.py) | Grouped & change-aware multi-crate Rust test runner (`--list`, `--check`, `--changed [--base origin/main]`, `--group <theme\|builder\|content\|plugin\|i18n\|site-media-seo\|ops\|core\|all>`, `--filter <pattern>`, `--runner <auto\|nextest\|cargo>`, `--no-unit`, `--no-fast-test`, `--release`, `--dry-run`, `--self-test`). Routes changed files across all 7 crates (with smart wiring-only and `tests/**`-only detection) to per-crate `--lib` / `--test` targets, prefers `cargo-nextest` with target-scoped flags when installed, provisions debug-only `OPENDASH_DEBUG_FAST_TEST` + `OPENDASH_TEST_TEMPLATE_DB` + pre-seeded site template outside `--release`, and canonicalizes temp paths. |
| [`build.ps1`](build.ps1) | Windows build pipeline (`[-Release]`): runs `npm ci && npm run build` in `cms/admin` and `cms/examples/plugins/sample-plugin`, then `cargo build --locked -p opendash-server`. |
| [`build-release-linux.sh`](build-release-linux.sh) | Builds reproducible-input `x86_64-unknown-linux-musl` release bundle (`[--out-dir <dir>] [--skip-npm-ci]`) with `opendash`, `deploy/`, `release-manifest.json`, and `checksums.txt`. |
| [`verify-release-artifact.py`](verify-release-artifact.py) | Verifies release bundle manifest, SHA-256 checksums, secret/runtime file hygiene, static ELF linking on Linux, and `--check-config` (`verify_bundle`, `run_self_test`; accepts `<bundle_dir>` or `--self-test`). |
| [`check-health.ps1`](check-health.ps1) | Executes a single `Invoke-RestMethod` GET check against `http://127.0.0.1:<Port>/api/health` (`[-Port 18766]`) and asserts `status == "ok"`, `database == "ready"`, `scaffold == false`. |
| [`test_dev_launcher.py`](test_dev_launcher.py) | `unittest` suite (`DevLauncherTests`) covering site-root resolution and isolation in root `dev.py`. |
| [`worktree.py`](worktree.py) | Shared-`main` Git worktree helper (`create <slug> --agent <Agent> [--isolated-target \| --force-share-target] [--no-shared-node-modules]`, `list`, `remove <target> [--agent <Agent>] [--delete-branch]`, `clean-cache (--agent <Agent> \| --all)`, `--self-test`): creates sibling worktrees under `../worktrees/<agent>-<slug>` from `origin/main`, safely shares `.cargo-target-<agent>` for sequential lanes (auto-isolating when concurrent) & `node_modules` when `package-lock.json` matches, sets `--worktree user.name`, and unlinks/cleans safely on removal. |

### Standards, Documentation, i18n & CodeGraph (6)

| Script | Purpose & CLI Interface |
| --- | --- |
| [`check-tier1-fast.py`](check-tier1-fast.py) | Parallel static Tier-1 runner (`[--workers 4] [--skip-i18n] [--json] [--dry-run] [--self-test]`): runs standards, plans, agent artifacts, bump-version/run-tests/worktree self-tests, `cargo fmt --check`, `check-i18n --strict`, and `git diff --check` concurrently via `sys.executable`. |
| [`check-standards.py`](check-standards.py) | Static architecture boundary checker (pure Python 3.11+ stdlib; supports `--self-test`), enforcing 7-crate layering rules across [`cms/crates/`](../Cargo.toml) (`opendash-engine/src/storage/` owning 100% production SQL, zero SQL in `opendash-server/src/`, leaf crate isolation, LOC baseline across 7 crates + `cms/admin/`). |
| [`check-plans.py`](check-plans.py) | Validates relative Markdown links, [`docs/designs/SITEMAP.md`](../../docs/designs/SITEMAP.md) coverage/provenance, and `docs/verification/` evidence links (`[--self-test]`). |
| [`check-i18n.mjs`](check-i18n.mjs) | Checks syntax/ownership inventory and per-domain POT/VI/context/plural/placeholder coverage (`[--strict] [--output report.json]`); rejects unknown flags and stale exceptions. Uses the pinned Admin TypeScript AST. |
| [`codegraph-index-docs.mjs`](codegraph-index-docs.mjs) | Verifies canonical contracts, ADRs, and `docs/designs/*.md` (`[--list-sources]` works offline) and runs cross-platform `codegraph init -y` / `codegraph sync` (`codegraph` CLI v1.6+, optional legacy fallback via `CODEGRAPH_ENGINE_PATH`). |
| [`codegraph-query.mjs`](codegraph-query.mjs) | CLI wrapper for CodeGraph v1.6+ (`status`, `explore`, `symbol`, `callers`, `callees`, `impact`, `node`, `callgraph`, `entrypoints`) plus zero-dep canonical doc search (`docs <query>`). |

### Shared Helpers, Baseline Fixture & Performance Benchmark (3)

Shared stdlib test utilities (`e2e_helpers.py`), baseline DB fixture generator, and deterministic lifecycle benchmark runner:

- [`e2e_helpers.py`](e2e_helpers.py) — Shared pure-stdlib helpers (`free_port`, `wait_for_health`, `launch_server`, `stop_server`, `api_json`, `set_cms_locale`, `admin_login`, `make_png`) imported by the kept E2E and benchmark suites.
- [`make_baseline_fixture.py`](make_baseline_fixture.py) — Generates or verifies `cms/fixtures/baseline_0001.sqlite` (`create_baseline_fixture`).
- [`entry_lifecycle_benchmark.py`](entry_lifecycle_benchmark.py) — Canonical S04 baseline-vs-candidate performance benchmark (`--baseline-binary`, `--candidate-binary`, `--artifact-dir`, optional `--sizes`) verifying NFR gates P1–P3 across deterministic 1k/10k/50k fixtures.
- [`sitemap_scale_benchmark.py`](sitemap_scale_benchmark.py) — Isolated native10k/100k sitemap qualification: complete URL/annotation checks, serial/concurrent crawls, restart and600s SQL mutation load.
- [`sitemap_write_benchmark.py`](sitemap_write_benchmark.py) — Paired full Editor saves against offline fixture copies with/without sitemap triggers.
- [`sitemap_storage_benchmark.py`](sitemap_storage_benchmark.py) — Disposable copies of stopped scale fixtures;20ms observed WAL sampling by startup/rebuild/backup/steady phase, native encrypted Stored-ZIP export and source-matched index-size comparison. Exports precede steady writes; backup limits are unchanged.

### Live Browser E2E Suites

Require Python Playwright and Chromium/Chrome (`--binary <path>`, plus script-specific `--artifact-dir` / `--browser` flags):

- [`acf_content_structure_e2e.py`](acf_content_structure_e2e.py) — ACF Content Structure (`0063`) end-to-end CUJ suite covering CPT creation & native `<dialog>` delete, 4-tab Field Groups & entry meta persistence, Taxonomy Term meta/SEO & Editor inline term creation, and Custom Options Pages with multilingual `<LocaleTabs>` & RBAC.

- [`admin_i18n_multilingual_e2e.py`](admin_i18n_multilingual_e2e.py) — Admin i18n and multilingual settings (`0051`) browser journeys.
- [`cms_i18n_completeness_e2e.py`](cms_i18n_completeness_e2e.py) — CMS i18n, author/locale isolation, live TinyMCE refresh and package/override lifecycle (`--binary`, `--site-root`, `--port 0`, `--output`); [`cms_i18n_package_checks.py`](cms_i18n_package_checks.py) supplies isolated native package fixtures.
- [`entry_lifecycle_trash_e2e.py`](entry_lifecycle_trash_e2e.py) — Entry Trash/Restore/Purge, Reading guard, dormant retained-Trash maintenance, Editor vs Admin RBAC, Studio/Editor trashed guards, and plugin host confirmation Chrome E2E suite.
- [`entry_lifecycle_quick_edit_e2e.py`](entry_lifecycle_quick_edit_e2e.py) — Inline Quick Edit, site-timezone `published_at`, single-taxonomy delta, 412 diff + explicit rebase, simultaneous Single Edit + Quick Edit 401/Cancel isolation, trashed-target 409 guard, and 390px mobile Chrome E2E suite.
- [`entry_lifecycle_bulk_actions_e2e.py`](entry_lifecycle_bulk_actions_e2e.py) — Bounded current-page Bulk Actions (broadened `draft_publish` CPT publication, single-taxonomy add/remove/replace, mixed-locale block, Trash/Restore/Admin-only Purge, mixed 200/412 + uncertain reconciliation without replaying successes, EN/VI, 390px mobile) Chrome E2E suite.
- [`manual_redirects_404_e2e.py`](manual_redirects_404_e2e.py) — Manual redirects (301/302), CSV dry-run/import/BOM export, aggregated 404 log, 1-click redirect, `401`/`412` draft recovery, RBAC, and `en`/`vi`/mobile Chrome E2E.

- [`editor_dashboard_media_ux_e2e.py`](editor_dashboard_media_ux_e2e.py) — Admin UX Package 2: 14 Chrome journeys for inline RichText/media history, schema/CAS, Editor context, combined filters, multi-taxonomy, Quick Edit 412/discard, Dashboard, mobile Media, public image ACL and safe bulk deletion.

Use `starter-blog-demo.py seed|inspect|serve|capture --run-name <name>` for the [Starter blog fixture](../fixtures/starter-blog/README.md). Seed creates only a fresh isolated root and never prints credentials. Run `test_starter_blog_demo.py`, `test_dev_launcher.py`, `test_starter_theme_browser.mjs` and the three `starter_blog_*e2e.py` scripts for the acceptance matrix. The [live demo](../../docs/operations/live-main-demo.md) is updated by the Owner.

## Invariants

- **Site data isolation:** Benchmark and E2E scripts must use `TemporaryDirectory` (`OPENDASH_SITE_ROOT` / `OPENDASH_DB_PATH`) and ephemeral loopback ports; they must never write to root `database/`, `themes/`, `plugins/`, `uploads/`, or target a running owner server.
- **Deterministic builds:** [`build.ps1`](build.ps1) and [`build-release-linux.sh`](build-release-linux.sh) use `npm ci` (unless `--skip-npm-ci` is passed) and `cargo --locked` against [`cms/Cargo.lock`](../Cargo.lock), [`cms/admin/package.json`](../admin/package.json), and [`cms/examples/plugins/sample-plugin/package.json`](../examples/plugins/sample-plugin/package.json).
- **No external runtime deps for core gates:** [`check-standards.py`](check-standards.py), [`check-plans.py`](check-plans.py), and [`verify-release-artifact.py`](verify-release-artifact.py) rely strictly on Python 3.11+ stdlib; [`check-i18n.mjs`](check-i18n.mjs) uses Node.js stdlib plus the pinned Admin TypeScript compiler (`npm ci` in `cms/admin/` first).

## Side Effects

- [`build.ps1`](build.ps1) and [`build-release-linux.sh`](build-release-linux.sh) install `node_modules` and write build artifacts into `cms/admin/dist/`, `cms/examples/plugins/sample-plugin/`, and `cms/target/`.
- [`make_baseline_fixture.py`](make_baseline_fixture.py) writes `cms/fixtures/baseline_0001.sqlite` when explicitly executed to regenerate the fixture.
- [`codegraph-index-docs.mjs`](codegraph-index-docs.mjs) initializes or updates the local gitignored `.codegraph/` SQLite index via `codegraph` CLI v1.6+.

## Verification

Run core static and self-test checks from the repository root:

```powershell
python cms/scripts/check-standards.py
python cms/scripts/check-standards.py --self-test
python cms/scripts/check-plans.py
python cms/scripts/check-plans.py --self-test
python cms/scripts/verify-release-artifact.py --self-test
python cms/scripts/run-tests.py --self-test
python cms/scripts/run-tests.py --list
node cms/scripts/check-i18n.mjs --strict
node cms/scripts/codegraph-index-docs.mjs --list-sources
python -m unittest cms/scripts/test_dev_launcher.py
python cms/scripts/worktree.py --self-test
```

- [`studio_ux_polish_e2e.py`](studio_ux_polish_e2e.py) — Package 3 Chrome acceptance: stable opaque preview swaps/CSP/scroll, runtime rebind, sidebar/viewport, one-step patterns/two sources, combined menu save/drag, theme metadata, revision guards and dry-run items. Disposable site only.

- [`admin_ops_ux_e2e.py`](admin_ops_ux_e2e.py): Gói 4 Chrome acceptance on a disposable native site (`--binary`, `--artifact-dir`), using [`admin_ops_ux_journeys.py`](admin_ops_ux_journeys.py) fixtures and journeys.
