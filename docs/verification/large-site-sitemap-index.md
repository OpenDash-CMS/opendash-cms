# Large-site sitemap index — implementation verification

Date:2026-12-03. PR[#670](https://github.com/thientran2359/opendash-cms/pull/670), `feat/seo-editor-mcp-foundation`. Production-source checkpoint `9402f7fd7`; qualification follow-up checkpoint `55ef7230b` adds tests/measurement tooling only. Owner subsequently reviewed the PR demo and directed merge/preview cleanup on2026-12-03: “oke rồi. merge rồi clear  demo pr 670 đi”. Deployment is not requested. Second-host qualification remains NOT RUN; record Implemented delivery rather than globally Verified support.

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

First release100k build grew DB700,674,048→817,840,128 bytes. Final retained DB after rebuilds/steady updates:828,555,264 bytes, derived tables/indexes139,190,272 bytes, below2*XML+100MiB=184,635,774. Final XML39,889,087 bytes; post-crawl WAL148,352 bytes. That campaign did not sample peak WAL; the follow-up below does. Debug100k/5 DB862,523,392 bytes; its exact dbstat was not captured before deletion. Derived data is included in DB backups. These datasets exceed the existing512MiB payload extraction cap; this feature does not establish large-backup restore support or implement the separate64GiB/8GiB/2GiB/100k-file direction.

## Paused-worker privacy matrix follow-up

Checkpoint `55ef7230b`:29 sitemap tests passed,0 failed,1 existing manual-allocation test ignored,47.81s. This includes11 new privacy tests; the18 existing selected sitemap tests also passed. Native runtime code is unchanged from `9402f7fd7`; the earlier release/browser qualifications remain applicable. Cumulative unique Rust passes are now981, not a new full-workspace run.

| Source/dependency coverage | Actual result |
|---|---|
|35 source tables | Semantic UPDATE committed per table; manifest equality checked against actual SQLite source-trigger table inventory. |
|21 renderable DELETE/INSERT cycles | Baseline ready; committed DELETE; immediate reader fence; worker drain and current positive baseline; separate committed INSERT and immediate NEW-scope fence; recovery ready. |
|8 invariant setting replacements | Valid DELETE+INSERT replacement transaction; no missing-singleton state committed; immediate global fence, then recovery. |
|6 referenced-parent DELETE attempts | Foreign keys enabled; rejection and explicit rollback preserve positive outputs. Separate unused content-type/taxonomy/locale/theme/media/term INSERT/DELETE cases exercise valid parent events. |
|OLD/NEW and cascade |9 entry-ref/claim owner moves, both entry translation groups, term groups/ref owners, both media generation keys, and entry deletion with children. |
|Real ingress, worker absent | In-process authenticated Admin and HTTP MCP published noindex; plugin projection writer; actual sample import remains draft before/after preparation; actual restore validation discards previously positive prepared data. |

The fixtures never spawn the index worker; only explicit drain calls advance it. Assertions inspect XML parts, managed-image URLs, full href URLs and HTML for both public baseline locales (the initialized default and French) before drain. Entry-affecting changes withdraw entry alternate groups; term changes withdraw term alternate groups; media changes withdraw image URLs. Successful ready reads and positive annotations are required before mutations and after recovery. A disabled index may omit a part with404; global preparation may fail closed with503. A negative-only503 is never accepted as a ready-site performance result.

Referenced parents protected by FK are `content_types`, `taxonomy_definitions`, `site_locales`, `theme_packages`, `taxonomy_terms`, `media_assets`. Replacement settings are public, locale state, reading, permalink, home SEO, legacy active theme, active theme selection and storage layout. Restoring a deleted published entry is a combined draft INSERT/publication recovery transaction (domain requires draft first); the separate new-group-member case proves INSERT-only fencing. Coverage is representative by table/operation/dependency, not every Cartesian combination of fields. No production test-pause endpoint was introduced.

Reproduce with canonical TMPDIR and serial Rust tests:

```sh
RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash sitemap_ -- --nocapture
```

Final local log:`cms/target/seo-verification/privacy-and-sitemap-final.log`. Goldfish re-reviewed the matrix/tooling, closed the three verification findings, and inspected the final passing log; it did not independently rerun binaries. Second-host evidence remains required for full qualification; the later Owner merge decision is recorded below.

## WAL and native backup follow-up

[Machine-readable final receipts](large-site-sitemap-qualification.json) retain raw bytes, sample counts, source/binary hashes and timings. Both10k/1-locale and100k/2-locale storage runs passed using the same reference release binary above. These storage runs overlapped Rust compilation/testing; their timings do not replace the earlier reference performance campaign.

Each run uses two disposable copies of the same stopped source fixture. Only derived rows are cleared on the baseline; both copies are vacuumed and preparation WAL checkpointed/closed before sampling. Baseline index rows are deliberately held empty/ready only for the storage comparison, not used to qualify public crawl correctness. Native Admin backup jobs succeed on both copies. Full content-entry SHA256 equality is required before exports. The indexed export precedes steady source mutations, avoiding a source-write confound. Archive growth includes ordinary per-run DB/job/manifest/encryption overhead; it is not a byte-perfect attribution of every page to one table.

| Dataset | Backup without index, bytes | Backup with index, bytes | Growth, bytes | Rebuild observed WAL peak, bytes | Steady writes / observed WAL peak, bytes |
|---|---:|---:|---:|---:|---:|
|10k entries |68,895,105 |77,437,361 |8,542,256 (8.15MiB) |4,985,232 (4.75MiB) |60 /243,112 |
|100k entries |675,476,450 |796,133,106 |120,656,656 (115.07MiB) |8,417,192 (8.03MiB) |600 /646,872 |

WAL sampling is nominal20ms observed file-size high-water, not proof of an instantaneous upper bound. Startup, rebuild, backup and steady stages are recorded separately. Indexed backup-stage peaks were45,352 bytes in both cases; startup peaks were103,032 bytes. Rebuilds took10.948s/112.148s; indexed backups5.613s/24.874s. The100k steady stage schedules600 committed SQL title/updated_at/version changes at1s intervals, requires sampled queue ages<=30s and final drain<=30s. It does not measure full Editor API throughput.

Backups use ZIP Stored (no compression), then age encryption. These are actual encrypted export sizes, not hypothetical compression estimates. A preliminary measurement incorrectly included fixture-VACUUM WAL and compared exports after different source writes; those diagnostic runs are superseded and not used in this table. Final measurements close/checkpoint preparation connections and compare exports before writes.

No backup volume limit was raised. Schema structure ceiling1,024 remains part of the approved foundation. The100k fixture exceeds512MiB even without the derived index: export success does not establish restore support because the current extraction guard also applies512MiB to the DB payload. Large-backup volume/restore changes remain a separate scope as Owner requested.

Reproduce on a stopped retained scale fixture:

```sh
python3.13 cms/scripts/sitemap_storage_benchmark.py --binary cms/target/release/opendash --fixture FIXTURE_ROOT --output NEW_ARTIFACT_DIRECTORY --steady-seconds 600
```

Final local receipts:`cms/target/seo-verification/storage-final-10000/receipt.json` and `storage-final-100000/receipt.json`. All owned native processes stopped after these measurements; demo data/processes were not changed.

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
Logs/JSON/screenshots are ignored under `cms/target/seo-verification/`. Checked-in reproduction tools:`sitemap_scale_benchmark.py`, `sitemap_write_benchmark.py`, `seo_editor_mcp_e2e.py`, `sitemap_storage_benchmark.py`.

## Independent review and qualification limits

[Goldfish implementation report](../designs/reviews/seo-editor-mcp-foundation/large_site_sitemap_implementation_review.md):two reviewers, initial plus targeted final round; five Major findings and one Nit closed. Narrow runtime-fix confirmations cover template reservation and worker contention/cancellation; explicit cancellation omission was corrected and independently closed. No remaining actionable finding in that reviewed scope. Reviewers did not run tests or reproduce performance receipts.

NOT RUN:second physical/reference host, Windows/Linux qualification, full Tier2 release suite, full1M-site support and large-backup volume expansion. The paused-worker source-table/operation matrix is now complete with domain exceptions explicitly recorded above. These exclusions keep global Verified status open; recorded local10k/100k gates passed. Owner subsequently reviewed the PR preview and directed merge/preview cleanup despite the already-disclosed single-host qualification limit. This changes the merge decision, not the recorded test results or support claims. Full qualification remains unverified; merge receipt is recorded on PR#670. Deployment is separate.

## Owner merge decision after preview

On2026-12-03 Owner reviewed the running PR#670 demo, then instructed “oke rồi. merge rồi clear  demo pr 670 đi”. The current source/test/evidence reviewed head was4de02f9a7. This closes the Owner merge gate with the known second-host limitation retained as NOT RUN; it does not create evidence for a second host, Tier2,1M-site or expanded backup restore support. Final closure changes documents only. Mark the delivered feature Implemented, preserve the measured qualifications, merge only the reviewed final head without CI/admin bypass, then remove the PR preview and feature worktree. Main demo binary deployment remains separate.
