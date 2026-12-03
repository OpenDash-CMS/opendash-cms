## docs/designs/large-site-sitemap-index.md

- Qualification remains limited to one Intel Mac. The second reference host, Windows/Linux, full Tier2 and full1M-site support are not verified; local10k/100k receipts must not be generalized into that support claim.
- Follow-up55ef7230b measured phase-separated observed WAL peaks and native encrypted Stored-ZIP backup growth on10k/100k, using source-matched exports before steady writes. Raw receipts and sampling limits are checked in. The100k DB exceeds the existing512MiB payload extraction cap; this amendment does not implement the separate larger-backup direction.
- Follow-up privacy matrix passed11 new tests:35 semantic UPDATE families,21 independent DELETE/INSERT cycles,8 valid settings replacements,6 FK-protected rejections plus valid unused-parent operations; OLD/NEW identity/cascade and actual Admin/MCP/plugin/import/restore paths run without a spawned sitemap worker. These cover representative table/operation/dependency cases with domain exceptions, not every field permutation.29 selected sitemap tests passed overall,1 existing manual allocator case ignored.
- Owner subsequently reviewed the PR demo and directed merge/preview cleanup. Second-host access remains unavailable and full qualification unverified; Owner merge disposition changes no test outcome or support claim. Main demo deployment and larger-backup implementation remain separate. GitHub workflows are currently disabled_manually; no CI state/rules were changed.
- No functional implementation drift was found in the inspected schema/worker/read/status/restore/CAS contracts. Online packing preserves actual IDs and may retain holes; tests were corrected to assert URL totals and per-part bounds rather than dense ordinal assumptions. Local qualification and the remaining exclusions are recorded in docs/verification/large-site-sitemap-index.md.

## docs/designs/seo-editor-mcp-foundation.md

- The original synchronous sitemap/cache503 observations and cache-unit receipts are historical after0072. The foundation verification now links the replacement's measurements; they must not be described as current large-site behavior.
