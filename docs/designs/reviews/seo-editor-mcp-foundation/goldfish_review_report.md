# Goldfish Review Report

**Target:** [SEO Authoring Foundation](../../seo-editor-mcp-foundation.md)

**Baseline:** `450075e880de1468c03c8014427c0f5398416034`

**Status:** Initial two rounds and Owner-authorized targeted follow-up completed. The final two Major findings are independently CLOSED; related namespace ownership remains CLOSED. Targeted follow-up outstanding: 0 Blocker / 0 Major / 0 Nit. Spec remains Draft; no implementation approval.

## Review setup

Two fresh-context, read-only native subagents reviewed the full original target (lines 1–399). Design Critic used the EGM feature-spec standard; Implementation Readiness used the implementation-readiness standard. Both reported their required persona, standard and source/context reads complete, with no inaccessible required source. They independently checked current code. No build, runtime test, migration, browser check or production edit was performed.

The ordinary review cap is two rounds under project AGENTS.md. Round 2 was limited to these reviewers' Major findings and the affected repairs. On 2026-12-03 Owner explicitly authorized an additional targeted verification: “Oke, cho Goldfish review nốt 2 sửa đổi cuối rồi báo lại mình, chưa triển khai code nhé.” This supersedes the ordinary cap only for the requested closure work. A second round with no open Major/Blocker is reported as a bounded project review, not the generic skill's two-consecutive-clean-round convergence claim.

## Round 1 findings and repairs

| ID | Reviewer | Severity | Original affected scope | Finding and repair disposition |
| --- | --- | --- | --- | --- |
| D1-1 | Design Critic | Major | lines 140–146, 277–291 | Term robots had no complete read/write/reset contract or owning files. PROPOSE FIX applied: Admin-only term three-state robots semantics, old-client preservation and core taxonomy/storage/API/term editor owners are explicit. |
| D1-2 | Design Critic | Major | lines 185–187, 264–265 | Cold sitemap planning lacked concurrency/work bounds and could starve under global epoch changes. PROPOSE FIX applied: single builder, bounded waiters, keyset batches, working/input/cache/response budgets, cancellation, one retry and explicit safe 503 behavior; concurrent/continuous-write cases added. |
| I1 | Implementation Readiness | Major | lines 185, 278–281, 287 | Reserved namespace belongs to core id.rs and a ratcheted permalink owner was omitted. PROPOSE FIX applied: both owners listed; one core reservation source, shared preflight, existing delegated checks and helper extraction preserve the LOC ratchet. |
| I2 | Implementation Readiness | Major | lines 159, 225, 286, 288, 327 | Revision/autosave conversion owners were omitted. PROPOSE FIX applied: server restore_preflight, Admin api/revisions and useSingleEditRevisions included with explicit mapping/recovery responsibility. |
| I3 | Implementation Readiness | Major | lines 159, 225, 286 | Persisted revision shape and old hash preservation were undecided. PROPOSE FIX applied: reuse seo_json, exact optional robots/keywords keys, omit empty additions, preserve five-field legacy serialization and outer envelope; byte/hash compatibility assertions added. |
| I4 | Implementation Readiness | Major | lines 120, 159, 217–225, 227, 285 | Composite authoring DTO and old replacement compatibility were incomplete. PROPOSE FIX applied: exact nested PatchField contract and merge matrix; legacy SeoMetadataInput unchanged, old PUT/composite/autosave preserve new fields, sparse patch maps authoring separately. |
| I5 | Implementation Readiness | Major | lines 233–247 | Arbitrary-URL sitemap explanation lacked a REST forwarding contract for stdio. PROPOSE FIX applied: POST /api/v1/seo/explain-url, explicit input/result/auth/origin/alias/query policy; entry mode reuses context GET. |
| I6 | Implementation Readiness | Major | lines 185, 266, 278, 297–300, 381 | Preflight was unsafe on early schemas and recovery assumed an Admin UI on a stopped server. PROPOSE FIX applied: shared read-only table-gated preflight before all migration writes for startup/restore; retained claims/manual redirects included; compatible-old-binary recovery instructions and failed-copy handling specified. |

No finding was downgraded, contested or accepted as an unresolved implementation risk. Applying a repair does not itself close it; the targeted re-review must verify it. The author also made global site indexing explicit in the index_eligible equation and tightened non-null proposal dependencies.

## Round 2 results

Both reviewers used new native subagents with `fork_turns: none` and the same role/standard as round 1. Both reported required reads complete and no inaccessible source. Their reviewed target was the 426-line repair revision.

| Finding | Independent round-2 result | Evidence and final author action |
| --- | --- | --- |
| D1-1 | OPEN, Major | Term half closed, but homepage PUT still decodes strict legacy SeoMetadataInput in `routes/seo.rs:593–598`, absent from allowlist. Final repair adds that exact owner to F04 for wrapper decoding and forwarding. Author checked the existing route; no independent third-round verification. |
| D1-2 | CLOSED | Resource/concurrency/cancellation/retry/cache budgets and safe generation failure were explicit in reviewed lines 209–213, with verification cases. |
| I1 | CLOSED in reviewed revision | Core reserved-root owner, delegated validators and ratcheted permalink owner were explicit. Final namespace simplification below removes the need to change those owners; this simplification is not independently re-reviewed. |
| I2 | CLOSED | Server restore-preflight and Admin API/autosave/recovery conversions are explicitly owned. |
| I3 | CLOSED | seo_json representation, optional empty-skipped additions and legacy canonical byte/hash preservation are specified. |
| I4 | CLOSED | Nested authoring PatchField matrix, separate legacy input and old-client/autosave preservation are specified. |
| I5 | CLOSED | URL explanation POST, same-origin/query/alias policy, permission and stdio mapping are specified. |
| I6 | OPEN, Major | The proposed old-binary recovery could not release automatic historical redirects: moving a published `/sitemap` leaves entry_redirects/permalink history, while Redirects Admin only deletes manual_redirects. Final repair eliminates the new root reservation and collision preflight instead of inventing a destructive history cleanup operation. |

### Final author repairs after round 2

The final Draft uses `/sitemaps/html` and `/sitemaps/html/{locale}`, inside the already-reserved `sitemaps` root (`opendash-core/src/id.rs:53–86`), preserving XML/image sitemap endpoints. It removes the `/sitemap` takeover, new reserved-root change, custom startup/restore preflight and unworkable redirect-history recovery procedure. Relevant plan owners and tests were narrowed accordingly. Homepage wrapper ownership was added explicitly.

At the original two-round boundary these were author remediations, not independent closures. The Owner-authorized follow-up below supplies the later closure evidence. This report does not claim generic two-clean-round convergence or independent re-audit of the full feature after the final edits.

## Owner-authorized targeted follow-up on 2026-12-03

Two fresh-context read-only Goldfish agents (`fork_turns: none`) checked the final repairs against documentation at `5936838a4` and the unchanged code baseline `450075e88`. Both reported all required persona/standard/context/source reads completed with no required source inaccessible. No production files, migration, runtime calls, build or tests were used.

| Scope | Reviewer result | Independent evidence |
| --- | --- | --- |
| D1-1 homepage robots wrapper ownership | CLOSED; 0 Blocker / 0 Major / 0 Nit | F04 now owns routes/seo.rs; source homepage PUT decoder/forwarding is routes/seo.rs:588–599. Storage home_seo.rs and entry_routes.rs cover reads, validation, CAS and writes. Spec sections 3–4 define omitted-preserve/null-clear/object behavior, keep legacy five-field SeoMetadataInput and preserve existing noindex. F08 owns homepage MCP changes. |
| I6 HTML sitemap namespace and historical redirect recovery | CLOSED | Existing core id.rs:55–86 reserves sitemaps. Explicit /sitemaps/html and /sitemaps/html/{locale} can coexist with the existing /sitemaps/{part} handler, whose parser accepts positive numeric .xml names only. F05/F07 own handlers/registration; no new reserved root or history cleanup is required. |
| Related I1 namespace ownership | Remains CLOSED | Reusing the existing reserved root removes the need to modify core/id.rs or expand ratcheted permalink ownership. Secondary locale handling must use current enabled/nondefault/not-deleted/multilingual authority. |

### Directly related clarification found and verified during follow-up

The sitemap reviewer found one additional Major in the final repair text: it promised that unchanged restore invariants rejected retained reserved-root data, but the existing restore path only checks integrity, foreign keys, schema/migrations and references. Reserved-root enforcement is currently a write-time route/rewrite guard.

Applied the reviewer's minimal documentation repair: section 4 explicitly preserves baseline restore behavior, makes no new semantic route-rejection promise, and prohibits deleting content or redirect history. F11 drops unnecessary permalink ownership; S03 and the sitemap verification row test existing write guards and static/numeric dispatch instead. The same reviewer then read the actual updated sections (lines181,310,335–337,404–407) and independently confirmed this Major CLOSED with 0 Blocker / 0 Major / 0 Nit. No restore feature or implementation work was added.

All original findings are now independently closed within their reviewed scope. The final follow-up is a closure of the two requested repairs and their direct consistency issue, not a new full-feature runtime or readiness certification. The technical spec stays Draft until Owner approval.

## Documentation validation

Initial Draft passed check-plans, its 13 self-test fixtures, agent-artifact validation and git diff --check. Documentation CodeGraph indexing was attempted but could not run because the configured CodeGraph engine is absent. The index source-list check found the expected source files. After final repairs, check-plans and its 13 self-test fixtures, agent-artifact validation, existing-path allowlist checks and diff checks passed. CodeGraph indexing remains unavailable; no engine installation or code-index initialization was attempted. During this follow-up, check-plans, its 13 self-test fixtures, agent-artifact validation and diff checks passed; no CodeGraph retry was made for the already-known missing engine.

## Scope boundary

This is a design-only deliverable. Tier 0, Tier 1 runtime/build/E2E, migration application and live-demo changes are NOT RUN. Source files and migration SQL listed in the plan have not been created or modified. Owner approval of this Draft and eventual merge remain separate gates.
