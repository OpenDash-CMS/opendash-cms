# Goldfish Review and Resolution — Studio Editable Components

- Target: [specification](../../studio-builder-editable-components-and-ux.md).
- Baseline: b20dab9b3; design-only feature worktree.
- Method: independent native agents with fork_turns none; no conversation history supplied. Filesystem and project-instruction exclusion are not asserted.
- Standards: EGM feature-spec and implementation-readiness standards. Both reviewers confirmed all supplied persona/standards/context reads.
- Owner workflow: repository 7-step process; drafting/review repairs are performed within the authorized design task, with one final Owner design approval gate.
- No production files, runtime site or layout records were modified.

## Round 1 — Completed

Target before repairs: full file, lines 1–575.

| ID | Reviewer | Severity | Scope in reviewed revision | Finding | Disposition / applied repair |
| --- | --- | --- | --- | --- | --- |
| GD-01 | design_critic | Major | 164–170, 230–232 | Authored node-ID paths cannot address shell Header/Footer od_part calls. | PROPOSE FIX → applied: discriminated block_ref/shell_call edges, server-derived digest identity, bounded graph validation and Header/Footer context tests. |
| GD-02 | design_critic | Major | 142–162 | Card expansion reaches absolute depth 9 inside current shipped wrappers. | PROPOSE FIX → applied: direct image/meta/title/excerpt plus one Footer Stack, maximum depth 8; reject too-deep/budget-exceeding conversions without restructuring ancestors. |
| CB-01 | codebase_details | Major | 142–162, 328–333 | Same Card depth issue; schema defaults also exceed 8-node/2-level caps. | PROPOSE FIX → applied with GD-02: exact seven-descendant, two-level default and conversion recipe. |
| CB-02 | codebase_details | Major | 118–136, 304, 335–339 | Featured-story native descendants have no selected-entry provider on listing pages. | PROPOSE FIX → applied: dedicated semantic leaves read one typed public FeaturedStoryView; no implicit native binding change; explicit option/fallback/empty/static-homepage cases. |
| CB-03 | codebase_details | Major | 89–95, 176–178, 230–237, 289–297 | Entry/listing roles lack a concrete token translation and native-schema inventory. | PROPOSE FIX → applied: five explicit part capability tokens, owner/caller/loop matrix, deny semantics and exhaustive native schema additions. |
| CB-04 | codebase_details | Major | 235–236, 294–302 | Existing plain-text ApiError/HTTP client cannot carry promised structured PUT issues. | PROPOSE FIX → applied: endpoint-local Saved/Invalid outcome, bounded JSON envelope, typed client parser and actual handler/client file ownership; shared error.rs unchanged. |

Five distinct Major issues, counting the shared Card finding once. Neither reviewer reported a Blocker. Reports returned normally; no failed reviewer is counted as clean. Repairs do not by themselves establish a clean reviewed revision.

The design reviewer also confirmed that the proposed exact-submission Save baseline avoids the existing concurrent-edit overwrite race. The codebase reviewer checked the expanded existing Modify asset/source paths and found no missing file.

## Round 2 — Completed focused independent confirmation

Reviewed revision: 603 lines before the final inventory wording correction. Two fresh-context agents read the selected standards, contracts, affected source and repaired document sections; both returned normally.

- design_critic: no remaining Blocker, Major or Nit within GD-01/GD-02 or directly introduced changes. Confirmed discriminated shell/AST edge identities and shallow Card expansion against actual shipped roots.
- codebase_details: no remaining Blocker/Major in CB-01–04. Confirmed the seven-descendant default, role-bound featured projection, exact capability/deny matrix and endpoint-local error contract.
- CB-05 — Nit: inventory still grouped home-featured with featured-post despite their different data binding. PROPOSE FIX → applied after review: split the inventory into role-bound FeaturedStoryView and native active-entry rows. This is wording alignment with the already-reviewed contract, not a new architecture change.
- Both reviewers confirmed required reads and made no edits/builds/tests. No failed/missing reviewer is treated as clean.

No outstanding Blocker/Major was reported within the focused repair scope. This is one full review round followed by one focused confirmation, within the repository's two-round cap; it is not a claim of two consecutive clean full rounds or formal EGM convergence. Owner approved the complete S01–S08 implementation in chat on 2026-12-01; provenance is recorded in the design header.

## Documentation validation

- check-plans and its 13 self-test fixtures passed before round-2 repairs.
- check-agent-artifacts passed.
- check-standards and its negative self-test passed using Python 3.13; default system Python lacks tomllib.
- Final document/link/artifact/standards checks and diff validation are rerun after the text repairs; the final command results are reported in the chat handoff.
- codegraph-index-docs.mjs was attempted but its configured legacy CodeGraph engine is absent. --list-sources passed and includes this spec. No new source index was initialized and no tool upgrade was installed.
- No feature builds, browser acceptance, runtime tests or A/B/A tests were run during drafting. They are required by the specification after implementation.
