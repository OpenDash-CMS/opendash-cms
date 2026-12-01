# Editable Starter Parts and Full-Document Theme Templates

- **Status:** Draft
- **Author:** Aster
- **Created:** 2026-12-01
- **Baseline SHA:** `54469b669`
- **Approved By:** Pending Owner design approval
- **Approval Evidence:** Research/design requested in chat 2026-12-01; full doctype/html/head/body authoring explicitly selected. Implementation not approved.
- **Goldfish Review:** Two rounds: design critic and codebase/readiness review; four Major findings repaired and focused Round 2 reports no remaining Major in repaired scopes. [Review record](reviews/studio-editable-theme-parts/goldfish_review_report.md).
- **Migrations:** None. Reuse theme-scoped `template_overrides` and its version preconditions.
- **New Dependencies:** None.

## Overview

Opening Header or Footer in Studio must load the same editable document that renders on the public site. The first save creates a site-owned override; opening and previewing do not write anything. Theme developers can author complete `single.html`, `archive.html`, `index.html` and other route templates, including doctype, html, head and body. These templates explicitly place shared parts.

Owner direction: move Header/Footer under `template-part/`; allow full-document templates rather than requiring a content fragment. This proposal requires approval before changing the product contracts and renderer.

## The Problem and Current Evidence

1. `cms/admin/src/studio/StudioWorkspace.tsx:393-430` hydrates an existing override, otherwise constructs `createStarterTemplateDocument`. It does not import the theme Header. The UI therefore offers a generic Heading instead of the displayed Header.
2. `storage/overrides/resolve_2axis/resolve_template_2axis_on_connection.rs:420-492` renders DB parts as Builder documents and theme parts as template strings. There is no theme-owned Builder part source.
3. `content_render/document_compose.rs:244-420` extracts the body and reconstructs the document, head and shell. Simply placing a full document in `single.html` does not grant the theme ownership of its head.
4. `storage/overrides/candidates/render_preview_part.rs:3-95` already handles mixed Theme/Builder graph boundaries in previews. Public theme composition must receive equivalent override-aware boundaries; flattening raw theme sources would bypass edited parts.
5. `opendash-core/src/builder_blocks/{parser.rs,tokens/parse.rs,tokens/serialize.rs}` already provides recursive `<!-- od:<block-id> ... -->` serialization and a parser. Reuse this codec; add strict schema-aware parsing instead of inventing another block language.
6. The built-in `opendash-starter` and example `opendash-starter-theme` are distinct packages. Both need an explicit update and independent visual baselines. Neither identity is renamed.

Paths in evidence items 2-4 are relative to `cms/crates/opendash-server/src/`.

## Goals

- Header/Footer open with their actual block tree and visual appearance, without an Initialize step.
- Preserve the current look of each starter package at desktop/tablet/mobile sizes, including dynamic menus, identity, theme options, locale URLs, search and CTA.
- Make Header/Footer reusable parts in `template-part/` and honor their DB overrides wherever templates reference them.
- Let trusted theme route templates own the complete document and explicit part placement.
- Preserve existing site customizations and legacy fragment themes.
- Keep the Section → Row → Column → Element builder structure and existing save/reset/auth/cache rules.

## Non-Goals

- Automatic conversion of arbitrary HTML, JavaScript or MiniJinja control flow into editable blocks.
- A visual editor for doctype/head or arbitrary route-template source code.
- Converting every route template into a Builder document.
- PHP execution, WordPress file compatibility or a new plugin ABI.
- Writing theme files when an administrator saves Studio, auto-applying this change to the running demo, or overwriting existing DB overrides.

## Critical User Journeys (CUJs)

1. **First open:** Given an untouched starter Header, opening Studio shows its real layout and editable nodes. Public and preview output match under the same locale/options/viewport. No DB row or dirty state is created.
2. **Edit and reopen:** Change a visible Header property or move a component; preview updates. Save once, reopen, and retain the change. All pages referencing Header use it; templates omitting Header do not gain one.
3. **Reset:** Restore defaults deletes only the selected scoped override with the existing version check. Studio reloads the current theme document; the public site matches it.
4. **Existing override:** Opening a previously saved custom Header loads it unchanged. The new default never replaces it silently.
5. **Full document:** A single template authors doctype/html/head/body and calls shared parts. Output contains exactly one document shell, core integrations once and Header/Footer only at the declared positions.
6. **Unsupported HTML part:** A normal HTML part remains previewable. Studio explicitly says it has no editable block definition. Replacing it with a blank Builder is a separately labeled, confirmed action, never the default Edit action.

## Technical Plan (Architecture)

```mermaid
flowchart LR
  File["template-part/header.html · block source"] --> Parse["Validated Builder document"]
  Parse --> Resolve["Effective part resolver"]
  DB["Site override, when saved"] --> Resolve
  Resolve --> Studio["Studio tree + preview"]
  Resolve --> Root["Full HTML template calls od_part"]
  Root --> Output["One document + core integrations"]
```

### 1. Explicit source and document formats

Extend Theme Format V1 additively; no SQL migration and no global format bump:

- `part_formats: { "header": "blocks", "footer": "blocks" }`; absent keys mean `html`. Every key must exist in `parts`. Paths remain the existing `parts` string mapping, now `template-part/header.html` and `template-part/footer.html`.
- `document_mode: "full" | "fragment"` on each route-template declaration and page-layout declaration. Absence means `fragment` for installed themes. A full page-layout is a document root in its own right; it is not nested inside another full template.
- Other partials remain ordinary HTML. Full-document files are never legal as template parts or declarative block render fragments.

A `blocks` part file contains the existing canonical comment-block syntax, not rendered HTML plus a parallel JSON file. Parse it directly into a BuilderDocument at package validation/loading. The public renderer and Studio both consume this parsed document. Do not run MiniJinja on comment JSON. Dynamic data is resolved by registered block renderers.

Add `parse_blocks_strict_with_schemas` to the existing pure Rust codec. It uses the supplied effective registry, rejects malformed markers, recovery/hoisting, unknown or disallowed nodes, duplicate IDs, invalid props, text outside declared text nodes, slot misuse and resource-limit violations. Keep the existing lenient entry-recovery API unchanged. Validate serialize/parse round trips for default documents.

### 2. One resolver for HTML and Builder part edges

Represent a resolved part as `SiteBuilder`, `ThemeBuilder` or `ThemeHtml`. Precedence: transient editor document for the selected part during preview → theme-scoped DB override → active theme default → existing missing-part behavior. Resolve against one captured theme/catalog/locale snapshot.

Use the existing `render_public_builder`/`render_preview_builder` paths for ThemeBuilder as well as SiteBuilder. Public HTML `od_part` calls must resolve through this graph, including HTML → Builder → HTML and nested references; they must not compile a hard-coded raw Header into every page.

Pre-render asynchronous Builder boundaries while holding the existing read transaction, then give only core-produced opaque fragments to synchronous template evaluation. Keep contiguous HTML-template expansion where useful, but stop at any DB/Builder boundary. Never grant user strings a general safe-HTML bypass. Share cycle/depth/expansion budgets across both source types: existing part depth 3, expansions 32, Builder depth/size and rendered-byte limits. Charge repeated occurrences, include dependency fingerprints and SiteCacheEpoch in cache keys, and propagate form, block-JS, popup and media requirements from children.

Do not query the database from MiniJinja helpers. Do not add SQL outside storage. Apply identical graph and annotation behavior to public pages, part previews, route previews and saved overrides.

### 3. Starter documents and editable components

Move each package's Header/Footer files to `template-part/` and update its manifest and packaging references. Convert those two files into native comment-block documents. Keep structural Section/Row/Column nodes; preserve semantic header/footer landmarks once through part rendering, rather than adding nested landmarks in leaf blocks.

Use package-owned declarative leaf blocks to preserve each starter's existing markup and option behavior where core blocks cannot reproduce it. Each has `blocks/<slug>/{block.json,render.html}`, appearance fields and content-source controls. Search, language and CTA must be individually selectable. The seven blocks per package are: header-brand, header-navigation, header-search, header-language, header-cta, footer-brand, footer-navigation. Use the effective package namespace, existing field types, icon/menu/locale/link render APIs and option hydration. Each schema has explicit template/part contexts and allowed Column parent. No new free-form expression or binding language.

A field's source choice is `theme` (default, reads the original option/site/menu value at render time) or `custom` (typed value in props). Theme mode preserves current behavior; custom mode is an intentional override. Define separate source selectors for independently editable values, not one switch for an entire component. Menus retain slot selection; locale links and search action URLs always use existing locale routing APIs. Theme defaults must not snapshot rendered text or menu entries into props.

Reuse existing structural controls: Section `content_width` (boxed/wide/full), padding/margin/background; Row gap and alignment; Column span, text_align/v_align and padding. Do not introduce a second width or spacing schema. Add only Section `tag`, a select enum `section|header|footer`, default `section`, non-responsive. `header`/`footer` values are valid only on a root Section of the matching `part:header`/`part:footer`; each shipped default uses exactly one matching landmark. The native renderer emits that tag instead of section. The part resolver adds no additional landmark wrapper. Existing Section defaults and persisted ASTs keep section. Package CSS scoped to each starter's parts reconciles native wrappers with the old markup; typed controls take precedence through existing CSS variables. No arbitrary Tailwind strings replace editable controls. Preserve user changes to these controls after save.

The dynamic data bridge is explicit, since current declarative blocks lack site/locale/search input. Add read-only `PartBlockContext` to `BlockRenderInputs` and forward it from `BuilderTemplateContext` through `page/node_renderer.rs`. Expose only `site.{title,tagline}`, `locale.{language_tag,direction,home_url,search_url,links}`, and `search.{query,active}`. Each locale link contains public label/code/url/current fields computed by the existing locale-target resolver for the current route, not guessed from path concatenation. Missing translation follows the existing resolver's fallback. The language leaf renders this list directly and does not recursively embed the old language-switcher HTML part. Search query is the current normalized query, auto-escaped; the action is the resolved locale search URL. Never pass the full server context, private options, secrets, unpublished entries or unchecked URLs. Use the same projected snapshot for public and preview, including transient site/options changes. Extend block URL provenance scopes for these core-produced locale URLs and typed custom link fields; retain URL scheme/media ACL checks. This bridge changes no plugin ABI.

### 4. Studio opens the effective document

Add authenticated read `GET /api/admin/studio/template-document?target=<canonical-key>&preview_locale=<locale>`. The response includes target, effective source, editable flag, document or null, override id/version, active theme id and revision digest, and a source token. A missing theme/default must be explicit; never substitute Page title while claiming to edit a real Header.

`StudioTargetsResponse` exposes `editor_kind: builder | html` (derived from effective source; an existing DB override is builder even if the theme default is HTML). Keep list responses lightweight; fetch the selected document only.

Studio hydrates the resolved document on selection, clears dirty state and enables editing immediately for builder sources. Unsaved changes remain local/in preview. Preserve existing draft recovery, 401/412 behavior, undo/redo, translation context and unsaved-navigation guards.

Every save, including first creation, existing override updates and explicit HTML replacement, uses the existing PUT path with required JSON `source_token: string` alongside target/document. `TemplateOverrideSaveInput` and the Admin API types must accept it. The read endpoint returns `source_token` as a lowercase 64-character SHA-256 digest of a canonical versioned tuple: target key, active theme scope/id, revision digest, effective source kind, and override id/version or explicit absent markers. Recompute the expected tuple under the admitted write transaction; never trust tuple fields supplied by the client. The token is a freshness marker, not an authorization secret. Missing token returns 428, malformed token 400, and token mismatch 412. Existing-row saves additionally require If-Match; missing it returns the existing 428 and stale versions return 412. Old callers must fetch the document endpoint/token before writing; token-free writes are deliberately rejected. Include the new token in the successful save response so consecutive saves do not require a second read. No persistent column is needed.

This fences same-version rows in different themes, first-save races and delete/recreate with version reuse. On any mismatch Studio keeps the local draft and requests reload/reconciliation rather than overwriting the current source. Apply the same active-theme/identity token fence to reset through a `source_token` field in its request, alongside the existing id/version check; reset still deletes only the requested row and reloads current defaults. For HTML replacement the document endpoint supplies a token even though its editable document is null. Theme update/switch invalidates the token. Existing integrations/tests using template writes or resets must adopt the read-token-write flow in this feature.

Display `Theme default · Editable` until first save, `Site customization` after save, and `Unsaved changes` independently. The source badge describes persisted state, not the unsaved preview source. HTML-only parts offer settings/source guidance and an explicit “Replace with a new Builder layout” action with a replacement warning.

### 5. Complete documents owned by route templates

A full template uses this conceptual structure (illustrative API, not implemented):

```html
<!doctype html>
<html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  {{ od_head() }}
</head>
<body>
  {{ od_part("header") }}
  <main><!-- template-specific content; od_content() for entry roots --></main>
  {{ od_part("footer") }}
  {{ od_footer() }}
</body>
</html>
```

The locale property names above are proposed aliases backed by existing resolved locale values. `od_head()` emits core SEO/title/robots/canonical/hreflang/OG/JSON-LD, enqueued styles/head scripts and head-hook insertion marker. `od_footer()` emits enqueued footer scripts, required block scripts and footer-hook marker; it does not render the Footer part. These names are distinct from `od_part("footer")`.

Extract core integration generation from `document_compose.rs` so fragment and full paths call the same implementation. Keep core SEO authoritative: full templates cannot add a second title, canonical, robots, hreflang, OG or JSON-LD block. Theme-specific additional metadata remains allowed. Theme owns charset/viewport (exactly one each); core integration does not emit a duplicate pair in full mode. Require UTF-8, one doctype/html/head/body, one od_head in head and one od_footer at the end of body, before closing body. Reject nesting, repeated/missing reserved integrations, duplicate reserved SEO metadata and full documents inside parts at validation; recheck final structural output after template evaluation. Require exactly one entry-content insertion for entry roots, and the existing target-specific slot rules elsewhere.

Full mode bypasses legacy document reconstruction and automatic Header/Footer insertion. Preserve authored document attributes, allowed custom head metadata, script order and stylesheet order under the existing trusted-theme policy. Apply CSP, media ACL checks, authorized fragment handling, route body classes, locale/dir invariants and render hooks through a finalizer that validates/enriches the owned document without dropping its head or adding a second shell. Core-generated HTML integration slots use internal tokens, never string interpolation marked globally safe. Reject malformed full documents with file/line/column diagnostics; do not silently reinterpret them as fragments.

Document ownership follows the winning resolver candidate, not a scan for '<html'. Preserve candidate priority. A winning full page layout is the root, receives entry content, and places or omits parts explicitly. A winning fragment route/layout or DB Builder template retains the current core-owned frame and shell policy. Thus existing page/template DB overrides continue working; they are not wrapped in the new single.html. Full templates do not expand a second document root. For starter page-layouts, convert default/full-width to full roots with Header/Footer calls, and Canvas to a full root without them. Canvas `chrome:none` remains explicit and is checked against shell-part use. Public extension routes with layout:theme, search, 404, index/home, entry, archive and taxonomy must all dispatch through the ownership result.

### 6. Format boundaries, lifecycle and safety

- Keep default mode fragment for existing packages. Root header.html/footer.html remain accepted for those packages; only shipped starters adopt the new location. No mandatory site migration.
- Update both folder/ZIP ingestion, dev watcher/sync, built-in fallback installation, CLI --check-theme, package digest inputs, blueprint/package handling and backup/restore validation for part format metadata. Loading must not silently drop malformed block parts.
- Existing DB overrides win unchanged, remain theme-scoped and survive upgrade/theme switches. Upgrading updates defaults only. The running demo is never updated by this design task.
- Package registry/catalog validation must use all declared blocks before parsing parts. Offline validation uses schema structure without requiring an installed site; site-level media/menu/reference access is checked in the existing activation/save/preview paths.
- Parts are part of the package, not independent DB writers. Reuse AdmittedMutation, CSRF and admin access for saves/reset and read authentication for the document endpoint. Tokens are freshness evidence, not authorization.
- Preview uses the public graph renderer with editor annotations and the existing iframe/CSP policy. Do not compare previews using placeholder data to a public page using live data and call it fidelity.
- Trusted theme markup retains ADR-0020 behavior. This proposal does not loosen editor/visitor sanitization or introduce arbitrary raw HTML props.

## Alternatives Considered

- **Move files only:** fixes organization but does not make HTML editable. Insufficient for the reported problem.
- **HTML plus a separate default AST:** two independently maintained Header definitions can drift. Prefer a single comment-block file consumed by both renderers.
- **Generic HTML-to-block conversion:** cannot preserve arbitrary conditions, scripts or dynamic data reliably. Outside this feature.
- **Edit the Header as one opaque HTML block:** cannot select/reorder the expected Header elements. Fails the editing journey.
- **Keep only a core-owned document shell:** simpler integration but does not satisfy the Owner's explicit full-document selection. Preserve it solely for existing fragment sources.

## Non-Functional Requirements

No new dependencies or migrations. Read-only open must make zero durable writes. Resolve graph/catalog once per request snapshot and reuse parsed documents by package digest; no per-node storage reads. Match baseline screenshots at 1440, 768 and 390 CSS pixels with fonts loaded and animations disabled; compare the Header/Footer regions at the same content/state, allowing at most 0.5% pixels outside a small antialiasing tolerance. Additionally check DOM geometry, accessible landmarks, search submission, locale/menu links and focus behavior; screenshots alone are insufficient. Match old public output before/after starter conversion, and public/Studio output after conversion. Every new .rs/.ts/.tsx file stays under 600 LOC; split existing oversized orchestrators by named responsibility.

## Risks and Trade-offs

Full-document ownership affects every public render entry point and SEO/assets/hooks; it is larger than a Header-only UI change. Retaining explicit fragment mode bounds migration risk. Native wrappers can alter layout, hence the old-site visual baseline is mandatory before conversion. Dynamic source controls add UI complexity, but preserve Options/Menu behavior without hard-coding values. The first implementation proves fidelity for the two shipped starters; arbitrary HTML themes must provide a block source before Studio can edit their layout.

## Detailed Implementation Plan

### Slice S01: Contracts, typed part sources and strict codec

**Dependencies:** Owner approval; no prior slice.

**File Ownership:** Modify `cms/crates/opendash-core/src/theme/{declarations.rs,enqueue.rs}`, `cms/crates/opendash-core/src/builder_blocks/{parser.rs,tokens/parse.rs}`, `cms/crates/opendash-server/src/theme/{types.rs,package.rs}`, `cms/crates/opendash-server/src/storage/theme/{types.rs,read/activate_revision.rs}`. Create named `theme/part_sources.rs` and core codec tests. Modify `cms/crates/opendash-server/src/dev_mode/{types.rs,service.rs}` alongside all ActiveTheme initialization sites. Update generated/documented theme schema through its existing Rust schema owner when exposed; list any newly discovered owning file before implementation.

**Acceptance Criteria:** Validate explicit formats and full/fragment modes, strict schema-aware comment codec, offline check diagnostics and parsed-source loading. Existing packages default to fragment/html and continue to load. No DB migration or dependency.

**Rollback:** Remove additive contracts/dispatch before adoption; leave existing package parsing intact.

### Slice S02: Shared graph resolution and document ownership

**Dependencies:** S01.

**File Ownership:** Modify `cms/crates/opendash-server/src/storage/overrides/{studio_preview.rs,template_preview_data.rs,resolve_2axis/resolve_template_2axis_on_connection.rs,resolve_2axis/render_public_builder.rs,candidates/render_preview_part.rs,candidates/preview_studio_with_cache_and_locale.rs,candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}`, `template_sec/{policy/composition_cache.rs,policy/environment.rs,policy/preview.rs,policy/block_render.rs,policy/block_url_scopes.rs,composition/composition_calls.rs,composition/ast_validation.rs}`, `content_render/{document_compose.rs,template_types.rs}`, `page/{node_renderer.rs,blocks_layout.rs,cache_types/types.rs}`, `builtin_blocks/section/block.json`, `opendash-core/src/builder/validation/checks.rs` (this last path is relative to `cms/crates/`), `document/{mod.rs,types.rs,head_and_seo.rs,normalize/tokenize_and_normalize.rs}`. Create `content_render/document_integrations.rs`, `document/full_document.rs`, `storage/overrides/part_sources.rs`; add focused unit/integration tests. Modify public route dispatchers and extension theme layout listed below.

**Acceptance Criteria:** All source boundaries honor overrides and budgets. Full documents own shell and keep author head/body; fragment roots retain old behavior; assets/SEO/hooks and generated JS are inserted once. Page layout/Canvas semantics are deterministic in public and preview.

**Rollback:** Disable new full-mode dispatch and restore fragment starter package versions; do not delete overrides.

### Slice S03: Studio effective-document editing and conflict safety

**Dependencies:** S01-S02.

**File Ownership:** Create `cms/crates/opendash-server/src/storage/overrides/template_document.rs`, `cms/crates/opendash-server/src/routes/themes/template_document.rs`, `cms/admin/src/studio/useStudioTemplateDocument.ts`. Modify `cms/crates/opendash-server/src/{app.rs,routes/themes/mod.rs,routes/themes/types.rs,routes/themes/packages_and_overrides/override_if_match.rs,storage/overrides/mod.rs,storage/overrides/studio_preview.rs}`, `cms/admin/src/{api/studio.ts,api/builder.ts,studio/StudioWorkspace.tsx,studio/StudioCustomizerNav.tsx,studio/StudioTargetList.tsx,studio/useStudioMode1Controller.ts}`. Add English/Vietnamese messages in the existing locale catalogs.

**Acceptance Criteria:** No generic initialization for theme Builder parts, zero-write open, persisted/dirty sources distinguishable, every-save source token, reset identity fence and subsequent If-Match protection tested, 401/412 retains drafts, reset reloads current defaults, HTML replacement is explicit.

**Rollback:** Revert Studio entry behavior without deleting existing overrides; keep read API additive until clients roll back.

### Slice S04: Starter conversion, package conformance and final verification

**Dependencies:** S01-S03.

**File Ownership:** In both `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` and `cms/examples/themes/opendash-starter-theme/`, modify `theme.json` (bump each package version from 1.0.0 to 1.1.0), `assets/style.css`, all nine route templates (`index.html`, `page.html`, `single.html`, `single-post.html`, `archive.html`, `archive-post.html`, `taxonomy.html`, `search.html`, `404.html`) and `page-layouts/{default.html,full-width.html,canvas.html}`; move/convert root `header.html` and `footer.html` into `template-part/`. Create the seven component block.json/render.html pairs enumerated in section 3 for each package. Modify `cms/crates/opendash-server/src/builtin_themes/mod.rs` embedded inventory, package/read/dev tests and relevant schema/CLI tests. Create `cms/scripts/studio_editable_parts_e2e.py` and `cms/scripts/theme_full_documents_e2e.py`. Modify `docs/{product/PRODUCT_REQUIREMENTS.md,contracts/CORE_FOUNDATION.md,contracts/M5_THEME_TEMPLATES.md,contracts/M8_WRITER_INVENTORY.md,designs/SITEMAP.md}` and create implementation verification record under `docs/verification/`.

**Acceptance Criteria:** Both starters preserve their own pre-change Header/Footer appearance and behavior. Editing/save/reopen/reset works; full-document pages retain functional SEO/assets/hooks and correct document structure. Old packages/DB overrides still render. All final Tier 1 checks pass on recorded feature SHA.

**Rollback:** Restore prior starter package assets through the normal update path; keep site-owned records intact. User authorizes any demo update separately.

### Target Files to Create/Modify: Cross-cutting dispatch inventory

The slice lists above are ownership declarations. All paths under S02 without a prefix are relative to `cms/crates/opendash-server/src/`. Additional existing render dispatch files requiring S02 changes are `routes/public_content/{index_home_render.rs,search_render.rs}`, `routes/public_content/assets_and_sitemap/{render_entry_response_with_cache.rs,enqueued_for_route.rs}`, `routes/extensions/theme_layout.rs`; update each to consume typed document ownership rather than always invoke the legacy shell composer. Update `dev_mode/service.rs` and `dev_mode/types.rs` snapshot handling if declared there; follow actual compile-time ActiveTheme constructors rather than storing a second unverified representation. The implementation must enumerate any discovered additional owning file in this plan before modifying it.

### Verification Plan

Design stage: inspect current source, run document link/path checks, `check-plans.py`, `git diff --check`, and rebuild the docs graph. Do not build a binary or claim feature behavior is tested.

Intermediate S01-S03: only `python3 cms/scripts/run-tests.py --check`, plus `npm --prefix cms/admin run typecheck` when Admin changes, then slice checkpoints. No intermediate build/test batches.

Final S04: run standards and plans checks with their self-tests, agent-artifacts check, cargo fmt --all --check, Admin build and strict i18n, `run-tests.py --changed`, both new E2E scripts and scoped existing starter/studio/search regressions, `git diff --check`. Use a temporary site and dynamic ports, never demo port 18766 or demo runtime data. Record commands, SHA, PASS/FAIL/NOT RUN and visual artifacts.

Regression matrix: HTML/blocks parts; HTML→Builder→HTML nesting and cycles; DB overrides at nested edges; first-save race/theme switch/changed default; existing-save theme switch with equal row versions; reset/recreate identity reuse; missing/malformed source tokens; save/reopen/reset/draft recovery; English/Vietnamese; desktop/tablet/mobile; empty/multi-item menus; search enabled/disabled; CTA/theme-option source vs custom values; footer identity and copyright; current search-query preservation and route-specific locale alternates; UTF-8 metadata; full/fragment root and Canvas; single/page/index/archive/taxonomy/search/404/extension routes; duplicate/missing integration rejection; asset order/block scripts/form/media propagation; folder/ZIP/embedded/dev reload/update/backup/restore; old overrides and unavailable theme block diagnostics.

Release Tier 2 remains separately scheduled and is not part of this design task.

## Design-stage Validation Record

Research baseline: `54469b669`, isolated branch `feat/studio-editable-theme-parts`. No production implementation or runtime data changed. `check-plans.py` and `git diff --check` passed during drafting; final checkpoint records the document checks. No Rust/Admin/E2E tests or builds were run for this design-only change.

`node cms/scripts/codegraph-index-docs.mjs` was attempted and exited 1 because the configured CodeGraph engine was not installed at the expected path. The MCP code lookup also reported the project unavailable; source research used direct current files. No installation or index creation was attempted. Docs indexing remains an environment-dependent follow-up, not completed work.

## Research References

- [WordPress classic post templates](https://developer.wordpress.org/themes/classic-themes/templates/post-template-files/): single.php can call get_header/get_footer.
- [WordPress block template parts](https://developer.wordpress.org/themes/templates/template-parts/): reusable parts and editable block markup.
- [WordPress template introduction](https://developer.wordpress.org/themes/templates/introduction-to-templates/): block themes can leave the standard outer document to WordPress. OpenDash's proposed full-document mode follows the Owner's explicit choice, rather than claiming all WordPress themes author that shell.
