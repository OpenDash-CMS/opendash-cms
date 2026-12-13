# OpenDash Skills repository migration

**Status:** Approved
**Approved By:** Owner
**Approval Evidence:** 2026-12-13 — “Duyệt, áp dụng cả 7 đề xuất vào đặc tả rồi triển khai K13–K19 đi. Vẫn chưa phát hành 1.4.0 nhé.”
**Goldfish Review:** Round 1 at 2785d192. Both reviewers completed. All six Major and one Nit accepted.
**Date:** 2026-12-13
**Scope:** K13–K19 after [K12](theme-kit-distribution.md) merged at c8d1b214. Owner requested a separate public repository and explicitly withheld 1.4.0 publication.

## Outcome and boundaries
Move the seven reusable AI skills and all kit tooling to [OpenDash-CMS/opendash-skills](https://github.com/OpenDash-CMS/opendash-skills). Keep CMS authoritative for runtime behavior, schema generation and live discovery. Remove the need for a CMS checkout to maintain ordinary skill docs, install a verified kit or run offline tests. Keep existing standalone installer commands and safety properties.
Two public repos require two independently reviewed feature PRs. Use one feature branch per repo and a local-only Studio adapter change. Keep both PRs draft pending Owner merge approval. No tags, releases, automatic merges, CMS runtime or database changes. Keep version 1.4.0 explicitly unreleased. No license grant or third-party integration claims. Never export workspace history, internal references, credentials, client sites or operator procedures. No Studio push or site mutation.
Use a pull model from Skills with immutable CMS revisions. Avoid cross-repository write credentials and CMS CI dependencies on a moving Skills branch. CMS can land new contracts before corresponding guidance is ready. Mark a stale pin explicitly and require fresh live discovery in every client.

Keeping a generated mirror of CMS skills would still require CMS changes for routine authoring and could leave two editable copies out of sync. Skills now owns reusable content and tooling. CMS owns executable contracts. Only the generated catalog and provenance cross this boundary automatically.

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

### Approved contracts
- A build without CMS is an offline candidate only. It must verify the committed snapshot against cms-source.json, validate pin syntax, examples, package inventory, safety, links and tests before output. Reject modified bytes or malformed pins. A well-formed but incorrect CMS SHA is checked online, never certified by offline checks. Require Linux pinned source parity on the exact Skills commit before accepting the migration. Neither check publishes a release.
- S01 seeds the baseline pin, preserves check_contract.py --check as the offline gate and runs python3 packages/opendash-theme-kit/check_contract.py --check, python3 -m unittest discover -s tests and python3.11 packages/opendash-theme-kit/distribution.py build --out NEW_DIR without a sibling CMS. Include existing package tests explicitly. In S02 run python3 scripts/sync-catalog.py --cms-root DIR --check on Linux against the detached pin. Compare manifests, expanded schemas and the Skills checkout’s Markdown against CMS Rust sources. Run the CMS icon check from the CMS root. Include a stale guidance fixture with unchanged JSON. Require both gates for acceptance.
- Compare the validated CMS main SHA with the recorded pin. Report the checked SHA in the run summary. If bytes are identical and all contract checks pass, retain the pin without a PR. Any failed contract or stale example blocks automation and requires manual review even when bytes match. If catalog bytes differ, mark the snapshot stale and open or refresh one draft only after all candidate checks pass. Distinguish failed comparisons from no change. Test each outcome.
- Use cms-source.json with exactly format=1, repository=OpenDash-CMS/opendash-cms, commit (40 lowercase hex) and catalog_sha256 (64 lowercase hex over original catalog bytes). Seed c8d1b21440616cc28432a03db0f7373ccaebb087. Run python3 scripts/sync-catalog.py --cms-root DIR --check for exact pin parity, or --compare SHA and --update SHA for a trusted target. Require a clean detached CMS checkout at the requested SHA. Run cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --check from that checkout. Accept exactly one tracked regular catalog at .agents/skills/opendash-theme-authoring/references/core-catalog.json or cms/contracts/core-catalog.json. Verify source HEAD and cleanliness again. Stage and validate both outputs outside the live checkout, then replace only skills/opendash-theme-authoring/references/core-catalog.json and cms-source.json under a lock with recovery backups. Restore both on failure. Abort on concurrent edits or changed candidate base, main or bot head. Test no partial writes and interrupted recovery.
- Use --skills-repo DIR for a reviewed checkout with skills/<id>/SKILL.md and packages/opendash-theme-kit/pack-plugin.py. Validate all seven entries and required assets before execution. For remote_theme_e2e.py accept exactly one source, either --kit FILE --sha256 HEX or --skills-repo DIR. ZIP mode must not touch a checkout. Require the checkout only for operations needing external scripts in the other runners. Reject incomplete, conflicting or invalid inputs without fallback. In the private adapter, --fixture-skills points directly to a skills directory and excludes --skills-repo. Explicit checkout beats sibling default. Test both additional skill omissions and missing assets. Stage the adapter against the feature checkout and switch the default only after the sibling main is populated and validated, before CMS removal. Preserve operator edits and existing site guards.

### Verification Plan
Follow the CMS Tier 0 and final Tier 1 gates per affected lane. Verify clean cloned layouts, pin mismatch and stale inputs, deterministic double builds, seven-skill installation, upgrade and rollback, public inventory and link checks, simulated sync with and without changes, and refusal of unsafe outputs. Verify both workflows on the feature PRs. Do not trigger a live bot PR to demonstrate automation. Run the four K11 REST and HTTP MCP cases against the migrated ZIP using the shared main debug binary on disposable sites. Check Studio using fixtures, its local unit suite and read-only preflight. Record exact source SHAs, checks, exclusions, merge order and recovery in docs/verification/skills-migration.md. Keep K20–K22 and public releases out of scope.

## Ownership appendix

Paths below are relative to the indicated repository. Explicitly list each historical document that needs a link change after review. Keep the private adapter map in a separate local review file only. Compare staged paths against the approved list and reject unrelated changes.

## S01–S03 tracked moves

Create in Skills in S01. Adapt contracts and sync tests in S02. Delete corresponding CMS paths only in S03. The 43 shipped inputs consist of 39 skill files and four package files. The other six package files are maintainer tools, inventory or tests.

| CMS source | Skills destination |
| --- | --- |
| `.agents/skills/opendash-plugin-authoring/SKILL.md` | `skills/opendash-plugin-authoring/SKILL.md` |
| `.agents/skills/opendash-plugin-authoring/references/js-runtime-db-and-jobs.md` | `skills/opendash-plugin-authoring/references/js-runtime-db-and-jobs.md` |
| `.agents/skills/opendash-plugin-authoring/references/plugin-manifest-and-packaging.md` | `skills/opendash-plugin-authoring/references/plugin-manifest-and-packaging.md` |
| `.agents/skills/opendash-plugin-authoring/references/routes-templates-and-admin-ui.md` | `skills/opendash-plugin-authoring/references/routes-templates-and-admin-ui.md` |
| `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py` | `skills/opendash-plugin-authoring/scripts/check_plugin_quality.py` |
| `.agents/skills/opendash-stitch-to-theme/SKILL.md` | `skills/opendash-stitch-to-theme/SKILL.md` |
| `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md` | `skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md` |
| `.agents/skills/opendash-stitch-to-theme/references/stitch-extraction-rules.md` | `skills/opendash-stitch-to-theme/references/stitch-extraction-rules.md` |
| `.agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py` | `skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py` |
| `.agents/skills/opendash-theme-authoring/SKILL.md` | `skills/opendash-theme-authoring/SKILL.md` |
| `.agents/skills/opendash-theme-authoring/examples/remote_theme_client.py` | `skills/opendash-theme-authoring/examples/remote_theme_client.py` |
| `.agents/skills/opendash-theme-authoring/examples/service/recipe.json` | `skills/opendash-theme-authoring/examples/service/recipe.json` |
| `.agents/skills/opendash-theme-authoring/examples/shop/recipe.json` | `skills/opendash-theme-authoring/examples/shop/recipe.json` |
| `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md` | `skills/opendash-theme-authoring/references/assets-js-and-functions.md` |
| `.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md` | `skills/opendash-theme-authoring/references/blueprint-and-seed.md` |
| `.agents/skills/opendash-theme-authoring/references/commerce-remote.md` | `skills/opendash-theme-authoring/references/commerce-remote.md` |
| `.agents/skills/opendash-theme-authoring/references/core-catalog.json` | `skills/opendash-theme-authoring/references/core-catalog.json` |
| `.agents/skills/opendash-theme-authoring/references/remote-operations.md` | `skills/opendash-theme-authoring/references/remote-operations.md` |
| `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` | `skills/opendash-theme-authoring/references/remote-site-assembly.md` |
| `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` | `skills/opendash-theme-authoring/references/studio-blocks-catalog.md` |
| `.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md` | `skills/opendash-theme-authoring/references/templates-and-helpers.md` |
| `.agents/skills/opendash-theme-authoring/references/theme-contract.md` | `skills/opendash-theme-authoring/references/theme-contract.md` |
| `.agents/skills/opendash-theme-authoring/references/theme-layout.md` | `skills/opendash-theme-authoring/references/theme-layout.md` |
| `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py` | `skills/opendash-theme-authoring/scripts/check_theme_quality.py` |
| `.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` | `skills/opendash-theme-authoring/scripts/sync_contract_check.py` |
| `.agents/skills/opendash-theme-design/SKILL.md` | `skills/opendash-theme-design/SKILL.md` |
| `.agents/skills/opendash-theme-design/agents/openai.yaml` | `skills/opendash-theme-design/agents/openai.yaml` |
| `.agents/skills/opendash-theme-qa/SKILL.md` | `skills/opendash-theme-qa/SKILL.md` |
| `.agents/skills/opendash-theme-qa/references/verification-matrix.md` | `skills/opendash-theme-qa/references/verification-matrix.md` |
| `.agents/skills/opendash-theme-qa/references/visual-qa-checklist.md` | `skills/opendash-theme-qa/references/visual-qa-checklist.md` |
| `.agents/skills/opendash-theme-qa/scripts/verification.py` | `skills/opendash-theme-qa/scripts/verification.py` |
| `.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py` | `skills/opendash-theme-qa/scripts/visual_qa_runner.py` |
| `.agents/skills/opendash-theme-release/SKILL.md` | `skills/opendash-theme-release/SKILL.md` |
| `.agents/skills/opendash-theme-release/agents/openai.yaml` | `skills/opendash-theme-release/agents/openai.yaml` |
| `.agents/skills/opendash-theme-release/references/handoff.md` | `skills/opendash-theme-release/references/handoff.md` |
| `.agents/skills/opendash-theme/SKILL.md` | `skills/opendash-theme/SKILL.md` |
| `.agents/skills/opendash-theme/agents/openai.yaml` | `skills/opendash-theme/agents/openai.yaml` |
| `.agents/skills/opendash-theme/references/continuity.md` | `skills/opendash-theme/references/continuity.md` |
| `.agents/skills/opendash-theme/scripts/checkpoint.py` | `skills/opendash-theme/scripts/checkpoint.py` |
| `cms/packages/opendash-theme-kit/README.md` | `packages/opendash-theme-kit/README.md` |
| `cms/packages/opendash-theme-kit/check_contract.py` | `packages/opendash-theme-kit/check_contract.py` |
| `cms/packages/opendash-theme-kit/distribution-files.json` | `packages/opendash-theme-kit/distribution-files.json` |
| `cms/packages/opendash-theme-kit/distribution.py` | `packages/opendash-theme-kit/distribution.py` |
| `cms/packages/opendash-theme-kit/pack-plugin.py` | `packages/opendash-theme-kit/pack-plugin.py` |
| `cms/packages/opendash-theme-kit/plugin.json` | `packages/opendash-theme-kit/plugin.json` |
| `cms/packages/opendash-theme-kit/rules/AGENTS.md` | `packages/opendash-theme-kit/rules/AGENTS.md` |
| `cms/packages/opendash-theme-kit/test_contract.py` | `packages/opendash-theme-kit/test_contract.py` |
| `cms/packages/opendash-theme-kit/test_delivery.py` | `packages/opendash-theme-kit/test_delivery.py` |
| `cms/packages/opendash-theme-kit/test_distribution.py` | `packages/opendash-theme-kit/test_distribution.py` |

## S01 Skills setup and offline checks

- `README.md`
- `AGENTS.md`
- `CHANGELOG.md`
- `.gitignore`
- `.gitattributes`
- `cms-source.json`
- `tests/test_offline.py`

## S02 Skills sync and workflows

- `scripts/sync-catalog.py`
- `scripts/validate-candidate.py`
- `tests/test_sync.py`
- `.github/workflows/ci.yml`
- `.github/workflows/sync-catalog.yml`

## S03 CMS changes

- `.agents/scripts/check-agent-artifacts.py`
- `.agents/README.md`
- `.agents/skills/README.md`
- `.github/workflows/governance.yml`
- `README.md`
- `cms/README.md`
- `cms/crates/opendash-core/examples/theme_catalog.rs`
- `cms/contracts/core-catalog.json`
- `cms/scripts/check-tier1-fast.py`
- `cms/scripts/skills_repo.py`
- `cms/scripts/test_skills_repo.py`
- `cms/scripts/remote_theme_e2e.py`
- `cms/scripts/remote_website_builder_e2e.py`
- `cms/scripts/core_blocks_v3_and_studio_route_e2e.py`
- `docs/designs/SITEMAP.md`
- `docs/designs/skills-migration.md`
- `docs/verification/skills-migration.md`

## S03 CMS documentation review list · update active instructions and broken links only, preserve historical claims

- `docs/designs/SITEMAP.md`
- `docs/designs/ai-theme-remote-discovery.md`
- `docs/designs/block-field-sets-wave1.md`
- `docs/designs/block-field-sets-wave2.md`
- `docs/designs/block-field-sets-wave3.md`
- `docs/designs/blueprint-offline-seeding-v2.md`
- `docs/designs/build-and-test-speedup-p2.md`
- `docs/designs/builtin-starter-and-storefront-themes.md`
- `docs/designs/commerce-core-storefront-ui.md`
- `docs/designs/core-blocks-v3-and-studio-route.md`
- `docs/designs/english-core-block-demos.md`
- `docs/designs/icon-library.md`
- `docs/designs/legacy-m5-m8-cleanup.md`
- `docs/designs/open-plugin-and-theme-skills-v2.md`
- `docs/designs/open-theme-dx-unblock.md`
- `docs/designs/opendash-commerce-master-plan.md`
- `docs/designs/opendash-commerce-phase3.md`
- `docs/designs/remote-website-builder-mcp-and-skills.md`
- `docs/designs/section-container-tokens.md`
- `docs/designs/settings-api-mcp.md`
- `docs/designs/skills-migration.md`
- `docs/designs/stitch-to-theme-skills.md`
- `docs/designs/theme-development-kit-master-plan.md`
- `docs/designs/theme-kit-acceptance.md`
- `docs/designs/theme-kit-delivery.md`
- `docs/designs/theme-kit-distribution.md`
- `docs/designs/theme-layout-foundation.md`
- `docs/designs/theme-studio-commerce.md`
- `docs/designs/universal-builder-blocks-and-ai-ux.md`
- `docs/designs/universal-builder-v2-bento-drawer-and-blocks.md`
- `docs/verification/2026-12-06-v0-2-0-release-verified.md`
- `docs/verification/2026-12-07-v0-2-1-release-verified.md`
- `docs/verification/2026-12-08-v0-3-0-release-verified.md`
- `docs/verification/2026-12-10-tier2-commerce-and-field-sets-verified.md`
- `docs/verification/2026-12-12-v0-4-0-release-verified.md`
- `docs/verification/theme-kit-acceptance.md`
- `docs/verification/theme-kit-distribution.md`
