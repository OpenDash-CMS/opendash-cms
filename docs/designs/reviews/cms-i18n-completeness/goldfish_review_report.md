# Goldfish Annotated Review Report — CMS i18n completeness

**Target:** [Spec](../../cms-i18n-completeness.md), full initial file1–245; revised file plus [ownership contract](ownership-contract.md) for follow-up.
**Source baseline:** b956d3ac822b53a3fc6a8ecdef52253802649124
**Date:** 2026-12-04
**Status:** Design and readiness reviews completed; all four original reviewer findings closed at document level. Zero remaining Blocker/Major. No implementation approval or runtime test claim.

## Configuration and isolation

Fresh-context native subagents (`fork_turns=none`), read-only: design critic against feature-spec-standard; implementation-readiness against implementation-readiness-standard. Both attested reading the bundled persona/standard, target, requested GoldfishContext and cited source. Required context: PRD, Core Foundation, Unified Field Schema; design also Plugin ABI/domain rules, readiness also date/time spec; both gettext spec and audit baseline. Context isolation means no parent conversation turns; it does not imply filesystem or host instruction exclusion. No builds/tests/code edits by reviewers.

## Round1 findings and resolution

### design-1-1 — Major — Opaque error provenance is asserted but undefined

- **Scope:** Initial spec93–95,188–192. Baseline i18n.rs117–133 translates plugin/veto strings by phrase; test387–408 expects a known plugin phrase to change. ApiError carries status/text only.
- **Rationale:** Adding catalog entries without origin transport can rewrite opaque guest text, contradicting data-preservation goals.
- **AI Suggestion:** PROPOSE FIX (applied to document).
- **Edit:** S03 now defines server-only ErrorLocalizationPolicy, CoreText/CoreJson pointer allowlists/Opaque modes, absent-policy behavior, guest boundary adapters and required contrary-test correction. Ownership contract fixes construction sites, mixed envelopes and plain-text collision assertions.

### readiness-1-1 — Major — Deferred producer/consumer ownership

- **Scope:** Initial spec77,148–165,174,197. Search last_job, backup listings and Builder registry loader were missing.
- **Rationale:** Future discovery is not an exact approved write boundary; root arrays need a compatible representation.
- **AI Suggestion:** PROPOSE FIX (applied to document).
- **Edit:** Added producer/consumer matrix with shape, item/object sidecar, loaders and exact owners, including routes/search.rs, operations/types.rs and storage/page/read.rs. Root arrays remain arrays. Coverage manifest enumerates exact candidate files; literal repairs and structural adapters have distinct permissions.

### readiness-1-2 — Major — HTTP origin transport undefined

- **Scope:** Initial spec93–95,159,188–192; overlaps design-1-1, retained as a separate reviewer finding.
- **Rationale:** Guest JSON code or plain-text phrase cannot prove trusted origin; preserving tuple requires a response metadata adapter design.
- **AI Suggestion:** PROPOSE FIX (applied to document).
- **Edit:** Same S03 response policy repair plus error.rs/app.rs/error_policy.rs ownership, template parameter transport, historical eligibility and absent/opaque policy behavior. Guest-to-ApiError conversions must be intercepted at the adapter.

### readiness-1-3 — Major — Reference/domain provenance underspecified

- **Scope:** Initial spec75,81,103–107,153–155. Loaded block catalog discards some provenance and current registry loads active providers only.
- **Rationale:** Unknown normalization/version selection or assumed inactive catalogs can misclassify custom labels or apply a wrong domain.
- **AI Suggestion:** PROPOSE FIX (applied to document).
- **Edit:** Defined MetadataSources fields, fixture/version sources, full structural JSON equality, digest serialization and no excluded descriptor/schema fields. Bind manifest owner/version/domain using validated loaders; unavailable inactive/missing catalog falls back conservatively without promising nonexistent retained catalogs. Added reference fixture paths and near-match tests.

## Follow-up scope

Only S01 display wire/source contract, S03 error policy, S04 source/reference resolution, exact ownership/manifest and affected verification assertions. At most two project review rounds; no claim of the plugin's two-consecutive-clean-round convergence. Final disposition will record actual follow-up results separately.

## Targeted follow-up and final correction

- **Design:** completed; design-1-1 closed. Reviewer checked the repaired policy/adapter design and affected preservation/tests against source. No new Blocker/Major/Nit in that repaired scope.
- **Readiness:** completed; readiness-1-1 and readiness-1-2 closed. Initial follow-up left readiness-1-3 partially open because raw migration0008 descriptors contain legacy fields rejected by the current typed loader after migration0061.
- **Final paragraph correction:** ownership-contract25 now derives references after the complete baseline migration/bootstrap chain through0072 and current typed loader/serializer. Historical seeds are evidence only; fixture source/version identity is separate; untouched migrated defaults must match and modified label/settings must fail. The same readiness follow-up reviewer read that correction and explicitly amended readiness-1-3 to Closed. No additional broad review iteration or test run occurred.

Both follow-up agents attested required persona/standard/context/source reads; the final amendment only re-read the corrected paragraph. This is initial review plus scoped follow-up under the project two-round budget, not the generic plugin's two-consecutive-clean-round convergence claim.

## Final disposition

| Finding | Severity | Disposition |
|---|---|---|
| design-1-1 | Major | Closed by design follow-up |
| readiness-1-1 | Major | Closed by readiness follow-up |
| readiness-1-2 | Major | Closed by readiness follow-up |
| readiness-1-3 | Major | Closed after targeted fixture paragraph confirmation |

No Blocker was reported. No Nit remains. The reviewed spec was Draft at review completion. Owner subsequently approved the design with “duyệt” on2026-12-04. The prior design-only instruction still holds coding; implementation, test/build, runtime acceptance, implementation Goldfish and merge authorization are future phases.

## Documentation validation

Executed on the isolated source export containing the proposed docs, without creating another active feature worktree or editing shared main:

- `python3 cms/scripts/check-plans.py`: PASS.
- `python3 cms/scripts/check-plans.py --self-test`: PASS,13 fixtures.
- `node cms/scripts/codegraph-index-docs.mjs --list-sources`: PASS, all cataloged source paths exist.
- Actual docs indexing: attempted but unavailable because the configured CodeGraph engine is absent. No installation, upgrade or new code index was performed.
- Agent-artifact and staged whitespace checks: PASS after rerunning with an isolated temporary Git index/context. Initial artifact-check invocation without Git context failed because the source export has no .git; the successful rerun supersedes that environment failure. Main checkout/index remained untouched.

No implementation/source/catalog/demo changes and no Rust/Admin build or runtime/E2E tests were made for this design-only request.
