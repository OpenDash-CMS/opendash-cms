# SEO completion and schema1,024: final implementation Goldfish

Date:2026-12-03. Feature branch:`feat/seo-editor-mcp-foundation`. Owner authorized schema1,024 plus completion/testing/review of the five SEO groups; merge and large-backup runtime expansion remain unauthorized.

## Review setup and coverage

Two fresh-context reviewers (`fork_turns:none`) read the EGM Codebase Details persona, Implementation Readiness Standard, scoped PRD/core/feature contracts and the actual owning code. Both were read-only: no edits, builds or test execution. Their source checks complement runtime receipts; review is not a substitute for tests.

- `seo_schema_final_goldfish`: delta `a47b45fe8..1f283c602`, schema resource guards, compiled fingerprints, count fixtures and native worker regressions. Final single main sync `bc058e381` touched only unrelated Admin topbar/date/activity files.
- `seo_completion_final_goldfish`: delta `78c0d9bec..1f283c602`, post-review HTML envelope, term media grants, proposal schema version, page/truncation preview and MCP transport errors/types/scopes. Earlier six implementation Major findings remain closed under the [prior report](implementation_goldfish_review_report.md).

## Schema review

Round1 found no production correctness/security defect. Shared1,024 cap is checked before full integrity/FK scans and DDL string materialization;256KiB/object,2MiB total SQL and exact compiled migration/fingerprint checks remain in force. No volume limit or applied migration changed.

**GFSC-01 Major:** native stress initially covered only short-DDL1,024/1,025 counts; SQL-byte fixtures were in-process and peak RSS was unmeasured. Resolution added native production-worker tests at single-SQL262144/262145 and total-SQL2097152/2097153 bytes, plus per-child `wait4` peak RSS/time. The macOS measurement helper is `#[cfg(test)]`; production spawn/reap behavior is unchanged. Fixture manifests were sorted so forged-schema cases reach schema validation rather than failing manifest order first.

Targeted Round2 verified the inspected working diff atop `61b4678ef` and actual receipts in local ignored `native-schema-final.log`: **1 native test passed**, covering all six boundary cases. Exact-boundary unknown schemas reach fingerprint rejection; over-boundary schemas reach resource rejection; no rejected target is published. Peak RSS11,210,752–25,333,760 bytes; worker elapsed187–668ms in this focused campaign, under the unchanged enforced512MiB cap. Separate schema-budget5/5 and migration/restore1/1 logs were checked. **GFSC-01 closed;0 remaining Blocker/Major.** Windows/Linux are not covered by this macOS evidence.

## SEO completion review

Round1: **0 Blocker /0 Major**, with two Nits:

- **SEO-FINAL-N01:** catalog advertised nullable `noindex` although storage rejects null. Closed by declaring boolean-only `noindex`; sparse omission/false behavior and text-field null remain intact.
- **SEO-FINAL-N02:** envelope and term image ACL runtime repairs needed direct regressions. Added one-doctype/head/body and SEO-head placement checks, conditional theme header/footer ordering, and actual nested-public/private, Admin-only and inactive term-image tests. Chrome ordering assertion runs when header/footer exist; it is not a dedicated custom-theme fixture.

Broader regression subsequently exposed a secondary-locale homepage stack overflow. Heavy render/SEO child futures were boxed at dispatch boundaries and small-future regressions added. Targeted follow-up at `04d9d2b26` verified that all arguments, awaits, query validation, publication/type checks and missing-page paths remain unchanged. Actual multilingual CUJ1/1, term-image1/1 and Admin i18n1/1 receipts were inspected. Future-size receipts were still running at review time and were not claimed by the reviewer.

Final targeted result: **0 remaining Blocker/Major; N01 closed and N02 addressed with the conditional-chrome qualification above.** No universal renderer-stack guarantee or large-site latency claim was made.

## Sitemap cache recovery follow-up

Final content lifecycle regression exposed a stale-plan recovery defect: a rejected serializer plan could remain cached until TTL. Commit `7d2014950` checks persisted public/SEO settings and origin before hot reuse and evicts only the exact rejected plan. A serializer retaining an older Arc cannot evict a newer generation. Existing lifecycle assertions now pass1/1: post-trash XML recovers to200 and excludes the trashed URL. Diagnostic capture was added to the test; the recovery/exclusion assertions were retained.

A fresh read-only `sitemap_cache_final_goldfish` reviewed this new narrow scope and owning callers/concurrency boundaries: **0 Blocker/Major**. It verified the actual lifecycle receipt; focused persisted-key/pointer-safe regression subsequently passed1/1 (2.21s), and the full sitemap API suite passed4/4 on the cache-fix binary (78.54s). Receipts are recorded in verification. The reviewer also inspected `d2b2c219f`: three fixture startup deadlines change15→60s; no runtime budget, guard or security/behavior assertion changes. No new Blocker/Major. This is an independent new defect scope, not a third broad review loop of earlier findings.

## Limits

The SQL planner performance campaign and feature/integration results are recorded in [verification](../../../verification/seo-editor-mcp-foundation.md). Schema1,024 does not enable the separate64GiB backup target. This review does not authorize merge/deployment, claim Windows/Linux qualification or replace Owner's merge decision.
