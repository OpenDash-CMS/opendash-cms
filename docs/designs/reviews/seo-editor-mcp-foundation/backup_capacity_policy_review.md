# Backup/restore capacity policy: independent Goldfish review

Date: 2026-12-03. Target: [Revised capacity policy](../../seo-schema-budget-amendment.md). Scope: research and a schema-guard implementation plan, before any runtime code change. The previous264-only amendment review is historical and does not cover this revision.

## Review setup

Two independent reviewers were started with `fork_turns: none` and no parent conversation. Both were explicitly read-only: no workspace edits, builds, tests, benchmarks or memory/history retrieval. They read their bundled EGM persona and standards and the scoped repository/primary-source context. CodeGraph reported the worktree unindexed; exact owning-source reads were used instead.

- Design Critic (`backup_capacity_design_goldfish`): Design Critic persona + Feature Spec Standard; full target lines1–117; PRD1–65, Core Foundation1–36, M8 Operations26–65; schema guard/fingerprint, backup policy/manifest, ZIP32 preflight; saved primary SQLite limits/Backup API/VACUUM documentation and measured native schema probe.
- Implementation Readiness (`backup_capacity_readiness_goldfish`): Implementation Readiness persona + Implementation Readiness Standard; full target lines1–117; same product/core/operations baseline plus version dispatch, archive extraction, snapshot/worker/deadlines and existing hardcoded budget tests. Targeted second round reread revised lines21–32,54–68,85–127 and archive imports1–8.

## Round1

Design Critic: **0 Blocker /0 Major /0 Nit** for the research/decision scope. Confirmed distinction between schema complexity and site volume, measured facts and targets, immediate schema amendment and future format3 project, and snapshot consistency vs cross-file consistency.

Implementation Readiness: **0 Blocker /2 Major**:

| ID | Finding | Resolution |
|---|---|---|
| IR-01 | Table conflated declared policy limits with effective restore behavior. Archive extraction applies512MiB to DB as well as other payloads, despite1GiB manifest policy. Reviewer also initially alleged format2 rejection. | Document now explicitly labels declared policy, records the narrower DB extraction behavior and requires a dedicated regression/fix before1GiB capability claims. Parent checked the owning import: local `validate_manifest_v1` aliases `validate_runtime_manifest`; format2-rejection allegation was contested and explicitly withdrawn by reviewer after source recheck. No runtime fix in this research. |
| IR-02 | S01 lacked exact file ownership and a concrete execution owner/output for migration-budget warnings. | Added exact source/test/doc allowlist, private production-shared resource predicate, compiled-engine budget test, warning schema/threshold tests and the exact final Tier1 cargo invocation with visible output. Only count assertions may use the shared object ceiling; byte and exact-count fixtures retain their semantics. |

## Targeted Round2 and result

Only the readiness reviewer with Major findings rechecked the changed scopes. Both IR-01 and IR-02 are **closed**, including explicit withdrawal of the incorrect format2 subfinding. Remaining findings in reviewed scope: **0 Blocker /0 Major /0 Nit**. Design Critic's clean research-scope review remains valid; it was not rerun broadly.

Result: **schema proposal ready for Owner decision; large-site numbers accepted as provisional research targets with a separate detailed-design gate**. This is not an implementation approval or evidence of large-backup support. Review did not establish native performance, platform memory enforcement or backup/restore round-trip success.

## Evidence and limitations

The disposable native probe measured264 objects, maximum SQL2,761 bytes and total SQL68,394 bytes at schema71. Probe binary SHA256: `8c2803a889d7390f1451878ee9d86ecaffe07b39b1b5cb0c4098144a33d93672`. This is the previously built feature binary; no new binary was built for this research. Raw receipt is local ignored `cms/target/seo-verification/schema-budget-research.json`; measured values and query are preserved in the policy so the decision does not depend on the ignored file surviving.

NOT RUN:1,024-object native worker stress;64GiB backup/restore benchmark; maximum manifest/file-count tests; Windows/Linux/macOS capacity qualification. Current production source limits remain256 objects and the existing volume bounds. No code, schema, dependency, deployed site, merge or published capability was changed.

Documentation checks: `check-plans.py` passed; its self-test passed13 fixtures; agent-artifact check and `git diff --check` passed. `node cms/scripts/codegraph-index-docs.mjs` was attempted but could not run because the CodeGraph engine is absent. No engine/dependency was installed. These checks do not validate runtime capacity.


## Owner volume reduction: targeted follow-up

Owner subsequently requested total backup strictly below20GB and each file at most100MB. A fresh read-only Design Critic (`backup_under20gb_goldfish`, `fork_turns:none`) reviewed the total-volume edits only: ZIP<=19,900,000,000 bytes, final encrypted artifact<20,000,000,000 bytes, decimal units,99,999,999-byte overhead reserve, throughput arithmetic and retained ZIP64/legacy compatibility gates. Result:0 Blocker /0 Major /0 Nit in that scope. No builds/tests/benchmarks.

The earlier64GiB/8GiB/2GiB review result is historical. The revised100MB ordinary-file limit and whether it includes the SQLite DB are NOT covered by the targeted clean result. Owner clarification is pending; the new per-file/DB policy is not implementation-ready or approved. No runtime limits changed.


## Owner restored the original reviewed capacity direction

On2026-12-03 Owner supplied the exact original five-row table and instructed “giữ theo đề xuất của bạn đi”:1,024 objects;64GiB decrypted complete archive;8GiB DB;2GiB other file;100,000 payloads. This supersedes the intervening<20GB/100MB revision and the uncommitted2GB DB proposal. The pending media/DB reviewer was interrupted; no completed or clean result is claimed for that abandoned revision.

The restored normative proposal matches commit5f4460df9, which the completed Design Critic/Readiness review above covers. No new broad review was run for this exact restoration. Approval provenance and historical-state wording are updated only. Owner selected the capacity direction; the preceding no-code instruction remains effective. Source/runtime limits are unchanged.
