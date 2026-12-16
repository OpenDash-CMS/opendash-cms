# OpenDash Theme Production Readiness Master Plan

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-13 — Owner approved the first delivery and accepted all six amendments A–F in the design review conversation.
**Goldfish Review:** Round 1, design_critic and implementation_readiness, baseline 225d303c. Eleven observations (three Blocker, seven Major, one Nit) resolved in six approved amendments A–F.
**Date:** 2026-12-13
**Author:** thientran2359 · prepared by Codex
**Scope:** R01–R16 roadmap. Only R01, R02, R03 and R07 are in the first feature. Baseline 225d303c includes [Commerce storefront #769](commerce-storefront-ux-and-media.md) and [Skills migration](skills-migration.md).

## Problem and outcome
An imported page can render publicly yet fail to open in Studio. An author can also save an override to make a missing image visible, masking a defect in the original template. A valid theme archive alone gives no evidence that another site will render the same data.
For a small shop, the first milestone is a round trip. Import a page, open it in Studio, change one heading, preview, save, reopen and follow its published link. A valid public image in a selected template or part must work before any override is saved. Invalid input must identify what to fix before the first write.
The final milestone is a theme that retains its intended content on a second site with different IDs, supports safe edits and survives upgrade and rollback. Use synthetic fixtures in public tests. Keep private examples, credentials, sites and reference assets outside all public repositories.

## Roadmap
| ID | Priority and dependency | Deliverable and exit test |
| --- | --- | --- |
| R01 | P0 · first | Share Builder checks with Blueprint. Reject duplicate IDs and invalid field values at the exact paths. Round-trip valid pages. |
| R02 | P0 · R01 | Match MCP discovery to REST and runtime for overrides and import errors. A client can save a region using only discovery and the preceding read. |
| R03 | P0 · R01 | Track public media in selected source templates, parts and resolved options. Revalidate after activation, reload and override changes. |
| R04 | P0 · R01–R03 | Extend typed media and form references to products, entries, terms and menus. Resolve ordered lists across different IDs and reject missing or ambiguous keys. |
| R05 | P0 · R04 | Separate theme-only installation from optional starter content. Verify both on populated sites without overwriting existing edits or automatically seeding a shop. |
| R06 | P0 · R01–R05, R07 | Expose one read-only audit through CLI, REST and MCP. Identify invalid templates, parts, documents, references and missing providers. Distinguish static results from executed install tests. |
| R07 | P0 · R01 | Align preview errors and Studio public links with saved entry state. Exercise published and unpublished routes. |
| R08 | P1 · R01, R07 | Add structure and content editing policies to existing node names, move, clone and undo. Enforce the policy on server writes and test nested changes. |
| R09 | P1 · R04 | Reuse list, entry-related and archive blocks. Add a general term list and explicit contextual filtering where missing. Verify current-entry exclusion, locale and empty results. |
| R10 | P1 · R07 | Check existing responsive columns and gaps before extending schema. Fix archive and product grid output at 320, 390, 768 and 1440 px without theme-specific overrides. |
| R11 | P1 · R07, R08 | Open existing Commerce JSON layouts in Studio. Verify cart, checkout, account and tracking with mandatory controls intact and server-owned totals. |
| R12 | P1 · R11 | Map Commerce style controls to existing tokens. Run two different visual themes over the same checkout behavior. |
| R13 | P1 · R06, R08 | Report editable regions, names, fixed IDs and opaque HTML. Keep design judgments in the private Studio audit. |
| R14 | P1 · R05, R06, R13 | Exercise independently seeded clean install, upgrade with edits, conflicting override and rollback on disposable sites. Record artifact hashes and skipped checks. |
| R15 | P2 · existing icon catalog | Add plugin icon ownership and collision rules to existing Core and theme icons. Test picker discovery and safe fallback after disabling a provider. |
| R16 | Every delivery | Update examples and contract checks in the separate Skills repository when behavior changes. Re-discover live capabilities in Studio. Record revisions and explicit test gaps before distribution. |

## First feature boundaries
Keep the existing AST V1, draft and publish behavior, scopes, request preconditions, plugin ABI and dependency pins. No automatic repairs, new public audit endpoints, substitution inside arbitrary HTML, portable remapping or Commerce layout changes in this feature. No publication of Theme Kit 1.4.0. Later rows require separate designs and approvals.
The CLI, Admin, REST, MCP and ZIP import paths converge at Engine apply_blueprint_with_options. Validate there. Keep pure checks in Core, schema and visibility resolution in Engine storage and protocol mapping at the edges. Browser-only checks miss remote imports. Rendering an entire site during validation would introduce session, locale and data dependencies. Instead test round trips separately and distinguish structural errors from unavailable runtime context.

## Detailed Implementation Plan

### Slice S01 — R01 Blueprint and Builder
- **Dependencies:** [Blueprint V2](blueprint-offline-seeding-v2.md), existing Builder save validation and mixed-body codec.
- **File Ownership:** See the matching slice in section E.
- **Acceptance Criteria:** For each entries[i].builder_blocks use one document-wide ID map, bounded traversal, canonical ID and serialization rules, child/context constraints, field types and the restricted Builder save policy for imports. Preserve plain HTML entries. A single-line heading with a newline fails at props.text. Return both locations for duplicate IDs. Keep separate entries independent. Never silently rename nodes or discard props.
Resolve placeholders on a copy. Validate the prospective theme and provider catalog, entry type, locale and same-batch dependencies before reporting dry-run success. Use the selected folder candidate when theme.activate is present. Reject unresolved new blocks with an actionable path. Keep the existing save policy for unchanged unavailable nodes in a previous document, never grant it to a new import. Check serialized body identity against the Admin codec. Preserve existing draft recovery.
Run this preflight before durable ingestion or activation for apply too. Use decoded metadata and prospective form identifiers without requiring provisional IDs to exist in storage. Recheck the actual schema, references and resolved document inside the write transaction before entry writes. Abort on stale context. Fence activation compensation to the exact activation result and clean up only newly created unreferenced media. Dry runs must leave selection, assets, refs, entries and versions unchanged.
- **Rollback:** Revert validation integration and diagnostics together. Preserve existing bodies and stored documents.

### Slice S02 — R02 REST and MCP
- **Dependencies:** S01 diagnostic paths and existing template document read model.
- **File Ownership:** See the matching slice in section E.
- **Acceptance Criteria:** Declare optional string region_key for update_template_override. Echo the value from get_template_document when present, omit for unscoped targets. Keep ownership checks, target, source_token and version checks. Test an index region and a part with valid, missing, foreign and stale inputs. Never infer a region from the first node.
Keep REST field_errors with path and message and existing status codes. Add stable code and optional node_id and related_path for Builder errors, for example builder.duplicate_node_id at entries[0].builder_blocks[2].children[0].id. Use builder.invalid_field for a bad prop. Map the same data to MCP tool errors as JSON text with isError set, replacing debug dumps. Preserve successful payloads. Use bounded messages without raw content, filesystem paths or credentials. Test discovery against handler arguments and document the round trip for Skills.
- **Rollback:** Revert additive discovery and transport adapters without bypassing ownership checks.

### Slice S03 — R03 public media references
- **Dependencies:** S01, existing active theme resolution, media lifecycle, [writer inventory](../contracts/M8_WRITER_INVENTORY.md) and [field schema](../contracts/UNIFIED_FIELD_SCHEMA.md). Reserve migration **0086_theme_source_media_refs.sql** for this feature only.
- **File Ownership:** See the matching slice in section E.
- **Acceptance Criteria:** Maintain a derived SQLite index of typed references keyed by theme ID, revision ID, revision digest, locale, canonical target, source part or region, role and media ID. Index by media ID. Runtime revisions are views, so compare the live identity and digest explicitly. Include both storage formats. Project only recognized public fields of validated active block trees. Reuse the resolver for reachable nested parts with cycle and depth limits. Never scan arbitrary strings, execute template code on media requests, or manufacture an override.
Index candidates on activation, reload, accepted file updates and upgrade of an existing site. Rebuild under the admitted writer from the verified source snapshot. Compare revision and selection version before committing projection changes with the corresponding state. On failure preserve the last coherent state and fail closed for mismatched generations. Rebuild on restore before serving. No disk writes or catalog rebuild during a public GET. Keep SQL in Engine storage.
Treat index hits as candidates only. Check current selection, enabled locale, published route eligibility, active media, provider and effective source versus override for the entire inclusion path. Changes to a part, pattern, provider, override, locale or publication must invalidate affected decisions. Reset restores eligible source references. Independent valid references continue to grant access. Preserve deletion protection separately from public visibility. An inactive or preview-only theme, a hidden field, orphaned part or draft alone must never grant public access.
Resolve Blueprint theme options against the selected schema and active assets, including existing IDs outside the current batch. Replace scoped option references even on clear. Preserve unsubmitted options and other locales. Keep staging and preview private. Test both /media/{id}/file and the canonical uploads URL, including cached reads after revocation.
- **Rollback:** Revert readers and writers together, keep the additive table inert and preserve originals. Never downgrade a live schema by deleting user data. Use a compatible backup for a binary that cannot read the new migration.

### Slice S04 — R07 Studio preview and public links
- **Dependencies:** S01 and S02, existing SEO route resolver and Studio same-site link guard.
- **File Ownership:** See the matching slice in section E.
- **Acceptance Criteria:** Supply nullable public_url from the saved entry's authoritative public path in the Builder read response. Refresh after successful save or publication. Match type, ID, locale and version before displaying. Clear on navigation, unresolved loads, trash, draft, pattern, disabled provider or unsafe URL. Ignore stale responses. Preserve Mode 1 sample links. No guessed slug, link to unsaved content, extra publish or loss of a draft on 401 or 412.
Show validation errors with the field path in preview instead of a blank frame. Compare the same published revision and locale across preview and frontend for heading, media and link output. Authenticated preview can show draft data without making it public.
- **Rollback:** Disable entry links and restore the previous UI while keeping the nullable response additive.

### Verification Plan
Use disposable sites, explicit site roots, dynamic ports and synthetic data. Reuse the existing binary only for baseline observations. Never reset a shared site or commit private fixtures. Between slices run Tier 0 and Admin typecheck when touched. Before the feature PR sync main once, run Tier 1 static checks, Admin build, changed tests, compiled schema budget and scoped E2E. Record exact commits and drift findings.
Exercise nested duplicates across siblings, malformed children, unregistered blocks, disabled providers, bad props, valid rich text, combined media and form seed, failed upsert and stale tokens. Compare dry-run and apply errors over CLI, REST and MCP. Verify no durable site changes at preflight rejection and the bounded recovery contract below on later failure. Test Admin and ZIP entry points.
On a clean and an upgraded site measure source-only public media before any save, after override, reset, reload, provider change and theme switch. Include conflicting IDs, missing assets, revoked access, cycles and restore. Check one batched indexed source lookup per request without walking all templates. Re-run Commerce featured-image fallback tests from #769.
In Chrome open the imported page, edit, preview, save, reload and follow the public link. Repeat with a draft, localized permalink, navigation race and expired session. Verify no sample link leaks across modes. Report unexecuted tests separately. A passing first feature does not certify portable installation.

## A. Source and override reachability
In 0086 store a generation keyed by theme, revision, digest, selection version and locale. Within each generation store eligible target roots, effective nodes identified by canonical target, region, source or override identity and version, unique parent→child edges and typed node→media links indexed by media ID. Resolve active source versus override per region. Include explicit static part calls, declared block inclusions and resolvable patterns. Never grant via computed, conditional or opaque template calls whose reachability cannot be established. Report skipped paths to the author. A shared child keeps independent incoming edges.
Compute distinct root→node reachability under the admitted writer with a visited set per root. Enforce existing document and template depth budgets plus hard limits of 4,096 nodes, 16,384 edges and 65,536 root-node pairs per locale and generation. Reject over-budget projection before publication with a diagnostic. Never publish a partial index. Store the derived pairs to bound GET work. Replace the unconditional template override grant with one batched check of active generation, public root, effective source and typed link for both sources and overrides. Use published-route eligibility at read time. Invalidate or rebuild on dependency changes in the same mutation. Stale or missing projections cannot authorize a request. Keep valid independent grants and deletion protection separate. Measure build time and row counts on shared-part fixtures.
Check index→A→C and index→B→C. Mask A, mask B, restore A, remove the last edge, change theme and add a separate published reference. Expect availability through either surviving path only. Repeat on both media URLs, including stale validators, orphan overrides, computed calls, cycles and fan-out at the limit and limit + 1.

## B. Failure before and after activation
Dry-run and failed preflight make no durable site changes. Decode first without ingestion. Record the current selection/version, revision digest, provider context and verified candidate digest. Recheck under existing writer and package coordination. Stop if changed. For requested activation accept only Activated matching the prepared candidate. Map stale or missing expected version to conflict and missing or corrupt candidates to validation failure. Gate the entry transaction with the exact returned selection, generation and digest. Never continue on an activation warning.
On late failure roll back the entry transaction and use compare-and-swap against the exact activation result to restore the original verified selection and media policy, including a previously empty selection. Never use the latest version as the expected one or substitute an unrelated revision. Restore a previous registration only when its bytes and identity still match. If another writer won, preserve that state and return conflict. If recovery cannot prove coherence, deny grants for the uncertain generation, return an explicit recovery-required error and log sanitized recovery evidence. Recheck references before removing only assets newly created by this attempt. Selection versions, registration generations and cache epochs may advance monotonically even when content is restored. A committed activation can be visible briefly before compensation. Do not describe this as an atomic import.
Inject failures before ingestion, after registration, after activation and inside entry writes. Include a concurrent switch, no prior selection, same-theme replacement, compensation failure and an independently referenced upload. Assert restored effective content and visibility or explicit conflict/recovery, with no broken success response.

## C. Typed diagnostics from Core to the caller
Add a Core BuilderDiagnostic with code, path, safe message, optional node_id and related_path. Validate raw array and node shape before typed conversion. Carry an indexed path stack through child, props and nested field checks. Keep first path per ID. Emit the first failure per document in input and depth-first order, at most 32 documents and a truncation indicator. Limit messages to 256 characters and paths to 1,024 bytes at segment boundaries. Reject invalid keys without echoing raw values. Keep the save API as a compatibility adapter around the same checks. Use builder.invalid_shape, invalid_id, duplicate_node_id, tree_limit, unavailable_block, invalid_context, invalid_child, invalid_field, invalid_media, invalid_reference and invalid_body, each with the builder. prefix.
Preserve existing REST status and details.field_errors and Admin field_errors. Preserve path and message for old clients. Return the same list via CLI JSON on validation failure and MCP isError=true with content[0].text containing serialized JSON. Verify transport equivalence by decoding the JSON. Keep non-validation failures separate and redact internal errors.

```json
{"field_errors":[{"path":"entries[0].builder_blocks[2].children[0].id","message":"Duplicate Builder node ID","code":"builder.duplicate_node_id","node_id":"hero","related_path":"entries[0].builder_blocks[0].id"}]}
```

## D. HTML authority and IDs
Require valid_package_id for all new imported node IDs, 3–64 lowercase ASCII letters, digits or hyphens, no outer hyphens, excluding core and legacy. Never rename stored IDs or narrow legacy recovery. Use shared fixtures across Rust and Admin tests, without executing JavaScript inside Engine. Exercise 2, 3, 64 and 65 characters, reserved IDs and trailing hyphens. Set allow_unfiltered_html=false for imported Builder documents for every channel in both preflight and final validation. Reject content requiring elevated HTML privileges with a field diagnostic. Do not change standalone HTML handling or ordinary authorized Builder saves. Test safe rich text and restricted HTML through each adapter.

## F. Public links after save and publish
Compute nullable public_url in EntryBuilderOpen within the same snapshot for reads and successful saves. Check publication, language, active provider and trash first. Resolve ordinary entries through storage::seo::resolve_public_entry_path_in_tx and the underlying canonical_entry_path_in_tx. Use the locale's live homepage claim for its assigned home and canonical_archive_path_in_tx with post and the entry locale for its assigned posts page. Use only a claim that resolves to the intended public target. No fallback to a guessed slug or an unrelated sample.
On save consume the returned URL. If publication changes the version separately, request getEntryBuilder and consume only URL metadata. Gate by current session and navigation sequence, entry type and ID, locale, latest saved version and publication state. On mismatch, failed refresh or unsafe path, clear the affected link without touching document, history, later edits or save success. Ignore late responses from previous targets. Link only to the last published version. Keep Mode 1 isolated. Test new typing before refresh, failed refresh after successful publication, stale navigation, 401 and 412, locale-specific home and posts page, draft and same-site checks.

## E. Implementation file map
A plus marks a new file. Shared files change in slice order.

**S01 · Typed checks**

- `cms/crates/opendash-core/src/blueprint/mod.rs`
- `cms/crates/opendash-core/src/blueprint/validate.rs`
- `cms/crates/opendash-core/src/builder/validation/mod.rs`
- `cms/crates/opendash-core/src/builder/validation/checks.rs`
- + `cms/crates/opendash-core/src/builder/validation/diagnostic.rs`

**S01 · Planning, resolution and rollback**

- `cms/crates/opendash-engine/src/storage/blueprint/mod.rs`
- `cms/crates/opendash-engine/src/storage/blueprint/preflight.rs`
- `cms/crates/opendash-engine/src/storage/blueprint/entries.rs`
- `cms/crates/opendash-engine/src/storage/blueprint/media.rs`
- `cms/crates/opendash-engine/src/storage/blueprint/forms.rs`
- + `cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs`
- + `cms/crates/opendash-engine/src/storage/blueprint/activation_guard.rs`
- `cms/crates/opendash-engine/src/storage/builder/context_and_lists/render_entry_builder_preview.rs`

**S01 · Shared codec fixtures and import tests**

- + `cms/contracts/blueprint-builder-cases.json`
- `cms/admin/scripts/test-mixed-body-editor.mjs`
- `cms/crates/opendash-server/tests/ops/blueprint_apply.rs`
- `cms/crates/opendash-server/tests/ops/blueprint_offline_seeding_v2.rs`

**S02 · Adapters and discovery**

- `cms/crates/opendash-server/src/cli.rs`
- `cms/crates/opendash-server/src/routes/mcp_http/tool_catalog.rs`
- `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`
- `cms/crates/opendash-server/src/routes/api_v1/blueprint.rs`
- `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
- `cms/crates/opendash-server/src/routes/operations/blueprint_zip.rs`

**S02 · Protocol tests and documentation**

- `cms/crates/opendash-server/tests/ops/oauth_mcp.rs`
- `cms/crates/opendash-server/tests/ops/blueprint_zip_import.rs`
- `cms/scripts/studio_template_regions_e2e.py`
- `docs/designs/theme-production-readiness-master-plan.md`

**S03 · Projection, registration and lifecycle**

- `cms/crates/opendash-engine/src/storage/theme/mod.rs`
- + `cms/crates/opendash-engine/src/storage/theme/source_media.rs`
- + `cms/crates/opendash-engine/src/storage/theme/source_media_graph.rs`
- `cms/crates/opendash-engine/src/storage/theme/read/activate_revision.rs`
- `cms/crates/opendash-engine/src/storage/theme/read/folder.rs`
- `cms/crates/opendash-engine/src/storage/theme/editor_sync.rs`
- `cms/crates/opendash-engine/src/storage/theme/live_cache.rs`
- `cms/crates/opendash-engine/src/storage/overrides/override_write.rs`
- `cms/crates/opendash-engine/src/storage/overrides/theme_override_ops.rs`
- `cms/crates/opendash-engine/src/storage/blueprint/mod.rs`
- `cms/crates/opendash-engine/src/storage/settings/theme_options/storage.rs`
- `cms/crates/opendash-engine/src/storage/media_refs.rs`
- `cms/crates/opendash-engine/src/storage/public_content/taxonomy_queries/media_is_referenced.rs`
- `cms/crates/opendash-engine/src/storage/restore.rs`

**S03 · Schema, startup, restore and tests**

- + `cms/migrations/0086_theme_source_media_refs.sql`
- `cms/crates/opendash-server/src/cli_main.rs`
- `cms/crates/opendash-server/src/routes/operations/restore_and_maintenance.rs`
- `cms/crates/opendash-engine/src/storage/theme_tests/mod.rs`
- + `cms/crates/opendash-engine/src/storage/theme_tests/source_media.rs`
- `docs/contracts/M8_WRITER_INVENTORY.md`

**S04 · Builder response and routing**

- `cms/crates/opendash-engine/src/storage/builder/mutations_and_save.rs`
- `cms/crates/opendash-engine/src/storage/builder/read_and_preview/entry_builder_snapshot.rs`
- `cms/crates/opendash-engine/src/storage/builder/read_and_preview/mutate_entry_builder.rs`
- `cms/crates/opendash-engine/src/storage/permalinks/path_builders.rs`

**S04 · Studio state, preview, tests and translations**

- `cms/admin/src/api/builder.ts`
- `cms/admin/src/studio/StudioWorkspace.tsx`
- `cms/admin/src/studio/StudioSidebarFooter.tsx`
- `cms/admin/src/features/revisions/useStudioMode2Actions.ts`
- `cms/admin/scripts/test-studio-lifecycle.mjs`
- `cms/scripts/editor_studio_tabs_e2e.py`
- `cms/scripts/studio_tailwind_and_blueprint_import_e2e.py`
- `cms/l10n/opendash.pot`
- `cms/l10n/vi.po`

**S04 · Evidence**

- `docs/designs/SITEMAP.md`
- + `docs/verification/theme-production-readiness.md`

### Integration files identified at implementation
- S02 also updates `cms/crates/opendash-server/src/mcp/tools.rs`. The stdio bridge currently prepends HTTP text to structured Blueprint errors.
- S03 also touches `cms/crates/opendash-engine/src/storage/theme/read/load_active_theme.rs` for access under the existing package guard, and `cms/crates/opendash-engine/src/storage/overrides/template_document.rs` for single override reset.
- S03 replays the snapshot from the existing provider ACL writer in Engine storage/page/read.rs. A locale view over the shared graph avoids duplicating identical ASTs for each enabled locale. Migration assertions, Blueprint option helpers and theme test fixtures change alongside it.
- S04 uses the existing post-write entry snapshot. It adds a scoped entry link hook in Admin studio/useStudioEntryLink.ts and threads it through useStudioMode2Revisions.ts. Preview validation reuses Core diagnostics in Engine builder/context_and_lists/builderrendercontext.rs. Permalink tests and the owning tinymce_editor_e2e.py exercise published links.
- Verification adds cms/scripts/blueprint_builder_contract_e2e.py and cms/scripts/theme_source_media_e2e.py with the existing synthetic theme fixture. The selection response is captured inside the writer using storage/theme/read/find_revision_by_id.rs. API diagnostics are classified in cms/scripts/check-i18n-inventory.json.
- Integration regressions require the real Commerce status overlay in storage/page/read.rs and replay after storage/commerce/provisioning.rs toggles. Registration of an already-selected folder also refreshes the snapshot from storage/package_installations/lifecycle.rs. Validate package bytes before in-memory localization compilation.

### R02 handoff for Skills and Studio

Before editing, discover the connected server's tools and schemas. For a region-scoped document, require `region_key` support in the write schema. Read the document again after each save. If an override changed in the meantime, compare the new document with the intended edit before retrying. Keep the key, source token and version scoped to the exact theme and target.

```js
const current = await call("get_template_document", { target: { kind: "index" } })
const args = {
  target: current.target,
  document: editCopy(current.document),
  source_token: current.source_token
}
if (current.region_key != null) args.region_key = current.region_key
if (current.override_id != null) args.version = current.version
await call("update_template_override", args)
```

Here `call` decodes MCP JSON text and checks `isError` first. For a part, read with a target such as `{ kind: "part", part_key: "header" }` and use only the fields supplied for that target. For Blueprint errors, display both `path` and `related_path` where present. Older servers can return just a path and message. Re-run dry-run after an edit, handle conflicts at apply time and verify the saved document and public page separately.
