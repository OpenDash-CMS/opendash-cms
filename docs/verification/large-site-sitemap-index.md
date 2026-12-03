# Large-site sitemap index — implementation verification

Date:2026-12-03. Feature lane `feat/seo-editor-mcp-foundation`, PR[#670](https://github.com/thientran2359/opendash-cms/pull/670). Owner authorized implementation,10k/100k testing and Goldfish. No merge or deployment. Main synced once at `52c44ec34` (`origin/main@3ec75ea47`); production source includes S01 `2ffccf8b1`, S02 `3dedba703`, S03 `b9fcaf18a`, failure/restore fixes `25ce2b8b8`. Final test/document checkpoint follows.

## Delivered behavior

Six derived tables and source-transaction triggers replace full-site HTTP planning. One admitted worker resumes durable cursors, prepares candidate-scoped XML with dependency-version CAS, bounds chunks and isolates failed routes. XML/HTML readers filter dirty/blocked/old-policy rows in SQL before materialization. Existing `/sitemap.xml`, numeric parts and HTML URLs remain. Admin exposes progress/counts/errors and CSRF-guarded202 rebuild. Isolated restore resets disposable state immediately after migrations, before source sanitization can fire invalidation triggers.

Ordinary additions/changes can be briefly omitted; withdrawn data is fenced immediately by the committing source transaction. Initial/global rebuild can return503 with Retry-After5; ready-site qualification below does not count503 as success. No stale fallback or increased request/backup limits.

## Native scale qualification

Host:Intel Core i7-8700B3.20GHz,32GiB RAM,12 logical CPUs, macOS15.8.2. Debug and release on this same machine, not two physical hosts. Native scale timing ran after heavy compilation completed; the final reference runs overlapped one sequential Content integration process and, at the start of debug10k, the tail of offline fixture seeding. Receipt load averages record this competing load. Source fixtures contain4–16KiB HTML,80%post/20%CPT, taxonomy bindings,10%managed image annotations, active and disabled SQL plugin projections, and1/2/5-locale groups. Projection fixtures qualify SQL visibility, not execution of a newly authored guest plugin.

| Profile / entries / locales | Bootstrap | Root p95 | Part p95 | HTML p95 | Four crawls p95 |
|---|---:|---:|---:|---:|---:|
| Debug10k /1 |14.826s |1.870ms |52.312ms |140.282ms |388.003ms |
| Debug100k /5 |111.045s |6.658ms |240.291ms |119.574ms |1090.983ms |
| Release10k /1 |8.466s |1.497ms |49.747ms |114.040ms |205.481ms |
| Release100k /2 |98.939s |1.493ms |175.942ms |121.801ms |861.024ms |

All ready root/part/HTML samples returned200, each request<=3s. Each p95 has30 serial samples; four-crawl campaign32 samples. Every primary fixture URL was checked for presence/uniqueness, all parts<=5,000 URLs/48MiB and actual numeric IDs. Debug100k served100,061 URLs/21 parts with10,000 images and600,360 alternate links; release100k served100,025 URLs/21 parts with10,000 images and300,072 alternates. Hot restart preserved last_completed_at without re-extraction.

Debug100k sustained600 seconds of1 title-source change/s; ordinary queue age p95/max0s at sampled1-second resolution, every sampled unaffected part200. This producer used direct committed SQL updates, not full Editor API saves. Source JSON totals454,740,000 bytes at100k, above the removed64MiB whole-site cumulative cap. The earlier failed100k startup fixture omitted FTS maintenance and spent83.514s repairing search before the sitemap worker started; corrected fixtures maintain FTS and measure sitemap time separately from startup. That failed fixture is not a sitemap503 result. An earlier10k measurement16.770s also preceded FTS-fixture correction; the table uses corrected final receipts.

## Resource, schema and storage evidence

Explicit single-thread Rust allocator window,256 realistic bodies plus128 distinct CPT schemas:peak additional2,157,156 bytes, below8MiB. This is measured Rust working allocation for that fixture, excludes SQLite C allocations and is not a universal peak proof. Native bootstrap RSS delta65,523,712 bytes at debug100k/5 and54,173,696 at release100k/2, both below96MiB. Baseline is conservative startup minimum; receipts retain raw peak/baseline. Production allocator is unchanged.

Compiled current schema:384 objects, maxSQL5,988 bytes, totalSQL170,892 bytes; limits1,024/256KiB/2MiB. Historical33/69/current72 restore/fingerprint and exact resource-bound tests passed; unknown objects reject. The100,001-marker overflow smoke completed0.592s with actual queue count matching the counter. Native schema-budget and overflow regressions also passed. A stale conversion fixture expecting264 objects was corrected to384; its focused recheck passed.

Release100k/2 DB grew700,674,048→817,840,128 bytes; dbstat assigns128,552,960 bytes to the six derived tables and their indexes, below `2*XML+100MiB`=184,634,688. Emitted XML39,888,544 bytes. Post-crawl WAL119,512 bytes; peak WAL during backfill was not sampled. Debug100k/5 DB862,523,392 bytes; exact derived dbstat was not captured before that disposable fixture was deleted. These DB sizes include derived data in backups. Compression/large-backup throughput was not qualified; the separate64GiB/8GiB/2GiB/100k-file design remains unimplemented and current file/DB extraction constraints remain. Sitemap100k success does not establish large-backup restore support.

Paired native full Editor-save comparison at100k,30 timed samples/case after5 warmups: baseline without sitemap triggers median2030.622ms/p95 2281.147ms; triggers+worker median2037.336ms/p95 2180.429ms. Observed p95 delta-4.415%, within<=20%; do not infer an improvement from this run's noise. Producer waits at least1s between starts but each full save itself takes about2s; this does not claim1 full Editor save/s. The600s freshness producer above is independently1 committed SQL change/s.

The initial write experiment timed out because seed claims used `/posts/*` and `/scale-news/*` while configured patterns disagreed; first Save legitimately reconciled roughly100k claims (diagnostic60.424s). Fixture settings were corrected; no production permalink change was made to hide that mismatch. Final scale receipts additionally check sampled post/CPT public URLs return200. Future seeds include locale-home/archive claims; the harness now settles after warmups and checks timed saves do not change the global policy/claim count. The retained p95 receipt predates those additional harness assertions and is not evidence they executed. Public sitemap timeouts/3s assertions stayed unchanged. Bulk route migrations and incremental multi-thousand-item bursts do not inherit the steady-write latency result; the legacy5k packing fixture explicitly requests Admin rebuild rather than claiming a bulk-delta SLA.

## Runtime and browser campaign

S01–S03 Tier0 Rust checks passed; Admin typecheck passed. Final main-synced Admin production build, strict i18n, standards+self-test, plans+self-test, artifact checks and fmt passed. Existing bundle-size warnings remain.

Broad changed-workspace campaign:206 Core +6 SDK +454 server units passed,1 allocation campaign ignored for separate explicit execution,1 stale schema-count fixture failed and is corrected. New units cover source rollback/withdrawal, persistent versions/CAS, SQL interruption503/Retry-After, oversized/invalid route isolation, image activation without entry edit, poisoned real restore, maintenance drain/no late publication, queue overflow and packing/capacity.48MiB envelope accounting uses actual stored fragments; the1M boundary uses reserved counters, not a million-route support claim.

Integration continuation:Builder24/24 passed. Content52 passed,2 failed due a stale migration number and a positive synchronous-sitemap expectation; fixtures now expect72 and await background preparation before positive reads. Immediate withdrawal assertions remain; final checks also require200 after preparation. The5k/5,001 fixture checks exact URL totals and<=5k per actual part, allowing the approved sparse/online packing semantics. Focused reruns passed. Other resumed integrations:authoring4, proposals2, HTTP/stdio MCP4, sitemap4, native status/restart/contention3, Operations34, Plugin30, SSRF1, i18n19 and Theme100 (one existing legacy-binary test ignored). Across broad execution and scoped resumptions:206 Core+6 SDK+456 normal server units+1 explicitly selected allocation unit+301 integrations=970 unique Rust tests passed; this is cumulative coverage, not a fresh all-green invocation of the initial command.

Chrome158.0.8127.91:8/8 passed, including unsaved-buffer analysis, selective staging, atomic human save/acceptance, in-flight controls, sitemap progress/202 rebuild, desktop/mobile,412 buffer retention and no page errors. The first browser poll raced the human Save and received the documented409 context-change response; the script now waits for successful Save HTTP response before checking saved context. No production guard was removed.

Pre-template-fix debug/browser binary SHA256:`25c31d97c5cffc38f4ec01bddee0b01dfa26a7f8e2db125958608085e5747401`. Reference release binary SHA256:`b326cfe909b309a3cf0bc911bbdf64af6cb787ec1dd35ed96ba7384db0670c00`. The final debug binary after template reservation fix is `deb53be5ae7ee277ce6fd9cd292579183de9fcb7984e61c168d04243ee7cb500`; scoped native writer/i18n/restore/schema tests and5 override unit checks passed on it. Native SQLite version is3.51.3 (SQLx), distinct from fixture Python SQLite3.53.1. Release/browser receipts predate the isolated template transaction fix; sitemap preparation/read paths and UI were unchanged by that fix.

Local raw logs/JSON/screenshots are ignored under `cms/target/seo-verification/`; commands are the checked-in `sitemap_scale_benchmark.py`, `sitemap_write_benchmark.py` and `seo_editor_mcp_e2e.py`.

Final runtime qualification reproduced SQLite517 BUSY_SNAPSHOT in template override save. The two save/reset write transactions now reserve BEGIN IMMEDIATE before reading CAS/source state; checks and permissions remain. The affected native i18n group passed5/5 and all5 existing override unit checks passed. Goldfish independently confirmed those exact write boundaries; no remaining actionable finding. No unrelated deferred read transactions were changed.

Strict full-save qualification subsequently caught worker infrastructure backoff after ordinary SQLite writer contention:60 markers remained after30s. The worker now yields on writer-reservation BUSY/LOCKED and explicit/callback cancellation without acknowledgment or error receipt, and retries after1s. Actual infrastructure errors retain receipt/backoff. Final worker units16/16 and native status/restart/8s-writer-contention3/3 passed; release was rebuilt after this correction. Fresh release10k/100k,600-second steady and strict full-save receipts are being finalized below; earlier p95 receipts alone do not establish the cleanup fix.

## Independent review and remaining qualification

[Implementation Goldfish](../designs/reviews/seo-editor-mcp-foundation/large_site_sitemap_implementation_review.md):two independent reviewers, initial + targeted final round. Five Major findings and one Nit closed by independent static inspection, no remaining Major/Blocker within that reviewed scope. Reviewers did not run tests or reproduce benchmark receipts.

NOT RUN:second physical/reference host, full Tier2 release suite, Windows/Linux qualification, full1M-site support, large-backup volume expansion, peak WAL/compressed backup growth. Local source full-save overhead and final integration resumptions passed. This amendment remains not globally Verified because host/platform qualification is incomplete. CodeGraph engine is unavailable; actual code inspection was used. The final documentation indexing command returned “Không tìm thấy CodeGraph engine”; no installation or index mutation was attempted. Owner merge approval remains a separate gate.
