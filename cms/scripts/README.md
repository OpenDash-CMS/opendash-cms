# Build, Packaging, Standards, CodeGraph & Test Scripts (`cms/scripts/`)

## Overview

`cms/scripts/` contains operational tooling covering workspace builds, grouped fast Rust testing, worktree management, release/feed packaging, architecture/documentation/i18n gates, CodeGraph indexing/querying, shared helpers, performance benchmarks, site seeders, and Playwright E2E suites. See also [workspace verification commands](../../README.md#kiểm-chứng-tại-workspace).

## Interface

### Build, Worktree, Packaging & Test Runners

| Script | Purpose & CLI Interface |
| --- | --- |
| [`run-tests.py`](run-tests.py) | Grouped & change-aware multi-crate Rust test runner (`--list`, `--check`, `--changed`, `--group <...>`, `--filter`, `--runner <auto\|nextest\|cargo>`, `--no-unit`, `--no-fast-test`, `--release`, `--dry-run`, `--self-test`). |
| [`worktree.py`](worktree.py) | Shared-`main` Git worktree helper (`create`, `list`, `remove`, `clean-cache`, `--self-test`) managing `../worktrees/<agent>-<slug>` (or `../../worktrees/<agent>-<slug>` inside `repos/`), shared `.cargo-target-<agent>`, and `node_modules` links. |
| [`build.ps1`](build.ps1) | Windows build pipeline (`[-Release]`): runs `npm ci && npm run build` in `cms/admin`, then `cargo build --locked -p opendash-server`. |
| [`build-release-linux.sh`](build-release-linux.sh) | Builds static `x86_64-unknown-linux-musl` / `aarch64-unknown-linux-musl` release bundles (`[--out-dir <dir>] [--skip-npm-ci]`). |
| [`package-release.py`](package-release.py) & [`verify-release-artifact.py`](verify-release-artifact.py) | Packages release archives/manifests and validates `SHA256SUMS.txt`, ELF linking, and `--check-config` (`--self-test`). |
| [`bump-version.py`](bump-version.py) & [`test-deploy-scripts.py`](test-deploy-scripts.py) | Synchronizes crate versions (`--check`, `--self-test`) and tests `cms/deploy/` installer scripts offline. |
| [`test_dev_launcher.py`](test_dev_launcher.py) | `unittest` suite covering site-root isolation and launcher behavior in `dev.py`. |

### Standards, Documentation, i18n & CodeGraph

| Script | Purpose & CLI Interface |
| --- | --- |
| [`check-tier1-fast.py`](check-tier1-fast.py) | Parallel static Tier-1 runner (`[--workers 4] [--skip-i18n] [--json] [--dry-run] [--self-test]`): standards, plans, agent artifacts, bump-version/run-tests/worktree/theme-kit checks, `cargo fmt --check`, `check-i18n --strict`, `@opendash/sdk` parity, and `git diff --check`. |
| [`check-standards.py`](check-standards.py) & [`check_admin_style_a.py`](check_admin_style_a.py) | Enforces 7-crate layering (`100%` SQL in `opendash-engine/src/storage/`), Style A UI primitives/tokens, and LOC ratchets (`[--self-test]`). |
| [`check-plans.py`](check-plans.py) | Validates relative Markdown links, `SITEMAP.md` registration, EGM `Approved` provenance, and `docs/verification/` links (`[--self-test]`). |
| [`check-i18n.mjs`](check-i18n.mjs) & [`i18n-inventory.mjs`](i18n-inventory.mjs) | Checks POT/VI Gettext coverage and `check-i18n-inventory.json` dispositions (`[--strict]`). |
| [`codegraph-index-docs.mjs`](codegraph-index-docs.mjs) & [`codegraph-query.mjs`](codegraph-query.mjs) | Indexes contracts/ADRs/specs into local `.codegraph/` and provides cross-platform CodeGraph queries. |

### Content Feeds, Site Runners, Benchmarks & Playwright E2E Suites

- **Feeds & Demo Runners:** [`build-cloud-library.py`](build-cloud-library.py), [`generate-cloud-library-assets.py`](generate-cloud-library-assets.py), [`capture-cloud-library-previews.py`](capture-cloud-library-previews.py), [`build-updates-feed.py`](build-updates-feed.py), [`starter-blog-demo.py`](starter-blog-demo.py) (`starter_blog/`), and [`opendashcms-site.py`](opendashcms-site.py) (`opendashcms_site/`).
- **Shared Helpers & Benchmarks:** [`e2e_helpers.py`](e2e_helpers.py), [`make_baseline_fixture.py`](make_baseline_fixture.py), [`entry_lifecycle_benchmark.py`](entry_lifecycle_benchmark.py), [`sitemap_scale_benchmark.py`](sitemap_scale_benchmark.py), [`sitemap_write_benchmark.py`](sitemap_write_benchmark.py), [`sitemap_storage_benchmark.py`](sitemap_storage_benchmark.py).
- **Live Browser E2E Suites (`*_e2e.py`):** Feature-scoped Playwright suites isolating temporary `OPENDASH_SITE_ROOT` servers (`--binary <path>`), including `cloud_template_library_e2e.py`, `official_update_center_e2e.py`, `auth_security_reset_2fa_sessions_e2e.py`, `universal_builder_v2_e2e.py`, `remote_website_builder_e2e.py`, `opendashcms_site_e2e.py`, `starter_blog_*e2e.py`, and lifecycle/SEO/plugin/theme/i18n acceptance suites.

## Invariants & Verification

- Benchmark and E2E scripts must always isolate site roots via `TemporaryDirectory` (`OPENDASH_SITE_ROOT`) and ephemeral ports—never writing to root `database/` or live server port `18766`.
- Static verification entrypoint: `python3 cms/scripts/check-tier1-fast.py && python3 cms/scripts/check-tier1-fast.py --self-test`.
