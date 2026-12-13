# OpenDash Skills repository migration

**Status:** Draft
**Date:** 2026-12-13
**Scope:** K13–K19 after [K12](theme-kit-distribution.md) merged at c8d1b214. Owner requested a separate public repository and explicitly withheld 1.4.0 publication.

## Outcome and boundaries
Move the seven reusable AI skills and all kit tooling to [OpenDash-CMS/opendash-skills](https://github.com/OpenDash-CMS/opendash-skills). Keep CMS authoritative for runtime behavior, schema generation and live discovery. Remove the need for a CMS checkout to maintain ordinary skill docs, install a verified kit or run offline tests. Keep existing standalone installer commands and safety properties.
Two public repos require two independently reviewed feature PRs. Use one feature branch per repo and a local-only Studio adapter change. Keep both PRs draft pending Owner merge approval. No tags, releases, automatic merges, CMS runtime or database changes. Keep version 1.4.0 explicitly unreleased. No license grant or third-party integration claims. Never export workspace history, internal references, credentials, client sites or operator procedures. No Studio push or site mutation.
Use a pull model from Skills with immutable CMS revisions. Avoid cross-repository write credentials and CMS CI dependencies on a moving Skills branch. CMS can land new contracts before corresponding guidance is ready. Mark a stale pin explicitly and require fresh live discovery in every client.

## Detailed Implementation Plan
### Slice S01 — K13–K15 independent package
- **Dependencies:** Public repository initialized on main, K12 CMS baseline c8d1b214 and distribution-files.json.
- **File Ownership:** Skills README, AGENTS, CHANGELOG, skills/, packages/opendash-theme-kit/, tests/ and scripts/. No CMS deletions yet.
- **Acceptance Criteria:** Import only tracked regular blobs in the seven K12 skill roots and explicitly named package inputs, without importing Git history. Review staged paths and content before pushing. Preserve all entrypoints, references, examples and local links. Keep examples beside their consuming skill. Adapt package root discovery, identity, URLs, checks and build inventory to the Skills repository. Keep SHA-256 verification, deterministic ZIP, offline install, update and recovery. Version alone must never authorize replacement. Retain the seven-root allowlist, distribution and negative tests. Document local use with a checkout and pending distribution. No public artifacts uploaded.
- **Rollback:** Close the Skills draft and discard staged work. The CMS source remains usable until cutover.

### Slice S02 — K16–K17 catalog synchronization and CI
- **Dependencies:** S01 and the CMS Rust theme_catalog exporter. Use the full baseline commit as first source pin.
- **File Ownership:** Skills scripts/sync-catalog.py, cms-source.json, package contract checks, authoring sync_contract_check.py, tests and .github/workflows/. CMS owns exporter, generated contract and icon checks.
- **Acceptance Criteria:** Store exact CMS commit, repository and catalog digest. An explicit sync command reads an exact clean CMS checkout, regenerates the catalog via the locked Rust exporter, verifies raw and expanded contract parity, and updates only the snapshot and pin. Support the baseline path and post-cutover path. Keep handwritten guide changes manual. Read-only comparison fails on malformed pin, wrong checkout, missing catalog, drift or stale examples. Distinguish identical catalog with changed contracts via the Markdown contract checks. Never execute untrusted CMS revisions with write permissions.
Run offline distribution, package, recipe and link tests on Linux and Windows without sibling directories. Linux checks live source contracts against a detached public checkout at the pinned SHA. Schedule a daily and manual main comparison in Skills. Separate read-only generation from same-repository PR creation. Only allow the fixed public CMS repository and Skills default branch for write-capable runs. Validate generated file paths, digest and source revision before staging. Reuse one bot branch and open PR for changed metadata, avoid empty PRs and never overwrite manual work. Report permission or contract failures with manual local recovery instructions. No tokens in logs. Do not assume a PR created with GITHUB_TOKEN triggers pull_request CI. Require validated candidate and reviewed checks before merge.
- **Rollback:** Disable the sync schedule and restore previous snapshot and pin. No release side effects.

### Slice S03 — K18 remove duplicate CMS ownership
- **Dependencies:** S01 and S02 passing on an immutable Skills commit reachable on GitHub. Merge Skills first, then CMS after a separate Owner decision.
- **File Ownership:** CMS .agents/skills/ (seven roots), .agents/scripts/check-agent-artifacts.py, cms/packages/opendash-theme-kit/, cms/crates/opendash-core/examples/theme_catalog.rs, cms/contracts/, cms/scripts/, .github/workflows/governance.yml, READMEs, docs and verification records.
- **Acceptance Criteria:** Retain only CMS development skills. Move the generated CMS contract to cms/contracts/core-catalog.json. Keep locked exporter --check and --write, icon checks and CMS governance independent of Skills availability. Maintain artifact guards and required workflow names. Remove obsolete package jobs only after equivalent checks run in Skills. Repair active docs, preserve historical evidence using immutable source links and run check-plans without exclusions. Never copy back source to satisfy tests.
Provide an explicit external checkout option for the three affected browser scripts and document how to supply a reviewed Skills checkout. Keep remote_theme_e2e.py --kit --sha256 usable without any sibling checkout. Avoid import-time external dependencies for unrelated helpers. Test missing and invalid roots and isolated checkouts.
- **Rollback:** Revert the CMS cutover PR to restore K12 paths. Preserve the external repo and restore prior operator configuration.

### Slice S04 — K19 local Studio adapter
- **Dependencies:** Reviewed Skills checkout and K18 integration. Keep the production default on a valid source during PR review.
- **File Ownership:** Local operator repository only, preflight, CLI shared skill resolution, adapter instructions and fixture tests. No public file may contain private project identifiers or data.
- **Acceptance Criteria:** Resolve the sibling Skills checkout by default and allow an explicit local path for testing. Verify the seven skills and required assets before use. Keep fixture-only behavior. Never silently fall back to stale CMS skills after cutover. Preserve unrelated local edits and all existing runtime, binary, branch, listener and site guards. Test in isolation and run only read-only preflight on the shared site. Record any local patch separately without committing operator work to public repos.
- **Rollback:** Restore only adapter changes and use the previous compatible CMS revision if required. Do not reset any project or site.

### Verification Plan
Follow the CMS Tier 0 and final Tier 1 gates per affected lane. Verify clean cloned layouts, pin mismatch and stale inputs, deterministic double builds, seven-skill installation, upgrade and rollback, public inventory and link checks, simulated sync with and without changes, and refusal of unsafe outputs. Verify both workflows on the feature PRs. Do not trigger a live bot PR to demonstrate automation. Run the four K11 REST and HTTP MCP cases against the migrated ZIP using the shared main debug binary on disposable sites. Check Studio using fixtures, its local unit suite and read-only preflight. Record exact source SHAs, checks, exclusions, merge order and recovery in docs/verification/skills-migration.md. Keep K20–K22 and public releases out of scope.
