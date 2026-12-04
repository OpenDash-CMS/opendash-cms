# Goldfish — performance qualification assessment

Read-only assessment of source and verification report at HEAD `96b7e67c8260073710f8b66cf8603a06b138344c` plus current working documentation. No build, test, benchmark or repository edit performed.

**Conclusion: an outstanding pre-merge qualification item remains.** The report correctly states this at `docs/verification/cms-i18n-completeness.md:41`. The implemented optimizations and attribution are useful investigation evidence, but do not yet demonstrate a documented resolution of the approved performance requirement (`docs/designs/cms-i18n-completeness.md:152,255`). This is a verification gate, not a newly identified security/data-integrity defect or a request for another full review round.

Current74 debug p95 grows from6.217 to22.576ms (about3.63x, +16.359ms); maximum-valid fixture grows from15.194 to78.577ms (about5.17x, +63.383ms). These numbers cross the investigation threshold substantially. The threshold is not a requirement to make a larger translated response cost less than10% more under every circumstance: a measured, explicit resolution can document accepted absolute overhead and payload cost. Merely retaining unexplained/unqualified production overhead does not supply that resolution.

## Why the existing benchmark cannot close the gate alone

- `metadata_benchmark_tests.rs:19-35` measures clone + binding + projection + serialization, with41 sequential samples and no HTTP/SQL. Its `projection_sql_queries:0` is a constant describing the pure function, not an observed endpoint query count.
- It uses an empty CatalogSnapshot, so real catalog hashing/lookup/translation behavior is not represented. View construction is outside the timed loop. The actual middleware also buffers and parses an already serialized route response (`metadata_response.rs:95-124`), which this microbenchmark omits.
- The73-resource subset is accurately identified as a comparison fixture rather than a reconstruction of the historical live catalog. Keep that distinction; it is not a substitute for a like-for-like endpoint baseline.
- Hash-once, projection-local translation memoization, Arc schemas and the bounded coordinator/epoch source cache are present. They remove obvious repeated work, but no representative final production-style latency measurement or instrumented warm/cold additional-query measurement establishes their practical effect yet.

## Smallest useful next step

Run a scoped qualification, not a Tier2 release sweep: reuse the final candidate binary/temporary site and existing fixture preparation where possible, and measure the authorized metadata endpoint with the overlay adapter enabled versus bypassed over the **same exact raw DTO/fixture**. A focused optimized middleware harness is also suitable if it includes response serialization, buffering/parsing, a populated real Core/Starter catalog snapshot, projection and final serialization. Avoid a new production debug endpoint or feature toggle.

Use both the current shipped catalog (plus the declared73 subset if retaining the spec comparison) and the validated maximum nested fixture. Warm caches first; alternate baseline/overlay runs, collect enough samples for a stable p95 (e.g.100-200 after warmup), and record SHA/profile, locale/catalog population, bytes, keys, p50/p95 and absolute delta. Instrument additional storage calls: one cold source-cache population and warm repeated requests; verify the observed counts remain batched and do not scale with label count. No live-demo data or ports are needed.

If optimized representative latency is acceptable, document the observed absolute budget/tradeoff and why the remaining extra payload/work is accepted; make any scope/acceptance change explicit to Owner rather than silently waiving the approved gate. If latency is still unacceptable, profile this focused path before editing: likely candidates are the duplicate JSON parse/serialization, per-leaf pointer allocations/lookup, and repeated source/reference enumeration. A bounded raw-signature/owner/catalog-epoch projection cache or typed route-side projection could address measured hot work, but neither should be added speculatively or without preserving provenance and epoch invalidation.

No additional broad tests, full release sweep, or architectural rewrite is justified solely by the present microbenchmark. The concrete remaining item is representative latency/query qualification and its documented resolution.
