# Builder editing policies and contextual lists — R08, R09

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-13 — Owner approved amendments A–G and implementation of R08 and R09. Skills 1.4.0 remains unreleased.
**Goldfish Review:** Round 1 on 6692b991. design_critic and implementation_readiness completed. One Blocker and eight Majors addressed below in seven amendments.
**Date:** 2026-12-13
**Author:** Codex
**Baseline:** 6692b991 · [Theme production readiness](theme-production-readiness-master-plan.md) · [Portability](theme-portability.md)

## Problem and boundaries
A theme author needs to preserve a section's structure while a shop editor changes copy and images. Builder already supports names and protects unavailable nodes. Client controls alone cannot prevent a replacement document or a restore from discarding a layout. An editor also needs a category directory and lists scoped to the current archive or article without custom templates.
Reuse Builder AST V1, existing mutation permissions, preconditions, writer admission, draft/publish behavior, list hydration, public routes and typed references. An optional metadata field keeps existing documents valid. Older strict readers may reject new documents, so use live discovery before emitting new fields. No migration, new role, plugin ABI, arbitrary HTML rewriting, new query language, Commerce layout redesign or release of 1.4.0.
These are editing constraints on saved documents. They do not restrict deletion of the owning entry, theme source replacement, switching themes or full-site recovery. They do not make text inside an opaque HTML block independently editable.

## Alternatives (A)
Keep the server comparison because client-only restrictions cannot cover replacement, import or restore. Store optional policy metadata with AST nodes to preserve it across exports and revisions. A separate lock table would require migration and synchronization at each restore. Keep core/product-categories bound to product_cat so existing Commerce selectors and queries retain their contract. Reuse core/term_query for a native term directory with its own batched public counts and links. Entry-related and archive loops render entries and cannot list terms without changing their item schema. Extend core/list for opt-in contextual queries to keep its existing cards, hydration and pagination. A second entry loop would duplicate those paths.

## Detailed Implementation Plan

### S01 — R08 policy contract and server enforcement
- **Dependencies:** R01 and R07. Preserve unknown-provider checks and normal validation. Keep Core pure and perform all reads and writes in Engine storage.
- **File Ownership:** See the corresponding slice in delivery map E below.
- **Acceptance Criteria:** Optional node meta.edit_policy accepts structure or locked. Absence means unrestricted locally. For each protected node preserve the ancestor ID and block-type chain, sibling indices along that path and the entire subtree's ordered node IDs and block types. Structure permits valid prop edits and renaming, including layout props, while preserving other metadata. Locked freezes the normalized subtree including props and names. A stricter descendant wins. No mutable child can relax an ancestor. Reject removal, wrapping, reparenting, reorder, replacement, changed IDs and clearing a protected path. Free siblings after the protected path remain editable.
- Compare the previous persisted normalized tree with the final candidate under the same admitted transaction after authorization and version checks. On first override use the effective source. On reset compare the effective fallback or empty tree. Apply the same guard to direct document saves, mixed HTML/Studio body conversion, pattern writes, override save/reset, revision restore and import/replace paths that write these documents. Check dry-run and preview without writing. Revalidate on applying a saved draft. Reject loss of protected marker metadata. Existing inactive-node protections still apply.

#### B — Mixed body identity
Use one strict comparison projection on both sides. At each parent preserve every explicit marker and its ID. Treat each contiguous non-whitespace free HTML span between markers as one ordered slot, independent of generated Text chunk IDs. Ignore separator whitespace outside markers. Preserve raw span bytes inside a full lock. Keep source spans through Studio projection and compare the final serialized candidate, rejecting a conversion that changes protected paths. Treat absent and empty meta equally. A policy alone makes meta nonempty. On policy-only saves patch only the targeted opening marker in persisted source, preserving all other bytes. If either side of a protected comparison has malformed, missing or ambiguous markers, reject the write and retain the original and editor input. Keep existing behavior for unprotected legacy content. Fixture pairs must cover no-op saves, free HTML before the lock, whitespace, marker truncation, policy-only metadata and byte-preserving unlock.

#### F — Authority and protocol
Expose meta.edit_policy in the Builder schema shared by REST and MCP. Add x-opendash-edit-policy with values [structure, locked], change_transport admin_session, header X-OpenDash-Policy-Only, value "1" and remote_change false. Ordinary remote saves preserve locks. Keep existing authentication, scopes, CSRF, preconditions, override region and source_token checks. Parse intent only at the normal session Builder and override PUT routes. Pass a typed intent plus the authenticated actor to storage. Every other writer defaults to ordinary comparison. No role or intent inferred from JSON. Dry-run and preview apply the same comparison without persistence.

| Request | Result |
|---|---|
| Missing credentials, insufficient permission or stale version | Preserve 401, 403 or 412 and existing required-precondition errors. |
| Unknown or repeated policy header value | 400 invalid_policy_intent. |
| Editor, bearer or MCP caller requesting a policy change | 403. No new privilege from an existing write scope. |
| Admin with valid intent and exactly one changed policy | Apply after CAS. Remove outer full lock first. Preserve all other content. |
| Combined change, invalid tree movement or silent removal | 422 builder_policy_violation. |
| First override | Compare against effective source, inherit policies and require source_token plus the existing create precondition. |
| New document | Permit initial policies in trusted theme source or authenticated Admin creation. CLI without an authenticated Admin cannot introduce policies. Reject during preflight with a diagnostic. |
| Existing import, reset or restore | No policy additions, removal, escalation or downgrade. Require identical policy map and conforming content. Unlock or adjust separately first. |

Return code, node_id, path and reason in the existing validation envelope. Carry the same fields through MCP error content and Blueprint diagnostics. Verify every row and no revision or after-save event on rejection.
Roll back the entire rejected mutation without after-save events. Unlock an outer full lock before changing a descendant policy. Reject ordinary removal of a policy.
- **Rollback:** Remove policies through guarded saves and export a compatible copy before reverting strict readers. Never silently strip metadata.

### S02 — R08 authoring experience
- **Dependencies:** S01. Use the same fixtures for Rust and Admin decisions.
- **File Ownership:** See the corresponding slice in delivery map E below.
- **Acceptance Criteria:** Show section name, effective policy and the ancestor responsible. Offer administrator-only policy controls on a clean saved document with clear scope. Explain that structure protects the block tree and still allows style values to change. Preserve names and policy through HTML markers, read, save and preview. Reject edits that would discard protected content in HTML mode. Keep ordinary editing unchanged for unprotected documents.
- Check each proposed tree before committing drag, insert, cut, paste, duplicate, delete, rename, prop edits and undo/redo. Disable invalid actions and explain why. Do not allow copying a protected branch to create new policies through paste. Reset history after a successful policy change. Preserve unsaved input on server rejection or concurrency errors and reload only by explicit choice.
- **Rollback:** Hide new controls and retain server checks and read support until policy-bearing documents have been migrated.

### S03 — R09 term directory and contextual filters
- **Dependencies:** R04. Reuse core/entry_query, core/term_query, core/empty_fallback and existing locale and publication rules. Keep core/entry-related, core/entry-terms, core/archive-loop and Commerce blocks compatible.
- **File Ownership:** See the corresponding slice in delivery map E below.
- **Acceptance Criteria:** Add a native leaf core/term-list with required taxonomy_key, dynamic parent_only and hide_empty, manual include_ids (up to 24 ordered typed term references), limit 1–48, show_count and empty_state. Use localized canonical archive links and escaped names. Show only active public terms with a routable archive in the requested locale. Count distinct publicly visible entries directly assigned per term in that locale. Apply dynamic filters before limit and sort by name then ID. Manual mode preserves first selection order after translation and deduplication, ignores dynamic flags and skips unavailable targets. Empty selection yields the configured empty state. Resolve portable term references during import using R04.
- Add term_source only to core/list. Missing or explicit keeps existing behavior and manual order. For dynamic mode current_term selects the matching archive term and entry_terms selects any matching term on the current single entry. Require taxonomy_key bound to type_key. Reject contextual mode with manual selection, explicit term IDs or an enabled interactive taxonomy filter. Preserve include_descendants, sort, limit, offset, pagination and explicit exclusions.

#### C — Mode transitions
Override field visibility only in core/list. Show term_source for dynamic queries. Show term_ids only in explicit dynamic mode. Enable include_descendants for a hierarchical taxonomy when explicit has a selection or context supplies the roots. On entry to context clear both term_id and term_ids and disable the interactive filter in one undoable editor action. On entering manual clear contextual source and descendant options. Returning to explicit starts with no stale term selection and resets unsupported flags. REST, MCP and Blueprint reject incompatible mixtures, including legacy aliases, before discarding hidden values. Adjust Core semantic validation and Admin together. Exercise explicit → contextual → manual → explicit, undo and save/reload. Keep other field-set consumers unchanged.

#### D — Compatibility
For absent or explicit term_source preserve the original per-call current_entry_id input, defaults and pagination. Manual remains ordered and unchanged. Only current_term and entry_terms consume the new verified context. On a contextual single, exclude the verified current entry unless exclude_current is false. Apply exclusions before count, offset and page selection. An archive has no current entry. Compare original and new IDs, totals and page boundaries for omitted, true and false on body, template part, preview and public routes.

#### G — Query contract
Pass a request-scoped context with active locale and one of None, Single(entry_id, type_key) or Archive(taxonomy_key, term_id). Derive it from the resolved public route or the authorized preview target. Inherit it unchanged in parts. Resolve entry terms from the current entry and validate taxonomy binding to the queried type. A missing, mismatched or untranslated scope must return an empty page with has_next false before entry SQL. Never send an empty restriction to an unrestricted resolver. Hide unrelated drafts. Dynamic directory limit defaults to 6 and accepts 1–48. Manual directory uses up to 24 ordered selections and ignores hidden dynamic limits and flags.

Keep the existing 24-root and 32-level boundaries. Detect the next distinct root or depth before truncation. Cap descendant expansion at 512 distinct terms per list, guard against cycles and stop on the first excess. On overflow use the empty state with a preview diagnostic, never partial or unrestricted results. Count core/list and core/term-list once each against the same eight-list ceiling in Core, Admin and RenderBudget, including nested parts. Bypass shared result caching for contextual or directory output and any containing cached fragment or page. Use request-local reuse only. Batch translations, archive links and distinct visible counts. Test 24/25 roots, 32/33 levels, 512/513 terms, 8/9 mixed lists, cyclic input, two locales and the same template on two entries and two archives. With warm metadata, directory SQL statement counts must remain constant from 1 to 24 selected terms. Charge the shared render budget and batch term lookup, links and counts.
- **Rollback:** Convert new blocks and filters to reviewed static equivalents before reverting. Do not drop contextual restrictions to force a fallback.

### E — Delivery map
Paths below use C = `cms/crates/opendash-core/src`, G = `cms/crates/opendash-engine/src`, V = `cms/crates/opendash-server/src` and A = `cms/admin/src`. Braces enumerate exact sibling files. Plus denotes a new file.

| Slice | Files | Change |
|---|---|---|
| S01 | C/builder/{document,mod}.rs, +C/builder/node_policy.rs, C/schemas.rs | Add metadata, pure comparison and schema discovery. Keep template slot checks independent. |
| S01 | G/storage/builder/{mod,mutations_and_save}.rs, +G/storage/builder/policy_guard.rs, G/storage/builder/read_and_preview/mutate_entry_builder.rs | Pass trusted intent, check the persisted and final candidate after CAS, include reset and preflight. |
| S01 | G/storage/entries/body_and_refs/{commit_composite_entry_save,set_publication_status,schema_fenced}.rs, G/storage/{patterns,revisions/restore,blueprint/entries,cloud_library/commit,hub/github}.rs | Apply the same guard on body replacement, publishing, restore and import. |
| S01 | G/storage/overrides/{override_write,template_document,theme_override_ops,preview_context}.rs | Compare effective source, override, preview and reset with version and source fences. |
| S01 | V/routes/{builder,themes/packages_and_overrides/override_if_match}.rs, V/routes/api_v1/{builder,design,blueprint,openapi}.rs, V/routes/mcp_http/{tools_content,tools_design,dispatch}.rs | Parse session intent and map errors. Document ordinary remote writes and capability limits. |
| S01 | +cms/contracts/builder-policy-cases.json, G/storage/builder/tests/tests.rs, +V/routes/builder_policy_tests.rs | Share fixtures, assert transactional rollback, session and remote results. Register tests in V/routes/builder.rs. |
| S02 | A/builder/document/{types_and_tree,validation,mutations,clipboard_and_insert}.ts, +A/builder/document/nodePolicy.ts, A/builder/{BuilderEditorCore,BuilderInspector}.tsx | Mirror the guard on tree actions, history, paste and inspector. |
| S02 | A/features/editor/{mixedBodyCodec,mixedBodyHtml}.ts, A/features/editor/MixedBodyEditor.tsx, A/features/revisions/useStudioMode2Actions.ts, A/studio/StudioWorkspace.tsx, A/api/{builder,studio}.ts | Preserve raw spans, submit isolated changes through existing client and retain rejected input. |
| S02 | cms/admin/scripts/{test-mixed-body-editor,test-studio-ux}.mjs, +cms/admin/scripts/test-builder-policy.mjs | Reuse policy fixtures and test controls and history. |
| S03 | V/builtin_blocks/list/block.json, +V/builtin_blocks/term-list/block.json, C/builder/validation/{list_rules,checks}.rs, A/builder/document/{legacy_props,validation,clipboard_and_insert}.ts, A/builder/BuilderInspector.tsx | Register directory, mode transitions, alias checks and shared count. |
| S03 | G/storage/builder/context_and_lists/{mod,builderrendercontext,list_query_resolver,render_entry_builder_preview}.rs, +G/storage/builder/context_and_lists/term_directory.rs, G/storage/entries/{fences_and_terms,mutations_and_status/apply_builder_list_term_remap}.rs | Add typed context, batch reads and bounded traversal. Keep taxonomy when contextual. |
| S03 | G/storage/public_content/entry_builder_body.rs, G/storage/overrides/{preview_context,resolve_2axis/render_public_builder,resolve_2axis/resolve_template_2axis_on_connection}.rs, G/storage/page/read.rs | Forward context through preview and parts. Mark dependent renders for cache bypass. |
| S03 | G/page/{node_renderer,blocks_runtime,loop_engine}.rs, +G/page/term_directory.rs, G/page/mod.rs | Render escaped links and counts, route empty states. |
| S03 | G/storage/builder/tests/tests.rs, +cms/admin/scripts/test-contextual-lists.mjs, cms/contracts/core-catalog.json, cms/l10n/{opendash.pot,vi.po}, cms/scripts/check-i18n-inventory.json | Exercise the query matrix, regenerate catalog and reconcile translations. |

R16 is a separate Skills change after CMS verification. Update opendash-skills/skills/opendash-theme-authoring/references/{core-catalog.json,theme-contract.md,studio-blocks-catalog.md}, cms-source.json and tests/test_sync.py against the verified CMS revision. Use opendash-theme-studio/theme_kit.py for read-only live discovery and record missing capabilities explicitly. Do not bundle private projects or publish 1.4.0.

### Verification Plan
- After intermediate slices run run-tests.py --check and Admin typecheck as applicable. Sync origin/main once for final Tier 1, Admin build, targeted Admin tests, run-tests.py --changed, diff checks and drift review.
- Exercise nested locks, sibling shifts, unchanged saves, unavailable nodes, administrator unlock, unauthorized saves, missing metadata, stale versions, atomic rollback, import dry-run/apply, revision restore, reset and HTML round trips. Browser check keyboard and drag actions, history, saved reload and rejected edits on an isolated site.
- Seed two locales, two archives, overlapping and empty terms, draft/private entries and different numeric IDs. Verify links, counts, manual order, translation gaps, pagination, exclusion toggle, empty results, SQL scaling, budgets and cache isolation across preview and frontend. Test REST/MCP discovery and Blueprint references. Regress existing lists and Commerce categories.
- R16 handoff updates documented examples and contract checks in Skills and rechecks live Studio discovery against the tested revision. Record exact SHAs, executed checks and gaps. No distribution tag or release.
