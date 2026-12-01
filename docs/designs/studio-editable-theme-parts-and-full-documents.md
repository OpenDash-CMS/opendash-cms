# Full HTML Templates with Editable Studio Layout Regions

- **Status:** Verified
- **Author:** Aster
- **Created:** 2026-12-01
- **Baseline SHA:** `54469b669`
- **Approved By:** Owner
- **Approval Evidence:** Owner chat 2026-12-01: “Duyệt thiết kế nhé, bạn triển khai trọn gói luôn đi”, explicitly including Studio Header/Footer/Single/Index/Archive and per-theme isolation.
- **Goldfish Review:** Revised architecture: one full independent design review plus one focused repair review; cross-context fallback Major repaired, no remaining Major reported. Prior revision also had design/codebase review. [Previous review record](reviews/studio-editable-theme-parts/goldfish_review_report.md).
- **Migrations:** None. Reuse theme-scoped `template_overrides`; its ast_json stores an explicitly versioned template-layout envelope. No SQL migration number required.
- **New Dependencies:** None.
- **Merge Approval:** Owner chat 2026-12-01: “Duyệt merge PR #651 nhé. Bạn merge, dọn worktree rồi cập nhật demo để mình thử trực tiếp luôn.”
- **Merged PR:** [#651](https://github.com/thientran2359/opendash-cms/pull/651), `f2f3309e88488f8f7bf687fc4f4b193c0c128901`.

## Overview

Opening Header, Footer or a route template in Studio must load the same editable layout document that renders on the public site. The first save creates a site-owned override; opening and previewing do not write anything. Theme developers can author complete `single.html`, `archive.html`, `index.html` and other route templates, including doctype, html, head and body. These templates explicitly place shared parts.

Owner direction: move Header/Footer under `template-part/`; require full-document templates with no legacy fragment rendering; make the layout inside main editable for Single, Index, Archive and other route/layout templates. The experimental project does not require old-theme compatibility. Owner approved this direction before implementation; merge remains a separate Owner gate.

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
- Remove the legacy root-fragment path entirely. All route/page-layout roots are full HTML documents.
- Edit the main layout of every shipped route/page-layout in Studio; keep document shell source separate from layout overrides.
- Keep the Section → Row → Column → Element builder structure and existing save/reset/auth/cache rules.

## Non-Goals

- Automatic conversion of arbitrary HTML, JavaScript or MiniJinja control flow into editable blocks.
- A visual editor for doctype/head or arbitrary route-template source code.
- Editing arbitrary template source as blocks. Only explicitly marked main regions and block parts are editable; the complete HTML file remains the document root.
- PHP execution, WordPress file compatibility or a new plugin ABI.
- Writing theme files when an administrator saves Studio, auto-applying this change to the running demo, or overwriting existing DB overrides.

## Critical User Journeys (CUJs)

1. **First open:** Given an untouched starter Header, opening Studio shows its real layout and editable nodes. Public and preview output match under the same locale/options/viewport. No DB row or dirty state is created.
2. **Edit and reopen:** Change a visible Header property or move a component; preview updates. Save once, reopen, and retain the change. All pages referencing Header use it; templates omitting Header do not gain one.
3. **Reset:** Restore defaults deletes only the selected scoped override with the existing version check. Studio reloads the current theme document; the public site matches it.
4. **Existing new-format override:** Opening a saved layout restores that exact region document. Old-format overrides are reported as incompatible, never rendered or automatically converted.
5. **Full document:** A single template authors doctype/html/head/body and calls shared parts. Output contains exactly one document shell, core integrations once and Header/Footer only at the declared positions.
6. **Single/Index/Archive layout:** Opening Single exposes its dynamic title/content blocks; opening Archive or Index exposes its headings, query loop and pagination. Save changes the shared layout, not entry content, queries or permissions unless their explicit block controls were edited.
7. **Unsupported HTML part:** A normal HTML part remains previewable. Studio explicitly says it has no editable block definition. Replacing it with a blank Builder is a separately labeled, confirmed action, never the default Edit action.

## Technical Plan (Architecture)

```mermaid
flowchart LR
  File["Header/Footer blocks or root main-region blocks"] --> Parse["Validated Builder document"]
  Parse --> Resolve["Effective part resolver"]
  DB["Matching region override, when saved"] --> Resolve
  Resolve --> Studio["Studio tree + preview"]
  Resolve --> Root["Full HTML root inserts main region and parts"]
  Root --> Output["One document + core integrations"]
```

### 1. Full-document roots and explicit editable sources

All declared route templates and page-layout templates must be complete doctype/html/head/body documents. There is no document_mode switch, default fragment mode, missing-doctype inference or compatibility renderer. Retire the old shell composer after extracting reusable integration builders. Plain HTML remains valid for reusable parts and block render templates, which are never document roots.

Keep `parts` as key-to-file strings and add `part_formats: {"header":"blocks","footer":"blocks"}`; omitted part keys mean ordinary HTML partials. Both shipped starters declare `template-part/header.html` and `template-part/footer.html` as blocks. A block part uses the existing canonical comment-block syntax, with no mirrored JSON definition and no MiniJinja evaluation inside comment JSON.

Every route/layout file declares exactly one static editable region named main, directly inside its sole main element. Fixed boundary syntax:

```html
<main class="site-main">
  <!-- od:layout {"key":"main"} -->
  <!-- od:core/section {"id":"single-section"} -->
    <!-- od:core/row {"id":"single-row"} -->
      <!-- od:core/column {"id":"single-column"} -->
        <!-- od:core/entry-title {"id":"single-title","props":{"tag":"h1"}} /-->
        <!-- od:core/entry-content {"id":"single-content"} /-->
      <!-- /od:core/column -->
    <!-- /od:core/row -->
  <!-- /od:core/section -->
  <!-- /od:layout -->
</main>
```

The outer main and shell remain authored HTML. The interior uses the existing BlockNode/BuilderDocument format. Entry Title renders the current entry title; Entry Content occupies the existing entry-content slot. The example is illustrative syntax, not implementation. A Studio user edits the inner tree and its spacing/colors/columns; changing main's source attributes or moving the region in the shell is a developer file edit.

Before MiniJinja compilation, a dedicated hybrid-source parser extracts the region byte range, parses the interior with the strict schema-aware block codec, and replaces it with one core-controlled composition boundary. Boundary comments are not block nodes. Reject duplicate, missing, nested or unclosed regions, different keys, free-form HTML outside declared core/text content, conditional/looped markers, and placement outside main. Do not locate these regions with a runtime string replacement over rendered user data. Source diagnostics retain original file/line/column offsets. Template-declared parts use the same strict codec but have no layout boundary markers.

Add parse_blocks_strict_with_schemas to the existing pure Rust codec: reject recovery/hoisting, malformed markers, duplicate IDs, unknown/disallowed blocks, invalid props and resource limits. Keep lenient entry-content recovery separate. Read-only parsing/loading never creates overrides.

### 2. One resolver for HTML and Builder part edges

Separate root selection from override selection. Choose the winning full HTML root from the active theme candidate chain first; then apply only its matching main-layout override. A DB Builder document never replaces a full root or causes selection of the old shell composer. Do not let a generic override leapfrog a more specific declared root. Filter candidates by semantic family before root selection: entry (Single/SingleCustom/Singular/Page/PageLayout), listing (Index/Archive/Taxonomy), Search and NotFound. Index is listing-only and is no longer a universal fallback for entry/search/404 requests. Entry candidates require their effective main entry slot; Search requires its search-results behavior; NotFound retains 404 status and not-found layout. If no compatible active-theme root exists, choose an embedded native core full document for that request family, using a separate reserved fallback identity; do not apply a differently keyed theme override to it. These read-only core roots use the same full-document finalizer; their body is produced by the native core route renderer and is not exposed as an editable theme AST. This is not a theme-fragment compatibility path. Native theme targets remain selectable only when backed by a declared root; missing-root Studio shows the actual fallback as read-only with a source diagnostic, rather than offering an override that public rendering would ignore. Each root has its own canonical template target; changing Single does not implicitly change a selected single-post template.

Represent a resolved part as `SiteBuilder`, `ThemeBuilder` or `ThemeHtml`. Precedence: transient editor document for the selected part during preview → theme-scoped DB override → active theme default → existing missing-part behavior. Resolve against one captured theme/catalog/locale snapshot.

Use the existing `render_public_builder`/`render_preview_builder` paths for ThemeBuilder as well as SiteBuilder. Public HTML `od_part` calls must resolve through this graph, including HTML → Builder → HTML and nested references; they must not compile a hard-coded raw Header into every page.

Pre-render asynchronous Builder boundaries while holding the existing read transaction, then give only core-produced opaque fragments to synchronous template evaluation. Keep contiguous HTML-template expansion where useful, but stop at any DB/Builder boundary. Never grant user strings a general safe-HTML bypass. Share cycle/depth/expansion budgets across both source types: existing part depth 3, expansions 32, Builder depth/size and rendered-byte limits. Charge repeated occurrences, include dependency fingerprints and SiteCacheEpoch in cache keys, and propagate form, block-JS, popup and media requirements from children.

Do not query the database from MiniJinja helpers. Do not add SQL outside storage. Apply identical graph and annotation behavior to public pages, part previews, route previews and saved overrides.

### 2a. Per-theme database prefix (Owner clarification, 2026-12-01)

Every persisted Studio layout belongs to a stable theme_id namespace. Logical keys are `theme:<theme_id>:<canonical_target_key>#<region>`; use `#main` for route layouts and `#part` for whole parts. For example, `theme:opendash-starter:single#main` and `theme:opendash-starter-theme:single#main` are different records, as are their Header/Footer keys.

Physically reuse the existing table and composite identity: base_theme_scope = exact theme_id, canonical_target_key = existing typed target key, with region_key in the versioned payload (one main region per root, so no additional unique-index column is needed). This is the storage representation of the per-theme prefix; do not create a table per theme or use theme version, folder name or display name as its identity. Keep theme scope and typed route key separate in SQL, rather than passing the composite display key to the core candidate parser.

All list/read/preview/save/reset/reference availability paths require exact nonempty theme scope. Remove the existing `base_theme_scope IN (?, '')` global fallback from get/list; empty-scope rows are incompatible diagnostic-only records and are never applied to any theme. No copy-on-read or automatic copying of layouts when changing themes. Both the scope and record id/version must match on updates and reset, even when the target string is the same. Scope comes from the captured server-side active-theme snapshot and is revalidated in the admitted write transaction.

Switch A → B shows only B defaults/customizations; switch back to A restores A customizations. Updating A keeps its namespace because theme_id is unchanged; revision digest still fences stale saves. Cache keys, editor draft identities and source tokens include theme_id, target and region, preventing unsaved drafts as well as saved layouts leaking across themes. Core fallback roots use a reserved read-only identity and never write under an empty theme prefix.

Required regressions: save distinct Header and Single/main layouts in two themes with equal row versions; switch A/B/A; list/open/preview show only the active namespace; reset A leaves B intact; update A preserves A identity; reject cross-theme id/token saves/resets; ignore global empty-scope overrides; never restore A's local unsaved draft into B.

### 3. Starter documents and editable components

Move each package's Header/Footer files to `template-part/` and update its manifest and packaging references. Convert those two files into native comment-block documents. Keep structural Section/Row/Column nodes; preserve semantic header/footer landmarks once through part rendering, rather than adding nested landmarks in leaf blocks.

Use package-owned declarative leaf blocks to preserve each starter's existing markup and option behavior where core blocks cannot reproduce it. Each has `blocks/<slug>/{block.json,render.html}`, appearance fields and content-source controls. Search, language and CTA must be individually selectable. The seven blocks per package are: header-brand, header-navigation, header-search, header-language, header-cta, footer-brand, footer-navigation. Use the effective package namespace, existing field types, icon/menu/locale/link render APIs and option hydration. Each schema has explicit template/part contexts and allowed Column parent. No new free-form expression or binding language.

A field's source choice is `theme` (default, reads the original option/site/menu value at render time) or `custom` (typed value in props). Theme mode preserves current behavior; custom mode is an intentional override. Define separate source selectors for independently editable values, not one switch for an entire component. Menus retain slot selection; locale links and search action URLs always use existing locale routing APIs. Theme defaults must not snapshot rendered text or menu entries into props.

Reuse existing structural controls: Section `content_width` (boxed/wide/full), padding/margin/background; Row gap and alignment; Column span, text_align/v_align and padding. Do not introduce a second width or spacing schema. Add only Section `tag`, a select enum `section|header|footer`, default `section`, non-responsive. `header`/`footer` values are valid only on a root Section of the matching `part:header`/`part:footer`; each shipped default uses exactly one matching landmark. The native renderer emits that tag instead of section. The part resolver adds no additional landmark wrapper. Existing Section defaults and persisted ASTs keep section. Package CSS scoped to each starter's parts reconciles native wrappers with the old markup; typed controls take precedence through existing CSS variables. No arbitrary Tailwind strings replace editable controls. Preserve user changes to these controls after save.

The dynamic data bridge is explicit, since current declarative blocks lack site/locale/search input. Add read-only `PartBlockContext` to `BlockRenderInputs` and forward it from `BuilderTemplateContext` through `page/node_renderer.rs`. Expose only `site.{title,tagline}`, `locale.{language_tag,direction,home_url,search_url,links}`, and `search.{query,active}`. Each locale link contains public label/code/url/current fields computed by the existing locale-target resolver for the current route, not guessed from path concatenation. Missing translation follows the existing resolver's fallback. The language leaf renders this list directly and does not recursively embed the old language-switcher HTML part. Search query is the current normalized query, auto-escaped; the action is the resolved locale search URL. Never pass the full server context, private options, secrets, unpublished entries or unchecked URLs. Use the same projected snapshot for public and preview, including transient site/options changes. Extend block URL provenance scopes for these core-produced locale URLs and typed custom link fields; retain URL scheme/media ACL checks. This bridge changes no plugin ABI.

### 4. Studio opens the effective document

The same document API handles part:header, part:footer and route/layout target keys. For route/layout targets it returns only main's BuilderDocument, plus resolved root key and region key main; it never returns the shell as editable nodes.

Add authenticated read `GET /api/admin/studio/template-document?target=<canonical-key>&preview_locale=<locale>`. The response includes target, effective source, editable flag, document or null, override id/version, active theme id and revision digest, and a source token. A missing theme/default must be explicit; never substitute Page title while claiming to edit a real Header.

Main-region saves preserve the full root file, Header/Footer calls, head integrations and entry content. Reset of main removes only that template layout override. Header/Footer remain independent targets. Full-document preview shows the entire page, but pick/edit annotations are restricted to the selected main region; Header/Footer are context and offer navigation to their own targets. Sample entry/category/locale selection changes preview data, not template props.

`StudioTargetsResponse` exposes `editor_kind: builder | html` (derived from effective source; an existing DB override is builder even if the theme default is HTML). Keep list responses lightweight; fetch the selected document only.

Studio hydrates the resolved document on selection, clears dirty state and enables editing immediately for builder sources. Unsaved changes remain local/in preview. Preserve existing draft recovery, 401/412 behavior, undo/redo, translation context and unsaved-navigation guards.

Every save, including first creation, existing override updates and explicit HTML replacement, uses the existing PUT path with required JSON `source_token: string` alongside target/document and `region_key` (`main` for route/layout, null for a part). Validate that the target owns that region. `TemplateOverrideSaveInput` and the Admin API types must accept it. The read endpoint returns `source_token` as a lowercase 64-character SHA-256 digest of a canonical versioned tuple: target key, region key, root-source fingerprint, active theme scope/id, revision digest, effective source kind, and override id/version or explicit absent markers. Recompute the expected tuple under the admitted write transaction; never trust tuple fields supplied by the client. The token is a freshness marker, not an authorization secret. Missing token returns 428, malformed token 400, and token mismatch 412. Existing-row saves additionally require If-Match; missing it returns the existing 428 and stale versions return 412. Old callers must fetch the document endpoint/token before writing; token-free writes are deliberately rejected. Include the new token in the successful save response so consecutive saves do not require a second read. No persistent column is needed.

This fences same-version rows in different themes, first-save races and delete/recreate with version reuse. On any mismatch Studio keeps the local draft and requests reload/reconciliation rather than overwriting the current source. Apply the same active-theme/identity token fence to reset through a `source_token` field in its request, alongside the existing id/version check; reset still deletes only the requested row and reloads current defaults. For explicit ordinary-HTML part replacement the document endpoint supplies a token even though its editable document is null. Theme update/switch invalidates the token. Existing integrations/tests using template writes or resets must adopt the read-token-write flow in this feature.

Display `Theme default · Editable` until first save, `Site customization` after save, and `Unsaved changes` independently. The source badge describes persisted state, not the unsaved preview source. HTML-only parts offer settings/source guidance and an explicit “Replace with a new Builder layout” action with a replacement warning.

### 5. Complete documents owned by route templates

A full template uses this structure (the inner block tree is abbreviated):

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
  <main>
    <!-- od:layout {"key":"main"} -->
    <!-- native Section/Row/Column tree with dynamic content blocks -->
    <!-- /od:layout -->
  </main>
  {{ od_part("footer") }}
  {{ od_footer() }}
</body>
</html>
```

The locale property names above are proposed aliases backed by existing resolved locale values. `od_head()` emits core SEO/title/robots/canonical/hreflang/OG/JSON-LD, enqueued styles/head scripts and head-hook insertion marker. `od_footer()` emits enqueued footer scripts, required block scripts and footer-hook marker; it does not render the Footer part. These names are distinct from `od_part("footer")`.

Extract core integration generation from `document_compose.rs` and remove its root-reconstruction/auto-shell path. All public document paths use the full-document finalizer. Keep core SEO authoritative: full templates cannot add a second title, canonical, robots, hreflang, OG or JSON-LD block. Theme-specific additional metadata remains allowed. Theme owns charset/viewport (exactly one each); core integration does not emit a duplicate pair in full mode. Require UTF-8, one doctype/html/head/body, one od_head in head and one od_footer at the end of body, before closing body. Reject nesting, repeated/missing reserved integrations, duplicate reserved SEO metadata and full documents inside parts at validation; recheck final structural output after template evaluation. Require exactly one effective entry-content consumer in the main region for entry roots, using core/entry-content or core/content_slot under the existing validator; forbid a second od_content() elsewhere in the file. Archive/Index/Search use their existing target-context block rules; loop item entry consumers do not count as the outer entry slot. Refactor CsecContentKind/composition validation to consume region slot metadata: the full root boundary satisfies the entry requirement through its region document; the template compiler must not demand an additional literal od_content(). Recompute these effective counts for every unsaved/saved region document. Preserve existing content ACL, pagination and route query semantics.

Remove legacy document reconstruction and automatic Header/Footer insertion. Preserve authored document attributes, allowed custom head metadata, script order and stylesheet order under the existing trusted-theme policy. Apply CSP, media ACL checks, authorized fragment handling, route body classes, locale/dir invariants and render hooks through a finalizer that validates/enriches the owned document without dropping its head or adding a second shell. Core-generated HTML integration slots use internal tokens, never string interpolation marked globally safe. Reject malformed full documents with file/line/column diagnostics; do not silently reinterpret them as fragments.

A winning page layout is itself a full document with one main region. Default/full-width place Header/Footer explicitly; Canvas omits them and uses chrome:none. Route/page-layout overrides replace only main's AST. When an old standalone Builder root has no corresponding full theme root, surface an unsupported-source diagnostic; never reconstruct a document around it. Core fallback/error pages are explicit embedded full documents. Extension layout:theme resolves a full root with a main region and supplies its body as an entry-slot input, rather than invoking the old shell composer.

Use existing native core/entry-title and core/entry-content for Single/Page; core/archive-title, core/archive-loop, core/loop-item and core/archive-pagination for list layouts. Index listing reuses the same validated archive query context used for its current recent-post listing, not a new independent query. Per-item cards retain dynamic entry bindings. Search uses its existing search blocks; taxonomy uses its current filtered archive context. Add package declarative components only where existing blocks cannot express the shipped default; all such leaves must be individually selectable when their content is separately editable. Expand the projected block context with read-only route entry/archive/taxonomy/search view data only as required, with the same public/private filtering as existing native template blocks.

### 5a. Versioned override payload and clean cutover

Use ast_json envelope `{ "template_layout_version": 2, "region_key": "main", "document": <BuilderDocument> }` for route/layout records; parts use region_key null. This is a template storage envelope, not a change to BuilderDocument schema_version or entry/pattern serialization. All new-format writers/readers and revisions/backup/media-ref scanners validate/unwrap it before walking nodes. Incompatible raw records remain eligible for read-only media-reference extraction so retention/GC does not remove their media; decoding for retention does not authorize rendering. Restore validates either stored representation for preservation and reports old template records as incompatible after restoration, without failing the whole content restore. HTTP document fields remain BuilderDocument plus explicit region_key; storage wrapping is internal.

Existing unversioned raw AST records are incompatible: do not render, auto-convert or delete them. The document API returns the valid new theme default plus an incompatible_override warning and that row's id/version in the source token. Studio explains that saving replaces the incompatible layout; only an explicit save may update that row with the new envelope, using its token and If-Match. Until then raw bytes remain intact for backup/inspection. Reset can explicitly remove the incompatible row with the same identity fence. This diagnostic handling is not a legacy renderer. No other content/entry values are reset.

Theme packages without complete roots/valid main regions fail --check-theme/install/activation/dev sync with actionable file diagnostics. Already selected incompatible themes produce a visible diagnostic/full fallback, not fragment output or automatic destructive installation. Convert all shipped executable themes and fixture packages in this feature; do not operate the live demo as part of design work.

### 6. Format boundaries, lifecycle and safety

- Full-document roots are mandatory. Retire all fragment-root dispatch, documentation, examples and tests; keep reusable partial rendering only inside documents. No old-theme compatibility path.
- Update both folder/ZIP ingestion, dev watcher/sync, built-in fallback installation, CLI --check-theme, package digest inputs, blueprint/package handling and backup/restore validation for part format metadata. Loading must not silently drop malformed block parts.
- New-format DB overrides remain theme-scoped and survive upgrade/theme switches; old-format handling follows section 5a. Upgrading does not overwrite compatible custom region documents. The running demo is never updated by this design task.
- Package registry/catalog validation must use all declared blocks before parsing parts. Offline validation uses schema structure without requiring an installed site; site-level media/menu/reference access is checked in the existing activation/save/preview paths.
- Parts are part of the package, not independent DB writers. Reuse AdmittedMutation, CSRF and admin access for saves/reset and read authentication for the document endpoint. Tokens are freshness evidence, not authorization.
- Preview uses the public graph renderer with editor annotations and the existing iframe/CSP policy. Do not compare previews using placeholder data to a public page using live data and call it fidelity.
- Trusted theme markup retains ADR-0020 behavior. This proposal does not loosen editor/visitor sanitization or introduce arbitrary raw HTML props.

## Alternatives Considered

- **Move files only:** fixes organization but does not make HTML editable. Insufficient for the reported problem.
- **HTML plus a separate default AST:** two independently maintained Header definitions can drift. Prefer a single comment-block file consumed by both renderers.
- **Generic HTML-to-block conversion:** cannot preserve arbitrary conditions, scripts or dynamic data reliably. Outside this feature.
- **Edit the Header as one opaque HTML block:** cannot select/reorder the expected Header elements. Fails the editing journey.
- **Keep only a core-owned document shell:** simpler integration but does not satisfy the Owner's explicit full-document selection. Rejected: the Owner explicitly removed fragment compatibility.

## Non-Functional Requirements

No new dependencies or SQL migrations. The override envelope is a breaking template-data contract. Visual parity requirements apply to main regions as well as Header/Footer. Read-only open must make zero durable writes. Resolve graph/catalog once per request snapshot and reuse parsed documents by package digest; no per-node storage reads. Match baseline screenshots at 1440, 768 and 390 CSS pixels with fonts loaded and animations disabled; compare the Header/Footer regions at the same content/state, allowing at most 0.5% pixels outside a small antialiasing tolerance. Additionally check DOM geometry, accessible landmarks, search submission, locale/menu links and focus behavior; screenshots alone are insufficient. Match old public output before/after starter conversion, and public/Studio output after conversion. Every new .rs/.ts/.tsx file stays under 600 LOC; split existing oversized orchestrators by named responsibility.

## Risks and Trade-offs

Full-document ownership affects every public render entry point and SEO/assets/hooks; it is larger than a Header-only UI change. The cutover intentionally rejects old theme roots; every shipped example and caller must change in the same feature. Native wrappers can alter layout, hence the old-site visual baseline is mandatory before conversion. Dynamic source controls add UI complexity, but preserve Options/Menu behavior without hard-coding values. The first implementation proves fidelity for the two shipped starters; arbitrary HTML themes must provide a block source before Studio can edit their layout.

## Detailed Implementation Plan

### Slice S01: Contracts, typed part sources and strict codec

**Dependencies:** Owner approval; no prior slice.

**File Ownership:** Modify `cms/crates/opendash-core/src/theme/{declarations.rs,enqueue.rs}`, `cms/crates/opendash-core/src/builder_blocks/{parser.rs,tokens/parse.rs}`, `cms/crates/opendash-server/src/theme/{types.rs,package.rs}`, `cms/crates/opendash-server/src/storage/theme/{types.rs,read/activate_revision.rs}`. Create named `theme/part_sources.rs`, `theme/layout_regions.rs` and core codec tests. The region parser retains source offsets and registers the main composition boundary. Modify `cms/crates/opendash-server/src/dev_mode/{types.rs,service.rs}` alongside all ActiveTheme initialization sites. Update generated/documented theme schema through its existing Rust schema owner when exposed; list any newly discovered owning file before implementation.

**Acceptance Criteria:** Validate part formats, mandatory full roots and main-region extraction, strict schema-aware comment codec, offline check diagnostics and parsed-source loading. Incomplete roots and malformed regions fail validation with precise diagnostics. Legacy template roots never render. No DB migration or dependency.

**Rollback:** Remove additive contracts/dispatch before adoption; leave existing package parsing intact.

### Slice S02: Shared graph resolution and document ownership

**Dependencies:** S01.

**File Ownership:** Modify `cms/crates/opendash-server/src/storage/overrides/{studio_preview.rs,template_preview_data.rs,resolve_2axis/resolve_template_2axis_on_connection.rs,resolve_2axis/render_public_builder.rs,candidates/render_preview_part.rs,candidates/preview_studio_with_cache_and_locale.rs,candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}`, `template_sec/{policy/composition_cache.rs,policy/environment.rs,policy/preview.rs,policy/block_render.rs,policy/block_url_scopes.rs,composition/composition_calls.rs,composition/ast_validation.rs}`, `content_render/{document_compose.rs,template_types.rs}`, `page/{node_renderer.rs,blocks_layout.rs,cache_types/types.rs}`, `builtin_blocks/section/block.json`, `opendash-core/src/builder/validation/checks.rs` (this last path is relative to `cms/crates/`), `document/{mod.rs,types.rs,head_and_seo.rs,normalize/tokenize_and_normalize.rs}`. Create `content_render/document_integrations.rs`, `document/full_document.rs`, `storage/overrides/part_sources.rs`, `storage/overrides/layout_payload.rs`; modify `storage/overrides/candidates/publictemplatecontext.rs` for family-safe candidate fallback; modify template ast_json consumers in `storage/{page/read.rs,media_refs.rs,restore.rs,overrides/studio_preview.rs,overrides/resolve_2axis/resolve_template_2axis_on_connection.rs}` and `storage/{revisions/ref_cache.rs,fields/types.rs}` for part availability checks; add focused unit/integration tests. Modify public route dispatchers and extension theme layout listed below.

**Acceptance Criteria:** All source boundaries honor overrides and budgets. Full documents own shell and keep author head/body; all region overrides stay inside their selected root; assets/SEO/hooks and generated JS are inserted once. Page layout/Canvas semantics are deterministic in public and preview.

**Rollback:** Roll back the entire feature binary/package set together; do not ship a second root-rendering mode. Preserve raw override records and database backup.

### Slice S03: Studio effective-document editing and conflict safety

**Dependencies:** S01-S02.

**File Ownership:** Create `cms/crates/opendash-server/src/storage/overrides/template_document.rs`, `cms/crates/opendash-server/src/routes/themes/template_document.rs`, `cms/admin/src/studio/useStudioTemplateDocument.ts`. Modify `cms/crates/opendash-server/src/{app.rs,routes/themes/mod.rs,routes/themes/types.rs,routes/themes/packages_and_overrides/override_if_match.rs,storage/overrides/mod.rs,storage/overrides/studio_preview.rs}`, `cms/admin/src/{api/studio.ts,api/builder.ts,studio/StudioWorkspace.tsx,studio/StudioCustomizerNav.tsx,studio/StudioTargetList.tsx,studio/useStudioMode1Controller.ts}`. Add English/Vietnamese messages in the existing locale catalogs.

**Acceptance Criteria:** Actual main-region trees for all declared route/layout targets and actual Header/Footer trees, zero-write open, persisted/dirty sources distinguishable, every-save source token, exact-theme prefix isolation, reset identity fence and subsequent If-Match protection tested, 401/412 retains drafts, reset reloads current defaults, HTML replacement is explicit.

**Rollback:** Revert Studio entry behavior without deleting existing overrides; keep read API additive until clients roll back.

### Slice S04: Starter conversion, package conformance and final verification

**Dependencies:** S01-S03.

**File Ownership:** In both `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` and `cms/examples/themes/opendash-starter-theme/`, modify `theme.json` (bump each package version from 1.0.0 to 1.1.0), `assets/style.css`, all nine route templates (`index.html`, `page.html`, `single.html`, `single-post.html`, `archive.html`, `archive-post.html`, `taxonomy.html`, `search.html`, `404.html`) and `page-layouts/{default.html,full-width.html,canvas.html}`; move/convert root `header.html` and `footer.html` into `template-part/`. Convert each route/layout main region to a block tree preserving its original design and data bindings. Create the seven Header/Footer component block.json/render.html pairs enumerated in section 3 for each package, plus explicitly inventoried route leaves required for parity. Modify `cms/crates/opendash-server/src/builtin_themes/mod.rs` embedded inventory, package/read/dev tests and relevant schema/CLI tests. Convert all executable templates in `cms/examples/themes/{sample-theme,theme-js-starter}/` and the embedded fallback full roots; update their manifests/fixture inventories. Create `cms/scripts/studio_template_regions_e2e.py` and `cms/scripts/studio_editable_parts_e2e.py` and `cms/scripts/theme_full_documents_e2e.py`. Modify `docs/{product/PRODUCT_REQUIREMENTS.md,contracts/CORE_FOUNDATION.md,contracts/M5_THEME_TEMPLATES.md,contracts/M8_WRITER_INVENTORY.md,designs/SITEMAP.md}` and create implementation verification record under `docs/verification/`.

**Acceptance Criteria:** Both starters preserve their own pre-change Header/Footer appearance and behavior. Editing/save/reopen/reset works; full-document pages retain functional SEO/assets/hooks and correct document structure. All shipped routes have editable main layouts, old roots are rejected, old raw overrides are diagnosed and compatible new overrides remain intact. All final Tier 1 checks pass on recorded feature SHA.

**Rollback:** Restore prior starter package assets through the normal update path; keep site-owned records intact. User authorizes any demo update separately.

### Target Files to Create/Modify: Cross-cutting dispatch inventory

The slice lists above are ownership declarations. All paths under S02 without a prefix are relative to `cms/crates/opendash-server/src/`. Additional existing render dispatch files requiring S02 changes are `routes/public_content/{index_home_render.rs,search_render.rs}`, `routes/public_content/assets_and_sitemap/{render_entry_response_with_cache.rs,enqueued_for_route.rs}`, `routes/extensions/theme_layout.rs`; update each to consume typed document ownership rather than always invoke the legacy shell composer. Update `dev_mode/service.rs` and `dev_mode/types.rs` snapshot handling if declared there; follow actual compile-time ActiveTheme constructors rather than storing a second unverified representation. The implementation must enumerate any discovered additional owning file in this plan before modifying it.

Implementation discovery inventory (within the same approved slices):

- S01/S02 split source parsing and validation into `theme/{layout_regions,part_sources,source_cache,source_graph,source_validation}.rs`; full-root orchestration lives in `storage/overrides/{root_render,preview_document}.rs`. The core-owned read-only fallback lives in `content_render/fallback_document.rs`; `routes/content.rs` also supplies this explicit envelope for authenticated entry previews.
- S02 preserves entry-body ownership through `content_render/{entry_body,entry_view,page_render}.rs` (`FieldView.is_entry_content` prevents rendering body twice) and locale aliases in `content_render/search_view.rs`. The mixed graph uses renderer-neutral context projection in `template_sec/policy/{environment,part_block_scopes,block_url_scopes}.rs`; optional trusted-theme Link conditions retain the existing lenient undefined behavior.
- S03 uses `studio/studioTemplateDraft.ts` and the corresponding Admin script tests for theme/target/region/locale draft identity; route source transitions reset the iframe and sample-entry/term identities. Missing or damaged roots remain read-only, including synthetic fallback revisions sharing a selected package's theme ID. `storage/overrides/candidates/list_studio_targets.rs` enumerates all manifest-declared roots, including slug-specific roots before their first override.
- S04 appearance work also owns `page/{archive_pagination_plain,blocks_archive,root_wrapper,loop_engine,search_blocks}.rs` and the `builtin_blocks/{search-form,search-results,archive-loop,archive-pagination}` descriptors. Optional Search labels and numbered pagination preserve starter appearance while existing block defaults retain their behavior. The built-in archive intro is a separate `blocks/archive-intro` leaf. Entry field parts omit the body field already consumed by Entry Content.
- S02/S04 integration closure also owns `storage/theme/render_source.rs` (synthetic diagnostic fallbacks never enter theme rendering), `storage/overrides/preview_context.rs` (published preview samples keep their public canonical URL; drafts keep private preview URLs), `page/{node_renderer,render,theme_block_context}.rs` (Builder chunks use div inside the root's sole main, visibility works on that chunk, authorized cover media stays projected), and `cli_dev.rs` / `mcp/tools.rs` (newly generated themes already satisfy the full-root contract). Existing preview sandbox/CSP remains in force; theme controls use progressive server-rendered markup, while browser-only reader enhancements remain browser-only.
- Runtime fixture updates in `tests/{theme,builder,content,i18n,ops}` explicitly construct complete roots and fetch source tokens before authorized writes; shared constructors are in `tests/support/{current_packages,template_fixture}.rs`. Negative malformed-source, ACL and stale-token cases continue exercising their original rejection boundaries. This test-only source construction is never called by production package loading.
- S04 keeps sample-theme's guarded plugin badge/publication metadata in `template-part/entry-meta.html`, referenced from its editable main tree, and synchronizes the three example READMEs with native content slots and full-document ownership.
- S02 source inspection in `storage/overrides/surface_inspection.rs` retains conservative batch field/projection hydration for authored root HTML, as for ordinary HTML parts; native-node field usage alone cannot describe arbitrary loop aliases outside the editable region. Existing public exposure/role/location filters remain authoritative.

### Verification Plan

Design stage: inspect current source, run document link/path checks, `check-plans.py`, `git diff --check`, and rebuild the docs graph. Do not build a binary or claim feature behavior is tested.

Intermediate S01-S03: only `python3 cms/scripts/run-tests.py --check`, plus `npm --prefix cms/admin run typecheck` when Admin changes, then slice checkpoints. No intermediate build/test batches.

Final S04: run standards and plans checks with their self-tests, agent-artifacts check, cargo fmt --all --check, Admin build and strict i18n, `run-tests.py --changed`, the three new E2E scripts and scoped existing starter/studio/search regressions, `git diff --check`. Use a temporary site and dynamic ports, never demo port 18766 or demo runtime data. Record commands, SHA, PASS/FAIL/NOT RUN and visual artifacts.

Regression matrix: HTML/blocks parts; HTML→Builder→HTML nesting and cycles; DB overrides at nested edges; per-theme prefix A/B/A isolation and empty-scope rejection; first-save race/theme switch/changed default; existing-save theme switch with equal row versions; reset/recreate identity reuse; missing/malformed source tokens; save/reopen/reset/draft recovery; English/Vietnamese; desktop/tablet/mobile; empty/multi-item menus; search enabled/disabled; CTA/theme-option source vs custom values; footer identity and copyright; current search-query preservation and route-specific locale alternates; UTF-8 metadata; full roots and Canvas; missing/duplicate/conditional regions; default/edit/save/reopen/reset for Single/Index/Archive; route layout saves leave content entries and shell unchanged; missing Single/Page/Search/404 roots with only Index declared; correct family fallback content/status and no unrelated override application; single/page/index/archive/taxonomy/search/404/extension routes; duplicate/missing integration rejection; asset order/block scripts/form/media propagation; folder/ZIP/embedded/dev reload/update/backup/restore; incompatible old payload diagnostics and unavailable theme block diagnostics; every ast_json scanner unwraps the new template envelope.

Release Tier 2 remains separately scheduled and is not part of this design task.

## Design-stage Validation Record

Research baseline: `54469b669`, isolated branch `feat/studio-editable-theme-parts`. No production implementation or runtime data changed. `check-plans.py` and `git diff --check` passed during drafting; final checkpoint records the document checks. No Rust/Admin/E2E tests or builds were run for this design-only change.

`node cms/scripts/codegraph-index-docs.mjs` was attempted and exited 1 because the configured CodeGraph engine was not installed at the expected path. The MCP code lookup also reported the project unavailable; source research used direct current files. No installation or index creation was attempted. Docs indexing remains an environment-dependent follow-up, not completed work.

## Implementation Verification Record

S01–S04 are merged in PR #651 after Owner approval. Current receipts and limitations are recorded in [the feature acceptance report](../verification/2026-12-01-studio-full-document-templates.md); the scoped design/code audit is [the drift report](../verification/2026-12-01_STUDIO_FULL_DOCUMENTS_DRIFT_REPORT.md). The design-stage record above is historical and does not describe implementation testing. Feature status is `Verified` from the recorded complete Tier1 and browser receipts; demo deployment is a separate authorized operation.

Canonical docs indexing subsequently completed successfully using the already installed compatible Darwin engine via `CODEGRAPH_ENGINE_PATH`; no installation, source-index creation or persistent configuration change was needed. This resolves the historical docs-index limitation above.

## Research References

- [WordPress classic post templates](https://developer.wordpress.org/themes/classic-themes/templates/post-template-files/): single.php can call get_header/get_footer.
- [WordPress block template parts](https://developer.wordpress.org/themes/templates/template-parts/): reusable parts and editable block markup.
- [WordPress template introduction](https://developer.wordpress.org/themes/templates/introduction-to-templates/): block themes can leave the standard outer document to WordPress. OpenDash's proposed full-document mode follows the Owner's explicit choice, rather than claiming all WordPress themes author that shell.
