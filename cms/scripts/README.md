# Build, Packaging, Standards, CodeGraph & Test Scripts (`cms/scripts/`)

## Overview

`cms/scripts/` contains operational tooling covering workspace builds, grouped fast Rust testing, worktree management, release/feed packaging, architecture/documentation/i18n gates, CodeGraph indexing/querying, shared helpers, performance benchmarks, site seeders, and Playwright E2E suites. See also [workspace verification commands](../../README.md#kiểm-chứng-tại-workspace).

## Interface

### Build, Worktree, Packaging & Test Runners

| Script | Purpose & CLI Interface |
| --- | --- |
| [`run-tests.py`](run-tests.py) | Grouped & change-aware multi-crate Rust test runner (`--list`, `--check`, `--changed`, `--group <...>`, `--filter`, `--runner <auto\|nextest\|cargo>`, `--no-unit`, `--no-fast-test`, `--release`, `--dry-run`, `--self-test`). |
| [`run-e2e.py`](run-e2e.py) | Unified browser E2E discovery, import check, and suite runner across the 7 domain folders under [`e2e/`](e2e/README.md) (`--list`, `--domain <...>`, `--suite <...>`, `--binary <path>`, `--check-imports`, `--dry-run`, `--self-test`). |
| [`worktree.py`](worktree.py) | Shared-`main` Git worktree helper (`create`, `list`, `remove`, `clean-cache`, `--self-test`) managing `../worktrees/<agent>-<slug>` (or `../../worktrees/<agent>-<slug>` inside `repos/`), shared `.cargo-target-<agent>`, and `node_modules` links. |
| [`build.ps1`](build.ps1) | Windows build pipeline (`[-Release]`): runs `npm ci && npm run build` in `cms/admin`, then `cargo build --locked -p opendash-server`. |
| [`build-release-linux.sh`](build-release-linux.sh) | Builds static `x86_64-unknown-linux-musl` / `aarch64-unknown-linux-musl` release bundles (`[--out-dir <dir>] [--skip-npm-ci]`). |
| [`package-release.py`](package-release.py) & [`verify-release-artifact.py`](verify-release-artifact.py) | Packages release archives/manifests and validates `SHA256SUMS.txt`, ELF linking, and `check config` (`--self-test`). |
| [`bump-version.py`](bump-version.py) & [`test-deploy-scripts.py`](test-deploy-scripts.py) | Synchronizes crate versions (`--check`, `--self-test`) and tests `cms/deploy/` installer scripts offline. |
| [`test_dev_launcher.py`](test_dev_launcher.py) | `unittest` suite covering site-root isolation and launcher behavior in `dev.py`. |

### Standards, Documentation, i18n & CodeGraph

| Script | Purpose & CLI Interface |
| --- | --- |
| [`check-tier1-fast.py`](check-tier1-fast.py) | Parallel static Tier-1 runner (`19` CI checks; `[--workers 4] [--skip-i18n] [--json] [--dry-run] [--self-test]`): standards, plans, agent artifacts, bump-version/run-tests/run-e2e/worktree/theme-kit/public-docs/studio-blocks checks, `cargo fmt --check`, `check-i18n --strict`, `@opendash/sdk` parity, and `git diff --check`. |
| [`check-standards.py`](check-standards.py) & [`check_admin_style_a.py`](check_admin_style_a.py) | Enforces 7-crate layering (`100%` SQL in `opendash-engine/src/storage/`), Style A UI primitives/tokens, and LOC ratchets (`[--self-test]`). |
| [`check-plans.py`](check-plans.py) | Validates relative Markdown links, `SITEMAP.md` registration, EGM `Approved` provenance, and `docs/verification/` links (`[--self-test]`). |
| [`check-studio-blocks.py`](check-studio-blocks.py) & [`check_public_docs.py`](check_public_docs.py) | Validates the 87 Core Block manifests/schema contracts and public documentation self-tests/links (`[--self-test]`). |
| [`release_licenses.py`](release_licenses.py), [`prepare_license_review.py`](prepare_license_review.py) & [`audit_licenses.py`](audit_licenses.py) | Dependency/asset license auditing and reproducible `SOURCE.md` / vendor notice packaging (`test_audit_licenses.py`, `test_release_licenses.py`). |
| [`check-i18n.mjs`](check-i18n.mjs) & [`i18n-inventory.mjs`](i18n-inventory.mjs) | Checks POT/VI Gettext coverage and `check-i18n-inventory.json` dispositions (`[--strict]`). |
| [`codegraph-index-docs.mjs`](codegraph-index-docs.mjs) & [`codegraph-query.mjs`](codegraph-query.mjs) | Indexes contracts/ADRs/specs into local `.codegraph/` and provides cross-platform CodeGraph queries. |

### Content Feeds, Site Runners, Benchmarks & Playwright E2E Suites

- **Feeds & Packaging Tools:** [`build-cloud-library.py`](build-cloud-library.py), [`capture-cloud-library-previews.py`](capture-cloud-library-previews.py), and [`build-updates-feed.py`](build-updates-feed.py) *(the `opendashcms-website` runner lives in `OpenDash-CMS/opendashcms-website`; Cloud Template source items live in `OpenDash-CMS/opendash-templates`)*.
- **Shared Helpers & Benchmarks:** [`e2e_helpers.py`](e2e_helpers.py), [`make_baseline_fixture.py`](make_baseline_fixture.py), [`entry_lifecycle_benchmark.py`](entry_lifecycle_benchmark.py), [`sitemap_scale_benchmark.py`](sitemap_scale_benchmark.py), [`sitemap_write_benchmark.py`](sitemap_write_benchmark.py), [`sitemap_storage_benchmark.py`](sitemap_storage_benchmark.py).
- **Live Browser E2E Suites ([`e2e/`](e2e/README.md)):** Feature-scoped Playwright suites organized into 7 domain subdirectories (`admin/`, `content/`, `studio/`, `themes/`, `commerce/`, `plugins/`, `ecosystem/`) isolating temporary `OPENDASH_SITE_ROOT` servers (`python3 cms/scripts/run-e2e.py --list`).

## Invariants & Verification

- Benchmark and E2E scripts must always isolate site roots via `TemporaryDirectory` (`OPENDASH_SITE_ROOT`) and ephemeral ports—never writing to root `database/` or live server port `18766`.
- Static verification entrypoint: `python3 cms/scripts/check-tier1-fast.py && python3 cms/scripts/check-tier1-fast.py --self-test`.
