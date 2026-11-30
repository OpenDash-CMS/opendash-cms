# Direct Storage — Goldfish Review Record

- Date: 2026-11-30.
- Target: [specification](../../docs/designs/direct-package-and-calendar-media-storage.md).
- Baseline: `cfde2e81967839e213636d1d83526a790e6510cb`, schema `0068`.
- Status: two scoped rounds completed; specification remains Proposed for detailed Owner review.
- Scope: document design only. No implementation, build, feature tests, live conversion or deployment.

## Review setup and evidence

Two native subagents ran with `fork_turns: none`, without conversation history. They read the installed EGM design-critic / implementation-readiness personas and their feature-spec / implementation-readiness standards. Both reported reading the target and selected PRD, Core Foundation, Plugin ABI and M8 writer/startup-recovery context, then relevant baseline source. They were read-only and did not modify files or compile. Instruction-file exclusion is not claimed; fresh conversation context is the verified isolation mechanism.

Round 1 target: original spec lines 1–377. Round 2 target: amended spec around lines 1–584. Historical review line numbers are not pointers into the final edited document. Current section headings below identify the repaired scope. Maximum two review rounds respected.

## Findings and resolution

| ID | Reviewer severity | Decision | Repair / evidence in final spec |
| --- | --- | --- | --- |
| DESIGN-R1-1 | Major | PROPOSE FIX, applied | Existing-data migration and CLI sections assign old job recovery to offline `prepare`; read-only plan reports recovery_required; recover, re-plan and backup sequence explicit. |
| DESIGN-R1-2 | Major | PROPOSE FIX, applied | Package lifecycle + exact persistence sections retain removed descriptor tombstones as durable commit witnesses and generation high-water marks. Recovery must precede reinstall. |
| DESIGN-R1-3 | Nit | PROPOSE FIX, applied | Alternatives state their documented trade-offs without attributing unsupported rejection wording to Owner. |
| READY-R1-1 | Major | PROPOSE FIX, applied | Exact persistence section defines typed columns/constraints, manifest DTOs, aliases, transaction token and schema-object budget. |
| READY-R1-2 | Major | PROPOSE FIX, applied | Removed tombstones survive plugin row deletion and distinguish committed deletion from precommit recovery. |
| READY-R1-3 | Major | PROPOSE FIX, applied; final repair author-checked | CLI separates raw backup, prepare, read-only plan and prepared backup. After Round 2, added concrete plan-independent `storage backup --raw-pre-prepare` and mandatory `prepare --safety-receipt`; raw receipt cannot authorize cutover. |
| READY-R1-4 | Major | PROPOSE FIX, applied | Backup section defines strict immutable V1, new V2 DTO/key grammar and separate private recovery bundle/receipt plus restore-to-new-root procedure. |
| READY-R1-5 | Major | PROPOSE FIX, applied | HTTP contract defines list/install/update/activate/delete/unregister, exact CAS, DTOs, revision retirement and distinct current/legacy asset routes. Preserve ApiError text responses; use route-local structured errors. |
| READY-R1-6 | Major | PROPOSE FIX, applied | Conservative rollback fence compares all DB logical state and managed file/config/secret hashes under offline lock; reject any mutation/uncertainty. |
| READY-R1-7 | Major | PROPOSE FIX, applied | Exact Existing Caller Allowlist enumerates existing production/test callers and replacement snapshot/location interfaces; no architectural consumer discovery deferred to S01. |

## Round 2 results

- Design reviewer: all three prior findings resolved; no introduced Blocker/Major in the scoped fixes.
- Readiness reviewer: six findings resolved; READY-R1-3 partially unresolved because raw safety-backup capability lacked a concrete command. No other new Blocker/Major.
- Author then applied and directly checked the remaining CLI repair: raw backup needs no successful plan, changes only its destination, validates a full raw receipt before prepare, and requires a fresh prepared receipt for migrate. This final change and small consistency corrections were not reviewed in a third independent round. Do not describe the result as two consecutive clean rounds or EGM convergence.
- No outstanding author-identified design fix is being deferred. Owner review of the detailed Proposed specification remains; implementation behavior is unverified.

## Document validation and limitations

- `check-plans.py`: PASS before final delivery; includes link and SITEMAP consistency.
- `check-plans.py --self-test`: PASS, 13 fixtures.
- `check-agent-artifacts.py`: PASS.
- `git diff --check`: PASS before final commit.
- All 122 enumerated existing production caller paths were checked to exist before the removal of the unnecessary global `error.rs` change (121 remain).
- Applied existing SQL files `0001`–`0068` to an isolated in-memory Python SQLite database: 247 total schema objects. This is baseline planning evidence, not execution of the proposed `0069` or SQLx verification.
- Initial indexing attempt failed at the default engine path. On Owner-requested retry (2026-11-30), the cached macOS engine `~/.cache/opendash-codegraph/0.21.0/codegraph-server-darwin-x64` was located; SHA-256 `f6a0af8cdf8d8d5ee30a60a728b32659ccd1e4619bc7c9b14963698cdf519e16` matched the previously recorded engine. With explicit `CODEGRAPH_ENGINE_PATH`, docs indexing completed exit 0 for all 69 canonical sources, including 50 chunks for this spec. A `codegraph-query.mjs docs` readback returned the spec as the first result. The document-indexing limitation is resolved for this worktree/run. CLI 1.6.2 code indexing is separate and remains uninitialized; no CLI reindex, installation upgrade or persistent configuration change was made.
- Production code/build/tests/data migration: NOT RUN, because this request only authorizes drafting a spec.
