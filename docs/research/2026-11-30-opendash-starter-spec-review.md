# OpenDash Starter Theme — Scoped Goldfish review (2026-11-30)

- **Target:** [Proposed spec](../designs/opendash-starter-theme-and-blog-demo.md) and [Stitch analysis](2026-11-30-opendash-starter-stitch-analysis.md).
- **Code baseline:** `fc4ac1331b514dd8a76a9acdd38a145cfe0779f1`.
- **Method:** One fresh-context read-only Goldfish (`starter_spec_goldfish`), applying implementation-readiness and feature-spec standards, followed by a bounded confirmation of the identified corrections. This is not two broad review loops or a GitHub approval.
- **Context read:** Both target documents, implementation-readiness/design-critic personas and standards, PRD, Core Foundation, relevant Unified Field Schema sections; current code for bootstrap, entry/author views, relational hydration, template declarations/composition, blueprint schema/storage, development launcher and E2E helpers; embedded header/search and list/contact block schemas.
- **Result:** No Blocker. Initial findings: two Major and one Nit. All three corrected; reviewer confirmed resolution on 2026-11-30. No open findings from this scoped review.

## Findings and resolutions

| ID | Severity | Finding | Resolution / confirmation |
| --- | --- | --- | --- |
| G1 | Major | Spec named a nonexistent `od_menu` and left part arguments/signatures implicit; loop locals are not inherited. | Spec line 121 now uses core menu views, named arguments, literal part keys, depth/expansion limits; line 150 defines inputs per reusable part. Reviewer confirmed resolved. |
| G2 | Major | A selected featured `entry_ref` is a summary and cannot supply full author/date/read-time/taxonomy fields. | Spec lines 150–152 distinguish summary from optional matched full metadata, require an ID match and forbid a new server lookup. Reviewer confirmed resolved. |
| G3 | Nit | Search instructions could imply an existing generic search renderer. | Spec lines 121/147 name actual SSR form, query/type/facet/snippet/pagination and empty states from the embedded template. Reviewer confirmed resolved. |

## Validation of this documentation change

- `check-plans.py`: PASS; `--self-test`: PASS, 13 fixtures.
- `check-agent-artifacts.py`: PASS.
- Slice shape check: five slices, each with Dependencies, File Ownership, Acceptance Criteria and Rollback; implementation/verification sections present, no TODO/TBD.
- `git diff --check`: PASS.
- Canonical CodeGraph documentation indexing: PASS, exit 0, 67/67 canonical source documents (0 missing), using the existing compatible local Darwin engine through `CODEGRAPH_ENGINE_PATH`. The new spec indexed as 38 chunks. The initial default-path attempt could not locate the engine; the explicit-path retry completed successfully. No dependency installation or index initialization was performed.
- No theme/demo implementation, binary build, browser acceptance or production deployment was performed. All implementation commands in the spec describe future work.

## Approval boundary

At the time of this initial review the document was **Proposed**. The Owner subsequently approved the direction and requested demo retirement plus a live-main audit; the spec now records that approval and a separate addendum review. The review confirms the bounded proposal's consistency with the current code; it does not approve the proposed identity, scope differences from Stitch or the demo launcher cutover on the Owner's behalf.

## Implementation-baseline correction (2026-11-30)

Native validation on `origin/main@a8b1119b` exposed a gap in initial G1: runtime keyword support does not mean the strict composition validator accepts those arguments. The implemented spec now uses literal context-only part calls and typed inline loop fragments, without enabling loader mode or changing core C-SEC. Directory documentation is consolidated in README because root ASSETS/DESIGN files are outside V1; ZIP packaging excludes README using the supported fixture helper. These are explicit implementation adjustments, not claims that the original proposal matched the validator. See the final verification and scoped drift report.
