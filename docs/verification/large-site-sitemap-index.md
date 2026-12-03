# Large-site sitemap index — implementation verification

Date:2026-12-03. Feature lane `feat/seo-editor-mcp-foundation`, PR[#670](https://github.com/thientran2359/opendash-cms/pull/670). Owner approved implementation,10k/100k testing and independent Goldfish; no merge or deployment.

## Implementation checkpoints

- S01: persistent state/source versions/queue/parts/rows/dependencies and source-transaction triggers; Tier0 compiled.
- S02: candidate-scoped policy/image preparation, durable enumeration, exact dependency CAS, per-route blocked state and online packing; Tier0 compiled.
- S03: prepared XML/HTML readers with one read snapshot, actual sparse IDs, status/rebuild UI and restore reset; Rust Tier0 and Admin typecheck passed.
- S04: final runtime and scale campaign in progress. Checkpoints above do not establish migration/runtime performance success.

## Current evidence

SQLite migration smoke ran on an isolated in-memory database, not demo data. The original broad entry-term trigger and overflow cleanup were found to repeat work; revised triggers limit relationship invalidation to relevant changes and perform a full queue cleanup only when the cap is crossed. A100,001-marker stress query completed in0.592s with counter matching actual queue size. This is a SQLite smoke measurement, not the requested native HTTP qualification.

Admin production build, strict i18n and draft-behavior tests passed in the first final campaign. Storage invariants passed15 tests (one allocation campaign intentionally selected separately). The native100k/5-locale debug campaign passed:100,061 prepared URLs,21 parts,10,000 image annotations and600,360 alternate annotations; bootstrap111.045s, root p95 6.658ms, part p95 240.291ms, HTML119.574ms, four crawls1090.983ms. All ready samples returned200. The600-second1-change/s producer retained queue age p95/max0s at the sampled1-second resolution. RSS delta65,523,712 bytes. Ready restart preserved last_completed_at. Raw source writes in this run changed title; this is freshness evidence, not full API mutation throughput. Reference-release, final broad runtime, storage/write-overhead and Chrome qualification remain in progress. Local raw logs and generated fixtures are ignored under `cms/target/seo-verification/`.

## Review findings being resolved

Fresh independent implementation/security and scale/readiness reviewers identified: unbounded error-receipt writes, SQL interruption returning500, relation/schema allocation before preflight, and deterministic renderer rejection failing to become per-route blocked state. Repairs add fresh bounded receipt admissions, end-to-end reader deadline normalization, relation/schema/JSON-node preflights and per-route renderer failure isolation. Runtime receipts and targeted second reviews will be recorded before readiness.

## Boundaries

No64GiB backup implementation, merge, demo rollout or claim of1M-site support. Reference-release feature benchmark is distinct from full Tier2 release. Unrun hosts and failed gates must be recorded explicitly; no503 sample counts as a successful ready-site sample.
