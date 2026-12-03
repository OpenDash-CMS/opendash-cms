# SEO editor and MCP foundation verification

Date: 2026-12-03. Feature: [approved spec](../designs/seo-editor-mcp-foundation.md). Branch: `feat/seo-editor-mcp-foundation`. Status: blocked on Owner schema-budget decision; not merged or deployed.

## Implementation and approval

Owner approved all five groups: metadata defaults, XML/image/HTML sitemaps, Editor workspace, deterministic checklist and MCP proposals. The wider 18-group roadmap was not implemented. No LLM service or automatic publishing was added. Approval explicitly excludes merge.

Checkpoints: `eeba8ac15` contracts/migration; `3d50e6758` effective policy; `be62f881e` sitemaps; `2c675d49b` context/analysis; `084ddbce3` authoring/revisions; `91314d103` proposal/MCP; `c1a3fa0b6` Editor/settings; `bddffde1a` Goldfish fixes/tests; `78c0d9bec` static-home canonical parity.

## Goldfish review

[Implementation review evidence](../designs/reviews/seo-editor-mcp-foundation/implementation_goldfish_review_report.md): two independent reviewers, two rounds, all six original Major findings closed; no open Blocker/Major in the reviewed scope. Reviewers did not run tests. The earlier design review remains separate.

## Tier 1 execution

| Check | Actual result |
| --- | --- |
| Rust Tier 0 between slices | Passed at each recorded checkpoint; no feature tests or binary builds between intermediate slices. |
| Admin build/typecheck | Passed; production Admin bundle built. |
| Admin SEO draft tests | Passed, 5 tests. |
| Strict i18n | Passed. |
| Standards + self-test | Passed using installed Python 3.13; system Python 3.9 lacks tomllib. |
| Plans + self-test | Passed; 13 plan fixtures. |
| Agent artifact check | Passed. |
| Rust format and whitespace | Final receipt pending. |
| Changed Rust tests | Running; shared runtime/core changes select the full workspace. First attempt stopped at a legacy test fixture missing two new DTO fields; fixture updated. |
| Feature API/sitemap/proposal acceptance | Included in changed-workspace run; final receipt pending. |
| Chrome feature E2E | Prepared; isolated site/port, final receipt pending. |
| Compact feature drift check | In progress. |

Ignored local logs and browser artifacts are under `cms/target/seo-verification/`. No runtime site data or credentials are committed.

## Scope and limits

Sitemap planning is intentionally bounded by output, count, memory, input and wall-time budgets. A site exceeding a resource budget receives a retryable 503 rather than a partial or older-generation private URL list. Checklist coverage is explicitly partial for unsupported/dynamic content. These behaviors are product limits, not ranking/indexing guarantees.

NOT RUN: Tier 2 release workspace campaign; Windows/Linux native/browser verification; deployment/demo rollout; merge. CodeGraph document indexing availability is reported with final documentation checks.


## Schema-budget blocker

A disposable native database with migration0071 has **264 sqlite_schema objects**, exceeding the unchanged256-object guard. The approved spec explicitly requires a revision at this boundary. The baseline256 is inferred from measured264 minus the inspected SEO delta8. Related migration/restore tests fail on this bound; the feature cannot be reported Verified or merge-ready.

The [revised Draft amendment](../designs/seo-schema-budget-amendment.md) proposes1,024 objects with development headroom while preserving256KiB SQL/object,2MiB total SQL and exact schema fingerprints. The earlier264-only proposal is superseded. Its separate64GiB large-backup target requires another detailed design and is not part of SEO runtime changes. Owner subsequently restored the exact1,024/64GiB/8GiB/2GiB/100,000 capacity direction. Intervening<20GB/100MB revisions are superseded. The no-code instruction remains effective; runtime limits remain unchanged. The new disposable native probe measured264 objects,2,761 maximum SQL bytes and68,394 total SQL bytes; this is schema evidence, not a backup/restore benchmark.

Chrome acceptance passed7 checks with Chrome158.0.8127.91, binarySHA256 `8c2803a889d7390f1451878ee9d86ecaffe07b39b1b5cb0c4098144a33d93672`. Rust core passed206 tests; SDK passed6 tests in the changed-workspace run before server tests reached this blocker. Final server/integration validation remains incomplete.


## Latest pre-amendment checkpoint

Current compile-only check passed after the scoped HTML-envelope, term-image and test-fixture corrections. Architecture standards, plans and whitespace checks pass. Runtime `MAX_SCHEMA_OBJECTS` is still256. Feature API execution on the previously built binary: proposal2/2 passed; sitemap2/3 passed; foundation3/4 passed. Remaining failures have scoped corrections awaiting runtime rerun. Full server unit execution:420 passed/10 failed; the log separates schema/count/version failures from a concurrent package-read503. No Feature PR is opened while acceptance is incomplete.

[Compact drift evidence](../../.agents/research/2026-12-03-seo-editor-mcp-foundation-drift-report.md) records the blocker and outstanding acceptance measurements. CodeGraph indexing was attempted and failed because its engine is unavailable.
