# Studio Builder: Editable Template Components and Reliable Editing

- **Status:** Verified
- **Author:** thientran2359 / Codex (Elephant)
- **Date:** 2026-12-01
- **Baseline SHA:** b20dab9b3ca04bb6b0ad721ef322913a3a3f2ed0
- **Owner Request:** Draft an EGM design addressing browser-audit F01–F14, prioritizing real template layouts and Hero/Post Card interiors, block correctness, Save state and Builder UX.
- **Approved By:** Owner.
- **Approval Evidence:** Owner chat 2026-12-01: “Duyệt spec nhé, bạn triển khai trọn gói 8 slice luôn”, requiring browser Hero/Post Card save/reload/public and theme A/B/A acceptance.
- **Goldfish Review:** Two review rounds completed: 5 distinct Major issues repaired (one shared finding); focused round 2 reports no remaining Blocker/Major. One inventory wording Nit was corrected. [Review and resolution record](reviews/studio-builder-editable-components/goldfish_review_report.md).
- **Migrations:** None. Reuse theme-scoped template_overrides and the version-2 layout envelope; no SQL migration number is required.
- **Dependencies:** No new runtime dependency and no Plugin ABI change.
- **Related Design:** [Full HTML templates and main regions](studio-editable-theme-parts-and-full-documents.md).
- **Evidence:** [Browser audit, F01–F14](../research/2026-12-01-studio-builder-browser-audit.md).
- **Implementation Verification:** [S01–S08 acceptance](../verification/2026-12-01-studio-builder-editable-components.md), source `f1384553f`; merged [PR #652](https://github.com/thientran2359/opendash-cms/pull/652) at `f21deb90f` after Owner approval.

## Overview

Studio must expose the layout that is actually rendered. A Header, Hero, article layout or repeated Post Card must not appear editable while its visible structure remains hidden in one HTML string. The theme continues to own each complete HTML document. Studio edits its main region or a named shared part and saves an override under that exact theme identity.

This feature converts the shipped starters' visible compositions into authored block trees, adds explicit shared-part editing, and makes selection, validation, preview and Save agree about the current document. It also addresses every navigation, loading, field, accessibility and interaction issue in the audit. S01–S08 are implemented and verified within the scope and limits in the linked acceptance report. Owner approved PR #652 merge and the manual live-demo update on 2026-12-01.

## The Problem

The browser audit found working native block editing but incomplete access to visible structure:

- Index references an HTML home-hero; its inspector exposes only a part selector. Post Card is a declarative leaf with only skip_featured.
- Opening three HTML parts produces a full-document/main validation error rather than a part preview.
- Index permits Entry Content insertion and then rejects the preview while Save stays enabled.
- Errors and unsaved notices survive successful Undo and target changes.
- Template titles are clipped; inheritance, active targets, defaults and interaction modes are hard to understand.

Baseline investigation paths, relative to the repository:

| Evidence | Current source |
| --- | --- |
| Exact-source GET, read-only fallback, source tokens | cms/crates/opendash-server/src/storage/overrides/template_document.rs, lines 1–195 |
| A selected HTML part enters the common preview pipeline | cms/crates/opendash-server/src/storage/overrides/preview_document.rs, lines 1–145; candidates/render_preview_part.rs |
| Hero is a single HTML expression; Card is a leaf | cms/examples/themes/opendash-starter-theme/template-part/home-hero.html; blocks/post-card/block.json and render.html |
| Root trees reference Hero and contain the opaque Card leaf | cms/examples/themes/opendash-starter-theme/index.html and archive.html |
| Save affordance uses dirty state, while slot validation is later in the save controller | cms/admin/src/studio/StudioWorkspace.tsx, lines 1290–1300; useStudioMode1Controller.ts, lines 215–245 |
| Inspector receives raw props; catalog and field sources load independently | cms/admin/src/builder/BuilderInspector.tsx; cms/admin/src/fields/UnifiedFieldForm.tsx; optionsSource.ts |
| Loop rules permit only third-party leaves | cms/crates/opendash-core/src/block_schema/mod.rs, lines 108–145; cms/admin/src/builder/document/loop_validation.ts, lines 1–81; cms/crates/opendash-server/src/page/loop_engine.rs, lines 1–180 |

The product now uses Unified Recursive AST V1, not a fixed four-level storage model. A root Heading is currently legal. F10 is an insertion/discoverability problem, not proof of invalid persisted AST. Section → Row → Column remains the default page-building workflow; this design does not revert the recursive AST.

## Goals

1. All shipped route templates and Page Layouts expose their real main composition. All referenced shipped parts expose their structure. Opening never creates an override.
2. Edit Hero columns, individual text, actions and callout independently. Edit Post Card image, metadata, title, excerpt, category and bookmark position independently while retaining per-entry data.
3. Preview and public rendering use the same AST, data projection, source precedence, CSS and component graph.
4. Prevent known-invalid insert/move/duplicate/paste/preset operations; block saving invalid or unvalidated documents.
5. Keep dirty state, validation, request state, source badges and recovery messages consistent across Undo, navigation, authentication and theme changes.
6. Resolve F01–F14 with explicit acceptance cases and preserve each theme's saved and unsaved data independently.

## Non-Goals

- Import arbitrary third-party HTML, JavaScript or MiniJinja control flow into editable blocks.
- Visually edit doctype/html/head/body or restore legacy root-fragment rendering.
- Add server autosave, revisions, multi-user merging or a multi-document Save All transaction for Mode 1.
- Run arbitrary theme JavaScript inside the authenticated editor preview or change plugin execution contracts.
- Silently replace installed theme packages or deploy this feature to the live demo before the separate merge/deployment step.

## Critical User Journeys (CUJs)

1. **Real first open:** Given an untouched shipped theme, when any route/main or part is opened, then its effective authored tree and real appearance are shown, Save is disabled and DB row count is unchanged.
2. **Hero interior:** Given Index, when the user chooses Edit shared component on Hero, then Studio shows Hero's subtree in page context, its shared scope and a return breadcrumb. Editing its title, two-column proportions and one button changes those nodes only.
3. **Card interior:** Given an Archive with multiple entries, when the user chooses a title/image on any card, then the corresponding authored child is selected in the one loop template. Moving title before metadata affects all cards; each card still uses its own entry.
4. **Invalid document:** Given Index, when Entry Content is searched for, then it is unavailable with an explanation. If an invalid document arrives through paste or an API call, Save is disabled in UI and the server rejects the write without modifying DB.
5. **Recovery:** Given an invalid edit or failed preview, when Undo restores the last valid saved document, then dirty clears, Save disables and obsolete validation/error messages disappear. A delayed old response cannot restore them.
6. **Defaults:** Given Header Brand in Theme default mode, when the inspector opens, then the selected source and effective text are visible. Custom inputs are shown only in Custom mode; clearing a color returns to inheritance.
7. **Save and context:** Given a valid shared-part edit, when Save succeeds and the page reloads, then only that part override exists and every actual reference uses it. The parent root's shell and unrelated templates/entries remain unchanged.
8. **A/B/A:** Given distinct Header, Hero, Card and main edits in theme A, when B is activated and edited, then neither B's saved data nor its local drafts contain A's edits. Returning to A restores A exactly, including its retained draft under the original source fence.
9. **Interact:** Given mobile preview, when Interaction is enabled, then Menu/details and approved core interactive blocks respond without block menus. Disabled theme-JS features have an explanation and an Open public page action.
10. **Find the right layout:** Given a post preview, when source details are opened, then Studio identifies the winning single:type:post root and explains the generic Single fallback rather than suggesting that editing generic Single changes this page.

## Technical Plan (Architecture)

### 1. Editing ownership and source resolution

Retain full HTML roots, exactly one od:layout main region and explicit od_part calls. Preserve the existing theme:<theme_id>:<target>#<main|part> logical prefix, composite DB scope, source_token, If-Match and admitted write transaction.

There are two editing scopes:

- **Route scope:** its main AST. Header/Footer and referenced shared parts are contextual surfaces with an Edit component action, not children copied into the route document.
- **Part scope:** one part AST. Hero/CTA edits are shared by every real reference in the same theme. A persistent label states this before editing and saving. The parent route and sample are preview context only.

Use a scope stack containing theme identity, target, source token, selected node, tree expansion, viewport, sample and return route. Only the active document is saved. Entering/leaving another scope with dirty edits offers Save and continue, Keep draft and continue, or Cancel. Invalid edits cannot take Save and continue. A retained draft never changes its original CAS baseline. Save status names the part/template and says that Studio Save updates the public site immediately.

Add optional manifest part_editor metadata, keyed by a declared part key, with label, group (primary or advanced), data_context (site, entry, listing, taxonomy, search or not_found), and optional preview_target. Omitted metadata means site context, a humanized key, and advanced grouping. Existing part_formats continues to select blocks versus HTML. Validate keys, lengths and preview targets at package validation; metadata cannot grant access to data or authorize writes.

Part validation and rendering carry two separate server-derived facts: owning part identity (for part:key, Header/Footer landmark rules and storage) and data-context capabilities (for entry/list/search blocks). The exact token matrix below defines matching; roles are not substituted for concrete route kinds. Site parts gain no current-entry or current-route archive/search capability. Validate each part edge against its actual caller: an entry part cannot be attached to Header or a listing. Reject incompatible graphs at theme check, preview and save; never infer privileges from a client-supplied sample.

Role assignments are explicit: site for Header/Footer, Hero, CTA, editorial-profile, home-latest-heading, home-heading, topic-directory, language-switcher and static 404 pieces; entry for article-*, single-*, page-fields, page-context, post-card and featured-post; listing for home-featured, archive-heading and pagination; taxonomy for taxonomy-eyebrow; search for search-heading. Topic directory is a public collection, not a current-term consumer, so page-context may safely reference it.

The roles introduce exactly five new allowed_contexts tokens: part_entry, part_listing, part_taxonomy, part_search and part_not_found. They are not aliases for single/page/index. Add them to the common Rust schema validator and TypeScript matcher.

| Location | Positive tokens used for allowed_contexts | Negative-token evaluation |
| --- | --- | --- |
| Route main | Existing concrete target tokens, including typed CPT/taxonomy tokens | Existing route rules |
| Site part | template, part, part:<owning-key> | Same owner tokens plus known actual caller route tokens |
| Entry part | Owner tokens plus part_entry | Owner/capability tokens plus known actual caller route tokens |
| Listing/taxonomy/search/not_found part | Owner tokens plus exactly its part_<role> token | Same token set plus known actual caller route tokens |
| Loop descendant in any permitted scope | Existing loop_item tokens and third-party explicit-loop rules only | Existing loop-item rules; do not pretend the node is in Single/Page |

A wildcard still matches all, and any matching explicit deny wins. A typed positive single:post never grants admission to an entry part; only an explicit part token grants it. A typed deny !single:post is checked against every known actual caller when validating a shared part, so reuse cannot evade a caller-specific prohibition. Without callers, direct part editing checks owner/capability tokens and its validated preview_target; each later reference is validated against its actual caller before acceptance. A shared part edit must be valid in every current effective caller context, not just the selected preview sample.

Add part_entry to core entry-title, entry-excerpt, entry-meta, entry-featured-image, entry-field, entry-terms, entry-nav and entry-related schemas. Add part_listing and part_taxonomy to archive-title, archive-description, archive-featured-image, archive-loop and archive-pagination. Add part_search to search-form/search-results; archive-pagination also admits part_search only when the existing search pagination data is available. Existing generic breadcrumbs/list and layout blocks retain their current declarations, constrained by policy and graph checks. Do not add any part capability to entry-content. The exact role assignments and Page-versus-Single deny cases are parity fixtures.

All parts forbid core/entry-content and equivalent content-slot consumers. The required entry body slot remains in the owning main AST, exactly once. This avoids a hidden shared part becoming an extra consumer. Keep existing part depth 3, expansions 32, document depth 8, nodes 512, 256 KiB AST and 512 KiB rendered-output budgets. A part reference is still a graph boundary, not an expanded persisted AST.

### 2. Hero and the other shipped HTML compositions

Convert declared visual parts in both shipped starters to part_formats blocks. Use native layout/text/media/template blocks where their behavior matches. Package-owned leaves are permitted for one semantic element, such as an option-backed heading, TOC list, entry tool button or field-value renderer. They must expose relevant content/source and appearance controls; they must not conceal an entire multi-column section or card.

Hero's authored structure is:

    Section: Hero (first-page visibility shell)
      Row: Hero columns
        Column: Intro
          Eyebrow
          Heading: Hero title
          Text: Hero description
          Stack: Actions
            Link button: Primary
            Link button: Secondary
        Column: Callout
          Heading: Callout title
          Text: Site tagline

A package-owned hero-layout container may own the first-page visibility condition and outer semantic shell, with an authorized children slot; row/column and all visible text/actions remain authored children. It exposes visibility (theme first-page default or always) and normal surface/spacing controls. It reads a typed first-page value, not an expression supplied by the administrator.

Reuse the established theme/custom source selectors on individual dynamic leaves. Fixed semantic roles map to declared public option keys; no arbitrary property paths, expressions or HTML input are introduced. Theme mode reads current options/site values at render time. Custom mode stores typed text/link/media props. Changing one node does not rewrite Theme Options. Header/Footer leaves receive the same default/conditional-field corrections.

Extend the existing internal PartBlockContext bridge only with fields needed by the converted leaves: public projected entry values, route kind and first-page state, public breadcrumb/term summaries and resolved display-only values for option-backed leaves. Derive these from TemplateRenderData and existing ACL-filtered hydration. Pass no sessions, private custom fields, options secrets or unrestricted server object. Per-node projection includes only declared needs; URLs use existing provenance and media checks. This is internal Rust/template context, not a Plugin ABI payload.

Featured-story binding is role-bound semantic leaves, not a new context-provider container. For home-featured, resolve one FeaturedStoryView per request from the public, same-locale options.featured_post record when eligible; otherwise use the first entry from the existing route listing projection. If neither exists, the view is absent. Do not add a separate latest-post query or change listing order. The view has entry_id, title, excerpt, canonical url, public cover media descriptor (id/variants/width/height/alt or null) and first_page. It is produced in storage/overrides/template_preview_data.rs and candidates/publictemplatecontext.rs from the existing batched data, forwarded by page/cache_types/types.rs through PartBlockContext, and never populated from browser input. A cross-locale/draft/trashed/unavailable featured option is ineligible and falls back; previewing an explicitly authorized draft entry does not make that draft a public featured selection.

The home-featured tree uses option-image(role=featured_cover), option-text(role=featured_badge/title/excerpt) and option-link(role=featured_action), all reading this same view. Each leaf exposes Theme/Custom and its own presentation fields. The featured-story container controls visibility/surface only and never changes native descendant entry binding. By contrast, the standalone featured-post part has entry context and uses native active-entry children. The two parts are not treated as interchangeable. Tests include an explicit featured option, first-listed fallback, empty listing, missing image, page 2, and a static homepage Page whose entry differs from the featured post.

The fixed option-text roles are hero_eyebrow, hero_title, hero_description, hero_callout_title, site_title, site_tagline, contact_title, contact_description, editorial_title, editorial_description, featured_badge, featured_title and featured_excerpt. option-link roles are hero_primary, hero_secondary, contact_action, editorial_action and featured_action. option-image roles are editorial_avatar and featured_cover. Map each role to the corresponding existing manifest option/site field or core localized string; unknown roles are invalid, no arbitrary key/path is accepted. entry-tools is one action leaf with role copy_link or permalink; bookmark-action is a separate leaf. TOC, field-list and navigation expose their item/heading layout controls without making runtime-generated content into stored text snapshots.

Inventory is closed over the manifests, not just the three broken preview examples:

| Package / existing parts | Editable replacement |
| --- | --- |
| Example: header, footer | Existing native structure; correct sources, individual action controls and defaults |
| Example: home-hero, contact-cta, editorial-profile, home-latest-heading | Native container trees and independently selectable option-backed text/link/media leaves |
| Example: home-featured | Featured-story shell with independent role-bound image/badge/title/excerpt/action leaves from FeaturedStoryView; preserve selected-option versus first-listed-entry fallback and first-page behavior |
| Example: featured-post | Entry-context part with native active-entry image/title/excerpt and independent action children; not the home-featured provider |
| Example: archive-heading, search-heading, page-context, article-breadcrumb | Native heading/breadcrumb/description composition with typed route data |
| Example: article-meta, article-cover, article-tools | Independent metadata/image/tool leaves inside editable layout containers |
| Example: article-toc, article-sidebar | Editable TOC heading and list layout; dynamic list remains one semantic leaf with typography/spacing controls |
| Example: article-tags-profile, article-related, topic-directory | Editable headings/containers and existing terms/related/list projections; no hard-coded card HTML |
| Example: post-card, pagination | Editable display component or native pagination; actual repeated-card definition follows section 3 |
| Example: not-found-0 through not-found-4 | Editable heading/text/link/illustration pieces, meaningful names |
| Built-in: header, footer, home-heading, taxonomy-eyebrow, search-heading, language-switcher, not-found-0 through not-found-3 | Equivalent native structures; preserve built-in look independently of the example theme |
| Built-in: single-fields, page-fields, single-post-fields, single-navigation, single-post-navigation, post-card | Editable field/navigation/card compositions; dynamic field output stays ACL-filtered, its item layout/heading/style are exposed |

Every declared part must be either editable as above or explicitly removed from the shipped default graph and manifest with a documented reason in acceptance evidence. There is no acceptance shortcut that marks an opaque multi-element part editable merely because its outer container has spacing controls. Existing saved references must remain resolvable; do not remove a key while a retained override depends on it.

### 3. Post Card as an editable loop composition

Add a new package block post-card-layout rather than changing the meaning of saved post-card leaf nodes. It is a declarative container with an authorized children slot, explicit loop_item context and existing skip_featured behavior. Its default visible children are independently authored:

    Post Card layout                         (depth 6 in current shipped roots)
      Featured image (entry bound)           (depth 7)
      Entry Meta: date and reading time      (depth 7)
      Entry Title (linked to current entry)  (depth 7)
      Entry Excerpt                         (depth 7)
      Stack: Card footer                    (depth 7)
        Entry Terms: primary category       (depth 8)
        Bookmark action                     (depth 8)

The container owns a single grid/flex shell; it does not insert a separate authored Card body Stack. Direct children follow authored order. Horizontal-image layout uses a container grid with the image in the image track and other direct children in the content track, preserving order in that track. The exact schema default has the seven descendants shown above (five direct children, two inside Footer), two relative child levels and maximum overall depth 8 at the shipped depth-6 insertion. This is also the legacy-expansion recipe; copy supported props/meta to the new root and assign fresh IDs to seven children. If a retained leaf is deeper than 6 or fails any node/byte/third-party budget after simulation, disable expansion with a localized reason; do not restructure ancestors or raise limits. The user can first move the leaf to a permitted shallower location using normal commands. Test the actual current shipped ancestor chain and depth-7/custom-boundary rejection.

Provide variant props through existing controls: image placement/ratio, spacing, surface, border/radius, and responsive alignment. Use native entry blocks for dynamic values, extending their typed date/category presentation controls only where necessary to preserve the existing design. Keep the current featured-item suppression predicate and pagination/count semantics; this feature does not silently change the archive query or which item is treated as featured.

Third-party containers are currently forbidden in loops. Extend Rust and TypeScript loop compatibility together: an explicitly loop-capable declarative container may render children only if every descendant passes the existing loop allowlist, field restrictions, parent rules and budget checks. Preserve 16 descendant nodes, relative depth 4, 2 third-party nodes, no html_id, no nested queries or content slots, and all bans on repeater/richtext/gallery/entry_ref/term_ref/options_source. Both container and bookmark leaf count toward the third-party cap. Defaults must also fit the separate preset/default_children limits of 8 nodes and 2 levels; full shipped AST may author deeper structure within loop limits. Do not increase limits merely to fit the sample.

In loop_engine.rs, replace the current core-only container early return with explicit dispatch: existing native core containers retain render_native_container; a compatible declarative container uses the same validated C-SEC cache and field hydration as render_loop_csec_leaf, but supplies a generated children nonce, scalar parent context and children metadata. A validated shell that evaluates to empty is intentional conditional suppression (including skip_featured): render no descendants and emit no slot-consumption error. For a nonempty shell, render descendants with the same projected entry/entry_schema and loop index, then replace exactly one authorized children slot via HtmlSlotTable; zero/multiple consumption is a render diagnostic and no children become raw safe strings. Propagate diagnostics/assets/form/popup flags and budget through this same branch. Compiled leaf and native leaf dispatch remain unchanged.

Render the container via the existing validated children-nonce machinery, including one-time consumption and accumulated diagnostics/asset needs. Do not use a raw safe-string or accept loop entries from the browser. Reuse the existing batched LoopProjection and field schemas; no query per card.

All repeated instances identify the same authored node plus a bounded occurrence key. Any visible instance can select that authored child; the selected occurrence is an editor-only anchor for scroll/highlight. It never creates per-entry layout props or changes entry data. No duplicate HTML IDs are emitted. The tree has one card template, labeled as affecting all results in that loop.

Keep saved legacy leaf nodes registered and renderable. Offer an explicit, undoable Expand card layout command that replaces one leaf with post-card-layout plus children, preserving supported props/meta and allocating collision-free child IDs. Preview the conversion before Save; do not rewrite stored overrides on GET or package update. New default templates use the new container. This preserves user data without restoring fragment compatibility.

### 4. Correct part previews and contextual data

Branch by source type before full-document validation. A part is rendered with part semantics, then placed in a dedicated preview-only complete document; never send its raw fragment to the route main-region parser. The wrapper has exactly one complete main element: ordinary part output goes inside main; Header output precedes an empty main and Footer output follows it. It never wraps a Header/Footer inside a second matching landmark. The wrapper uses the same allowed styles/assets and preview sanitizer. It does not add a public root-fragment rendering mode.

For contextual editing, accept preview_context with a declared parent target and a bounded part-reference path. Each edge has kind block_ref or shell_call and a server-derived reference_id (64-hex digest of parent source fingerprint, origin kind, authored node ID or static call ordinal, and child part key). shell_call covers od_part calls in full HTML roots and HTML parts; block_ref covers explicit AST references. The graph read returns these edges and their child keys; clients never invent source offsets or call ordinals. Validate that the path exists in the server-resolved parent graph, refers to the selected part and uses the active theme. The selected transient AST substitutes only that part; use saved/default ancestors and the normal graph budget. When entering from a dirty parent, keep that parent draft locally and show a notice that the component preview uses the last saved parent. Returning restores the retained draft and re-renders it with the newly saved part. If saving the child changes the parent dependency fence, re-read the parent snapshot. When its own saved AST/root identity is unchanged and only that child dependency changed, offer Refresh component baseline while retaining local main edits; that explicit reconciliation updates the dependency token only. If the parent saved AST/root also changed, keep the old token and require the existing conflict/reconciliation flow. No implicit Save All is introduced.

A direct part URL uses its validated preview_target when present, otherwise the standalone wrapper and the correct data-context sample. Missing references produce a localized diagnostic with Retry and source details. Third-party HTML-only parts also preview correctly but remain honestly read-only; replacement remains explicit and warns that it starts a new layout, not an HTML import.

Replace Auto (latest) placeholders with the latest eligible published entry/term in the selected type and locale, using deterministic published-time/id ordering. Explicitly selected drafts remain admin-only samples. If no eligible record exists, show Sample data in both selector and banner. Include resolved sample identity/mode in preview responses. Taxonomy/Search/listing fixtures follow the same honest real-data versus sample labeling; changing samples never dirties a layout.

### 5. One policy for editing, validation and Save

Derive TemplateEditPolicy on the server from active theme, owning target, role, catalogs and part graph. Return it with the document read: context tokens, entry-content rule, permitted root/landmark choices, graph compatibility and relevant limits. The client does not author or persist this policy.

Add pure semantic validation returning structured issues with code, node_id, field/path and blocking flag. Share Rust entry-slot/landmark/loop rules across package check, preview and save; mirror them in TypeScript and verify parity using the same scenario fixtures. Effective entry-content count excludes loop projections, rejects hidden duplicate consumers, and requires exactly one main slot for entry roots. A main content slot cannot be moved into a part or loop. Existing optional/content-mode rules are retained where the server already supports them.

Run prospective policy checks for insert, presets, media insertion, copy/paste, duplication, movement, deletion and property changes. Hide irrelevant template blocks by context; when a user searches by exact name, show an unavailable explanation rather than silently doing nothing. Section tag offers header/footer only at the matching part root. Deleting the required content slot is blocked with a reason; moving/replacing it is one atomic validated command. Temporarily incomplete text/property input may remain in the inspector, with node/field diagnostics and Save blocked. Invalid externally loaded documents are preserved for repair; Undo/Redo may restore invalid history without allowing it to save.

Use a document generation/hash to bind validation and preview results to the exact AST and scope. Save is enabled only for an editable dirty current document, loaded catalogs/policy, valid fields/AST, successful semantic preview validation for that generation, valid source identity, and no auth/conflict/save operation in progress. A generic network preview failure shows Retry and retains the last good canvas as stale; it does not authorize Save for an unvalidated generation. On successful validation Save becomes available. Server write validation remains authoritative even when bypassing UI.

### 6. State, concurrency and recovery

Separate state into persisted-source descriptor, saved AST baseline, current AST/history, semantic validation, preview request and save request. Dirty is derived from current versus saved AST plus explicit replacement/conversion, never from notice text. Selection, scroll, viewport, sample and opening a scope do not dirty the document.

Key every asynchronous request by site/user/role/auth generation/theme/revision/target/region/locale plus document generation and request sequence. Cancel on changes and ignore late completions. An old error or success cannot replace the new target's state. Successful save updates only the baseline/version/token for the exact submitted AST; if edits occurred while the request was running, retain them and remain dirty. Do not let an old save completion clear a newer draft.

Messages have owners and lifetimes: current validation issues remain until repaired; preview errors until retry succeeds or the request scope changes; save errors until retry/dismiss/scope change; success toast expires. The persistent footer status is derived: Loading, No changes, Unsaved changes, Checking layout, Fix layout errors, Saving, or Saved. Undo to baseline removes unsaved indicators immediately and triggers validation of the restored generation.

Keep 401 drafts quarantined until the same actor/role regains access; never show them to a new actor. On 412 keep original local document and source fence; offer Reload current source, Keep local draft, and explicit reconciliation. Theme switch/update invalidates policy/catalog/field-option caches and source tokens. No source token or equal version can cross theme boundaries. Local drafts and histories remain scoped by the exact existing draft identity.

### 7. Template discovery and inheritance

Use two-line rows: full human title first, short source badge/status second; technical target/source details are expandable. At sidebar widths 280, 320 and 420px, Header/Footer and the distinguishing part of each common title remain readable without relying on hover.

Provide search by title/key, source filter and Editable-only filter. Default order: current/winning layout when there is page context, Header/Footer, primary route/CPT templates, Page Layouts, shared design components; advanced/internal and unused parts are collapsed. Name shipped Sections using existing meta.name; no new metadata model is needed.

Return resolution metadata from the same family-aware resolver used for public rendering: requested target, selected root, candidate chain/reasons, effective override and matching source. A contextual Open effective template action uses the winning key, never assumes generic Single/Archive. For Category/Tag without a declared root, show Inherits Taxonomy and Open inherited layout when that is the actual winning source. Preserve read-only status for a genuine reserved core fallback. Do not offer to save an override that public rendering would ignore. No new writable inherited root is created in this feature.

### 8. Inspector and field defaults

Use schema defaults plus current props for presentation and conditional logic without writing defaults merely on open. Show Theme default explicitly and an effective text/link summary from the same render projection. Inactive Custom fields are hidden; switching sources retains local custom values for reuse but does not apply them in Theme mode. Remove competing Footer contact-label inputs by making the typed link label the single Custom value; provide an explicit undoable normalization for an existing override that stored both values, choosing the currently rendered value.

A blank optional color means inherited, with a clear Reset to inherited action. Do not display an arbitrary blue swatch as if stored. Resolve effective color/token at the selected occurrence and viewport through the read-only preview bridge where available; show Inherited (value unavailable) until it is available. Computed appearance is display-only and is never persisted as a hard-coded default.

Dynamic selects and catalog schemas have loading/ready/error states. Do not label a valid value missing before a successful catalog response. On fetch failure retain the stored value, offer Retry and block operations needing that catalog. Cache keys include site/actor/theme/revision/context/locale as applicable; a theme switch cannot reuse another theme's template-part choices.

### 9. Selection, insertion and accessible actions

One selection controller drives canvas highlight, inspector title, toolbar/breadcrumb and tree selection. Reveal ancestors, scroll the tree selection into view, and use meta.name before technical block IDs. A clear Back to structure button returns from inspector to the selected node, not a collapsed root.

Insertion names its destination (inside selected Column, after selected block, or end of page). New page-level content uses a Section/Row/Column wrapper by default when no suitable container is chosen; this is one undoable UI command and respects all limits. Keep valid recursive AST compositions legal. Do not wrap loop children or existing loaded trees automatically. After insert/duplicate/move or pattern/media insertion, reveal and highlight the resulting node after the matching preview generation commits. Report suppressed/empty content instead of silently scrolling nowhere.

Move canvas actions into a dedicated editor overlay layer outside content headings, links, buttons and forms. Preserve content accessible names and valid HTML. Provide labeled keyboard actions, visible focus, Escape to close menus, and tree/keyboard alternatives to drag-and-drop. Test both actual drag-and-drop and keyboard move with the same policy.

### 10. Edit versus Interaction preview

Replace the ambiguous checkbox with explicit Edit and Interaction modes. Edit mode selects blocks and intercepts content navigation; Interaction mode removes editing hit targets/hover menus and permits native details/summary and the already-authorized core micro-JS. Link navigation stays routed through the parent Studio resolver and dirty guard. Forms never submit real contact data in preview.

Do not enable arbitrary theme scripts. Mark the preview as Layout preview and explain which theme-JS controls require Open public page. That action resolves a safe same-site URL for the selected published sample; for a draft or unavailable route it is disabled with a reason. Reset interaction mode when moving to another editing scope.

Bridge messages keep nonce/source checks, bounded node/occurrence identities and approved message types. Update the pinned bridge script hash whenever the script changes. Interaction changes no persisted document.

### 11. API and type contract

Keep the existing GET /api/admin/studio/template-document, GET /api/admin/studio/targets, POST /api/admin/studio/preview and existing template PUT/reset endpoints. No new writer endpoint is added.

- Template document response adds edit_policy (version 1), part_editor or null, resolution and references. Policy contains version, data_context, entry_content_rule, allowed_root_tags and limits. Ownership remains the typed target in the same response; catalog admission and caller context tokens are derived on the server rather than duplicated as client-authored policy fields. References are bounded direct part edges with kind, server-derived reference_id and child key for both AST and shell references; a part's parent-usage list is capped at 50 plus total count and is computed from the current effective theme graph, not whole-site content scanning.
- Resolution contains requested_key, resolved_root_key or null, source_kind, read_only_reason or null and ordered candidates with selected/absent/incompatible_override/lower_priority reasons. It is an explanation of current precedence, not a different selection algorithm.
- Preview input adds validation_generation (integer) and optional preview_context { parent_target_key, part_path }. part_path is an ordered array of { kind: block_ref|shell_call, reference_id } with at most 3 edges; it never accepts a filesystem path, URL or arbitrary HTML. Parent source/theme identity is derived/revalidated on the server.
- Preview response echoes generation/hash and adds validation { valid, issues }, resolved_sample { mode: real|sample, type_key?, entry_id?, taxonomy_key?, term_id?, locale } and scoped surface descriptors { theme_id, target_key, region_key, node_id, occurrence_key? }. Selection messages use these descriptors; public HTML has no editor-only fields.
- Structural/semantic-invalid preview documents return HTTP 200 with valid false and no new executable HTML; retain the last good preview as explicitly stale in UI. Authorization, bad request shape, unavailable source and source/theme conflicts still use normal 4xx responses. Network/server failure does not masquerade as valid=false.
- An issue is { code, node_id?, field_path?, blocking, message_key, message_params }. Bound issues to 100 (plus truncated=true when needed), string lengths to existing diagnostic limits, and accept only valid issue objects at the client. The server receipt hashes the typed serialized candidate AST, source token and dependency fingerprint with SHA-256. The client uses its exact scope/document fingerprint and monotonically increasing request generation to reject stale responses; no independently implemented JavaScript SHA canonicalizer is needed. Localized display is derived from message_key/params; raw compiler source is an expandable diagnostic, not the main alert.
- The PUT payload contains target/document/region_key/source_token and candidate_token with If-Match where already required. A valid preview issues candidate_token for the exact candidate AST, current source token and all reachable dependencies, including newly introduced part references. PUT recomputes that receipt in its write transaction; a missing receipt is 428 and a changed candidate/dependency is 412. Recompute policy and semantic validity in the admitted transaction using current theme/catalog/dependency snapshot. UI validation echoes are never proof of validity and are not trusted by PUT. Reject invalid writes with 400 and structured issues. Continue using 428 for missing preconditions and 412 for stale identity/version.
- Structured PUT validation is endpoint-local: save_typed_override_outcome_fenced returns ApiResult<TemplateOverrideWriteOutcome>, with Saved(record) or Invalid(issues). Invalid rolls back/drops the transaction without writes or cache-epoch change. The PUT handler in routes/themes/packages_and_overrides/override_if_match.rs maps Invalid to HTTP 400 JSON { code: template_layout_invalid, error: summary, validation_issues, truncated }; Saved retains current 201/200 and ETag behavior. Authentication, source-token/If-Match checks and their existing ApiError responses retain current 401/403/428/412 behavior and precedence. No shared error.rs redesign is needed. api/client.ts adds bounded validationIssues decoding and a typed optional property on ApiClientError; it accepts this envelope only for the expected code and uses ordinary text error fallback otherwise.
- Pure Rust interfaces: TemplateEditPolicy::for_target plus storage edit_policy supplies TemplateEditPolicy; validate_template_edit(document, policy, catalog, context, prior) returns Vec<TemplateEditIssue>. Storage supplies the graph and active snapshot; core has no I/O. TypeScript validateStudioTemplate mirrors fast semantic decisions; candidate mutations return document/selection or a reason.

Part graph dependency fingerprints belong in source-token freshness: include the sorted direct/transitive part source and override id/version fingerprints, catalog/schema digest and metadata/policy version, within existing bounded graph traversal. A Card/part/catalog update between validation and Save must return 412, not accept a stale parent policy. Bump the token tuple version, not the persisted layout envelope.

### 12. F01–F14 closure map

| Finding | Design section | Required evidence |
| --- | --- | --- |
| F01 opaque internals | 1–3 | Hero sub-elements and Card children edited, saved, reloaded and verified publicly |
| F02 part preview failure | 4 | Three observed parts plus every declared part load without root/main error |
| F03 invalid block and Save | 5 | Forbidden insertion filtered; invalid paste/API rejected; no invalid write |
| F04 stale errors/dirty | 6 | Undo, rapid navigation and delayed-response tests |
| F05 winning template unclear | 7 | Single/Archive precedence and Category/Tag inheritance shown accurately |
| F06 clipped list | 7 | 280/320/420px sidebar screenshots and keyboard search |
| F07 misleading defaults | 8 | Theme/Custom source tests, no open-time mutation, Footer label normalization |
| F08 incorrect swatch | 8 | Effective inherited colors and Reset at each viewport |
| F09 selection mismatch | 9 | Tree/canvas/inspector/toolbar agree after selection and navigation |
| F10 invisible insertion | 9 | End-of-page Heading insertion reveals new node; one-step Undo |
| F11 interaction mode | 10 | Mobile menu/details, core tabs, safe navigation and blocked form submit |
| F12 synthetic latest | 4 | Real latest versus empty-site sample, type/locale/draft cases |
| F13 loading mislabels | 6, 8 | Slow/failing catalogs do not show missing or delete-only until resolved |
| F14 language/accessibility | 7–10 | English/Vietnamese UI, clean heading names, keyboard and focus tests |

## Alternatives Considered

- **Convert rendered DOM back into blocks:** would lose dynamic sources, loops, option links and ownership. Not proposed; author explicit block sources instead.
- **Add more fields to opaque Hero/Card leaves:** improves colors but still prevents reordering or replacing inner elements. Not proposed for multi-element compositions.
- **Copy every shared part into the parent AST:** avoids scope navigation but loses synchronization and makes identical shared edits diverge. Use explicit part scope instead; loop card layout is local to its owning loop and says so.
- **Enable all theme JS in preview:** improves apparent parity but changes authenticated-preview security and can submit forms or navigate out. Keep the restricted preview and expose the public page.
- **Rewrite all saved documents on upgrade:** yields uniform trees but risks overwriting user layout decisions. New defaults plus explicit undoable local expansion preserve existing overrides.

These are proposed design choices for Owner review, not claims that the Owner previously rejected the alternatives.

## Non-Functional Requirements

- Preserve one Rust binary, pure core validation and all SQL inside storage. Use api/client.ts for Admin HTTP.
- No new persisted override format or DB table. Manifest/editor API additions are typed and bounded; package update never writes layout overrides.
- Cache rendered parts by theme/revision, source fingerprints, selected layout and dependency epoch; do not cache authenticated draft HTML as public. Profile part projections and card rendering to retain batching.
- Do not write theme files from Studio. Reset removes only the chosen theme/target override after the existing confirmation and source/version fence.
- Keep existing theme version IDs stable; publish package version 1.2.0 for each changed starter (theme_id remains unchanged). Version bump/install is explicit, not an on-disk demo edit.
- Match existing layouts at desktop/tablet/mobile before accepting conversion. Check spacing, image sizing, landmark count, header/footer links and script-disabled fallbacks; use per-package baselines, not one starter's screenshot for the other.
- Every new .rs/.ts/.tsx source file stays under 600 LOC. Refactor changed ratcheted modules by feature responsibility.
- Roll back by reverting the feature/package version using a backed-up site. A binary that cannot read the added metadata/new blocks must not be deployed onto retained new overrides without restoring that backup; no claim of old-binary compatibility is made.

### Final implementation refinements

- Document reads also return `own_source_token`. When only a child source changes, the editor offers an explicit baseline refresh that retains parent edits. Own-template changes require review/reload. Delayed reads cannot replace a newer edit or Save baseline.
- Scoped history uses the same site/actor/theme/target/locale ownership as local drafts. Scope navigation has one Save / Keep draft / Stay decision; it cannot trigger a second shell discard prompt.
- Canvas messages carry authored node ID plus rendered occurrence. Preview swaps preserve the selected clone and mount portal actions hidden until positioned.
- Public sample disclosure reconstructs Page layout, assigned Single custom template, typed Taxonomy and Archive route candidates from authorized sample records. The public-page action uses a server-resolved same-origin URL.
- Option Text defaults to theme typography; custom font size is opt-in. Card appearance and image position have actual styles, with image placement adapting to the current authored child count. Built-in Card padding defaults to its existing 24px and remains editable.

## Detailed Implementation Plan

### Target Files to Create/Modify

All paths below are repository-relative. Brace notation enumerates the named files; asset sets are exhaustively defined by the package manifest inventory above.

| Operation | Files | Change and reason |
| --- | --- | --- |
| Create | cms/crates/opendash-core/src/builder/template_edit_policy.rs | Typed data-context tokens and semantic issue API; reusable pure validation |
| Modify | cms/crates/opendash-core/src/builder/{mod.rs,validation/types.rs,validation/checks.rs}; src/block_schema/{mod.rs,validate.rs} within opendash-core | Thread edit policy and loop container constraints; preserve budgets and default-child restrictions |
| Modify | cms/crates/opendash-core/src/theme/{declarations.rs,enqueue.rs} | Add/validate part_editor metadata |
| Modify | cms/crates/opendash-server/src/theme/{mod.rs,layout_regions.rs,part_sources.rs,source_validation.rs,source_graph.rs,source_cache.rs} | Policy-aware strict part parsing, cache keys and package checks |
| Create | cms/crates/opendash-server/src/storage/overrides/template_edit_policy.rs; template_resolution_details.rs | Server policy/graph validation and same-resolver source/usage explanation |
| Modify | cms/crates/opendash-server/src/storage/overrides/{mod.rs,template_document.rs,studio_preview.rs,preview_document.rs,override_write.rs,root_render.rs,part_sources.rs,preview_samples.rs,template_preview_data.rs,theme_policy.rs}; candidates/{list_studio_targets.rs,render_preview_part.rs,preview_studio_with_cache_and_locale.rs,publictemplatecontext.rs}; resolve_2axis/{render_public_builder.rs,resolve_template_2axis_on_connection.rs} | Return metadata/policy, context substitution, proper part wrappers, samples, scoped validation and source fences |
| Modify | cms/crates/opendash-server/src/routes/{builder.rs,themes/template_document.rs}; src/routes/themes/{mod.rs,types.rs,packages_and_overrides/override_if_match.rs} | Extend read/preview DTOs and router wiring; reuse existing PUT/reset mutation guards |
| Modify | cms/crates/opendash-server/src/page/{loop_engine.rs,node_renderer.rs,root_wrapper.rs,cache_types/types.rs}; src/template_sec/policy/block_render.rs | Safe container rendering in loops, occurrence annotations and limited typed display context |
| Modify | cms/crates/opendash-server/src/builtin_blocks/{entry-title,entry-excerpt,entry-meta,entry-featured-image,entry-field,entry-terms,entry-nav,entry-related,archive-title,archive-description,archive-featured-image,archive-loop,archive-pagination,search-form,search-results}/block.json; src/page/{blocks_entry.rs,blocks_entry_nav.rs,blocks_entry_field.rs,blocks_entry_field_complex.rs} | Preserve date/category/image presentation with typed controls |
| Modify | cms/admin/src/api/{studio.ts,builder.ts,client.ts}; src/types.ts | Extend typed response/policy/preview-context and issue contracts |
| Create | cms/admin/src/studio/{studioTemplatePolicy.ts,useStudioTemplateStatus.ts,useStudioTemplateScope.ts,useStudioSelection.ts} | Pure policy parity, lifecycle state, part navigation and synchronized selection |
| Modify | cms/admin/src/studio/{StudioWorkspace.tsx,useStudioTemplateDocument.ts,studioTemplateDraft.ts,useStudioMode1Controller.ts,StudioTargetList.tsx,StudioCustomizerNav.tsx,StudioSamplePickerBar.tsx,StudioBlockCatalog.tsx,StudioBlockTree.tsx,StudioSidebarHeader.tsx,StudioSidebarFooter.tsx,StudioPreviewPane.tsx,useStudioBrowseLinks.ts} | Wire policy/status, list/source UX, shared editing, insertion, loading and modes |
| Modify | cms/admin/src/builder/{BuilderEditorCore.tsx,BuilderInspector.tsx,BuilderPreviewFrame.tsx,previewFrameBridge.ts,previewScriptBridge.ts,previewFrameHelpers.ts}; document/{validation.ts,loop_validation.ts,mutations.ts,clipboard_and_insert.ts,types_and_tree.ts} | Route every mutation through policy; overlay actions, source defaults and generation-bound reveal |
| Modify | cms/admin/src/fields/{UnifiedFieldForm.tsx,optionsSource.ts,controls/ChoiceControls.tsx,controls/VisualControls.tsx} | Show defaults without mutations; honest dynamic-source states, effective colors and cache identity |
| Modify/Create | cms/examples/themes/opendash-starter-theme/ and cms/crates/opendash-server/src/builtin_themes/opendash-starter/: theme.json, every declared template-part/*.html, route *.html and page-layouts/*.html; assets/style.css and declared language catalogs | Convert all visible compositions using the closed inventory; label defaults; retain separate package designs and new versions |
| Create | In each package: blocks/{hero-layout,option-text,option-link,option-image,featured-story,post-card-layout,bookmark-action,entry-tools,toc-list,field-list,entry-navigation,topic-directory}/{block.json,render.html} | Bounded semantic leaves/containers with existing Unified Field types; no new field engine. Split entry-tools into independent authored buttons, not one hidden group |
| Modify | In each package: existing blocks/{header-brand,header-navigation,header-search,header-language,header-cta,footer-brand,footer-navigation,post-card}/{block.json,render.html} where present | Correct source defaults/conditions and preserve retained leaf documents with explicit conversion UI |
| Modify | cms/l10n/opendash.pot and cms/l10n/vi.po; theme language source/catalog files selected by existing build tooling | Localize user labels, diagnostics, source explanations and actions |
| Create | cms/crates/opendash-server/tests/builder/studio_template_editing_policy.rs; tests/theme/studio_editable_components.rs; cms/admin/scripts/test-studio-template-policy.mjs; cms/scripts/studio_template_components_e2e.py | Semantic/API/visual/browser coverage, including A/B/A and mutation parity |
| Modify | cms/crates/opendash-server/tests/{builder.rs,theme.rs}; cms/admin/package.json; scripts/test-studio-ux.mjs and test-field-engine.mjs | Register focused suites and regression cases |
| Modify | cms/scripts/{studio_editable_parts_e2e.py,studio_template_regions_e2e.py,theme_full_documents_e2e.py}; fixtures used by those scripts | Adopt policy/source metadata and explicit sample modes without changing isolated-site discipline |
| Modify/Create | docs/product/PRODUCT_REQUIREMENTS.md; docs/contracts/{CORE_FOUNDATION.md,UNIFIED_FIELD_SCHEMA.md,M8_WRITER_INVENTORY.md}; docs/designs/SITEMAP.md; docs/verification/2026-12-01-studio-builder-editable-components.md | Document the approved delta, boundaries and actual final test evidence; retain historical acceptance documents |

The generated asset file inventory below expands all package asset sets. Proposed new modules are marked Create; production files are untouched during drafting.

### Slice S01: Policy and editor metadata

- **Dependencies:** Owner approval of this complete design.
- **File Ownership:** Core edit policy, block/manifest validation, server policy/document/source metadata and DTOs in the inventory.
- **Acceptance Criteria:** Deterministic policy for route/part/context; forbidden content slots/landmarks and graph edges rejected; exact-theme tokens retained; all shipped manifests parse with bounded metadata.
- **Rollback:** Revert this slice before dependent slices; no persisted layout writes or migration.

### Slice S02: Preview composition and real samples

- **Dependencies:** S01.
- **File Ownership:** storage/overrides preview/document/context/source-resolution files and Admin sample DTO/bar.
- **Acceptance Criteria:** HTML and block parts preview with valid complete wrappers; contextual references validated; latest real/sample labels truthful; auth, locale and URL/media boundaries unchanged.
- **Rollback:** Revert preview/DTO changes together; no saved AST transformation.

### Slice S03: Safe editable Card containers

- **Dependencies:** S01.
- **File Ownership:** Core/TS loop compatibility, server loop rendering/annotations, package Card schemas, core presentation controls and explicit legacy-leaf expansion.
- **Acceptance Criteria:** Card children reorder/style independently within absolute depth 8; clones map to authored nodes; budgets/default_children limits and zero-N+1 projections hold; saved old leaves remain intact until explicit conversion.
- **Rollback:** Revert new defaults/engine together before any production deployment; retained snapshots allow restoring earlier package versions.

### Slice S04: Convert shipped visible component trees

- **Dependencies:** S01–S03.
- **File Ownership:** Both package asset sets and internal typed render-context bridge.
- **Acceptance Criteria:** Closed manifest inventory has no opaque multi-element Hero/Card/section; Theme Options remain live defaults; first-page/featured/TOC/bookmark/locale behavior preserved; no open-time DB writes.
- **Rollback:** Restore prior package sources; never delete user overrides to make conversion pass.

### Slice S05: Shared scope and truthful source navigation

- **Dependencies:** S01, S02, S04.
- **File Ownership:** useStudioTemplateScope, document hook, source details/target list, routing integration and part entry/return actions.
- **Acceptance Criteria:** Shared impact visible; dirty navigation has three explicit choices; correct winner/inheritance shown; no implicit copy or Save All; A/B/A isolates source and drafts.
- **Rollback:** Revert UI/routes together; existing exact-target reads/saves continue to preserve records.

### Slice S06: Validation, Save and request lifecycle

- **Dependencies:** S01, S02, S05.
- **File Ownership:** Policy/status hooks, document mutations, mode controller, preview/save request orchestration and footer/header.
- **Acceptance Criteria:** Invalid/unvalidated AST cannot enable Save; every insertion path respects policy; Undo clears dirty correctly; stale responses ignored; concurrent edit during Save retained; 401/412 retain scoped drafts.
- **Rollback:** Revert state/controller as one unit; do not mutate saved records during rollback.

### Slice S07: Selection, inspector, discovery and interaction UX

- **Dependencies:** S03, S05, S06.
- **File Ownership:** Tree/canvas/overlay/inspector/field controls, cache identities, template list, bridge script/hash and l10n files.
- **Acceptance Criteria:** F06–F14 acceptance cases pass; defaults show effective source, inserted nodes are revealed, all selection surfaces agree, native mobile menu works in Interaction mode, headings have clean accessible names.
- **Rollback:** Revert bridge and pinned hash together; keep layouts/data unchanged.

### Slice S08: Final acceptance, drift and handoff

- **Dependencies:** S01–S07.
- **File Ownership:** Test files, E2E scripts, package fixtures, docs/contracts and final verification report.
- **Acceptance Criteria:** Complete Tier 1, native-browser matrix and scoped drift report pass at a recorded SHA; F01–F14 each has evidence; Owner receives one Feature PR and remaining limits.
- **Rollback:** No deployment until separate merge approval; failed acceptance remains on feature branch for repair.

### Verification Plan

**During implementation:** S01–S07 use only Tier 0 between slices: python3 cms/scripts/run-tests.py --check and npm --prefix cms/admin run typecheck for Admin changes. No binary build, runtime test or per-slice PR.

**Final Tier 1, once all slices are coded:**

    python3 cms/scripts/check-standards.py
    python3 cms/scripts/check-standards.py --self-test
    python3 cms/scripts/check-plans.py
    python3 cms/scripts/check-plans.py --self-test
    python3 .agents/scripts/check-agent-artifacts.py
    cargo fmt --manifest-path cms/Cargo.toml --all --check
    npm --prefix cms/admin run build
    node cms/scripts/check-i18n.mjs --strict
    npm --prefix cms/admin run test:studio-ux
    npm --prefix cms/admin run test:fields
    node cms/admin/scripts/test-studio-template-policy.mjs
    python3 cms/scripts/run-tests.py --changed
    git diff --check

Run existing theme check tooling for both new package versions. Run the existing part/region/full-document E2Es and new component E2E using their documented isolated-site arguments; the new script must expose --help and require an isolated site root plus dynamic/explicit test port. A script launch is not acceptance: capture actual results and inspect screenshots.

| Layer | Required cases and assertions |
| --- | --- |
| Core/parity | Context token matrix for part_entry under Page/Single, typed denies across callers, listing/taxonomy/search, and loop children; graph compatibility/cycles; slot/landmark rules; every mutation and preset; 8/512/256KiB limits; loop 16/4/2 limits; default_children 8/2; malicious or unknown fields rejected |
| Server/API | Zero-write opens; direct invalid saves rejected; matching source tokens and CAS; 428/412; same-version cross-theme rejection; part wrapper and referenced-context ACL including shell Header/Footer calls and nested AST edges; structured invalid-PUT/client issue decoding; media pins/reset/cache dependencies; private/draft samples not public |
| Async state | Old preview/error after target switch; late catalog/theme response; typing during Save; Undo to baseline; failed retry; auth user/role change; sample/viewport changes do not dirty AST |
| Components | Hero title/action/callout + responsive columns; card image/title/metadata/footer rearrangement and styling; each repeated entry stays distinct; featured fallback/first-page suppression; every declared part's source/tree/preview |
| Templates | Header/Footer; Page/Single/Index/Archive/Taxonomy/Search/404; typed Single/Archive; default/full-width/canvas; Category/Tag inherited versus real core fallback |
| Save/public parity | Save Hero and Card edits; reload Studio and actual public pages; compare AST, computed layout, entry values and unchanged full-document shell/SEO; restore/reset only the intended scope |
| Themes A/B/A | Use opendash-starter-theme and opendash-starter with equal versions where possible. Save distinct Header, shared component and Single/Index/Archive layouts; switch A/B/A; verify DB prefixes, public output, local unsaved drafts, cache and reset isolation. A-only Hero must be absent in B; do not invent a matching B part |
| UX/accessibility | Sidebars 280/320/420px; desktop/tablet/mobile iframe; VI/EN; keyboard tree/menus/Undo/Redo and actual drag/drop; clean heading names, non-nested controls, focus after insert/delete/navigation, slow/failing catalog |
| Interaction | Mobile summary Menu, details, core tabs/slider; links obey dirty guard; external URLs handled safely; forms blocked; theme-JS controls explained; no arbitrary script execution |

Use seeded temporary sites and accounts; never test persistent Save/reset/theme-switch over the owner's live edits. Preserve visual baselines before updating fixtures. For blank/missing-image/empty-list/disabled-feature cases show meaningful empty states rather than assuming non-rendered content means missing nodes.

Run one scoped drift review at final implementation. Record SHA, commands, screenshots, source tokens/identities without credentials, actual pass/fail and NOT RUN items. Tier 2 Rust release tests remain a batch-release activity and are not silently added here.

**For this design-only change:** run documentation checks, artifact checks, diff/link checks and node cms/scripts/codegraph-index-docs.mjs. Do not claim runtime fixes or run the feature acceptance suite before implementation.

*Drafted with EGM; implementation and merge remain separate Owner gates.*

## Expanded Package Asset File Inventory

The following existing files are Modify targets; paths come from the baseline checkout. New block files are enumerated separately. No directory glob authorizes unrelated changes.

### cms/examples/themes/opendash-starter-theme

- Modify: cms/examples/themes/opendash-starter-theme/theme.json
- Modify: cms/examples/themes/opendash-starter-theme/404.html
- Modify: cms/examples/themes/opendash-starter-theme/archive-post.html
- Modify: cms/examples/themes/opendash-starter-theme/archive.html
- Modify: cms/examples/themes/opendash-starter-theme/index.html
- Modify: cms/examples/themes/opendash-starter-theme/page.html
- Modify: cms/examples/themes/opendash-starter-theme/search.html
- Modify: cms/examples/themes/opendash-starter-theme/single-post.html
- Modify: cms/examples/themes/opendash-starter-theme/single.html
- Modify: cms/examples/themes/opendash-starter-theme/taxonomy.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/archive-heading.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-breadcrumb.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-cover.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-meta.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-related.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-sidebar.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-tags-profile.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-toc.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/article-tools.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/contact-cta.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/editorial-profile.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/featured-post.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/footer.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/header.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/home-featured.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/home-hero.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/home-latest-heading.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/not-found-0.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/not-found-1.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/not-found-2.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/not-found-3.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/not-found-4.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/page-context.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/pagination.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/post-card.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/search-heading.html
- Modify: cms/examples/themes/opendash-starter-theme/template-part/topic-directory.html
- Modify: cms/examples/themes/opendash-starter-theme/page-layouts/canvas.html
- Modify: cms/examples/themes/opendash-starter-theme/page-layouts/default.html
- Modify: cms/examples/themes/opendash-starter-theme/page-layouts/full-width.html
- Modify: cms/examples/themes/opendash-starter-theme/assets/style.css
- Modify: cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme-vi.mo
- Modify: cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme-vi.po
- Modify: cms/examples/themes/opendash-starter-theme/languages/opendash-starter-theme.pot
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-brand/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-brand/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-navigation/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-navigation/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-search/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-search/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-language/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-language/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-cta/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/header-cta/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/footer-brand/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/footer-brand/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/footer-navigation/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/footer-navigation/render.html
- Modify: cms/examples/themes/opendash-starter-theme/blocks/post-card/block.json
- Modify: cms/examples/themes/opendash-starter-theme/blocks/post-card/render.html

- Create: cms/examples/themes/opendash-starter-theme/blocks/hero-layout/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/hero-layout/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/option-text/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/option-text/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/option-link/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/option-link/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/option-image/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/option-image/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/featured-story/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/featured-story/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/post-card-layout/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/post-card-layout/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/bookmark-action/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/bookmark-action/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/entry-tools/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/entry-tools/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/toc-list/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/toc-list/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/field-list/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/field-list/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/entry-navigation/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/entry-navigation/render.html
- Create: cms/examples/themes/opendash-starter-theme/blocks/topic-directory/block.json
- Create: cms/examples/themes/opendash-starter-theme/blocks/topic-directory/render.html

### cms/crates/opendash-server/src/builtin_themes/opendash-starter

- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/theme.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/404.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/archive-post.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/archive.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/index.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/page.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/search.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/single-post.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/single.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/taxonomy.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/footer.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/header.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/home-heading.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/language-switcher.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/not-found-0.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/not-found-1.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/not-found-2.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/not-found-3.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/page-fields.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/post-card.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/search-heading.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/single-fields.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/single-navigation.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/single-post-fields.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/single-post-navigation.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/taxonomy-eyebrow.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/page-layouts/canvas.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/page-layouts/default.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/page-layouts/full-width.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/style.css
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/languages/opendash-starter-vi.po
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/languages/opendash-starter.pot
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-brand/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-brand/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-navigation/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-navigation/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-search/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-search/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-language/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-language/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-cta/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/header-cta/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/footer-brand/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/footer-brand/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/footer-navigation/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/footer-navigation/render.html
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/post-card/block.json
- Modify: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/post-card/render.html

- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/hero-layout/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/hero-layout/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/option-text/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/option-text/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/option-link/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/option-link/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/option-image/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/option-image/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/featured-story/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/featured-story/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/post-card-layout/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/post-card-layout/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/bookmark-action/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/bookmark-action/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/entry-tools/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/entry-tools/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/toc-list/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/toc-list/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/field-list/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/field-list/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/entry-navigation/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/entry-navigation/render.html
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/topic-directory/block.json
- Create: cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/topic-directory/render.html
