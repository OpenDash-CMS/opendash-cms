# Large-site sitemap index — implementation verification

Date:2026-12-03. PR[#670](https://github.com/thientran2359/opendash-cms/pull/670), `feat/seo-editor-mcp-foundation`. Production-source checkpoint `9402f7fd7`; documentation closure follows. Owner approved implementation and10k/100k testing, explicitly no merge/deployment. Local qualification passed; second-host/global qualification remains incomplete.

## Delivered behavior

Six derived tables and source-transaction triggers replace full-site HTTP planning. One admitted worker resumes durable cursors, prepares candidate-scoped XML with persistent dependency CAS, bounds chunks and isolates failed routes. XML/HTML readers filter dirty/blocked/old-policy rows in SQL before materialization. Existing `/sitemap.xml`, numeric parts and HTML URLs remain. Admin shows progress/counts/errors and CSRF-guarded202 rebuild. Restore resets derived state immediately after migrations, before source sanitization.

Ordinary additions/changes may be briefly omitted; source commits immediately fence withdrawn data. Initial/global preparation can return503/Retry-After5. No ready-site503 counts as success, stale fallback, request-budget increase or backup-limit expansion. Template save/reset reserve BEGIN IMMEDIATE before CAS reads. Ordinary writer contention/cancellation yields without acknowledging markers or installing infrastructure backoff; real DB/format errors retain bounded receipts/backoff.

## Final native qualification

Host:Intel i7-8700B3.20GHz,32GiB RAM,12 logical CPUs, macOS15.8.2. Native SQLite3.51.3; fixture Python SQLite3.53.1. Heavy compilation finished before timing. Final scale and paired-save campaigns used independent offline copies and ran concurrently; receipts record load averages. This is one physical host, not two.

Fixtures contain4–16KiB HTML,80%post/20%CPT, taxonomy bindings,10%managed-image annotations and active/disabled SQL plugin projections. Projection fixtures qualify SQL visibility, not a newly authored guest plugin. At100k raw JSON totals454,740,000 bytes, above the former64MiB cumulative planner cap. Sampled post/CPT public URLs return200; configured patterns and seeded claims agree.

| Final release dataset | Prepared URLs / parts | Bootstrap | Root p95 | Part p95 | HTML p95 | Four crawls p95 |
|---|---:|---:|---:|---:|---:|---:|
|10k entries /1 locale |10,013 /3 |8.122s |1.364ms |42.654ms |83.143ms |168.201ms |
|100k entries /2 locales |100,026 /21 |111.454s |1.489ms |192.719ms |84.237ms |836.253ms |

All ready root/part/HTML samples returned200; each request<=3s. Each serial p95 has30 samples; four crawls32 samples. Every primary fixture URL was checked for presence/uniqueness and each XML part<=5,000 URLs/48MiB. Final100k includes10,000 image annotations and300,078 alternates. Ready restart preserved last_completed_at without re-extraction.

Final100k sustained600 seconds of1 committed entry change/s (title, updated_at and version). Queue age p95/max both0s at1-second sample resolution; sampled unaffected parts remained200. Producer tick p950.436s. This producer is SQL, not full Editor API throughput.

Earlier debug receipts:10k/1 bootstrap14.826s, part p9552.312ms;100k/5 bootstrap111.045s, root6.658ms, part240.291ms, HTML119.574ms and four crawls1090.983ms. Debug100k served100,061 URLs/21 parts with10,000 images/600,360 alternates and also passed600s of1 title change/s. They predate the final scheduling fix; final release above repeats the affected load test. The earlier malformed fixture omitted FTS maintenance and spent83.514s repairing search before the sitemap worker started; corrected fixtures maintain FTS and separate startup from preparation. That startup failure is not a sitemap503.

## Source-save impact and resources

Final paired full Editor saves at100k:30 timed samples/case after5 warmups and settled background work. Baseline without sitemap triggers p952154.227ms; triggers+worker p952165.206ms; delta+0.510%, within20%. Timed policy revision/claim count stayed unchanged and pending scopes drained within30s. Each full save itself takes about2s; this does not claim1 full Editor save/s.

The first write fixture had claims inconsistent with configured patterns; first Save legitimately repaired roughly100k claims (diagnostic60.424s). Settings/aliases were corrected in fixtures, without a production permalink change. A stricter run then exposed ordinary lock contention entering infrastructure backoff, leaving60 pending scopes. The actual worker correction above is validated by the final comparison and a native8s-held-writer test requiring drain within5s after release.

Final explicit Rust allocator campaign:256 realistic bodies plus128 distinct CPT schemas, peak additional2,157,188 bytes (<8MiB). SQLite C allocations excluded; this is a measured fixture, not a universal peak proof. Final release100k RSS delta52,088,832 bytes (<96MiB); debug100k/5 delta65,523,712 bytes. Receipts retain baseline/peak; production allocator unchanged.

Current compiled schema:384 objects /5,988 maxSQL bytes /170,892 totalSQL bytes, below1,024/256KiB/2MiB. Native schema/restore tests cover historical33/69/current72, authentication order, unknown fingerprints and exact resource boundaries. Queue overflow100,001-marker smoke took0.592s with actual/counter agreement; native overflow regression passed.

First release100k build grew DB700,674,048→817,840,128 bytes. Final retained DB after rebuilds/steady updates:828,555,264 bytes, derived tables/indexes139,190,272 bytes, below2*XML+100MiB=184,635,774. Final XML39,889,087 bytes; post-crawl WAL148,352 bytes, peak WAL not sampled. Debug100k/5 DB862,523,392 bytes; its exact dbstat was not captured before deletion. Derived data is included in DB backups. These datasets exceed the existing512MiB payload extraction cap; this feature does not establish large-backup restore support or implement the separate64GiB/8GiB/2GiB/100k-file direction.

## Checks and correction receipts

Main synced once at `52c44ec34` (`origin/main@3ec75ea47`). S01–S03 Tier0 Rust checks and Admin typecheck passed. Final standards+self-test, plans+self-test, artifact checks, rustfmt, Admin production build and strict i18n passed. Existing compiler/bundle warnings remain. CodeGraph documentation indexing was attempted and returned “Không tìm thấy CodeGraph engine”; no installation/index mutation was attempted.

970 unique Rust tests passed cumulatively:206 Core +6 SDK +456 normal server units +1 explicitly selected allocation unit +301 integrations. The initial broad `run-tests.py --changed` stopped at a stale fixture; this is not represented as a fresh all-green single command. Scoped resumptions corrected current schema/migration expectations and positive reads for asynchronous preparation. One existing legacy-binary Theme case remains ignored.

| Native integration domain | Passed |
|---|---:|
| Builder / Content / Media-SEO |24 /54 /22 |
| i18n / Operations / Theme |19 /34 /100 |
| Plugin / SSRF |30 /1 |
| Authoring / proposals / HTTP-stdio MCP / sitemap |4 /2 /4 /4 |
| New status-rebuild / interrupted restart / writer contention |3 |

Source rollback/withdrawal, persistent versions/CAS, SQL interruption503/Retry-After, per-route oversized/invalid isolation, image activation, real poisoned restore, maintenance drain/no late publication and capacity tests passed.5k/5,001 packing fixtures explicitly rebuild, verify exact URL totals and per-part bounds with actual IDs; online packing may retain holes. They do not establish a multi-thousand-item incremental burst SLA.1M capacity uses reserved counters, not a full1M-site support claim. Immediate withdrawal is checked before waiting; eventual ready responses must also return200 without withdrawn URLs.

Final worker suite16/16 and new native suite3/3 passed after contention handling. The earlier reproducible SQLite517 template save failure was repaired by writer reservation; affected i18n group5/5 and existing override unit checks5/5 passed. Existing checks were not relaxed to tolerate stale URLs.

Final Chrome158.0.8127.91:8/8 passed:current-buffer analysis, selective staging, human save/acceptance, in-flight controls, sitemap progress/202 rebuild, desktop/mobile,412 retention and no page errors. A first browser poll raced Save and hit the documented409 context-change response; it now waits for Save success before checking saved context.

Final debug/browser SHA256:`556e44675508c356de6cf7d987e34f07111d2e7514672d4323ac37e893050159`.
Final reference-release SHA256:`361674daea080c9bf2f1e1c09107175d4c7aea4386ce2441aec6550e2c945d6e`.
Logs/JSON/screenshots are ignored under `cms/target/seo-verification/`. Checked-in reproduction tools:`sitemap_scale_benchmark.py`, `sitemap_write_benchmark.py`, `seo_editor_mcp_e2e.py`.

## Independent review and qualification limits

[Goldfish implementation report](../designs/reviews/seo-editor-mcp-foundation/large_site_sitemap_implementation_review.md):two reviewers, initial plus targeted final round; five Major findings and one Nit closed. Narrow runtime-fix confirmations cover template reservation and worker contention/cancellation; explicit cancellation omission was corrected and independently closed. No remaining actionable finding in that reviewed scope. Reviewers did not run tests or reproduce performance receipts.

NOT RUN:second physical/reference host, Windows/Linux qualification, full Tier2 release suite, full1M-site support, peak WAL/compressed-backup growth, large-backup volume expansion and an exhaustive standalone stopped-worker CRUD matrix for every source table. Representative privacy transactions, static trigger review and broad native writers do not replace that exact matrix. These exclusions keep global Verified status open; recorded local10k/100k gates passed. No merge or deployment; Owner decision remains separate.
