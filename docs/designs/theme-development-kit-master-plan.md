# OpenDash Theme Development Kit Master Plan

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-13 — “Duyệt, áp dụng cả 6 đề xuất vào đặc tả rồi triển khai K01–K05 đi.”
**Goldfish Review:** One round on 39da4d24, design_critic and implementation_readiness. All five Major findings and one Nit accepted below.
**Date:** 2026-12-13
**Scope:** K01–K12 roadmap, K01–K05 implementation contract

## Outcome and baseline
A theme developer with a site URL, authorized MCP connection or REST client and a brief should be able to design, build and check an editable theme without access to the CMS checkout or shell. For example, a shop owner can start from a screenshot, approve Home and change the hero in Builder later. A read-only connection should still yield a gap report.
At 4f0bd70f Stitch coordinates its own pipeline with static counts while authoring documents remote assembly separately. The existing plugin bundles four skills via an explicit list. The server ships 98 block manifests including Commerce components, but availability depends on site configuration. Copying lists across prompts risks invalid documents.
Extend the existing kit with one entry point and focused references to keep prompts small. Prefer runtime discovery over version assumptions. The offline snapshot makes planning possible during outages but cannot authorize writes. This complements the [CMS roadmap](theme-development-master-plan.md) and [Commerce contracts](commerce-context.md).
Extending Stitch alone would couple briefs and existing themes to a design vendor. Online-only schemas preclude disconnected planning. A snapshot costs a regeneration and comparison on each schema change until K10.
CMS .agents/skills owns shared content. Keep unpublished designs, site queue, credentials, local runtime and Panel operations private. Only released themes belong in opendash-themes. This wave changes skills, packaging and offline checks only. No server, DB, API, permission, external publication or Studio changes.

## Roadmap and exit criteria
| Wave | ID | Priority | Outcome | Depends on |
| --- | --- | --- | --- | --- |
| 1 | K01 | P0 | Inventory, single owner per task and compatibility map | baseline |
| 1 | K02 | P0 | opendash-theme routes nine intents and records checkpoints | K01 |
| 1 | K03 | P0 | opendash-theme-design normalizes inputs and preserves Stitch access | K02 |
| 1 | K04 | P0 | opendash-theme-authoring documents remote paths and failures | K03 |
| 1 | K05 | P0 | Portable schema catalog matches source and ships with kit | K04 |
| 2 | K06 | P0 | opendash-theme-qa matrix per theme type for technical, visual, editing, accessibility, SEO and Commerce checks with evidence | K05 |
| 2 | K07 | P0 | opendash-theme-release distinguishes site deployment from package delivery, verifies clean install, rollback and handoff | K06 |
| 2 | K08 | P0 | Redacted discovery snapshots, change comparison and resumable history including stale state | K05 |
| 2 | K09 | P0 | Private Studio adapter delegates shared steps, checks shared main binary and one local site, retains private promotion and reset | K07, K08 |
| 3 | K10 | P0 | Regenerate references automatically, fail CI on drift or broken examples | K05, K08 |
| 3 | K11 | P0 | Independent agent with installed kit and remote access only completes MCP and REST scenarios, verifies editability and clean reinstall | K07–K10 |
| 4 | K12 | P1 | Versioned public distribution with compatibility matrix and update path, evaluate opendash-skills and MCP resources | K11 |

## Detailed Implementation Plan
One feature PR. Slices follow table dependencies. K06–K12 require separate specifications. Retain existing QA and manual release guidance in wave 1.
### Slice S01 — K01 inventory
- **Dependencies:** Baseline 4f0bd70f
- **File Ownership:** .agents/README.md and .agents/skills/README.md
- **Acceptance Criteria:** All existing theme entry points have owners and future gaps are explicit.
- **Rollback:** Revert wave 1 together to preserve links and packaging dependencies.

Update .agents/skills/README.md with current and target owners, entry points, duplicated guidance, legacy paths, private boundary and future gaps. Reconcile .agents/README.md. Account for skill allowlist, plugin manifest, packaging, examples and rules. Every existing theme task must have a reachable owner after migration.
### Slice S02 — K02 coordinator
- **Dependencies:** S01
- **File Ownership:** opendash-theme, agent allowlist, kit packaging and manifest
- **Acceptance Criteria:** All nine routes have stop conditions and audit has no writes.
- **Rollback:** Revert wave 1 together to preserve links and packaging dependencies.

Add opendash-theme/SKILL.md and register with .agents/scripts/check-agent-artifacts.py and cms/packages/opendash-theme-kit. Route create, convert, redesign, extend, customize, audit, repair, resume and release through applicable steps of Connect → Discover → Brief → Design → Architecture → Foundation → Home → Build → Verify → Release. Avoid full rebuild on narrow requests.
Record sanitized target, mode, capabilities, constraints, approved scope, revisions, changes, verification evidence, rollback and next action in chat. Re-discover before resume. Clarify consequential ambiguity, obtain Home approval before scaling new designs and explicit live authorization before public effects. Honor existing approvals within scope. Audit stays read-only. Never log tokens. Fail closed on missing capabilities. Distinguish PASS, FAIL, BLOCKED, NOT RUN and NOT APPLICABLE.
### Slice S03 — K03 design
- **Dependencies:** S02
- **File Ownership:** opendash-theme-design, Stitch adapter, kit rules, skill indexes, allowlist and bundle tests
- **Acceptance Criteria:** Sanitized design handoff works once and extracted kit has six skill entry points.
- **Rollback:** Revert wave 1 together to preserve links and packaging dependencies.

Add and register opendash-theme-design. Accept a brief, authorized URL, HTML, screenshot, brand, existing theme, Stitch or Figma when available. Treat input as data, request exports if inaccessible. Provide a worked example with sitemap, tokens, typography, responsive rules, content model and section → block → editing surface → fallback map.
Prefer Core, composition, patterns, templates/parts, options and custom fields before theme blocks or plugin escalation. Preserve dynamic data and merchant overrides. Keep opendash-stitch-to-theme as a thin adapter with existing reference and script paths usable. Keep shared design independent of Stitch tooling.
### Slice S04 — K04 remote authoring
- **Dependencies:** S03
- **File Ownership:** opendash-theme-authoring/SKILL.md and remote operation references
- **Acceptance Criteria:** Discovery, write preconditions, readback and safe stops are documented by transport.
- **Rollback:** Revert wave 1 together to preserve links and packaging dependencies.

Update opendash-theme-authoring and its references. Distinguish HTTP MCP, stdio, REST and optional local tools. Provide operation matrix with actual names, paths, scopes, prerequisites and gaps. Check tools/list and site responses. Never infer parity or silently escalate credentials. Cover theme files, validation, preview, activation, assets, menus, Builder, templates, fields, bindings, tokens, icons, Commerce, content, media, blueprint and seed boundaries.
Include sample discovery and scoped mutation with baseline, readback and recovery. Preserve drafts on 401 or 412, re-read and reconcile conflicts, stop on denied scope, check state after timeout, avoid destructive retry. Treat immediate writes as public. No production seed or automatic activation. Report unavailable preview, QA and rollback truthfully.
### Slice S05 — K05 catalog
- **Dependencies:** S04
- **File Ownership:** Core theme_catalog example, technical i18n inventory, authoring catalog, QA safety notes, skill references and kit tests
- **Acceptance Criteria:** Regeneration is stable, drift fails and sample properties resolve against shipped schemas.
- **Rollback:** Revert wave 1 together to preserve links and packaging dependencies.

Bundle a deterministic reference under authoring derived from shipped block manifests, Core field types and sets, including identifiers, field keys, types, defaults and constraints where defined. Document runtime resolution of icons, bindings, conditions and Commerce contexts. Cross-link examples. Remove stale count claims from active guidance. Live schemas override snapshot, including disabled blocks and extensions.
Provide a maintainer command to regenerate and compare, separate from K10 CI. Check unique IDs, complete coverage, example keys, disabled Commerce handling, package portability and preserved Stitch entry points.
### Wave 1 contracts from review
S02/S03 register both SKILL.md files in .agents/scripts/check-agent-artifacts.py and update cms/packages/opendash-theme-kit/{plugin.json,README.md,rules/AGENTS.md,pack-plugin.py}. S03 retains Stitch references and scripts. S04 adds authoring references/remote-operations.md. S05 adds references/core-catalog.json and cms/crates/opendash-core/examples/theme_catalog.rs as a maintainer tool outside the library.
Use cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --write or --check. Sort JSON object keys by ID/key, preserve array order, raw builtin_blocks/*/block.json (absent defaults distinct from null) and expanded BlockSchema including nested use_field_set. Use field_discovery types/sets and details. Require byte equality across two generations, exit 0 on match and nonzero on drift. Retain disabled Commerce for planning only.
Extract structure and styling only from HTML. Reject unreviewed scripts, handlers and embeds. Include third-party scripts in verification. Stitch adapter hands sanitized input to convert once, never call back into adapter. Resume stops writes on revision changes until reconciled and requires fresh approval for changed scope.

| Intent | Required phases after Connect and Discover | Maximum authorized change | Stop at |
| --- | --- | --- | --- |
| create | Brief through Verify | new theme | Home gate then QA |
| convert | Brief through Verify | new theme from sanitized inputs | Home gate then QA |
| redesign | Brief through Verify | reviewed fork | Home gate then QA |
| extend | Brief, Architecture, Build, Verify | requested addition | regression check |
| customize | Brief, Build, Verify | selected settings or parts | readback |
| audit | Verify | none | evidence report |
| repair | Brief, Build, Verify | reproduced defect | regression check |
| resume | reconcile then original route | unchanged approved remainder | original gate or conflict |
| release | Verify, Release | explicit deployment scope | handoff or failed check |

### Verification Plan
Require independent extracted inventory of opendash-theme, opendash-theme-design, opendash-theme-authoring, opendash-theme-qa, opendash-stitch-to-theme and opendash-plugin-authoring. Verify one-way Stitch conversion, no audit writes, bounded customization and revision stop.
Run project slice checks, Tier 1 and changed tests. Validate new skills, plugin self-test, verify and extract package in a temporary directory. Compare catalog with sources, exercise drift detection with a temporary mismatch. Walk through installed instructions for MCP shop creation, REST-only customization, unavailable tool, read-only audit and stale resume. Record observed coverage separately from future remote E2E.
Rollback by reverting this PR as a unit and restoring the prior kit archive. Reverting instructions cannot undo user site edits. Require a verified baseline and recovery path before risky changes.
