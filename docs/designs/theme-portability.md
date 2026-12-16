# Theme portability and audit — R04, R05, R06

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-13 — Owner approved all seven amendments and implementation of R04, R05 and R06 after the review.
**Goldfish Review:** Round 1 on f517e36d. design_critic and implementation_readiness raised two blockers and seven major findings. All resolved by amendments A–G below.
**Date:** 2026-12-13
**Author:** Codex
**Baseline:** f517e36d · [Production readiness roadmap](theme-production-readiness-master-plan.md) · [first delivery](../verification/theme-production-readiness.md)

## Problem and scope
An ordered list can point to another shop's records when the target assigns different IDs. A theme installation must leave the owner's content alone. A successful file check cannot establish that the theme works with a site's data.
Keep the existing theme ZIP and optional Blueprint as separate inputs. Theme install, activation and starter content are independent steps. Existing sites can install only the theme. A starter import explicitly targets an already active revision. Existing Blueprint V1, Builder AST, permissions and theme package formats remain compatible. No migration, plugin ABI, arbitrary HTML replacement, ZIP auto-execution, account or order import, release or public catalog change.
The current Engine resolves media and form placeholders, menu links and reading slugs. It writes entries before menus and Commerce products. CreateOnly checks some keys before the transaction, while several writers use upserts. HTTP MCP defaults unknown modes to upsert. A dedicated starter operation lets unsupported servers reject the request. Never emulate it by calling ordinary upsert. Reusing fixed numeric IDs would be simpler but cannot detect a collision with unrelated target data.

## Detailed Implementation Plan

### S01 — R04 portable references
- **Dependencies:** R01–R03, existing Blueprint V1 schema, field registry and locale plan.
- **File Ownership:** Core blueprint/{mod,validate,commerce,references}.rs and Builder list rules. Engine storage/blueprint/{mod,preflight,forms,entries,commerce,site_and_menus,builder_preflight,references}.rs and storage/fields. Exercise the existing Admin JSON and ZIP, CLI, REST and MCP entry points. Keep SQL in storage.
- **Acceptance Criteria:** Accept whole-value strings `$entry:page:about`, `$product:blue-vase`, `$term:product_cat:vases` and `$menu:primary` in schema-declared entry, term and menu fields. A product is an entry of type product. Use the receiving document locale or effective default for global fields. No implicit cross-locale lookup, title match or first match. Validate key segments under existing type, taxonomy, slug and menu rules. Resolve numeric entry and term IDs and preserve the menu key as a string. Keep existing media and form syntax, ordinary numeric IDs and literal text. Recognize new references only in typed positions including repeating fields, entry and product fields, Builder node props, manual list include_ids and declared theme options. Never scan HTML, URLs, raw template files or arbitrary JSON. Reject wrong kind, missing, duplicate list targets after normalization, ambiguous, inactive, trashed and invalid locale references at the exact indexed path. Preserve caller order. Apply the same visibility, limits and target restrictions as direct IDs.
Build a bounded dependency plan before ingestion. Project same-batch schema, enabled Commerce, terms including implicit product categories, forms, menu keys and both entry sources. Reject multiple declarations of the same logical target. Normalize legacy property names and check the prospective document without persisting fabricated IDs. Use the same plan for dry-run, audit and apply. Reject self-dependency or cycles in new content with related paths. Stable topological order permits forward references. Create menu identities before dependent entries, then populate their links after content exists. Keep ordinary legacy writes compatible. Resolve again inside the existing admitted transaction using real row IDs, recheck target identity and run full Builder and field validation before commit. Retain existing compensation and upload cleanup on failure. Require content:read for external data lookups in addition to existing scope checks.
- **Rollback:** Remove new syntax and planner together. Saved documents contain native field values and remain readable.

### S02 — R05 optional starter content
- **Dependencies:** S01 planner, existing theme lifecycle, Blueprint media handling, writer admission and selection checks.
- **File Ownership:** Engine storage/blueprint/{starter,mod,preflight,activation_guard,media,site_and_menus}.rs. Server routes/api_v1, routes/operations, cli_theme, mcp and routes/mcp_http. Document separate theme-only and starter examples. Existing Admin theme installation remains unchanged.
- **Acceptance Criteria:** Keep installation free of starter writes. Offer `opendash theme starter <slug> <blueprint.json>`, `POST /api/v1/themes/{slug}/starter` and `theme_starter` over HTTP and stdio MCP. Use the authenticated API for CLI and stdio. No remote file paths. Accept Blueprint JSON with inline media through existing size and decoder limits. Require an explicit boolean apply flag, default false. Preview returns proposed creates, conflicts and a token bound to the exact payload, site, active theme identity, digest, selection version, relevant dependencies and effective locale. Require the matching token plus explicit apply for writes. Replan under the admitted writer and reject changed state with conflict. Never downgrade an unsupported operation to upsert. Reject unknown explicit Blueprint modes on the current adapters.
Only create new entries, terms, products on an already enabled shop, contact forms, menus and media. Allow existing data as validated references. Keep occupied slots, existing reading assignments, customizations and media metadata intact. Only set vacant home and menu assignments when explicitly requested. Fail the entire plan on collisions, duplicate SKUs, attempted replacement, theme activation, site changes, schema changes, option or token changes, Commerce configuration, automatic provisioning, or unsupported sections. Include implicit terms and metadata patches in collision checks. Enforce the allowlist on raw input before deserialization can discard keys. No overwrite or implicit publication beyond V1 status rules and granted scopes. Return a conflict on repeat without touching edited rows. Reuse existing authorization and mutation guards including recovery, CSRF, MCP permissions and per-payload scopes. No new implicit grants. Roll back the data transaction and clean only newly created, unreferenced uploads on failure.
- **Rollback:** Withdraw the dedicated operation. Leave imported data and the selected theme intact.

### S03 — R06 read-only audit
- **Dependencies:** S01–S02, R07, package validation, Builder diagnostics and theme source graph.
- **File Ownership:** Engine storage/theme/audit.rs, source_media_graph.rs and storage/blueprint. Server cli_theme.rs, routes/api_v1/themes.rs, routes/mcp_http/{tool_catalog,tools_theme,tools_theme_lifecycle}.rs and mcp/tools.rs plus discovery, contract tests and usage guide.
- **Acceptance Criteria:** Add `opendash theme audit <slug> [--blueprint file] --json`, `POST /api/v1/themes/{slug}/audit` and `theme_audit` via HTTP and stdio MCP. CLI uses the connected site's API. Require site:read and content:read plus existing MCP access. Apply the same checks before exposing content or provider existence. Keep folder validation and local theme_check intact. Read verified installed folder or ZIP sources under the package gate and a consistent SQLite snapshot. Reject mismatched generations. No mutation lease, writes to business data, ingestion, activation, template execution, preview or external network fetch. Never accept server-local paths or return source text, secrets, private record values or filesystem paths.
Check declared templates, regions, parts, effective overrides and stored Builder documents against the selected catalog. Distinguish inactive theme source checks from active-site checks. Reuse typed resolution for media, forms, products, menus, terms, entries, patterns and optional Blueprint input. Surface missing providers, unknown blocks and skipped dynamic part calls. Report source and effective override separately. Return schema_version, theme identity and digest, per-check status and counts, overall status, truncated and ordered diagnostics with severity, code, target, path, safe message and optional node_id and related_path. Use R01 path and message limits, cap diagnostics at 200, bound document traversal and response size, and mark incomplete coverage explicitly. Sort by target, path and code. Any error fails, warnings or incomplete static coverage require review. Always mark install, reinstall and browser checks not_run. Static success never certifies installation. Return the same findings in successful transport envelopes for completed audits. Separate authentication, invalid requests, stale reads and internal failures from findings. CLI exits nonzero for failed or incomplete static checks.
- **Rollback:** Remove discovery, adapters and audit service together. No stored audit state.

### Verification Plan
Use temporary sites and synthetic fixtures. Import one ordered sample on two sites with deliberately different IDs. Check exact logical order, locale collisions, existing references, a forward product reference, menu links, malformed and ambiguous keys, nested fields, cycles, invalid providers and plain text. Compare dry-run, apply and audit diagnostics. Verify numeric IDs remain compatible. Exercise product Builder content and both media and form placeholders.
Install theme only on an empty and a populated site. Compare entries, media, settings, overrides and Commerce state. Preview then apply optional starter data, edit it, retry and verify edits survive. Inject a concurrent collision, a stale token, invalid permissions, a late failure and an occupied slot. Ensure unchanged rows and cleanup. Test unknown mode rejection and no fallback against older capability lists.
Compare CLI, REST and both MCP transports on clean and broken fixtures. Include an inactive theme, missing asset, masked source, computed part, stale override, invalid document, malformed ZIP, oversize input and truncated results. Prove no business writes or file changes. Record live browser and fresh-site install tests separately. Run Tier 0 between slices. Sync main once before final Tier 1, changed tests, focused E2E and drift review. One feature PR covers all three slices.

## Approved implementation details

These amendments govern the corresponding slices above.

### A. Two starter requests can race
Rebuild the complete creation and dependency plan after BEGIN IMMEDIATE on the same connection that performs the writes. Recheck the preview fingerprint, current permissions and theme identity before any changes. Use insert-only branches for starter records, including Commerce metadata. Only fill vacant slots and home settings by conditional write with affected-row checks. Any conflict rolls back the whole starter transaction. Race two previews of the same input and a separate owner edit. At most one starter succeeds and the owner edit is never replaced.

### B. Preview token and apply protocol
Use a strict request containing blueprint, apply (boolean default false), and preview_token (required only when true). CLI flags are --apply and --preview-token. Preview returns creates, conflicts, preview_token and expires_in_seconds. Issue tokens only for a nonempty conflict-free plan. Use auth::generate_random_token and a per-site in-memory registry of at most 256 short-lived records. Expire after ten minutes, restart or restore. Bind the current actor and credential identity, target, SHA-256 of canonical JSON with recursively sorted keys and preserved array order, and a deterministic hash of the plan. Include effective locale, selection version, verified revision digest, provider/schema state, shop enablement, referenced row IDs and relevant versions or value hashes, target vacancies, assignments and media hashes. Do not store raw credentials or content. Reauthorize, atomically consume and replan before media ingestion, then compare again inside A using C's ownership rules. Return 409 starter_preview_stale for expired, reused or changed previews, 409 starter_conflict for occupied targets and normal auth errors before lookup. Require fresh preview after failure. Test wrong site, actor, payload, expiry, changed references and token replay.

### C. Inline images and rollback
In starter mode only, reject duplicate inline image digests in the input and collisions with existing assets by ID or content hash. Reference an existing active image explicitly by media_id without metadata changes. Require ingestion to return whether this attempt created the asset. Treat unexpected reuse as conflict. At the transactional recheck recognize only exact created IDs and hashes owned by this attempt. On failure use existing cleanup only for those still unreferenced. Cover duplicate keys with identical bytes, media-only reapply, competing uploads and independent references.

### D. One ordered entry and product plan
Use a single dependency graph for entries and commerce.products with original indexed paths. Validate product-only documents too. Plan prospective schemas and typed edges before ingestion. In one transaction prepare schemas, provider state, forms, terms and menu identities first, then resolve, validate and write each entry or product in stable dependency order. Complete Commerce metadata before marking a product available. Populate menu links, reading settings and deferred typed theme options using real IDs. Validate all resolved references, media links and claims again before commit. Reject cycles and unsupported references. Test a theme option pointing to a new product and a malformed product-only document.

### E. Many products can share one term
Coalesce implicit uses by taxonomy, effective locale and slug. Resolve an active existing term without modifying it, otherwise use the single explicit declaration or create one implicit row. Reject multiple explicit declarations. Declaring an existing key as a new starter term is a conflict. References to it remain valid. Test two products sharing terms, different locales, a missing term and a pre-existing edited label.

### F. Audited source and coverage
Accept optional revision_id or CLI --revision. Resolve the exact requested revision owned by the theme, otherwise its active selection or a unique installed candidate. Return 409 on ambiguity. Include kind, revision and digest. Use that candidate's catalog for source files and optional Blueprint. Check all declared targets and candidate-scoped overrides separately. On the active selection check every non-trashed entry Builder document including drafts, patterns and products, in stable ID order. On inactive candidates mark live site coverage not_run. Expose invalid overrides and skipped calls as diagnostics. Preserve existing package and request limits. Cap documents at 2,000, aggregate decoded scan input at 32 MiB, serialized response at 512 KiB and retained findings at 200. Count every detected error including omitted ones. Status is fail on any error, review on warnings, truncation or incomplete applicable coverage, otherwise pass. Check states also allow not_run. Never count the separately reported install, reinstall and browser checks toward static status. CLI returns 0 pass, 1 fail, 2 review, 3 execution error. Test multiple revisions and an error beyond the display limit.

### G. Exact ownership and cross-repository handoff
Paths below are relative to the repository root. Braces list the files sharing one action.

- S01. Define typed syntax in `cms/crates/opendash-core/src/blueprint/{mod,references}.rs`. Use field definitions and existing list limits. Implement planning, validation and ordered writes in `cms/crates/opendash-engine/src/storage/blueprint/{mod,references,entries,commerce,site_and_menus,preflight,builder_preflight}.rs`. Enforce read scopes via shared preflight, `cms/crates/opendash-server/src/routes/{api_v1/blueprint,mcp_http/tools_design}.rs` and `cms/crates/opendash-server/src/cli.rs`. Keep operations/{blueprint,blueprint_zip}.rs on this Engine path.
- S02. Add starter checks and media ownership in `cms/crates/opendash-engine/src/storage/blueprint/{starter,media,forms,mod}.rs`. Use a bounded process-local registry. Record writer behavior in `docs/contracts/M8_WRITER_INVENTORY.md`.
- S03. Collect diagnostics in `cms/crates/opendash-engine/src/storage/theme/{mod,audit,source_media_graph}.rs`. S02 and S03 expose shared operations via `cms/crates/opendash-server/src/routes/api_v1/{themes,portability}.rs`, `cms/crates/opendash-server/src/routes/mcp_http/{dispatch,tool_catalog,tools_design,tools_theme,tools_theme_lifecycle}.rs` and `cms/crates/opendash-server/src/{cli_theme,mcp/tools}.rs`. Centralize adapter logic where possible.
- Verify existing `cms/crates/opendash-server/tests/ops/{blueprint_apply,blueprint_zip_import,mcp_stdio,oauth_mcp}.rs` alongside `cms/scripts/theme_portability_e2e.py`. Record outcomes in `docs/verification/theme-portability.md` and `docs/designs/SITEMAP.md`. Include a separate R16 handoff with discovery payloads, usage, compatibility and Skills distribution status. No Skills release in this PR.

## R16 handoff for Skills and Studio

Discover capabilities separately on each connected site. Use the authenticated `GET /api/v1/openapi.json` and MCP `{"jsonrpc":"2.0","id":1,"method":"tools/list"}`. Look for both POST paths below and for `theme_audit` and `theme_starter` with the expected input schemas. A local stdio client can be newer than the server. Stop on missing capability, permission error or unexpected response. Never substitute a general Blueprint write, an older seed mode or a guessed numeric ID.

**Theme only.** Install the ordinary theme ZIP and select the desired revision through the existing lifecycle. Stop there to keep the owner's content. The installation does not run a Blueprint. To inspect an installed theme, POST `{}` to `/api/v1/themes/example/audit` or use the following MCP request.

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"theme_audit","arguments":{"slug":"example"}}}
```

**Optional starter.** With the theme active, save the following Blueprint as `starter.json`. The explicit draft status keeps this example unpublished.

```json
{"blueprint_version":1,"entries":[{"content_type":"page","slug":"about","title":"About","status":"draft"}]}
```

POST `{"blueprint":<contents of starter.json>}` to `/api/v1/themes/example/starter` or call the MCP tool.

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"theme_starter","arguments":{"slug":"example","blueprint":{"blueprint_version":1,"entries":[{"content_type":"page","slug":"about","title":"About","status":"draft"}]}}}}
```

Check the proposed creates, conflicts and expiry. After explicit approval, repeat with the same credentials, slug and Blueprint, adding `"apply":true` and `"preview_token":"<fresh value>"` beside `blueprint`. A preview is single-use, process-local and valid for at most 600 seconds. On 409 inspect the conflict and preview again. Even unrelated edits to the site's inventory can invalidate a preview. Use inline images or an existing active media ID without changes. Enable Commerce separately before importing products.

The connected CLI reads `OPENDASH_URL` and `OPENDASH_TOKEN`. Only the client reads the local file.

```sh
opendash theme audit example --blueprint starter.json --json
opendash theme starter example starter.json --json
# Run separately after reviewing the plan and setting PREVIEW_TOKEN.
opendash theme starter example starter.json --apply --preview-token "$PREVIEW_TOKEN" --json
```

- Audit requires admin access with `site:read` and `content:read`. Use `revision_id` or `--revision` to select one revision. Inspect `schema_version`, `theme`, `status`, `checks`, `counts`, `truncated` and `diagnostics`. CLI exit codes are 0 for pass, 1 for fail, 2 for review and 3 for execution errors. Installation, reinstallation and browser testing have separate evidence. Never claim them based on an audit.
- Starter requires admin mutation access with `design:write`, `content:read` and the payload scopes, including `content:write` for this example. Publishing and uploads require their corresponding scopes. MCP additionally requires its existing access grants.
- Replace site-specific IDs only in typed fields. For example, the manual list props `{"query_mode":"manual","include_ids":["$product:vase","$product:bowl"]}` select products by slug in the receiving locale. Numeric IDs remain local. Text and template sources are literal.
- Distribution is separate. The Skills checkout inspected for this handoff pins CMS `c8d1b214`. In the next Skills change, refresh `opendash-theme-authoring/references/blueprint-and-seed.md`, `references/remote-operations.md`, `examples/remote_theme_client.py` and discovery tests against the merged CMS revision. Exercise older servers without these tools before distribution. No Skills version or package is published here.
