# Goldfish Annotated Review Report

**Target:** [TinyMCE Editor and Studio HTML Fields](../../tinymce-editor.md)
**Date:** 2026-12-04
**Baseline:** `b956d3ac8`
**Scope:** Owner-authorized replacement of the flattening design with mixed-content preservation.
**Status:** resolved; focused independent follow-up completed with 0 remaining Blocker/Major.
**Reviewers:** independent fresh-context Goldfish design/codebase review completed.
No runtime tests or implementation were performed by the reviewer.

## Round 1

Result: 0 Blocker, 3 Major. The canonical sidecar, protected structure and editable
slots align with the requested direction, but the three gaps below prevent a
claim of implementation readiness until corrected and independently rechecked.

### G1 — Long HTML hydration and public rendering

- **Severity:** Major.
- **Affected Scope:** spec HTML wrapping/save lifecycle; `StudioWorkspace.tsx:543-576`,
  `entry_builder_snapshot.rs:153-158`, `tokens/serialize.rs:111-142`,
  `storage/public_content/entry_lookup.rs:273-277`.
- **Discrepancy:** server Builder GET already chunks HTML; an Editor-only preflight
  misses direct Studio loading. Public rendering also parses mixed freeform before Studio opens.
- **AI Suggestion:** PROPOSE FIX (accepted under the Owner's request to revise and review).
- **Applied Edit:** common Mode 2 hydration uses identity/version-matched raw body,
  source/catalog binding and safe local preparation before installing a document,
  including direct links/reload/retained drafts. New over-limit mixed HTML is safely
  wrapped before composite save, with IDs allocated once. Failed preparation keeps
  the pending edit and blocks malformed save/transition; opening never persists.

### G2 — Paired Text and mixed freeform media references

- **Severity:** Major.
- **Affected Scope:** spec media guarantees; `field_media_refs.rs:28-35`,
  `builder_blocks/tokens/refs.rs:68-95,122-134`.
- **Discrepancy:** mixed bodies skip ordinary field scanning; the comment scanner
  omits paired Text HTML and freeform gaps, risking missing public media refs on save.
- **AI Suggestion:** PROPOSE FIX (accepted).
- **Applied Edit:** explicitly include a bounded canonical reference-reader correction
  for paired core/text HTML and freeform through existing schema/richtext collection.
  Preserve catalog, inactive-depth, ACL/public eligibility and existing transaction
  rules. Add reader fixtures plus composite save/media/privacy regressions. No new
  writer/SQL/schema/sanitizer policy; no JSON-only UI workaround.

### G3 — Existing default elision versus literal prop equality

- **Severity:** Major.
- **Affected Scope:** post-Studio equivalence criteria;
  `storage/builder/mutations_and_save.rs:97-122`,
  `storage/builder/read_and_preview/mutate_entry_builder.rs:159-184`.
- **Discrepancy:** existing Builder saves remove active-schema props strictly equal
  to declared defaults, contradicting literal unchanged-prop assertions.
- **AI Suggestion:** PROPOSE FIX (accepted).
- **Applied Edit:** allow only this enumerated existing default elision under the same
  catalog snapshot. IDs/hierarchy/references/non-default/unknown/inactive/metadata
  remain invariant. No blanket normalization exception or silent test relaxation.

## Resolution and Follow-up

3 PROPOSE FIX accepted/applied; 0 contested, escalated or declined. Follow-up is
limited to these changed scopes plus exact file ownership and associated tests.
The reviewer re-read the current target and read the Codebase Details persona plus
Implementation Readiness Standard before the focused follow-up. It confirmed G1,
G2 and G3 closed; referenced existing fixtures/callers were located. Final result:
0 remaining Blocker/Major within reviewed scope. The project caps review at two
rounds; this report does not claim two clean rounds
or statistical convergence. Owner implementation approval remains separate.

## Documentation Checks

Standards + self-test, plans + self-test, agent-artifact check and diff whitespace
checks passed. Final plans/link and diff whitespace checks also passed after closure.
CodeGraph documentation indexing was attempted but the local engine is unavailable;
no index update is claimed. Runtime/Admin/Rust/E2E tests are NOT RUN for this
specification-only change. Feature verification remains planned in the spec.
