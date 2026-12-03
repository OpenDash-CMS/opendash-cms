## docs/designs/large-site-sitemap-index.md

- Qualification remains limited to one Intel Mac. The second reference host, Windows/Linux, full Tier2 and full1M-site support are not verified; local10k/100k receipts must not be generalized into that support claim.
- Post-crawl WAL/DB growth was recorded; peak WAL and compressed-backup growth were not measured. The100k DB exceeds the separate existing512MiB payload extraction cap; this amendment does not implement the larger-backup direction.
- Paused-worker privacy assertions cover representative source/rollback/policy/image paths and broad native writers; an exhaustive standalone stopped-worker matrix for every source-table CRUD permutation was not executed. Static trigger review and native domain regressions do not substitute for that exact matrix.
- No functional implementation drift was found in the inspected schema/worker/read/status/restore/CAS contracts. Online packing preserves actual IDs and may retain holes; tests were corrected to assert URL totals and per-part bounds rather than dense ordinal assumptions. Local qualification and the remaining exclusions are recorded in docs/verification/large-site-sitemap-index.md.

## docs/designs/seo-editor-mcp-foundation.md

- The original synchronous sitemap/cache503 observations and cache-unit receipts are historical after0072. The foundation verification now links the replacement's measurements; they must not be described as current large-site behavior.
