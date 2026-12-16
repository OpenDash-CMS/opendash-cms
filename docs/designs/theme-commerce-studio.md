# Responsive grids and Commerce layouts in Studio — R10, R11

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-13 — Owner approved all seven amendments and implementation of R10 and R11. No Skills 1.4.0 release.
**Goldfish Review:** One round on 4f8386d4. design_critic and implementation_readiness completed. Nine Major findings and one Nit addressed in A–G.
**Date:** 2026-12-13
**Author:** thientran2359
**Baseline:** 4f8386d4 · [Production readiness R07–R11](theme-production-readiness-master-plan.md) · [Builder policies](theme-builder-queries.md)

## Overview
A theme author can set how many cards fit across a screen and rearrange the required parts of an existing store layout in Studio. Saving edits the selected theme file and can change the live store immediately. Studio shows the file and its language scope before the author saves.

## The Problem
Both grids use core/grid_layout. The archive renderer mixes utility classes with an inline repeat rule whose scoped column variable can stay at the desktop value on narrow screens. Product lists already compute separate track values. A theme that sets its own mobile variables can conceal the difference. Commerce JSON layouts already pass through a separate Core validator and trusted renderer. Studio's ordinary template editor uses HTML regions and database overrides, so it cannot safely edit those files as ordinary pages.

## Goals
Give archive and product grids predictable defaults and matching preview and public output. Let administrators inspect and rearrange existing transaction layouts with the same route restrictions as the file editor. Preserve existing files until explicit save.

## Non-Goals
No new fields, migration, template override kind, theme creation, HTML editor, customer preview, pricing or order changes. No custom styling controls from R12, new REST or MCP operations, Skills publication or 1.4.0 release.

## Critical User Journeys (CUJs)
- Given an archive and a product list, when the author saves desktop/tablet/mobile columns of 4/2/1 and gaps of 24/16/0 px, then 320 and 390 px show 1 column with zero gap, 768 px shows 2 with 16 px and 1440 px shows 4 with 24 px. Reopening preserves values including zero.
- Given a folder theme with a default checkout and a localized checkout, when the author chooses the localized file, groups the summary and submit controls, saves and reopens, then only that file changes. Checkout still submits through the server. If another editor saved first, the draft remains available and the newer file stays intact.
- Given a theme with no layout for a route, when the author opens Commerce layouts, then Studio explains that the current source is outside this editor. It creates no file. An invalid tree shows the path and reason and cannot be saved.

## Technical Plan (Architecture)
R10 uses the product track calculation for core/archive-loop and core/product-list in grid mode. Below 768 px use mobile, from 768 to below 1024 use tablet and from 1024 use desktop. Clamp columns to 1–6 and gap to 0–64 px. Missing or scalar columns give desktop D (default 3), tablet min(D,2) and mobile 1. For an object, default desktop to 3, inherit tablet from desktop and default missing mobile to 1. Gap defaults to 24 and cascades desktop to tablet to mobile. Preserve sparse input and the field set's step. Related products retain their own default of 4.
Use one pure calculation in Engine. Emit resolved archive values on the node through existing scoped CSS and its --od-loop-cols and --od-loop-gap hooks at all three sizes. Prevent scalar field CSS or inline defaults overriding narrower tracks. Keep the existing spacing attributes, preserve the grid class, empty states, filters, pagination and selectors with or without the filter wrapper. Use the existing product grid stylesheet and variables. Verify computed styles before changing product rules. Archive must work without Commerce assets.
R11 adds a Commerce layouts entry in Studio Templates. On demand list the active theme via listThemeFiles. Accept exact templates/commerce/<slug>.json and templates/commerce/<locale>/<slug>.json entries from that response. Match the public renderer's lowercase locale then base lookup. Label base files as shared across languages without a specific file. Make changing the shared file an explicit choice when a localized file is missing. Show the selected theme, path, effective language, any disabled Commerce status and read-only reason. Never infer file names from arbitrary input or edit HTML fallbacks.
Use the seven routes in commerce_layout::required, including order-lookup for tracking at /orders/lookup. Parse BuilderDocument V1 in a constrained editor. Require each route leaf exactly once and no others. Only nonempty core/row, core/column and core/stack can group leaves. Checkout has one immovable core/checkout-form root. Require unique ASCII alphanumeric, underscore or hyphen IDs of 1–128 bytes, depth at most 8 and at most 512 nodes. Reject unknown fields, nonempty props, non-null metadata, wrong versions and unsupported shapes. Keep IDs on moves. Keep the Core parser authoritative for every write.
Show an accessible ordered tree and a schematic view with labels only. Offer move up/down, wrap one node or group adjacent siblings, change group type and ungroup with undo/redo. Allocate collision-free IDs for new groups. Validate each candidate before applying it. No arbitrary insertion, deletion, hiding, duplication, policy changes, HTML, links, live form submissions or access to customer data in this view. Suppress ordinary Builder shortcuts while editing. Keep R08 rules unchanged for other documents. A schematic cannot predict theme styling, so verify the public result separately.
Read via readThemeFile and retain the exact theme ID, path, content and ETag. Isolate drafts from ordinary templates. Guard close, navigation and language or theme changes when dirty. Reject stale asynchronous responses. Before explicit Save, check active identity and editability again, show the live effect and use saveThemeFile with CSRF and If-Match on the original resource. Never create, delete or auto-retry. Reuse file validation, admission, audit and runtime refresh. Show warnings and verify the saved resource by reading it back. Report a concurrent theme switch separately from a successful file write.
On 401, 409, 412, 422, 423, network loss or uncertain readback retain the draft and original identity in memory. Explain reload with confirmed discard or copy draft for recovery. Never silently rebase or overwrite. Disable double submission and prevent page unload while dirty where supported. Server-owned fragments, totals, validation, CSRF and route access checks remain in force.

### Approved amendments
A. Treat the configured count N as a ceiling for both grids. At content width W with gap G in pixels show max(1, min(N, floor((W + G) / (120 + G)))) tracks using CSS auto-fill with minimum min(W, max(120px, (W − (N − 1) × G) / N)) and maximum 1fr. Allow long text to wrap. Keep user values, rows and sliders unchanged. Test six columns with 64 px gaps at W=288 (one), W=1120 (six) and a single card.
B. Read getCommerceSettings().enabled in Admin/api/commerce.ts on open and immediately before PUT. Require positive status, matching active theme, exact listed path, text file and editable theme, entry and read result. Count zero PUTs on missing, disabled, unknown or failed checks. A toggle after preflight cannot be atomic with this API. Recheck state and is_active after saving and distinguish a confirmed file write from live visibility. Test toggles on both sides of preflight.
C. Extend Admin/features/editor/EditorDraftStore.ts with separate volatile recovery keyed by site, user, role, theme, locale and path. Keep original bytes, ETag and edited tree. Quarantine on 401. Fence stale responses by session epoch. Restore only to the reauthenticated owner after source verification. Different ETags enter conflict. Clear on site, account, role or explicit reset, confirmed discard or verified save. Exclude from autosave and shared Save. Test same and different users, late replies, reset and 412. Keep StudioWorkspace.tsx within 1394 lines using the hook.
D. Wrap any nonempty contiguous range with the same parent in order. Disable impossible moves and all changes to the checkout root. Accept null meta as absent. Reject objects for meta. For order-lookup, order-received and download-claim verify single-leaf wrap, type change, undo, redo, save and reopen. Test moves on cart, checkout and account.
E. S02 owns cms/l10n/opendash.pot and cms/l10n/vi.po for literal gettext labels, controls, accessible names, states and errors. Run node cms/scripts/check-i18n.mjs --strict and open the Vietnamese UI.
F. In cms/scripts/commerce_theme_baseline.py call studio_commerce_layouts_e2e.verify on shop-alpha after the existing COD assertion in --transactions with separate admin and shopper contexts. Run --context independently. In theme_layout_e2e.py measure /block-probe and the actual preview in a same-origin iframe with the site base, loaded styles and fonts. In cms/scripts/core_blocks_v3_and_studio_route_e2e.py use a separate Commerce-off treatment fixture with at least six published entries. Save and reopen archive:type:treatment. Measure /api/admin/studio/preview and /treatments at all seven widths.
G. Record the effective locale path on open. Relist before PUT and after readback. If a locale source appears or disappears, keep the draft and require explicit reselection before submitting. Never switch the write destination. After a concurrent change distinguish the saved file and the new effective file. Test a second session adding a locale file while the shared ETag remains unchanged.

## Alternatives Considered
Per-theme media queries would leave every new theme responsible for correcting the default. A new database override would need separate preview, export and precedence rules for files already portable with a theme. The existing file API keeps one source of truth. Its trade-off is direct publication and the risk of later replacement by a theme update. A general Builder canvas permits nodes that checkout rejects.

## Non-Functional Requirements
No extra database queries per card. Fetch files only inside the layout workflow. Reuse localized Admin controls with keyboard focus management and accessible errors. Keep file contents out of logs and persistent browser storage. Disable saving for known read-only, disabled or unknown status as specified in B. Preserve ordinary Studio navigation and file editing.

## Detailed Implementation Plan
### Target Files to Create/Modify
Paths below use Engine for cms/crates/opendash-engine/src/page, Server for cms/crates/opendash-server/src and Admin for cms/admin/src. New modules stay under 600 lines.

### S01 — R10 responsive grid output
- **Dependencies:** R07, core/grid_layout and existing responsive_i64_cascade_flags.
- **File Ownership:** Engine/blocks_layout_grid.rs owns resolve_grid_vars(props, default_cols, default_gap). Engine/blocks_commerce/mod.rs reuses it for existing consumers. Engine/scoped_css.rs emits archive breakpoints. Engine/blocks_archive_filters.rs combines padding and track declarations. Engine/blocks_archive.rs keeps utility classes consistent. Server/builtin_themes/opendash-commerce.css changes only if measured product output requires it.
- **Acceptance Criteria:** Unit cases cover absent, scalar, partial, explicit zero, full and bounded inputs. Test populated, filtered, padded and empty archive output. Existing product rows and sliders keep their behavior. No changes to persisted documents.
- **Rollback:** Revert the renderer and CSS changes together.

### S02 — R11 scoped layout editor
- **Dependencies:** R08 and the existing file API, Core commerce_layout and transaction_layout renderer. Independent of S01.
- **File Ownership:** Admin/studio/commerceLayout.ts defines route discovery, parseLayout, validateLayout and move/group operations. Admin/studio/StudioCommerceLayouts.tsx and Admin/studio/useCommerceLayout.ts own the dialog and file lifecycle. Admin/studio/StudioCustomizerNav.tsx exposes the entry. Admin/studio/StudioWorkspace.tsx connects the active theme, language, shortcuts and dirty guards. Reuse Admin/api/themeEditor.ts. cms/admin/scripts/test-studio-commerce.mjs checks route and edit contracts against Core fixtures.
- **Acceptance Criteria:** Open all seven routes without a write. Round-trip nested groups and ordering. Exercise missing or repeated controls, foreign nodes, form nesting, limits, invalid IDs, invalid props, stale loads, navigation, readonly and save failure. Prove that direct invalid file saves also fail.
- **Rollback:** Remove the Studio entry and editor. Valid saved JSON remains readable by the earlier CMS. Restore previous file bytes through the normal file editor with the latest ETag if the owner wants a content rollback.

### S03 — Combined verification
- **Dependencies:** S01 and S02.
- **File Ownership:** cms/scripts/theme_layout_e2e.py measures tracks. cms/scripts/commerce_transactions_e2e.py checks the public flow. New cms/scripts/studio_commerce_layouts_e2e.py drives Studio from cms/scripts/commerce_theme_baseline.py. docs/verification/theme-commerce-studio.md records results. docs/designs/SITEMAP.md tracks delivery.
- **Acceptance Criteria:** Complete the matrix below on disposable sites. Record tested SHA, actual widths and observed results separately from skipped checks.
- **Rollback:** Remove disposable fixtures and revert their harness wiring. Never change a shared demo to test orders.

### Verification Plan
Between slices run python3 cms/scripts/run-tests.py --check and npm --prefix cms/admin run typecheck for Admin edits. After one sync with origin/main run python3 cms/scripts/check-tier1-fast.py, git diff --check, npm --prefix cms/admin run build, node cms/admin/scripts/test-studio-commerce.mjs, python3 cms/scripts/run-tests.py --changed and the scoped Rust tests. Check drift before opening one draft PR.
Use a worktree debug binary and disposable site roots with commerce_theme_baseline.py --binary <path> --context and a separate --transactions run. Check computed tracks, gaps (within 1 px), actual first-row card count and horizontal overflow at 320, 390, 767, 768, 1023, 1024 and 1440 px on public and preview documents. Use enough cards, long titles, distinct grids on one page, a neutral theme without corrective CSS and an archive with Commerce disabled. Check scalar and responsive cases after save and reopen.
Drive actual Studio operations for each route according to D. Confirm scoped locale selection, unchanged base bytes, conflicting ETags, retained edits and denied writes. Exercise cart quantities and coupon failure, checkout for physical and digital carts, account access and order lookup. Assert required controls occur once when applicable, orders use server prices even with changed client amounts, and no private customer data enters Studio. Keep the earlier reverse-layout and invalid-save probes.
