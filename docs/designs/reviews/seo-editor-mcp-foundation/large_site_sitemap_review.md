# Large-site sitemap design — Goldfish review

Date:2026-12-03. Target: [Draft design](../../large-site-sitemap-index.md). Baseline code `8663086e8` (PR#670); research/documentation only, no implementation authorization. Worktree CodeGraph query returned unindexed/absent engine; reviewers used owning source, not a newly initialized index.

## Configuration and evidence

Two independent fresh-context reviewers (`fork_turns:none`), strict readonly with no delegation, source writes, builds, tests or migration execution:

- `large_sitemap_design_goldfish`: Design Critic persona and Feature Specification Standard; full draft, scoped PRD/Core/M8 and actual planner/query/image/coordinator source.
- `large_sitemap_readiness_goldfish`: Implementation Readiness persona and Implementation Readiness Standard; same scoped contracts plus restore/public dispatch ownership.

Both reported actual completion and confirmed required persona/standard reads. Proposed targets are not benchmark results. Historical10k/100k debug/native observations are distinguished from future acceptance gates.

## Round1 findings and Elephant resolutions

| ID | Severity | Finding | Resolution applied to draft |
|---|---|---|---|
| DC-01 / IR-04 | Major (duplicate issue) | One oversized/unprovable route keeps a shared marker/bootstrap pending forever, retaining global503. | PROPOSE FIX applied: per-route blocked placeholders and a token-CAS terminal transition remove unsafe XML, account for the failed consumer, allow finite scope/bootstrap completion, retain retry dependencies and Admin needs-attention state. Healthy routes remain available; no stale fallback. Added mixed-success bootstrap/shared-scope regressions. |
| IR-01 | Major | Global allocator/disposable dirty rows do not define durable dependency-version CAS. | PROPOSE FIX applied: sixth table `sitemap_source_versions`, retained deletion tombstones/expected0 semantics; exact format/policy/maintenance/claimed-marker/dependency-vector token and atomic publish/ack. Explicitly do not compare the unrelated global allocator. Added dependency-change and unrelated-write interleavings. |
| IR-02 | Major | Archive/home identity and persisted enumeration cursors ambiguous. | PROPOSE FIX applied: explicit route key `(kind,entity_key,locale)`, independent home key, content-type archive key, numeric entry/term IDs, deterministic sort and tagged numeric/text high-water cursor encoding. |
| IR-03 | Major | Dependency lookup misses referenced media excluded today but activated later. | PROPOSE FIX applied: capture potential public-source media and translation peers before lifecycle/eligibility filtering; later activation/replacement is discoverable without entry edit. Added inactive/unsupported-to-active test. |
| IR-05 | Major | Existing index renderer enumerates contiguous1..len although parts may have holes. | PROPOSE FIX applied: exact owner `src/seo.rs`, explicit-ID renderer contract, same-snapshot root construction, retirement/reuse/hole regressions. |
| DC-02 | Nit | Index lastmod cannot honestly track synchronous dirty-marker membership changes with worker stopped. | PROPOSE FIX applied: omit optional root-index lastmod for this phase; internal publication time is not advertised as file-modification time. Per-URL content lastmod unchanged. |

No finding was dismissed or downgraded. Review scope after repairs re-resolved to full draft1–232; second round was targeted to the listed repairs.

## Checks and boundary

Final documentation checks passed: plans and13 self-test fixtures, agent artifacts and whitespace. Docs indexing was attempted and failed because CodeGraph engine is absent; no engine/dependency was installed.0072 reservation checked against remote main and the other active local feature design directories; no competing reservation was found at research time. No runtime/SQL migration/source modification or new performance run is claimed. Draft requires separate Owner approval for persistent derived data, asynchronous freshness, terminal omissions and rollout before any implementation. Merge remains a separate gate.

## Round2 completion

Both original reviewers completed targeted follow-ups on the repaired sections of full draft1–232.

- Design Critic: DC-01 and DC-02 closed; no repair regression found;0 remaining Blocker/Major.
- Implementation Readiness: IR-01–IR-05 resolved; no repair regression found;0 remaining Blocker/Major.

The duplicate liveness reports represent one issue; all five unique Major issues and the lastmod Nit were repaired, not accepted as unmitigated risk. Exactly two rounds were used. Both reviewers reiterated that no runtime performance, migration or implementation verification occurred. The result is a reviewed Draft ready for Owner's design decision, not Approved or Implemented.
