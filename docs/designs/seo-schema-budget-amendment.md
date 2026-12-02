# SEO foundation: bounded schema-object budget amendment

**Author:** Aster / Elephant
**Date:** 2026-12-03
**Status:** Draft
**Related feature:** [SEO Editor/MCP foundation](seo-editor-mcp-foundation.md)
**Implementation authorization:** NOT APPROVED. Existing 256-object runtime guard remains unchanged.

## Problem and evidence

The approved SEO spec reserves migration 0071 with four tables, three explicit indexes and the proposal text-PK autoindex: eight new objects. It explicitly requires stopping/revising the spec if the existing schema-object ceiling is exceeded.

A disposable native site running the feature binary reports **264 objects after migration 0071**. The feature adds exactly eight, so the current compiled baseline is already **256 objects**. This invalidates the design's assumed headroom. The mandatory schema/restore tests detect the mismatch. Chrome authoring/proposal checks passing does not resolve this blocker.

Current owners:

- `cms/crates/opendash-server/src/storage/restore.rs`: `MAX_SCHEMA_OBJECTS = 256`; count/length query rejects excessive metadata before DDL strings are materialized.
- [M8 Operations contract](../contracts/M8_OPERATIONS_RELEASE.md), backup validation: <=256 objects, <=256 KiB SQL/object, <=2 MiB total SQL.
- Exact compiled schema fingerprints and migration-ledger checks remain additional guards; passing the count check alone never authenticates a database.

## Proposed amendment for Owner approval

Raise **only the object-count ceiling from 256 to 264**. The eight SEO objects produce 264; the amended bound admits exactly the known compiled schema and grants no spare objects. Retain **256 KiB SQL/object and 2 MiB total SQL**. Do not change the schema authenticity checks, worker limits, migration/restore order, foreign-key checks or guest/network prohibitions.

This is a 3.125% increase to the count ceiling, not an unlimited schema allowance. The total amount of SQL metadata materialized remains capped at 2 MiB. No existing table/data is removed or repurposed, and the approved SEO tables/indexes remain unchanged.

### Alternatives and decision

- **264 (recommended):** exactly the measured compiled schema. Future schema growth must be reviewed again; there is no unneeded headroom in this amendment.
- **272:** allows eight additional objects beyond this feature. Byte/fingerprint guards would still apply, but no current feature requirement justifies those spare slots, so reject it for this amendment.
- **256 with storage redesign:** retains the old count bound but requires removing or consolidating at least eight known objects, changing approved storage/index contracts and rerunning performance/migration review. This is a materially larger redesign.

If Owner keeps 256, implementation must pause for a separate storage redesign or independently justified removal of existing schema objects. Reusing unrelated public option/plugin stores for private proposal data is not an automatic fallback.

## Detailed Implementation Plan

### Slice S01: Guard and contract amendment

**Dependencies:** Explicit Owner approval of this amendment and its Goldfish review.

**File Ownership:** Modify `cms/crates/opendash-server/src/storage/restore.rs`, `docs/contracts/M8_OPERATIONS_RELEASE.md`, and the schema budget section of `docs/designs/seo-editor-mcp-foundation.md`; add focused restore-boundary regression assertions in existing storage tests.

**Acceptance Criteria:** Compiled 264-object schema passes unchanged authenticity checks; count 265 rejects before DDL materialization; overlarge single/total SQL metadata still rejects under the original byte ceilings; unknown/modified objects still reject below the new count ceiling. Error messages name the effective bound. No accepted older backup becomes writable before schema validation.

**Rollback:** Restore the old binary together with a compatible pre-0071 snapshot; do not lower the guard while retaining an incompatible newer schema or edit an applied migration.

### Verification Plan

Run affected restore/schema/operations tests, then resume the feature's final changed-workspace tests and API/Chrome acceptance. Record exact SHAs and the unchanged byte/fingerprint boundaries. This proposal does not authorize merge or deployment.

## Goldfish review

Two narrow design-review rounds completed: initial alternatives Major closed after selecting exact-required264 and documenting264/272/256 trade-offs. Final:0 Blocker /0 Major /0 Nit. [Independent review evidence](reviews/seo-editor-mcp-foundation/schema_budget_amendment_review.md). Runtime code has not been changed to raise the ceiling.

## Owner decision

Pending. Recommended: approve the exact-required 264-object amendment, then finish verification on the existing feature branch. The alternative retains 256 and requires a new storage design before this feature can be delivered.
