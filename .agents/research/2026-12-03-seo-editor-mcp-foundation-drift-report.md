## seo-editor-mcp-foundation.md

- **Blocker:** Migration0071 adds8 objects to the already256-object compiled baseline. Actual native schema264 exceeds the unchanged M8 restore ceiling256. The spec requires stopping/revising at this boundary. The separately reviewed Draft amendment proposes exact-required264 with unchanged byte/fingerprint guards; Owner approval is pending.
- **Verification incomplete:** Broad Rust execution reached206 core +6 SDK passes and420 server passes/10 server failures. Failures include the schema bound, legacy migration-version/count fixtures and a concurrent package-read503. Fixture updates are scoped; no final green runtime claim is made.
- **Runtime follow-up required:** Feature API binaries produced7 passing cases and2 failures: revision-restore test request used an unsupported schema-token key, and native HTML sitemap lacked the full-document integration envelope. Both were corrected; current cargo-check passes, but affected runtime tests must be rerun after the schema decision. Final term custom-media-field and proposal-envelope additions also require their scoped runtime pass.
- **Remaining acceptance measurements:** 10k/100k sitemap planner timings/EXPLAIN, final HTTP/stdio MCP parity coverage and final schema/restore boundary regressions remain to be recorded. CodeGraph document indexing could not run because the installed engine is absent; no engine was initialized or dependency installed into the repository.

## seo-schema-budget-amendment.md

- Owner decision pending. Runtime still uses256. Goldfish reviewed the amendment in two narrow rounds and closed its alternatives finding; no approval is inferred from static review.
