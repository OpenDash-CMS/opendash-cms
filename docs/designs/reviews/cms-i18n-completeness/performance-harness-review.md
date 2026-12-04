# Goldfish — scoped performance harness review

Read-only inspection of `metadata_middleware_benchmark_tests.rs`, its cfg(test) registration in metadata_response, cfg(test) SOURCE_QUERIES in metadata_sources, and the single-query package list implementation. No builds or tests run by reviewer.

**Assessment: the harness is suitable for the narrow response-adapter qualification recommended previously. No blocking harness defect found.** Actual successful output and a documented disposition of measured overhead are still required before closing the performance gate; source inspection alone does not supply benchmark results.

The harness uses real AppState/installed Starter sources and populated Core/Starter Vietnamese catalogs. It calls actual project_response and includes route JSON serialization, body buffering/parsing, per-response catalog-view construction, provenance source binding, projection and final serialization. Baseline/overlay start from identical DTO fixtures. Alternating order,20 warmup pairs and100 measured pairs improve the previous measurement. The p95 index94 is the nearest-rank95th percentile for100 samples. DTO preservation and a genuine Vietnamese catalog result are checked. The maximum fixture is validated with real FieldSpec validators and checks4850 projected keys.

The SOURCE_QUERIES counter observes completed calls to package_installations::list, not an arbitrary asserted pure-function count. Each current list implementation issues one SQL query; therefore cold2/warm0 genuinely establishes additional source-loader query behavior for successful requests in this isolated harness. Counter state is test-only/thread-local, and the default #[tokio::test] current-thread runtime keeps the measuring task on one thread. Run this targeted test in isolation: the production source cache and site epoch are process-global, so concurrent epoch-changing tests can invalidate the warm-cache assumptions or intentionally trigger the harness epoch assertion.

## Factual limits to retain in the report

- This is an **optimized test-profile response-adapter** benchmark (opt-level2), not release-binary HTTP latency, authorization/route-storage latency, network throughput or concurrency/load testing. Report the actual command/profile and do not relabel it production/release p95.
- Source-loader successful list-call counts are not whole-application SQL tracing. They do establish the additive batching/no-per-label lookup claim for this path; locale cache is warm and registry/package fixture count is finite.
- Comparison73 remains a deterministic subset of current74, not a reconstructed historical live73 catalog. Baseline/overlay comparability within each fixture is sound.
- Maximum-valid here means the validated nesting/leaf/choice-count fixture. Repeated Save labels exercise memoization; it is not every maximum-length/distinct-label/catalog/package combination. Do not generalize it to arbitrary worst-case input capacity.
- No full metadata_response request retry, ACL flow or network request is exercised. That is consistent with this narrow harness and should remain explicit.

If the measured adapter p95/bytes/keys and cold2/warm0 assertions pass, the missing representative adapter evidence is addressed. Then document why the remaining absolute overhead/payload is acceptable or apply a scoped measured fix. The spec's10% threshold requires investigation and documented resolution; it does not impose an automatic demand for another full test/review round or a Tier2 release sweep.
