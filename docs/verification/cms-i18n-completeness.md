# CMS i18n completeness — feature verification

Date: 2026-12-04. Environment: macOS15.8.2 Intel, rustc1.99.1, Node24.22.3, Python3.13. Branch: `feat/cms-i18n-completeness`. Status: Implemented; integrated local Tier1, native acceptance, embedding qualification and independent scoped Goldfish closure complete. Owner authorized CI completion, PR676 merge and main-demo update in chat on2026-12-04 (“Oke, xử lý nốt CI rồi merge PR #676 và cập nhật demo chính để mình kiểm tra i18n nhé.”).

## Delivered behavior

1. Generated Core metadata uses English sources and authenticated display sidecars. Complete immutable references cover unchanged historical Core/Starter metadata; authored and modified schemas remain literal.
2. Admin UI, finite labels, accessibility text and TinyMCE use the selected Admin catalog. Live locale refresh preserves drafts, pending source Apply semantics and external-value authority.
3. Host errors/validators and job views use explicit provenance and display fields. Opaque guest messages, raw receipts, status codes, host fallback codes and parameter values are preserved.
4. Shipped theme/plugin catalogs own their metadata and public system strings. Starter 1.2.1 is an explicit package update; startup does not replace an installed 1.2.0 package.
5. Strict inventory and negative fixtures detect missing coverage, domain/format errors and stale reviewed exceptions.

No SQL migration, backup-format/capacity change, public deployment or merge is included.

## Current main integration

PR [#676](https://github.com/thientran2359/opendash-cms/pull/676) initially conflicted with independently merged theme PR674. Theme integration checkpoint31eba5ed7 merges upstream1761884e4. Final integration also includes main email PR675 (`db9bde351a05d9f691dc78b27c63897a909eb588`) at6a4cff94b; final production closure is `779dcbeacb0fdc030d7e501510c8e894a0855699`. Upstream theme autodiscovery, editable files,64MiB theme limits, parser-stack handling and trusted-theme C-SEC behavior are retained. Public asset extractors remain ordinary Axum, while new Admin file-editor extractors use host rejection provenance.

New Theme Code Editor diagnostics use explicit CoreJson message/hint pointers. File/code/snippet and source/ETag remain literal. Warning responses gain optional display copies while preserving raw warning receipts. Shared catalog union retains upstream keys; strict inventory now covers trusted diagnostic constructors and negative fixtures. Current strict count15249 candidates /158 reviewed dispositions /9 catalogs /0 failures. Admin i18n15 passed; current Admin build passed; the earlier theme integration `cargo check --tests` passed. New email integration retains provider/security behavior and maps finite delivery states only at display sinks. Provider brands, endpoints, credentials and raw attempts stay literal. Catalog normalization repaired adjacent-entry parsing and removed compound-block duplication; [normalization receipt](cms-i18n-completeness-catalogs.json) records identity precedence and sizes. Current VI1,248,706 bytes is below the unchanged2MiB cap. Goldfish independently audited zero missing union identities or changed retained translations. The failed2MiB build and intentionally stopped pre-email compile are not passing evidence. Integrated Rust and native acceptance passed as recorded below; pre-integration results are preserved separately.

## Pre-integration evidence checkpoints

Production implementation and native acceptance source: `1443fa3c7b8c02cea36f4a4c8d8494134763be28`. Subsequent commits change test fixtures or documentation only. Intermediate Tier0 checks passed for S01–S04; S05 and main sync are recorded in feature history. Main sync `96b7e67c8260073710f8b66cf8603a06b138344c` includes main PR673.

The final default-profile `RUST_TEST_THREADS=2 python3.13 cms/scripts/run-tests.py --changed` passed Core208, SDK6, server481 (2 ignored), Builder24, Content54 and i18n19. It stopped at an Ops fixture's15-second polling deadline. The exact case passed in isolation; a test-only120-second terminal-state deadline then passed all Ops34. Plugin continuation exposed10/15-second startup fixture deadlines; measured fresh starts were15.9–18.2seconds. Test-only readiness changes use120seconds, detect child exit and install existing process guards before polling. All30 plugin tests then passed. Product deadlines, data/security assertions and backup limits are unchanged.

| Final integration scope | Passed | Evidence log under `/tmp/` |
|---|---:|---|
|Builder / Content / i18n|24 /54 /19|`opendash-i18n-final-changed-tests.log`|
|Ops|34|`opendash-i18n-final-integration-continuation.log`|
|Plugin / egress|30 /1|`opendash-i18n-final-remaining-integrations.log`|
|SEO authoring / MCP proposals / MCP transport|4 /2 /4|same remaining-integrations log|
|Sitemap consistency / large-site / site-media-SEO|4 /3 /22|same remaining-integrations log|
|Theme|101 +1 isolated rerun;1 ignored|`opendash-i18n-final-theme-rerun.log`, `opendash-i18n-theme-dev-final.log`|

The initial whole `--changed` invocation is **not** labeled PASS. Final coverage is assembled from its successful scopes and the affected continuations. Theme's initial100-pass/2-fail/1-ignored run found stale fresh-install Starter1.2.0 expectations; three assertions now expect the approved1.2.1 package. The legacy-binary1.2.0 assertion remains unchanged. No successful assertion was removed. The theme rerun passed101 cases and failed the dev-mode V1 function-hook assertion; the unchanged exact test then passed in isolation (14.37seconds). The failure was not reproduced; its precise cause is unproven. This is a scoped rerun receipt, not a claim that the complete concurrent theme invocation passed.

Admin build (TypeScript + Vite), standards and self-test, plans and13-fixture self-test, agent-artifact check, Rust formatting and diff checks passed. Admin i18n/negative fixtures with forced GC:13 passed; field engine13, navigation7 and mixed-body6 passed. Strict inventory:14870 candidates,147 exact reviewed dispositions,9 catalogs,0 failures. These counts describe source classification, not independently observed UI defects.

Final native Chrome acceptance:34 canonical routes per locale, English UI with Vietnamese content and the reverse; raw metadata equality, authored-label collisions, Core taxonomy overlays,401/403 status and machine-code preservation, four synthetic terminal job fixtures with raw receipts unchanged, live TinyMCE language changes and draft/source/replacement authority. Package A/B/A, own-domain override upload/delete, exact historical1.2.0 versus modified metadata, and explicit1.2.1 update preserving data all passed. No page errors; owned server stopped.

Runtime candidate SHA256: `a298576eded16c6d12000f7903ecb3969623c0dc3c4e648a56740456d2a7e198`. Admin dist SHA256: `96443211ce5a945efe32c00debf6ee3e1d85084907f616a843e7a32a0f7a5215`. The browser report's dirty flag was documentation-only; the CMS source diff was empty before execution. Admin source tree stayed unchanged after its successful build.

TinyMCE native regression passed three Editor/Studio roundtrips, protected content/media references, modal Apply/Cancel, Unicode chunks, mobile layout and401/412 draft retention. Same-origin bundled assets only; no browser runtime errors. CLI package checks returned `ok:true` for Starter1.2.1, sample-theme1.1.0, theme-js-starter1.1.0, opendash-starter-theme1.2.0, opendashcms-theme1.0.0 and plugin-js-example1.0.0. Other source-only plugin examples were catalog-checked, not separately compiled to Wasm.

Logs are retained alongside native artifacts in `logs/`; ephemeral `/tmp/` filenames above identify the original executions. Native artifacts are external to Git at workspace `ops/reports/cms-i18n-implementation-20261204/{e2e-final-accepted,tinymce-final}`. Earlier exploratory browser/package runs are not counted as passing final evidence.

Restore catalog acceptance additionally passed on test-only checkpoint `4e74e1048`: compiled Core VI site catalog included in the actual encrypted backup, restored into a separate root, byte-identical MO, and native restored server registry reports `site_override`, `has_override:true`, one entry. Existing recovery/safe-mode/ACL assertions still execute. Log: `opendash-i18n-restored-catalog-final.log`. The first attempt used an incorrect top-level-array expectation; the final test matches the actual `{domains:...}` response envelope and passed1/1.

## Goldfish

[Independent implementation review and scoped closure](../designs/reviews/cms-i18n-completeness/code-review-summary.md). Reviewers inspected source only; coordinator supplied executable test evidence. Design review is separate from code review and Owner merge approval.

## Performance investigation and qualification

Accepted isolated run: optimized **test profile, opt-level1**, source checkpoint `93231fad3`, Vietnamese locale, populated real embedded Core/Starter catalogs. [Machine-readable result and binary hash](cms-i18n-completeness-performance.json). All six measured adapter/source/registry files were checked unchanged at reuse, including through779dcbeac. The catalog data has since gained current upstream coverage and canonical normalization; these figures retain their original93231fad3 measurement identity and are not a fresh post-integration timing claim. Later typed input-extractor closure does not change this measured response-adapter path.

The harness uses production fresh-layout initialization and installs the real26-block Starter descriptor, then asserts all26 theme schemas receive nonempty sidecars. It times identical fixture DTOs through route-response serialization, real middleware body buffering/parsing, per-response catalog view, source validation/projection and final serialization. Baseline bypasses only the adapter. Each fixture uses20 warmup pairs and100 alternating measured baseline/overlay pairs. Network, authorization, route SQL/DTO construction and a cold UI-locale lookup are outside this focused adapter measurement.

| Fixture | Raw bytes | Overlay bytes / keys | Raw p50 / p95 ms | Overlay p50 / p95 ms |
|---|---:|---:|---:|---:|
|Comparison73|91519|150736 /1029|2.978 /4.212|13.822 /17.811|
|Current74 (48 Core +26 Starter)|91944|151465 /1033|2.684 /3.332|11.971 /14.508|
|Maximum48 leaves ×100 choices,2 nested groups|151245|450003 /4850|7.901 /8.790|39.973 /42.590|

Observed source-cache reads: **2 successful package-list calls on cold population,0 per warm response**, including the4850-label fixture. Each current storage list function executes one SQL query; this instrumentation observes those calls, not an exhaustive HTTP SQL trace. The configured UI locale is already cached in this fixture. The73-resource case is a fixed subset of current source, not a reconstruction of the historical live73-resource identity set. The maximum case tests structural counts with repeated translated labels, not every maximum-byte/distinct-label combination.

The relative increase remains above the spec's10% investigation trigger. Added work is JSON parse/serialization, trusted source validation, pointer/map/string allocation and a larger response. Improvements already in source: catalog hash once per response, translation memo within each projection, Arc-shared package schemas and a bounded coordinator/epoch source cache. No per-label SQL is introduced.

**Owner-accepted performance disposition (2026-12-04):** retain the protected display-only adapter and make its measured cost explicit: current74 adds11.177ms at p95 and59521 bytes; structural maximum adds33.799ms and298758 bytes. Overlay adaptation is limited to authenticated metadata endpoints; these numbers are not a public-site or production HTTP capacity claim. The evidence closes the missing measurement/investigation portion. Owner accepted this documented Admin-only overhead in chat on2026-12-04: “thế k vấn đề đâu, admin chậm 1 chút vì thêm tính năng cũng k sao”. This acceptance concerns the scoped performance tradeoff; separate merge authorization remains withheld and the measurement/platform/CI limits remain unchanged. No <=10% claim, new absolute SLO or silent waiver is introduced.

The benchmark is intentionally ignored in the concurrent workspace sweep because other tests mutate process-wide cache epochs. It was **actually executed separately with its exact filter, --include-ignored and one test thread**. A default filtered command reporting0 passed/1 ignored is compile evidence only. Earlier debug pure-projection measurements and the exploratory opt-level2 run are not the accepted qualification: the latter lacked production layout initialization and projected Core only. The corrected run above requires installed Starter participation explicitly.

## Explicit limits

- Earlier GitHub governance dispatch was refused with HTTP422 while workflows were disabled. On2026-12-04 Owner authorized resolving CI and merging; Governance and CMS Build & Test were re-enabled, with repository rules unchanged. Final-head CI receipts belong to PR676; local tests do not substitute for those checks.
- Tier2 full release sweep and Windows/Linux native/browser runs:NOT RUN; this feature does not add a release sweep to each PR.
- Existing mail recorder/transport fixtures run within the covered suites; external email delivery and a translated native delivery cross-product are not claimed.
- Locale recreation preserves TinyMCE content/selection but recreates its internal undo history.
- Old installed Starter1.2.0 packs may lack new Vietnamese metadata keys. Trusted English fallback applies until an explicit package/language-pack update; runtime does not borrow Core or another package's translations.
- Deterministic source inventory cannot prove arbitrary dynamically generated third-party text. Authored content and opaque extension payloads intentionally remain literal.
- CodeGraph engine/index unavailable on this host; no successful docs indexing or graph-based drift claim is made.

## Pre-integration packaging acceptance

Native browser and editor checks passed on production checkpoint1443fa3c7. The detached packaging smoke passed with `--features rust-embed/debug-embed`: source Admin dist hidden, executable copied outside the repository,8 embedded assets verified byte-for-byte. Binary SHA256: `585986cec0cfd52230b1c7116bc097017ba314dc3b8aa7b3099884b79fd67d1d`. Artifact: `packaged-embedded-final/results.json`; source dist was restored and the owned server stopped. This build feature exercises actual embedding in the dev profile; it is not a release/Tier2 claim. The initial packaging attempt on a default debug binary failed500 because pinned rust-embed8.6.0 uses filesystem resources in debug without `debug-embed`; it is not counted as passing evidence.

All final Rust scopes, restored-catalog regression, native acceptance and focused performance qualification have successful receipts as detailed above. Early failed invocations and the unchanged dev-mode isolated rerun remain documented. No merge has been performed.


## Integrated candidate acceptance

Native acceptance passed on production checkpoint779dcbeac: the existing34 canonical routes per locale plus the new Theme Code Editor route, opposite content/UI languages, raw metadata/authored values, job receipts,401/403, live TinyMCE locale/draft/source authority, package A/B/A/overrides/exact legacy/update preservation. New native editor checks assert exact en/vi422 message+diagnostic and header/body code, unchanged rejected-save source/ETag, exact dynamic warning/raw-warning pair and authored source round trip. No page errors; owned server stopped.

Runtime binary SHA256: `db34379093acc4ada1f4c7d4a7da404bb7cb9520740d8444df7d3efb5b1f0f87`; Admin dist SHA256: `5b045fd51efc1349a5c074371cedf09d64039311180de61b9ec47ea19c759613`. Dirty status is documentation-only; CMS diff against HEAD is empty. Native artifacts: `e2e-integrated-final/report.json`; English Editor screenshot visually checked after execution.

Current TinyMCE native regression passed all three Editor/Studio round trips, Apply/Cancel, protected blocks/media pins, Unicode, mobile and401/412 draft retention; no browser errors or external asset requests. Artifacts: `tinymce-integrated-final/`. Navigation7 and all six package CLI checks passed again on this binary. Strict15249/158/9/0 and Node i18n15 passed.

The native Theme Code Editor helper does not certify dirty-code drafts across locale/401/412 or runtime hint/snippet cross-products. Its exact error/warning/raw-source checks and the Rust precise-pointer/snippet unit test are narrower evidence. Existing resolved warning/diagnostic receipts do not retroactively translate until a new response arrives.

The complete `RUST_TEST_THREADS=2 python3.13 cms/scripts/run-tests.py --changed` command exited0: **1025 passed,0 failed,3 ignored**,2477.5seconds including compilation. [Machine-readable per-target counts and log SHA256](cms-i18n-completeness-tests.json). This is an actual successful whole invocation on779dcbeac, not a union of the earlier partial runs.

| Current target | Passed | Ignored |
|---|---:|---:|
|Core / SDK|215 /6|0|
|Server (including exact diagnostic pointers/snippet and compiled schema budget)|492|2|
|Builder / Content / i18n|24 /54 /19|0|
|Ops (including restored site catalog and email provider backup)|35|0|
|Plugin / egress|30 /1|0|
|SEO authoring / MCP proposals / MCP transport|4 /2 /4|0|
|Sitemap consistency / large-site / site-media-SEO|4 /3 /23|0|
|Theme|109|1|

Ignored cases are the pre-existing sitemap allocation campaign, isolated metadata benchmark and external legacy-binary roundtrip. The benchmark has its separate actual93231fad3 execution above; no post-integration benchmark timing is inferred. Both doc-test targets had0 tests. Final integrated detached embedding passed with dev `rust-embed/debug-embed`:8 assets byte-identical while source dist was hidden, executable outside the repository. Binary SHA256: `5e60f463a4933a43a866eaa5412eb8bef2683513471e78d5f337bf814165aa10`. Artifacts: `packaged-integrated-final/results.json`. Source dist restored, owned server stopped; this is not a release sweep. Current build/strict/standards/plans/artifact/format checks passed. Source remains779dcbeac; later commits update documentation/evidence only. Owner merge authorization is recorded above; merge remains gated on final-head CI success.

## Owner merge authorization and final synchronization

Owner authorized finishing CI, merging PR676 and updating the main Starter demo on2026-12-04. Final sync `de2a0877a045909fa45121365690113b6b57df9e` incorporates main `6895f4df97e956bde5bfd5e1e748e7cc8da2c002` (PR677/678). Core/server/Admin source and both Core catalog files are byte-identical to the accepted checkpoint; upstream example-theme HTML/CSS/JS and a new docs-code block are retained. The only overlapping VI entry was `Blocks`; the accepted feature translation `Khối` is retained. Four new example-theme labels were added to the owning opendashcms-theme POT/VI/MO (248 compiled entries); strict15257/158/9/0, standards and plans passed. Previous1025 Rust/native results retain their accepted source identity; final scoped package/native checks and GitHub CI validate this synchronization. No branch rule changes or CI bypass are authorized.
