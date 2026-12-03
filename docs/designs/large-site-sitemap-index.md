# Large-site sitemap index and incremental refresh

**Author:** Aster / Elephant
**Date:** 2026-12-03
**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner on2026-12-03: “Oke, mình duyệt phương án này. Triển khai giúp mình, kiểm thử với 10.000 và 100.000 URL, cho Goldfish review xong rồi báo lại, chưa merge nhé.”
**Implementation authorization:** Implement and verify this amendment on the existing feature lane/PR#670. Latest Owner decision after preview review on2026-12-03: “oke rồi. merge rồi clear  demo pr 670 đi”; merge/preview cleanup authorized. Deployment is separate.
**Baseline:** SEO feature PR [#670](https://github.com/thientran2359/opendash-cms/pull/670), `8663086e8`; production sitemap code `7d2014950`. That baseline was unmerged.
**Goldfish Review:** Review results are recorded in [the report](reviews/seo-editor-mcp-foundation/large_site_sitemap_review.md).
**Related:** [SEO foundation](seo-editor-mcp-foundation.md), [actual verification](../verification/seo-editor-mcp-foundation.md), [schema budget](seo-schema-budget-amendment.md).
**Migration:** `0072_large_site_sitemap_index.sql`, created under Owner approval on this feature branch. Main sync includes0070;0071 belongs to the SEO foundation. Applied migrations were not renumbered.

## Overview

Prepare and maintain a persistent, derived sitemap index inside the existing SQLite database. A bounded background task evaluates only changed sources and stores public XML fragments and HTML labels. Public requests read current prepared rows rather than executing site-wide policy/image extraction. Keep `/sitemap.xml`, `/sitemaps/{n}.xml` and HTML locale URLs. No Redis, daemon, cron setup, external queue or new dependency.

This is the Owner-approved amendment implemented on the five-group feature branch. In particular, it changes preparation from synchronous to asynchronous and permits temporary omission of changed routes while they are refreshed. It is explicitly approved by the new Owner instruction recorded above; the previous feature approval alone did not authorize it.

## The Problem and evidence

503 means `sitemap_plan_budget_exceeded`, with `Retry-After: 5`; it is a CMS resource guard, not a search-engine limit or a fixed10,000-URL ceiling. In the recorded debug/native campaign, both10k and100k entries/two locales hit the3-second planning attempt (3001/3000ms). A representative256-route batch took95/942ms. No release-mode benchmark was run in that earlier campaign; these historical figures are not a production SLA. New debug/release evidence is recorded in [large-site verification](../verification/large-site-sitemap-index.md).

Owning source inspected at baseline:

| Source | Observed work |
|---|---|
| `storage/seo/sitemap_parts.rs:114–213` | On a cold plan, walks the full site in256-route batches, hydrates annotations and renders one-row XML to determine exact byte boundaries. The attempt is discarded on timeout. Process cache expires or invalidates; no durable progress. |
| `storage/sitemap.rs:65–100,156–359` | Cursor predicate/LIMIT are outside the effective-policy/route CTEs. Recorded EXPLAIN materializes `entry_seo_effective`, scans candidates and uses a temporary sort; repeated batches can repeat broad work. Hreflang and images add queries. |
| `storage/seo/sitemap_parts.rs:215–281` | Serializing a part reads/hydrates its routes again. The cache stores boundaries, not finished content. |
| `storage/seo/sitemap_images.rs:25–54`; `sitemap_term_images.rs:16–26` |1MiB raw input per batch, plus cumulative64MiB planning input, can reject ordinary larger bodies even if URL count is modest. Faster SQL alone does not remove this independent limit. |
| `storage/seo/effective_policy.rs:23–60`; `route_facts.rs` | Existing shared policy handles provider state, locale, canonical, noindex, archive/term visibility and homepage cases. Preserve this authority. |

The evidence supports repeated broad work as a bottleneck; it is not a full CPU/IO attribution. The earlier `NOT MATERIALIZED` hint experiment did not establish improvement and was reverted. SQLite explicitly describes these hints as non-binding.

## Goals

- Qualification target:100,000 eligible routes with realistic text/media and multiple locales; validate10k as a mandatory smaller case.1,000,000 remains a hard ceiling and an exploratory benchmark, not an unmeasured supported-capacity promise.
- Normal sitemap requests perform indexed reads of at most one part, without parsing entry bodies, invoking plugins or scanning the entire site.
- Withdrawals, privacy/ACL changes and restrictive canonical/robots changes take effect for new requests immediately after their transaction commits.
- Ordinary continuous content updates do not cancel or restart a whole-site rebuild. Restart preserves useful progress; no full-site request-time fallback.
- Record freshness, backlog and errors for Admin, with no private paths/body/keywords in public diagnostics.

## Non-Goals

No schema/rich-result tooling, crawler, ranking guarantee, external service or large-backup volume expansion. Merge is now Owner-authorized; deployment is separate. Do not raise the existing3-second request budget or remove privacy guards. Do not execute arbitrary plugin/render code while indexing. Preserve HTML-head SEO delivery and Editor/MCP behavior.

## Critical User Journeys (CUJs)

1. **Large, ready site:** Given a completed100k-route index, when a bot requests the root and a numeric part, then both return200 from prepared data within the qualification budget.
2. **Trash/privacy:** Given an indexed article/image/translation, when a source transaction withdraws it, then requests whose read snapshot starts after commit omit it from URL, image and alternate fields, even while the worker is stopped.
3. **Publication:** When an article is published or edited, only impacted routes/groups are fenced; the page itself becomes public immediately as today. Sitemap additions/changes appear after background refresh. Unaffected routes remain available.
4. **Cold/bootstrap/global change:** A genuinely unbuilt or globally invalidated index may return503 with retry guidance while durable background work advances. Retrying does not restart work. The system must leave this state once a finite backlog is processed.
5. **Restart/backup:** Restart resumes compatible derived state. Restore invalidates derived state before serving, then rebuilds under ordinary server admission; no restored cache grants publicity.

## Technical Plan (Architecture)

### 1. Read model and preparation flow

`source transaction + dirty marker → bounded background evaluator → CAS publish fragment/dependencies/part → public indexed reader`

Treat the index as disposable derived data. Sources remain authoritative. A current row contains only already-authorized public URLs/annotations/label, never body text, private fields, focus keywords or proposal rationale. XML is produced by the existing escaping/absolute-URL renderer. HTML labels remain plain strings and are escaped at HTML rendering, never embedded XML.

Retain the present5,000 URLs/part,48MiB uncompressed XML/part,200 active parts and1,000,000 total URLs. Count each XML part envelope exactly, and bound the root index separately. These are simultaneous CMS bounds, below protocol maxima; byte-heavy annotations can exhaust capacity earlier. A part ID is a positive integer1–200. Empty part IDs can be reused; a previously fetched index is not a cross-request snapshot guarantee, as with the current dynamic URLs. Missing/empty retired parts return404; a part containing only temporarily fenced rows returns503 `sitemap_refreshing`, not an invalid empty urlset.

### 2. Proposed schema (six tables)

All SQL and migrations remain owned by `storage/`; keep core pure. Use integer revision counters, not timestamps, for ordering/CAS. Increment at transaction time; overflow rejects the transaction.

| Table | Required columns and indexes |
|---|---|
| `sitemap_index_state` | Singleton PK; format_version, policy_revision, source_revision, phase (`unbuilt/building/ready/error`), enumeration kind/cursor/high-water, bootstrap_cutoff_revision, last_completed_at, last_error_code. |
| `sitemap_source_versions` | `(scope_kind,scope_key)` PK; revision. Every relevant source trigger allocates the next singleton source_revision and upserts this key plus its dirty marker atomically. Versions persist after dirty acknowledgement, including deletion tombstones; absence means0. No pruning in this phase; measure historical-key growth under churn and report it as derived-storage cost, not merely current live-route count. |
| `sitemap_dirty` | `(scope_kind,scope_key)` PK; revision, expansion_cursor, attempts, next_attempt_at, error_code. One coalesced marker per key. Index for due work ordered by revision. |
| `sitemap_index_rows` | `(route_kind,entity_key,locale)` PK; numeric_id, source_key, nullable part_id, policy_revision, source_digest, row_state (`ready/blocked`), error_code, blocked_at, nullable xml_fragment/public_label/canonical_path, fragment_bytes, changed_at. Index `(part_id,route_kind,numeric_id,entity_key,locale)` and HTML `(locale,route_kind,numeric_id,entity_key)`. A blocked placeholder retains route identity/retry dependencies but no XML/label/public path or part allocation. |
| `sitemap_index_dependencies` | `(route_kind,entity_key,locale,scope_kind,scope_key)` PK; reverse index `(scope_kind,scope_key,route_kind,entity_key,locale)`. Includes own source and potential alternate/media inputs before eligibility filtering, not only emitted annotations. |
| `sitemap_index_parts` | Part ID PK; stored_count, stored_bytes (includes exact envelope), revision, changed_at. Counts include fenced rows until replaced/deleted, therefore bound visible output from above. |

Target/source scopes distinguish `entry`, `translation_group`, `term`, `term_group`, `archive`, `media`, `pattern`, and `global_policy`. Encode composite scope_key values as canonical JSON string arrays, e.g. archive `[type_key,locale]`; Entry/term/media IDs use their canonical stored ID strings (numeric entry/term IDs use canonical decimal). Translation-group keys are `[content_type_key,translation_group_id]`, term-group keys `[taxonomy_kind,translation_group_id]`, and source keys are pairs `(scope_kind,scope_key)`; never use lossy delimiter concatenation.

Route key is `(kind,entity_key,locale)`: home `(1,"home",locale)` independent of assigned Page; entry `(2,decimal_entry_id,locale)`; archive `(3,content_type_key,locale)`; term `(4,decimal_term_id,locale)`. `numeric_id` is the positive source ID for kinds2/4 and0 otherwise. No archive rowid identity persists. Stable ordering is `(kind,numeric_id,entity_key COLLATE BINARY,locale COLLATE BINARY)`. Entry/term enumeration stores integer last_id/high_water_id. Home stores locale-code cursor/high-water; archives store `(type_key,locale)` text cursor/high-water. All cursors are tagged canonical JSON; locale/type changes bump policy and supersede these small enumerations.

An evaluation token is `{format_version, policy_revision, maintenance_epoch, claimed_scope_key, claimed_dirty_revision, sorted[(dependency_scope,key,revision)]}` plus route key. Read source fields and all dependency versions in the SAME snapshot. Include source/translation peers, every potentially referenced media ID and policy inputs; absence of a version row is0. source_digest hashes a canonical serialization of this token excluding maintenance_epoch; it contains no private serialized source. In the publish transaction compare format/policy/maintenance epoch, exact claimed dirty revision and every persistent dependency version (including expected0); publish nothing on mismatch. Do NOT compare the global source_revision allocator: unrelated writes must not cancel this route. Keep version tombstones after queue deletion so acknowledgment cannot produce an ABA match. Clearing a scope is `DELETE ... WHERE key=? AND revision=captured`, only after its entire expansion is accounted for; newer revisions survive. Single worker, no concurrent evaluators/acknowledgers in this phase.

Schema trigger/index overhead is counted by the compiled schema guard; remain under1,024 objects and unchanged SQL byte caps. The exact compiled schema plus historical restore validation remains required. Do not infer website capacity from this schema-object ceiling.

### 3. Transactional invalidation, including dependency expansion

Use SQLite triggers in0072 to add/coalesce dirty markers in the SAME source transaction. They work for HTTP, MCP, plugin host operations, import, recovery and background projection writers without relying on post-commit hooks. Rollback rolls back the marker. A worker acknowledgement must not trigger source invalidation. Do not modify applied migrations.

The trigger manifest is explicit and checked against actual table schemas during implementation:

| Source writes (INSERT/UPDATE/DELETE, except noted) | Dirty scopes |
|---|---|
| `content_entries` (public-content/route/template/locale/group/state changes), `entry_seo`, `entry_builder_documents`, `entry_builder_media_refs`, `entry_pattern_refs`, `seo_public_media_refs` | Entry and OLD/NEW translation groups; affected per-type/locale archives and bound terms; pattern changes also mark `pattern:id` (all consumers depend on this). |
| `entry_terms` | Entry, OLD/NEW term and term translation groups, and affected archives. |
| `taxonomy_terms`, `term_field_media_refs` | Term, OLD/NEW term groups; linked entry/group routes when their emitted annotations depend on term data. |
| `permalink_route_claims`, `entry_public_paths` | OLD/NEW entry/term/home/archive targets and translation groups. Unknown target kind uses global policy invalidation. |
| `plugin_entry_projections` | Entry and translation group; projections are read as data, never executed by this worker. |
| `media_assets` public path/lifecycle/kind changes and `media_generations` | `media:id`; every emitted media URL has this dependency. Referencing a newly selected media is also caught by source entry/term changes. |
| `content_types`, `taxonomy_definitions`, `content_type_taxonomy_eligibility`, `content_type_taxonomy_overrides`, `content_field_groups`, `content_field_group_targets`, `builder_block_definitions` | Global policy revision++ and one global rebuild marker. Conservative broad invalidation covers attached-group/ACL/schema changes and previously absent dependencies. |
| `site_public_settings`, `site_locales`, `site_locales_state`, `site_reading_settings`, `site_permalink_settings`, `site_home_seo`, `seo_profiles` | Global policy revision++ and rebuild marker. |
| `plugins` enable/provider changes, `installed_packages`, legacy `site_active_theme`, `theme_active_selection`, `theme_revisions`, `theme_packages`, `site_storage_layout` | Global policy revision++ and rebuild marker; include startup/dev package reconciliation. Trigger only actual persisted base tables, never runtime views. |

No triggers for sessions, tokens, audit, contact submissions, autosaves or revisions that do not change public source. The manifest test must enumerate actual source schemas and all M8 writer families, with a real source transaction for each family. Missing/renamed tables fail migration/testing rather than being silently skipped. Check OLD as well as NEW identity before deleting or changing a group/type/locale. Cascade cleanup must not lose the original invalidation key.

A public row is visible only if row_state=`ready`, its policy_revision matches current policy and NO current dirty scope intersects its own/source/dependency keys. Apply this predicate in SQL BEFORE loading its XML/label. All emitted alternate URLs have dependencies on their sibling entries/terms/groups and route policy; an image URL depends on media plus the field/body grant source. Collect dependencies on ALL media IDs referenced by authorized public sources before filtering lifecycle, supported extension, missing path or delivery eligibility. A presently inactive/unsupported/missing media asset must still be discoverable on later activation/replacement, without editing the article. Likewise record potential translation siblings before their publication/noindex filtering. If dependencies cannot be bounded/proven, block that route using the terminal transition below; never hold a shared scope open forever.

This deliberately permits temporary sitemap omissions during ordinary refresh. It never permits serving an old fragment while deciding whether it is still public. Initial bootstrap and global-policy rebuild keep the public index unavailable until their finite base enumeration is complete. Once ready, new individual dirty routes may be omitted without making the whole site503. This freshness/availability tradeoff is covered by the Owner approval above.

### 4. Worker, batching and concurrency

One in-process worker per site, persistent queue and1-second idle poll; start after startup reconciliation, stop on coordinator shutdown. Public GET is read-only and never starts a writer. Admin retry/rebuild uses `require_admin_with_csrf` and `AdmittedMutation`; add no public or MCP mutation endpoint for rebuild in this phase.

For each bounded work chunk: obtain `SiteCoordinator::admit_mutation()`; capture maintenance epoch; read source/dependency revisions and at most128 candidate IDs in one short read transaction; evaluate outside the SQLite writer lock; publish with a short admitted `BEGIN IMMEDIATE` transaction only if source/dirty/policy revisions still match. Release lease after each chunk (maximum2 seconds of application work); check cancellation between chunks. Maintenance failure/cancellation leaves the marker durable and blocks late publication; Safe Mode pauses worker writes. No lease held for the entire backfill and no long reader snapshot across chunks.

Optimize candidates FIRST: keyset-select base entry/term IDs by their real ordered indexes; restrict effective policy/projection joins to those IDs and their bounded translation peers before expanding annotations. Archive/home candidates use their small keyed sets. No global effective-policy CTE materialization per128 rows, no N+1 schema/projection/image fetch and no OFFSET scan for the background cursor. Use the same authority functions/rules as delivery; differential tests compare with the original readers before switching.

Adaptive byte batching: start at128 IDs, preflight source `length(... AS BLOB)` and split until raw batch<=1MiB. Maximum raw single source512KiB; larger sources are not replaced with `'{}'` or silently treated as image-free. Their affected routes stay fenced with `sitemap_source_too_large` in Admin.8MiB evaluator working budget remains per chunk; prepared XML per publish chunk is capped at2MiB, splitting output before accumulation when necessary; AST/nesting/reference quotas remain. Remove the cumulative64MiB whole-site input limit in this new pipeline: processing1GiB over many bounded chunks is not allocating1GiB. This is an explicit algorithmic budget change, not an increase of peak working memory.

A dirty scope expands through indexed dependency reverse lookup and source relations. Persist its cursor; process impacted routes in chunks; clear that exact revision only when every impact is published, deleted or explicitly blocked by a terminal transition. A newer scope revision prevents old acknowledgement and restarts only that scope. New route identities are found from OLD/NEW source markers even if no projection/dependency row exists yet. Deletion yields a tombstone removal and updates part accounting. Coalesce1,000 edits to one entry into one pending key, retaining newest revision.

For bootstrap/global rebuild, enumerate source IDs using per-kind high-water marks captured at start and persist cursors. Concurrent creates/updates/deletes are covered by transactional dirty markers. Complete base enumeration, then drain markers up to the captured cutoff; newer ordinary markers may remain fenced. A policy revision change supersedes only that policy build. Ordinary entry writes do not reset the global cursor. Worker results under an older policy never become visible. An interrupted build resumes after verifying format/policy; incompatible state resets safely.

Queue cap:100,000 distinct keys; exceeding it atomically replaces pending detail with a global policy invalidation/build (no lost invalidation, no unbounded event list). Backoff1/5/30/300 seconds for errors; prioritize revocations/oldest revision, then bootstrap chunks; ensure one bootstrap chunk per second so a hot entry cannot starve enumeration. Ordinary writer-reservation contention, pool pressure and cancellation keep the scope pending and yield to the1-second retry poll. Genuine infrastructure errors retain the1/5/30/300-second backoff; deterministic oversize, unprovable-dependency, output-bound or capacity errors take the per-route terminal transition below. Do not retry in a tight loop.

**Terminal transition / finite completion:** under the same evaluation-token CAS, replace ONLY the failed route with `row_state=blocked`, remove its prior XML/label/path and part contribution, retain its identity and all provable dependency/retry keys, and record error_code/blocked_at. This durable per-route fence survives clearing the shared marker. A blocked placeholder counts as successfully processed for scope expansion/bootstrap accounting; other consumers publish normally, and the captured shared scope can be acknowledged. Finite base enumeration plus processing through cutoff reaches phase=`ready` even with failed_count>0 (Admin shows needs attention). Only database/format infrastructure failure that prevents safe reads/writes keeps phase=`error` and public503. No one oversized route can hold global503 indefinitely.

Blocked routes do not hot-loop in the queue. A source/dependency version change re-enqueues their impact using the retained dependency reverse index; Admin rebuild also retries them. Unprovable dependencies require own-source, global-policy or explicit Admin rebuild before retry. A successful later evaluation atomically replaces blocked state with ready XML and allocates part space. Never restore the previous fragment as an error fallback. With zero ready URLs, preserve the existing complete empty-index root behavior; this is distinguishable from incomplete bootstrap503 in Admin. This explicit omission/error contract, including blocked routes, is covered by the Owner approval above.

### 5. Part packing and request path

Store complete escaped XML fragments so online reads parse no bodies and invoke no render hooks. A single fragment is bounded to512KiB and must fit within48MiB minus envelope; preflight lengths before fetch. Existing annotation count/URL bounds remain, with exact byte-count accounting. Reject oversize output with an Admin error, never truncate a URL or annotation silently.

In a worker publish transaction, remove the old row's contribution, prefer its previous part if the new fragment fits, otherwise select the lowest numbered available part fitting both5,000 rows and48MiB. Allocate an unused ID1–200 if necessary. Publish row/dependencies/counts/revision atomically. Fenced old rows still count as reserved space until replaced, so filtering can only shrink responses. Delete/tombstone releases space. Omit optional `<lastmod>` in the root index for this phase: dirty markers can change visible membership without cheaply updating every affected part. Internal changed_at/revision tracks stored publication only and is not advertised as public file modification time. Per-URL lastmod keeps the existing actual content-source semantics, not index refresh time. Capacity failure commits the per-route blocked transition with `sitemap_capacity_exceeded`, while unaffected parts continue serving; no automatic ceiling increase. Admin rebuild may repack from scratch under a new policy revision; this is an explicit temporarily unavailable operation, not an invisible long request.

The root reads at most200 part records and current phase/revision. Change `seo::render_sitemap_index(settings, parts: usize)` to accept explicit sorted `&[SitemapIndexPart { id: usize }]`; render exactly those IDs, never `1..=len`. Do not emit optional index lastmod in this phase. Root, including settings, phase and actual IDs, is constructed from one read snapshot. Numeric parts read at most5,000 rows using the part index and SQL dirty/policy filter; serialize within exact48MiB. HTML reads ready rows with locale filtering, existing100-row pagination and the same visibility predicate. Existing HTML document finalizers/robots/permissions remain. Include title/label changes in invalidation. Index may list a part that is temporarily fully fenced; that part returns503 with retry guidance until refresh. No promise of an immutable cross-request numeric layout. Regression: active IDs `{1,3}` advertises1 and3 only; retire1/reuse2 yields2 and3 without phantom links.

Read phase/rows/dirty markers in ONE SQLite read snapshot, then release the connection. Linearization point is that snapshot: requests begun after a committed withdrawal exclude it; bytes already delivered or an earlier concurrent snapshot cannot be revoked. Disable shared/public HTTP caching (`Cache-Control: no-store`) for root/parts/HTML during this phase; no stale-if-error or early304 before visibility validation. Requests are bounded to3 seconds INCLUDING admission and SQL interruption/serialization; excess concurrency returns503 `sitemap_busy`, not unbounded waiters. For SQL cancellation, use the pinned SQLx0.9 `SqliteConnection::lock_handle` / `LockedSqliteHandle::set_progress_handler(1000, callback)` with callback returning false on deadline/cancel; remove the handler and reset state before returning the pooled connection (discard the connection if cleanup fails). Apply to both HTTP reads and worker chunks; timeout also bounds pool/lock acquisition and Rust loops. Do not treat dropping a SQL future as interruption. Retain1 active serializer and8 waiters initially; measure queue p95 under the qualification workload rather than claiming high-QPS scalability.

### 6. Operations, UX and storage cost

Add `GET /api/admin/seo/sitemap/status` (Admin session) with phase, ready/dirty/failed counts, oldest_pending_age_seconds, last_completed_at, reason codes and resumable progress. Extend existing Sitemap settings with public-language states: preparing / up to date / updating / needs attention; explain that a published page can precede sitemap refresh. Admin-only error detail must not expose secret/body content; public503 contains only stable reason and Retry-After5. `POST /api/admin/seo/sitemap/rebuild` resets derived state and schedules work, never blocks HTTP until completion. Use existing API client, localization and coordinator guards.

The worker is a new M8 background writer. Backup maintenance drains short leases and pauses it; dirty markers/derived tables may be copied consistently. Restore sanitization resets derived state/rows/dependencies/parts and increments policy before activation, without rebuilding inside the restore worker. Startup after restore resumes with no trusted old URL. Normal restart reuses only matching index format/current persistent policy; actual startup schema/provider reconciliation triggers invalidation. No extra runtime file cache, no additional filesystem backup convention. Older binaries cannot open a newly migrated DB; rollback retains data and uses a compatible binary/backup, not a down migration.

Cost is additional SQLite rows, indexes, writes and duplicated public XML. Measurement is mandatory: raw/index/page/WAL bytes, backup size change, mutation latency and drain time. No compression or large-backup limit change is included. If a site approaches its existing backup/DB policy, show the existing operations warning; this design does not promise large backup support. Queue/projection write failure rolls back source transactions if the SAME-transaction invalidation cannot be recorded; prefer visible write failure to a privacy leak.

## Alternatives Considered

| Option | Decision |
|---|---|
| Raise3s to30–60s | Reject as primary fix: repeats expensive work, ties up request/DB resources and still fails cumulative bytes. |
| Larger256-ID batch / CTE hint / index alone | Include candidate-first SQL as necessary work, but not sufficient to move whole-site extraction off HTTP. `NOT MATERIALIZED` is non-binding and its prior trial failed to prove improvement. |
| Cache old complete XML, serve stale while rebuilding | Reject: trash/private/media/provider changes can leak URLs/annotations. |
| Pure asynchronous whole-site regeneration keyed to every mutation | Reject: busy sites repeatedly invalidate full work. Use persistent per-source dirty work and ready-row fencing. |
| Redis, external search, CDN or separate cron | Unnecessary infrastructure for one-binary SQLite CMS; CDN stale-policy also conflicts with immediate withdrawal. |
| Live normalized projection without stored XML | Lower DB duplication, but reparses/reassembles annotations on crawls and complicates byte packing. Deferred; measure stored-fragment cost first. |

## Non-Functional Requirements and qualification gates

These are proposed ACCEPTANCE TARGETS, not results. Qualify on the same Intel Mac plus one documented reference host; pin binary SHA/profile/SQLite version and record competing load. Release-profile feature benchmark is scoped evidence, not a full Tier2 release run. Owner subsequently directed merge after reviewing the PR demo, with the already-disclosed second host still NOT RUN. Deliver as Implemented with recorded single-host evidence; retain the second-host target for full qualification and do not claim globally Verified.

| Gate | Proposed target |
|---|---|
| Ready10k/100k, mixed1/2/5 locales |200 root/parts/HTML; no timeout or cap503 with fixtures within documented bounds. Root p95<=250ms; sampled5k-URL part p95<=2s, each total<=3s at concurrency1. |
| Four concurrent crawls |No errors for a ready finite site, end-to-end p95<=3s on the reference host; record CPU/RSS/queue. Failure blocks claiming that concurrency level supported. |
| Bootstrap |10k<=30s;100k<=180s; no request restarts it, no long writer lock; normal restart of ready unchanged state does not re-extract bodies. |
| Steady updates |At100k, sustained1 public change/s for10 minutes: ordinary queue age p95<=5s and max<=30s; unaffected parts remain200; no global cursor resets. |
| Privacy |Stop worker, mutate every invalidation family, then assert absence after commit in XML/HTML/images/hreflang; direct/restore/MCP/plugin paths all covered. No tolerance window for leaked withdrawn data. |
| Resource/write impact |<=8MiB bounded evaluator data per chunk (instrument allocations), process peak-RSS delta<=96MiB during backfill, source mutation p95 overhead<=20%, maintenance drain<30s and no late commits. Record total DB/WAL growth; require analysis if derived DB exceeds2x emitted XML bytes plus100MiB metadata for100k. |
| Terminal failures/CAS |Bootstrap with one512KiB+ source and healthy routes finishes with200 for healthy data; shared media/pattern/group scope with one failed consumer clears after publishing others and blocking only failure. Change a dependency between capture/publish: no stale publish; unrelated source change: publish succeeds. Activate an inactive/unsupported referenced media without entry edit: output refreshes. Worker stopped withdrawal excludes immediately; index omits optional lastmod rather than asserting a stale time. |
| Capacity extremes |Exact/over5k URLs,48MiB,200 parts,1M total; adaptive1MiB batches,512KiB source, duplicate/moved/deleted routes and dependency fanout. Failure is explicit, not silent omission.1M run is exploratory unless it passes all support gates separately. |

Include realistic4–16KiB article bodies (100k x4KiB already exceeds64MiB cumulative), managed images, worst allowed long URLs, CPT/archive/taxonomy, active and disabled plugin projections, static home/posts page, public/private nested fields, five-language translation groups, media replacement and sparse/deleted IDs. Report median and p95 with at least30 samples; never substitute a benchmark that treats503 as success for these ready-site gates. If targets fail, keep this amendment unverified and return the measured bottleneck to Owner; do not raise limits or claim support automatically.

## Detailed Implementation Plan

### Target Files to Create/Modify

| ID | Exact owners and intended responsibilities |
|---|---|
| F1 | `cms/migrations/0072_large_site_sitemap_index.sql`; `cms/migrations/README.md`: six derived tables, indexes, explicit source-trigger manifest/reservation. Create under the approval recorded above. |
| F2 | New `cms/crates/opendash-server/src/storage/seo/sitemap_index.rs`, `sitemap_index_queue.rs`, `sitemap_index_candidates.rs`, `sitemap_index_publish.rs`, `sitemap_index_read.rs`, `sitemap_index_dependencies.rs`, `sitemap_index_enumeration.rs`, `sitemap_index_budget.rs`, `sitemap_index_limits.rs`, `sitemap_index_allocation.rs`, `sitemap_index_tests.rs`, `sitemap_index_capacity_tests.rs`: `invalidate/rebuild`, bounded candidate reads, dirty expansion/CAS, packing and read APIs. Register modules in existing `storage/seo/mod.rs`. Each new source<=600LOC. |
| F3 | New `cms/crates/opendash-server/src/seo_sitemap_worker.rs`; `cms/crates/opendash-server/src/main.rs`: `spawn_sitemap_index_worker(db,coordinator)` after reconciliation, short leases/cancel/backoff. Reuse existing renderer/policy/image authorities in `storage/{sitemap.rs,seo/{effective_policy.rs,route_facts.rs,sitemap_images.rs,sitemap_term_images.rs}}`; introduce candidate-scoped variants without changing delivery semantics. |
| F4 | `cms/crates/opendash-server/src/storage/seo/{sitemap_parts.rs,html_sitemap.rs}`; `cms/crates/opendash-server/src/routes/seo_authoring.rs`; `cms/crates/opendash-server/src/seo.rs`; `cms/crates/opendash-server/src/app.rs`: explicit-ID index renderer and replace online full planner with prepared readers; guarded status/rebuild handlers. Public dispatch owners are `cms/crates/opendash-server/src/routes/sitemap.rs` and `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs`; keep exact public URL dispatch, no generic route refactor. |
| F5 | `cms/crates/opendash-server/src/storage/restore.rs`; `cms/crates/opendash-server/tests/ops/writer_barrier.rs`; `cms/crates/opendash-server/src/storage/restore/budget_tests.rs`; `cms/crates/opendash-server/src/storage/search/tests/migration_and_restore.rs`; `cms/crates/opendash-server/src/storage_migration/tests.rs`; `cms/crates/opendash-server/src/storage/overrides/template_document.rs`: reset derived state after fingerprint validation, worker drain, template writer reservation before CAS snapshots and updated schema fixtures. |
| F6 | `cms/admin/src/api/seoAuthoring.ts`; `cms/admin/src/features/seo/SitemapSettings.tsx`; `cms/l10n/{opendash.pot,vi.po}`: typed status/rebuild client and localized progress/errors, no Editor permission expansion. |
| F7 | New `cms/crates/opendash-server/tests/seo_sitemap_large_site.rs`; existing `tests/{seo_sitemap_consistency.rs,content/lifecycle_closure.rs,content/provider_taxonomy_and_routes.rs,support/sitemap_ready.rs,support/seo_authoring_harness.rs,site_media_seo/sitemap.rs,site_media_seo/site_features_e2e.rs,i18n/locale_routing_and_seo.rs,i18n/multilingual_e2e.rs,theme/reading_page_templates.rs,ops/restore_failpoints.rs}`; new `cms/scripts/sitemap_scale_benchmark.py`, `cms/scripts/sitemap_write_benchmark.py`; existing `cms/scripts/seo_editor_mcp_e2e.py`: trigger-family transactions, scale/privacy/crash/CAS, Chrome progress states. |
| F8 | This draft; SEO foundation cross-reference; `docs/{product/PRODUCT_REQUIREMENTS.md,contracts/M8_WRITER_INVENTORY.md,designs/SITEMAP.md,verification/seo-editor-mcp-foundation.md}`; new `docs/verification/large-site-sitemap-index.md`: explicitly approved freshness amendment, migration ownership, actual receipts and remaining limits. |

### Slice S01: Schema and invalidation coverage

**Dependencies:** Owner approval of this amendment;0072 reservation reconfirmed.
**File Ownership:** F1,F2 trigger/queue helpers,F5 schema fixtures,F8.
**Acceptance Criteria:** Source transaction and invalidation atomic; rollback/CAS, OLD/NEW groups, all writer families and schema budgets specified above; no public reader cutover yet.
**Rollback:** Keep additive schema and old readers; no destructive down migration.

### Slice S02: Incremental worker and safe prepared data

**Dependencies:** S01.
**File Ownership:** F2,F3,F5 worker drain/reset.
**Acceptance Criteria:** Candidate-first read scopes, adaptive batches, durable progress, dependency expansion, online part packing, CAS and cancellation; no invocation of guest code and no whole-site admission lease.
**Rollback:** Stop worker; retain source/dirty state, old readers until cutover.

### Slice S03: XML/HTML readers and Admin status

**Dependencies:** S02.
**File Ownership:** F4,F6,F8.
**Acceptance Criteria:** Read snapshot/dirty/policy filter applied before materialization; existing URLs and HTML document finalization; guarded rebuild/status; explicit initial/global503 and ordinary eventual additions; no stale HTTP caches.
**Rollback:** Disable new reader only with the known old scalability limitation disclosed; never serve prepared rows without freshness checks. Preserve source data.

### Slice S04: End-of-feature verification and review

**Dependencies:** S01–S03.
**File Ownership:** F7,F8 and fixes confined to F1–F6.
**Acceptance Criteria:** All support gates actually pass or stay unverified; independent Goldfish implementation review, compact drift and one Feature PR/amendment to existing unmerged feature lane; no merge without Owner.
**Rollback:** No release/merge on correctness or mandatory performance failure; retain reports and fix affected scope.

### Verification Plan

The earlier research task ran documentation checks only. The current Owner instruction authorizes S01–S04 and actual10k/100k verification; historical measurements are not new results.

Under the approval above, use project Tier0 between Slices, one final Tier1 batch (standards+self-test, plans+self-test, artifacts, fmt, Admin build/strict i18n, changed Rust tests), targeted privacy/scale/restart/restore/maintenance tests and Chrome progress/rebuild flow. Add explicit compiled schema-budget test. Run the feature scale benchmark in both debug/reference-release profiles with JSON receipts, SQL EXPLAIN/call counts, raw input/allocations/RSS, DB/WAL growth and timings. Cancellation must interrupt actual SQLite work, not merely drop the HTTP future while SQLite keeps scanning. No full Tier2 unless separately requested or its release batch is due.

## Research sources

- [Sitemaps protocol](https://www.sitemaps.org/protocol.html):50,000 URLs and52,428,800 uncompressed bytes per sitemap; sitemap index also has protocol bounds.10k is not the protocol ceiling.
- [Google: managing large sitemaps](https://developers.google.com/search/docs/crawling-indexing/sitemaps/large-sitemaps): split into files and index; index lastmod describes the corresponding file.
- [SQLite WITH clause](https://www.sqlite.org/lang_with.html): materialization hints are non-binding. Candidate-first behavior must be proven by EXPLAIN and work counts, not by SQL spelling alone.

## Owner decision

Owner approved persistent derived storage, background refresh, immediate invalidation with temporary/terminal omission, transient bootstrap/global rebuild503 and the qualification targets. Execute S01–S04, record actual measurements and independent implementation review in PR#670. The later Owner instruction recorded above closes the separate merge gate; deployment remains separate.
