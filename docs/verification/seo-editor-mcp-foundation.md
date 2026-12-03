# SEO editor and MCP foundation verification

Date:2026-12-03. Branch:`feat/seo-editor-mcp-foundation`. Owner authorized all five SEO groups and the reviewed1,024-object schema amendment; the earlier no-merge instruction was superseded by Owner after PR preview review: “oke rồi. merge rồi clear  demo pr 670 đi”. Deployment and large-backup runtime expansion remain separate. Runtime implementation is complete on the feature branch; production-source checkpoint `7d2014950` includes sitemap cache recovery; `d2b2c219f` only extends three plugin fixture startup-health deadlines. Documentation-only closure follows that source checkpoint.

## Large-site follow-up (0072)

The receipts below describe the original five-group baseline before0072. The approved [large-site amendment](../designs/large-site-sitemap-index.md) replaces the synchronous/persisted whole-plan cache with a transactional durable prepared index; old cache tests and old scale503 observations are historical. Current amendment evidence,384-object schema usage and final qualification limits are recorded separately in [large-site verification](large-site-sitemap-index.md), with [independent implementation review](../designs/reviews/seo-editor-mcp-foundation/large_site_sitemap_implementation_review.md). Current merge authorization/qualification limits are recorded in the large-site report.

## Delivered scope

| Group | Implemented behavior |
|---|---|
| Metadata | Locale/site/home/CPT/taxonomy defaults; supported templates, inherited sources, canonical and restrictive robots shared by delivery/preview/sitemaps; positive page token and preview truncation warning. |
| Sitemaps | Existing `/sitemap.xml`, bounded numeric XML parts, managed public images, HTML sitemap with locale/pagination and document finalizers, authenticated URL exclusion diagnostics. |
| Editor | Search appearance/checklist/proposal tabs, current-buffer preview/checks, advanced robots, private focus keywords and401/412 draft retention. |
| Checklist | Deterministic Vietnamese/English advice with explicit partial/unknown coverage and bounded parsing; no score, density target, network crawler or embedded LLM. |
| MCP | Saved context/analyze/propose/explain plus sparse direct writes; shared HTTP/stdio catalog and error contract; proposals stage locally and accept only through human Save; public direct writes require acknowledgement. |

Migration0071 is additive and does not reuse0070. Authoring participates in CAS, revision/autosave/translation lifecycle; proposals retain their separate identity/status. One Feature PR will contain the complete change. The existing approved design and detailed ownership remain in the [spec](../designs/seo-editor-mcp-foundation.md).

## Schema and restore checks

The approved [amendment](../designs/seo-schema-budget-amendment.md) is implemented: object ceiling1,024; SQL/object256KiB and totalSQL2MiB unchanged; metadata bounds precede full scans/application DDL materialization, and schema fingerprints/ledger checks still precede writes. Current migrated schema:264 objects, maximum SQL2,761 bytes and total SQL68,394 bytes. Schema count headroom is760 objects; it is independent of website row count.

- Compiled-schema/resource/byte/authentication tests: **5 passed**. Historical33/69/current71 schemas validate; extra objects reject.
- Baseline upgrade/migration/restore regression: **1 passed** after updating the stale69 expectation to71.
- Native production worker restore/failpoint regression: **1 passed**, including1,024/1,025 objects, single SQL262144/262145 bytes, total SQL2097152/2097153 bytes. Exact resource boundaries reach fingerprint rejection for unknown schemas; exceeded boundaries reject before materialization; no rejected target publishes.
- Focused macOS native cases: peak RSS11,210,752–25,333,760 bytes;187–668ms per worker, under enforced512MiB. These are schema-test measurements, not a large-backup throughput benchmark.

The separate64GiB/8GiB/2GiB/100,000 backup direction remains design-only. Existing archive/file/worker limits are not raised. The pre-existing generic512MiB DB extraction discrepancy remains documented for that separate project.

## Feature and regression execution

Native fixtures use temporary site roots and separate ports; no demo data/ports are used. Local raw logs, scripts, binary receipts and screenshots are ignored under `cms/target/seo-verification/`.

| Check | Actual receipt |
|---|---|
| Core / SDK |206 core and6 SDK tests passed in the changed-workspace campaign. |
| Server unit campaign |434 passed;1 stale migration-version fixture failed, then the affected migration/restore case passed after correction. Two new allocation-boundary checks also passed: locale-home dispatch1,984 bytes and SEO wrapper56 bytes. |
| Feature authoring API |4/4 passed. |
| Feature proposal API |2/2 passed. |
| Persisted sitemap cache |1/1 passed on `7d2014950`: public/SEO version and origin changes without process-local epoch, hot reuse, pointer-safe old-serializer rejection, current-plan eviction and successful rebuild. |
| HTTP/stdio MCP parity |4/4 passed: shared schemas, saved read/analyze/explain, idempotency/no entry write, sparse omission/null/false, normalized errors and homepage locale/public-write acknowledgement. |
| Sitemap API |Final full suite4/4 passed on the cache-fix binary: shared XML/HTML policy and document envelope; cold concurrency/withdrawn URLs; entry images; nested term public/private/Admin-only/inactive image ACL. |
| Chrome |7/7 passed, Chrome158.0.8127.91, binary SHA256 `425caf7a0fdc46e071c441f18fa8495acf2cb78102a18bacaee5bff9a8a07e90`: unsaved analysis does not save; staging preserves edited/unselected title; human Save atomically accepts; in-flight settings freeze; mobile/desktop settings;412 retention; no page errors. Later backend-only stack/cache fixes have targeted runtime receipts; final-binary browser recheck also passed7/7 (see closure below). |
| Multilingual CUJ |1/1 passed after boxing heavy dispatch futures; secondary-locale homepage, translation and public URL flows exercised. |
| Admin i18n |1/1 passed after restoring the missing PO entry separator; installed English/Vietnamese coverage100%. |
| Admin build/typecheck |Passed after the single main sync; production build retains the existing bundle-size warning. |
| Admin draft behavior |5/5 passed. |
| Strict i18n |Passed. |
| Standards and self-test |Passed;43 mutation,16 public-Origin and10 delegated-CSRF negative fixtures. |
| Plans/self-test and artifacts |Passed;13 plan fixtures. |
| Builder integration |24/24 passed. |
| Content integration |45 initially passed; all9 failures passed in scoped resumptions (8/9 then lifecycle1/1). Lifecycle exposed rejected sitemap plans retained until TTL; persisted settings/origin checks and pointer-safe eviction repaired this. |
| Media/SEO integration |21 initially passed; remaining legacy shared-count fixture passed1/1 after update. Total22 cases covered. |
| Operations integration |32 initially passed; relocated writer inventory and unchanged cookie-only diagnostics fixtures then passed2/2. Total34 covered, including native backup/restore/failpoints and macOS worker guards. |
| i18n integration |16 initially passed; Admin bootstrap1/1, multilingual CUJ1/1 and theme-l10n hardening1/1 then passed. Total19 covered. |
| Theme integration |99 initially passed; startup-timeout case passed1/1 serially. Total100 passed,1 existing ignored case. |
| Plugin SSRF |1/1 passed. |
| Plugin lifecycle |15 initially passed. Of the15 startup failures,11 passed in serial resumption; the remaining4 passed4/4 after the test-only startup deadline repair. All30 cases covered. |

The first broad changed-workspace command stopped at its unit failure; integration domains are resumed explicitly instead of rerunning already-passing unrelated unit suites. Scoped reruns address stale schema fixtures, admission-inventory handler relocation, the unchanged cookie-only diagnostics policy, and native startup timing. Native stack sampling of the remaining serial timeouts showed `ensure_default_starter_theme → package_fs::prepare → sync_directory_chain/File::sync_all → fcntl`; three legacy plugin helpers now allow60s rather than15s for startup health only. All functional/security assertions and production worker limits remain unchanged. No security check was removed to turn a test green.

## Sitemap scale measurements and limits

Explicit debug/native10k and100k route fixtures include two locales and active plugin projections. The representative256-route batch took95ms/942ms respectively. EXPLAIN uses route-claim/profile/projection indexes and also materializes/sorts the shared candidate CTE. Both full cold plans reached the intentional3-second deadline and returned503 `sitemap_plan_budget_exceeded` (3001ms/3000ms); neither produced a partial or older-generation URL list.

This is a material cold-path capacity limitation on this test environment, not evidence of serving10k/100k cold sitemaps successfully. Timings were collected during local verification, not a production SLA. The approved bounded-failure behavior is retained; no deadline/memory cap was silently relaxed.

## Goldfish and remaining boundaries

[Final implementation review](../designs/reviews/seo-editor-mcp-foundation/final_implementation_review.md): two independent fresh-context reviewers, targeted follow-ups,0 remaining Blocker/Major. The six earlier implementation Major findings remain closed in the [earlier report](../designs/reviews/seo-editor-mcp-foundation/implementation_goldfish_review_report.md). Review is separate from actual runtime receipts.

NOT RUN: Tier2 release workspace campaign; Windows/Linux native/browser qualification; large-backup capacity project; deployment/demo rollout; merge. CodeGraph indexing was attempted but its engine is absent; no engine/dependency was installed. The intentional theme test `actual_old_new_old_binary_roundtrip_preserves_data_and_cas` remains ignored because its external legacy binary is unavailable. Production-source `7d2014950`, test-only startup checkpoint `d2b2c219f`; subsequent closure changes documentation only. Final-binary browser receipt is recorded below.

## Final branch closure

Feature PR: [#670](https://github.com/thientran2359/opendash-cms/pull/670). Initial review head `deb9b6fcf`; the follow-up adds this PR pointer only. Owner subsequently directed merge after reviewing the PR demo; see the current large-site report.

All selected integration cases have passing receipts across the initial campaign and scoped repairs/resumptions. No unresolved test failure or Goldfish Blocker/Major remains in the delivered scope. This statement does not turn the initial failed `--changed` invocation into a successful rerun. No production source changed after `7d2014950`; `d2b2c219f` changes test startup deadlines only.

Final Chrome receipt:7/7 PASS, Chrome158.0.8127.91, binary SHA256 `0df5871d67399350a87b0bd218247cfce9683e9069ebe190dac93a00b6213f7d`, no page errors; actual receipt/screenshots under ignored `cms/target/seo-verification/chrome-closure/`. This binary includes the sitemap cache fix. Final plugin resumption:4/4 PASS in35.97s (`plugin-startup-final.log`); earlier15+11 passing cases cover the remaining26 unique plugin tests. Final cache unit1/1, full sitemap4/4 and lifecycle recovery1/1 also passed.

Required standards/self-tests, plans/self-tests, agent-artifact, formatting and whitespace checks passed. Admin production build/typecheck/i18n and draft tests passed after the single main sync; subsequent changes are backend/test/docs only. The10k/100k cold-plan limitation above remains material. At that baseline stage the worktree/branch were retained for Owner review. Owner has now authorized merge/preview cleanup; deployment remains separate.

## Historical design-only large-site follow-up (superseded by0072 above)

Owner requested research after the cold10k/100k503 result. The [large-site sitemap draft](../designs/large-site-sitemap-index.md) proposes a persistent derived index, transactional invalidation, incremental background refresh and explicit freshness/error semantics. [Goldfish](../designs/reviews/seo-editor-mcp-foundation/large_site_sitemap_review.md) completed two design/readiness rounds with0 remaining Blocker/Major. This follow-up changes documentation only; it does not repair or rebenchmark the runtime limit reported above. Its acceptance targets and migration0072 are not implemented or authorized.
