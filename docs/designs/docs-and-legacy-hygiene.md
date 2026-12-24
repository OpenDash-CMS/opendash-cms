# Documentation Sync & Level 1 + Level 2 Legacy Hygiene (`docs-and-legacy-hygiene`)

- **Status:** Implemented
- **Date:** 2026-12-25
- **Author:** Orion
- **Approved By:** Owner
- **Approval Evidence:** Owner direct approval in chat · 2026-12-25 ("oke. làm mức 1 và 2 trên 1 worktree mới")
- **Goldfish Review:** 4-auditor read-only codebase & documentation verification sweep · 2026-12-25 · baseline 7a6ce0a2
- **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) · [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md) · [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md) · [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md) · [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md) · [CMS_ARCHITECTURE.md](../architecture/CMS_ARCHITECTURE.md)

---

## Overview

A comprehensive repository-wide audit against `main@7a6ce0a2` (`v0.7.1`) identified widespread documentation drift, two dead Markdown links in root runtime READMEs bypassed by `check-plans.py`, outdated pre-grant licensing wording following PR `#824`, inconsistent runtime/architecture metrics, unflagged historical ADRs, and residual Level-2 Format-1 Rust helpers and stale quota error messages.

This specification aligns all living project documentation (`docs/`, `.agents/`, `AGENTS.md`, `README*.md`, `cms/**/README.md`, `{database,plugins,themes,uploads}/README.md`) with the actual `v0.7.1` codebase, hardens `check-plans.py` and `check-tier1-fast.py`, and executes safe Level-2 Rust cleanup without modifying SQLite baseline DDL (`0001_v1_baseline.sql` or `0002_commerce_wave3_wishlist_flash_sales.sql`).

## The Problem

1. **Removed Features Still Documented as Live:** [`docs/operations/commerce-simplification.md`](../operations/commerce-simplification.md) still instructs clients on `templates/commerce/*.json`, `X-OpenDash-Commerce-Create`, `commerce_create_retired`, and `commerce_layout_read_only`, all of which were deleted in [`pre-v1-legacy-retirement.md`](pre-v1-legacy-retirement.md). [`plugins/README.md`](../../plugins/README.md) and [`uploads/README.md`](../../uploads/README.md) contain dead relative links (`sample-plugin`, `docs/contracts/M7_SITE_FEATURES.md`) missed by `check-plans.py`.
2. **Contract, Architecture & PRD Metric Drift:** [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md) documents 21 host ops (actual: 50 `HostOperationRequest` variants), `commerce_mark_paid` (wire tag: `commerce_mark_order_paid`), outdated Wasm/Boa/Jetsam/KV/log/deadline caps (`20M`/`16 MiB`/`128 MiB`/`64`/`2 MiB`/`20`/`5s` vs actual `50M`/`64 MiB`/`256 MiB`/`256`/`8 MiB`/`100`/`15s`), and misordered headings (`## 4 -> ## 6 -> ## 5`). [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md) and [`ADMIN_NAVIGATION_AND_EDIT_SCREEN.md`](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) still display the superseded 3-group navigation instead of the 4-group sidebar (`Content`, `Appearance`, `Site Tools`, `System`), list `99` Core Blocks instead of `87`, and describe licensing as pending despite `v0.7.1` shipping under `GPL-2.0-or-later` / `GPL-3.0`.
3. **Stale Governance, Operations & Crate READMEs:** `.agents/skills/opendash-elephant/SKILL.md`, `AGENTS.md`, `docs/designs/SITEMAP.md`, `docs/verification/README.md`, `docs/decisions/ADR-0001..0019`, `docs/operations/*`, and `cms/**/README.md` carry outdated module counts, migration counts (`1` instead of `2`), crate dependency pins, moved/removed Rust test targets, and pre-`worktree.py` `cms/target` cleanup guidance.
4. **Level-2 Code & L10n Residue:** `cms/crates/opendash-engine/src/plugin/host_ops/{kv_ops,policy}.rs` and `cms/l10n/` still emit `"64 KV operations"`, `"512 KB"`, `"20 logs"`, and `"2 MiB"` error strings despite raised quotas; `builtin_blocks.rs` miscounts `25` instead of `26` Runtime & Template blocks; dead Format-1 disk-revision helpers remain in `storage/theme/write.rs` and `storage/plugin/{write,revision_templates}.rs`; and `routes/operations/diagnostics.rs` contains a broken 1-param duplicate of `theme_revision_delete`.

## Goals

- Synchronize 100% of living project documentation with `v0.7.1` (`7a6ce0a2`) ground truth.
- Harden `check-plans.py` (root runtime/community README links and nested `docs/verification/<slug>/README.md` evidence links under linked bold `Verified` badges) and `check-tier1-fast.py` (`public-docs`, `studio-blocks`).
- Remove dead Format-1 `revisions/` Rust helpers and the broken `diagnostics.rs` duplicate route while preserving all active `410 Gone` compatibility (`app.rs:521`), `verify_revision_durability`, and SQLite migrations `0001`–`0002`.
- Align plugin host quota error messages and `cms/l10n/{error_codes.json,opendash.pot,vi.po}` with actual runtime constants.

## Non-Goals

- Modifying SQLite DDL (`0001_v1_baseline.sql`, `0002_commerce_wave3_wishlist_flash_sales.sql`) or removing inert legacy tables (`builder_homepage*`, `home_page`, `theme_blocks`, `site_active_theme`) needed for backup/restore schema compatibility.
- Removing `verify_revision_durability` or `DELETE /api/admin/themes/{theme_id}/revisions/{revision_id}` (`410 Gone` `package_revision_retired`).
- Altering table row payloads in `docs/operations/licensing/github-profile.md` parsed by `cms/scripts/profile_preview.py`, or touching pinned records in `docs/operations/licensing/{policy,rights,assets}.json`.
- Deleting gitignored local runtime directories (`plugins/revisions/`, `themes/opendash-starter/`) on the main checkout.

## Critical User Journeys (CUJs)

1. **CUJ 1 — Operators & Developers Read Accurate Docs (`S01`–`S03`):** Every link in root, runtime (`plugins/`, `themes/`, `uploads/`, `database/`), `docs/`, `.agents/`, and `cms/**/README.md` resolves cleanly; Admin sidebar docs match the 4-group IA; Plugin ABI limits and host ops match `opendash-engine`; operations and licensing docs reflect live `v0.7.1` behavior.
2. **CUJ 2 — CI Catches Root Doc Link Regressions (`S01`):** `python3 cms/scripts/check-plans.py` inspects root community/runtime READMEs and linked bold `Verified` rows pointing into `docs/verification/<slug>/README.md`, and `check-tier1-fast.py` runs `public-docs` and `studio-blocks` (`19` total checks).
3. **CUJ 3 — Clean Plugin Host Diagnostics & Format-1 Dead Code Removal (`S04`):** Exceeding KV/log quotas emits accurate limits (`256 ops`, `1 MiB`, `100 logs`, `8 MiB`) translated consistently in `error_codes.json` / `.pot` / `vi.po`, while `storage/{theme,plugin}/write.rs` and `routes/operations/diagnostics.rs` drop dead Format-1 revision functions cleanly.

## Technical Plan (Architecture)

1. **Checker Hardening (`cms/scripts/`):** Extend `check-plans.py` `STATUS_BOLD`, `is_verification_link` (`verified_dir in target.parents`), and checked file set (`README.vi.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `{database,plugins,themes,uploads}/README.md`) with self-test coverage; add stdlib-only `public-docs` and `studio-blocks` to `check-tier1-fast.py` (`19` checks).
2. **Documentation & Governance Sync (`docs/`, `.agents/`, `cms/**/README.md`):** Align contracts, PRD, Admin nav, architecture, operations, licensing prose (preserving `profile_preview.py` table rows and `rights.json` inputs), `SITEMAP.md` Table 1/Table 2 statuses, `docs/verification/README.md` index, `.agents` skills/runbooks, historical `ADR-0001..0019` archival banners, and all drifted `cms/` module READMEs.
3. **Level-2 Rust & L10n Cleanup (`cms/crates/`, `cms/l10n/`):** Update quota messages in `kv_ops.rs` / `policy.rs` and matching `error_codes.json` / `opendash.pot` / `vi.po` entries; update `builtin_blocks.rs` comment (`26 NativeRust`); remove dead `ensure_themes_layout_and_quarantine_stale`, Format-1 plugin revision disk staging/verification helpers in `storage/plugin/{write,revision_templates}.rs`, and broken `diagnostics.rs:161-164` route; rewrite `s03_revision_tests.rs` to verify digest/canonical determinism without removed Format-1 disk staging; prune stale `check-i18n-inventory.json` entries.

## Alternatives Considered

1. **Keep Documentation Updates Only (Level 1) Without Level-2 Cleanup:** Leaves contradictory `"64 KV"` / `"512 KB"` / `"20 logs"` runtime errors and ~290 LOC of unreachable Format-1 disk-revision code in `storage/plugin/write.rs`. Combined into one clean worktree per Owner approval.
2. **Drop Inert SQLite DDL Tables Now:** Breaks `0001_v1_baseline.sql` compatibility and pre-existing restore verification invariants; deferred out of scope per Non-Goals.
3. **Add `check-theme-schemas.py` to `check-tier1-fast.py`:** Rejected because `check-theme-schemas.py` depends on external `jsonschema`, which is unavailable in standard Python environments outside `.venv-e2e`.

## Non-Functional Requirements

- Zero SQL schema changes (`0001_v1_baseline.sql` and `0002_commerce_wave3_wishlist_flash_sales.sql` untouched).
- Preserve all license audit guarantees (`test_audit_licenses.py`, `test_release_licenses.py`, `profile_preview.py`).
- Preserve `check-i18n.mjs --strict` parity (`0` failures, `0` stale dispositions, `0` duplicate PO identities).
- Strict `Shared-main` isolation: all edits and commands run inside `worktrees/orion-docs-and-legacy-hygiene`.

## Detailed Implementation Plan

### Target Files to Create/Modify

- **New:** `docs/designs/docs-and-legacy-hygiene.md`
- **Checkers & Core Docs (S01):** `cms/scripts/{check-plans.py, check-tier1-fast.py}`, `{plugins,themes,uploads,database}/README.md`, `docs/architecture/{CMS_ARCHITECTURE,TECH_STACK}.md`, `docs/contracts/{CORE_FOUNDATION,PLUGIN_ABI,UNIFIED_FIELD_SCHEMA,M8_WRITER_INVENTORY}.md`, `docs/product/{PRODUCT_REQUIREMENTS,ADMIN_NAVIGATION_AND_EDIT_SCREEN}.md`, `docs/designs/SITEMAP.md`
- **Operations, Licensing, Governance & ADRs (S02):** `CONTRIBUTING.md`, `docs/ROADMAP.md`, `docs/operations/{commerce-simplification,self-hosting,live-main-demo,cloud-library-publishing,updates-feed-publishing}.md`, `docs/operations/licensing/{README,review,github-profile,website-handoff}.md`, `docs/designs/{SITEMAP,README}.md`, merged design spec headers, `docs/verification/README.md`, `AGENTS.md`, `docs/README.md`, `.agents/{AGENT_OPERATING_STANDARD,archive/README,skills/opendash-elephant/SKILL,skills/github-pr-review-merge/SKILL}.md`, `docs/decisions/ADR-00{01..04,06..07,09,11..19}*.md`
- **CMS READMEs (S03):** `cms/README.md`, `cms/migrations/README.md`, `cms/sdk/README.md`, `cms/packages/opendash-sdk/README.md`, `cms/examples/plugins/rust-seo-plugin/README.md`, `cms/fixtures/{README,m7/README}.md`, `cms/scripts/{README,e2e/README}.md`, `cms/crates/{opendash-core,opendash-engine/src/plugin,opendash-engine/src/storage,opendash-plugin-sdk,opendash-server,opendash-server/src/routes}/README.md`, `cms/admin/src/{api,builder,components,features,shell}/README.md`
- **Level-2 Rust & L10n (S04):** `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`, `cms/crates/opendash-engine/src/plugin/host_ops/{kv_ops,policy}.rs`, `cms/crates/opendash-engine/src/storage/theme/write.rs`, `cms/crates/opendash-engine/src/storage/plugin/{write,revision_templates,tests/s03_revision_tests}.rs`, `cms/crates/opendash-server/src/routes/operations/diagnostics.rs`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`

### Slice S01: EGM Spec, Static Checker Hardening, Root Runtime READMEs & Core Architecture/Contract/PRD Sync
- **Dependencies:** None (baseline `7a6ce0a2`).
- **File Ownership:** `docs/designs/docs-and-legacy-hygiene.md`, `cms/scripts/{check-plans.py, check-tier1-fast.py}`, `{plugins,themes,uploads,database}/README.md`, `docs/architecture/{CMS_ARCHITECTURE,TECH_STACK}.md`, `docs/contracts/{CORE_FOUNDATION,PLUGIN_ABI,UNIFIED_FIELD_SCHEMA,M8_WRITER_INVENTORY}.md`, `docs/product/{PRODUCT_REQUIREMENTS,ADMIN_NAVIGATION_AND_EDIT_SCREEN}.md`, `docs/designs/SITEMAP.md`.
- **Acceptance Criteria:** `check-plans.py`, `check-plans.py --self-test`, and `check-tier1-fast.py --self-test` pass cleanly with root README link coverage and `19` Tier-1 gates.
- **Rollback:** Revert Slice S01 commit on `feat/docs-and-legacy-hygiene`.

### Slice S02: Operations, Licensing, Roadmap, Governance, SITEMAP, Verification Index & ADR-0001..0019 Sync
- **Dependencies:** S01.
- **File Ownership:** `CONTRIBUTING.md`, `docs/ROADMAP.md`, `docs/operations/**`, `docs/designs/{SITEMAP,README}.md`, merged design spec headers, `docs/verification/README.md`, `AGENTS.md`, `docs/README.md`, `.agents/**`, `docs/decisions/ADR-0001..0019`.
- **Acceptance Criteria:** `check-plans.py` and `check_public_docs.py --self-test` pass with zero broken links and clean licensing/design header parity.
- **Rollback:** Revert Slice S02 commit on `feat/docs-and-legacy-hygiene`.

### Slice S03: `cms/**` Crates, Admin, Fixtures, Examples, SDK & Scripts READMEs Sync
- **Dependencies:** S02.
- **File Ownership:** `cms/README.md`, `cms/migrations/README.md`, `cms/sdk/README.md`, `cms/packages/opendash-sdk/README.md`, `cms/examples/plugins/rust-seo-plugin/README.md`, `cms/fixtures/**`, `cms/scripts/**README.md`, `cms/crates/**/README.md`, `cms/admin/src/**/README.md`.
- **Acceptance Criteria:** Every README under `cms/` matches on-disk crates, modules, limits, fixtures, and test targets, and `check-plans.py` passes cleanly.
- **Rollback:** Revert Slice S03 commit on `feat/docs-and-legacy-hygiene`.

### Slice S04: Level-2 Rust Dead Format-1 Cleanup, Quota Error String Alignment & Full Tier-1 Verification
- **Dependencies:** S03.
- **File Ownership:** `cms/crates/opendash-embedded-assets/src/builtin_blocks.rs`, `cms/crates/opendash-engine/src/plugin/package_l10n.rs`, `cms/crates/opendash-engine/src/plugin/host_ops/{kv_ops,policy}.rs`, `cms/crates/opendash-engine/src/storage/theme/write.rs`, `cms/crates/opendash-engine/src/storage/plugin/{types,write,revision_templates,tests/s03_revision_tests}.rs`, `cms/crates/opendash-server/src/routes/operations/diagnostics.rs`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`, `docs/designs/{docs-and-legacy-hygiene,SITEMAP}.md`.
- **Acceptance Criteria:** Zero dead Format-1 disk-revision helpers remain in `storage/theme/write.rs` or `storage/plugin/{write,revision_templates}.rs`; `diagnostics.rs` drops the broken 1-param route; quota error messages and `cms/l10n/*` match runtime constants; `check-tier1-fast.py`, `test_*licenses.py`, `run-tests.py --changed`, and `git diff --check` pass after syncing `origin/main`.
- **Rollback:** Revert Slice S04 commit on `feat/docs-and-legacy-hygiene`.

### Verification Plan

1. **Tier 0 between Slices (`S01`–`S03`):** `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test && python3 cms/scripts/check_public_docs.py --self-test` (plus `check-tier1-fast.py --self-test` at S01).
2. **Tier 1 unified batch at end of `S04` (after `git fetch origin main && git merge origin/main`):**
   - `python3 cms/scripts/check-tier1-fast.py`
   - `python3 cms/scripts/check-tier1-fast.py --self-test`
   - `python3 -m unittest discover -s cms/scripts -p 'test_*licenses.py'`
   - `python3 cms/scripts/run-tests.py --changed`
   - `git diff --check`
