# SEO Authoring Foundation: Metadata, Sitemaps, Editor, Checklist and MCP

**Author:** Aster / Elephant
**Date:** 2026-12-03
**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner message on 2026-12-03: “Oke, mình duyệt spec này. Triển khai đầy đủ 5 nhóm theo spec giúp mình, kiểm thử và Goldfish review xong rồi báo lại, chưa merge nhé.” Resumed by “tiếp tục đi”.
**Implementation authorization:** Full five-group implementation, verification and Goldfish review authorized. Owner subsequently reviewed the PR demo and authorized PR#670 merge and preview cleanup on2026-12-03: “oke rồi. merge rồi clear  demo pr 670 đi”.
**Branch evidence:** [Implementation verification](../verification/seo-editor-mcp-foundation.md) and [final Goldfish](reviews/seo-editor-mcp-foundation/final_implementation_review.md); latest Owner merge instruction above supersedes the earlier no-merge restriction.
**Owner scope evidence:** Owner requested a detailed spec and Goldfish review for the five agreed groups, explicitly without implementing code, on 2026-12-03.
**Baseline:** `origin/main@450075e880de1468c03c8014427c0f5398416034`.
**Feature branch:** `feat/seo-editor-mcp-foundation`; one feature worktree and one eventual feature PR.
**Migration reservation:** `0071_seo_editor_mcp_foundation.sql`. No SQL file is created during drafting. `0070` is already reserved in [Activity History](admin-activity-history.md), although that feature currently uses a separate database. Do not reuse it without coordination. Recheck reservations before implementation; never renumber an applied migration.
**Goldfish Review:** Two initial rounds plus Owner-authorized targeted follow-up completed. D1-1 and I6 independently closed; related I1 remains closed. Follow-up scope: 0 Blocker / 0 Major / 0 Nit. This is design review, not implementation approval. Evidence is recorded in [review report](reviews/seo-editor-mcp-foundation/goldfish_review_report.md).

## Overview

This feature gives writers one SEO workflow in the existing entry Editor. Administrators define metadata defaults and sitemap policies. Writers see the effective title, description, canonical and robots policy, receive a local checklist, and review SEO proposals created by an external agent over MCP. XML, HTML and image sitemaps use the same public URL decisions as rendered HTML.

The first delivery includes five groups: metadata, sitemaps, Editor, content checklist and agent MCP. The wider 18-group SEO roadmap remains unchanged. It does not authorize implementing Schema Builder, analytics, a crawler or an embedded AI service.

## The Problem

Entry metadata, homepage settings, taxonomy metadata and extension projections already exist. The entry preview uses the browser origin rather than a resolved public URL and does not show all server fallbacks. Extension canonical/noindex values affect HTML, while sitemap and sibling hreflang queries primarily read stored entry metadata. An agent's existing metadata tool builds a full replacement from optional arguments, risking unintended clears. The Editor has no proposal inbox or shared checklist.

The feature must make those decisions inspectable without creating another content store, granting private media public access, or publishing an agent's suggestion as a side effect.

## Goals

- G1: Configure title/description templates by locale, CPT and taxonomy; show inheritance and explicit overrides.
- G2: Resolve canonical, robots and discoverability once for HTML, preview, API/MCP, hreflang and sitemap readers.
- G3: Deliver XML and image sitemap output, a public paginated HTML sitemap, CPT/taxonomy inclusion controls and authenticated exclusion explanations.
- G4: Provide an Editor panel with real fallbacks and a reproducible checklist for Vietnamese and English content.
- G5: Let an authorized agent read a saved SEO context, run the checklist and create a field-level proposal that a human can merge into the Editor buffer before saving.
- G6: Preserve drafts, concurrent edits, publication semantics, extension precedence, media ACL and revision recovery.

## Non-Goals

Schema Builder or new JSON-LD generation; link crawling or automatic internal links; sitewide content audit; Google Search Console/GA4/rank tracking; IndexNow; News/Video/Local/Podcast/Commerce SEO; AI Visibility; scheduled jobs; bulk SEO import/export; arbitrary robots.txt editing; redesigning Studio; modifying body text, slugs or media alt through a proposal. Existing JSON-LD, redirects and social image selection remain supported.

The CMS does not call an LLM provider. An external agent uses the existing authenticated connection. The checklist is deterministic and performs no network requests. This feature does not claim Google ranking, indexing or rich-result guarantees.

## Current Owning Sources

Paths and ranges below refer to the baseline, not the proposed implementation.

| Source | Relevant responsibility |
| --- | --- |
| `cms/crates/opendash-server/src/seo.rs:58–200` | Metadata DTOs, validation, SeoView and JSON-LD budgets |
| `cms/crates/opendash-server/src/storage/seo/home_seo.rs:82–218` | Entry fallback, extension merge, OG media and entry hreflang |
| `cms/crates/opendash-server/src/storage/seo/view_context/resolve_public_entry_path_in_tx.rs:300–470` | Archive/term metadata and alternates |
| `cms/crates/opendash-server/src/storage/sitemap.rs:28–245` | Public route candidates, SQL inclusion, count and pagination |
| `cms/crates/opendash-server/src/storage/plugin_projections/read/spawn_recompute_owner_projections_batched.rs:190–282` | Active-owner projection selection; scalar precedence and noindex OR |
| `cms/crates/opendash-server/src/content_render/document_integrations.rs:1–60` | Trusted final SEO head |
| `cms/crates/opendash-core/src/content/entry_input.rs:25–60` | Omitted/Clear/Set patch semantics |
| `cms/crates/opendash-server/src/storage/entries/slug_resolution/translationlinksummary.rs:189–234` | Composite entry write DTO |
| `cms/crates/opendash-server/src/storage/entries/body_and_refs/commit_composite_entry_save.rs:300–330` | Transactional route/SEO writes and media references |
| `cms/crates/opendash-core/src/search/extract.rs:37–130` | ACL-aware content traversal; plain text is insufficient for heading/link analysis |
| `cms/admin/src/features/editor/EntrySeoPanel.tsx:5–20` | Current form and preview |
| `cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs:131–190`, `tools_design.rs:309–357` | HTTP MCP catalog and current SEO replacement behavior |

GoldfishContext also includes [PRD](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [Writer Inventory](../contracts/M8_WRITER_INVENTORY.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), the projection sections of [Plugin ABI](../contracts/PLUGIN_ABI.md), [M7](../contracts/M7_SITE_FEATURES.md) and [design index](SITEMAP.md). No guest ABI or dependency change is planned.

## Critical User Journeys (CUJs)

### CUJ 1: Define defaults without changing entered metadata

**Given:** An Admin has published posts, translated terms and manual SEO overrides.
**When:** They save a CPT title template for one locale.
**Then:** Entries without higher-priority titles use it; explicit titles remain unchanged; preview states the source; public caches invalidate. Other locales preserve their own settings.

### CUJ 2: Write a draft with inherited metadata

**Given:** A writer edits a new or saved draft.
**When:** They change the title, excerpt, focus keywords or SEO fields.
**Then:** The panel previews the effective metadata and updates its checklist without saving/publishing. For a new entry it shows a tentative path; it does not claim the URL is reserved or indexable.

### CUJ 3: Explain a missing sitemap URL

**Given:** An entry is published but its active plugin requests noindex or a different canonical.
**When:** An authorized writer inspects SEO context, or an Admin opens sitemap diagnostics.
**Then:** HTML, XML/image sitemap decisions and hreflang agree. Diagnostics name all applicable exclusion reasons and sources, without exposing plugin secrets.

### CUJ 4: Review an agent proposal

**Given:** An agent has `content:read` and `content:write` through its current user and token; a saved entry exists.
**When:** It creates a proposal changing title and description.
**Then:** Only a proposal is stored. The Editor can list and compare it; accepting selected fields changes only the local buffer. Entry metadata and publication state are unchanged until the writer uses the existing save action.

### CUJ 5: Preserve concurrent changes

**Given:** A proposal targets entry version 12; another writer saves version 13 or an SEO default changes.
**When:** The first writer opens or tries to stage the proposal.
**Then:** It is marked stale, with the changed dependencies. No silent rebase occurs. Local unsaved edits remain; the user can copy individual suggested text or request a refreshed proposal.

### CUJ 6: Keep excluded content private

**Given:** Draft/trash/private CPT content, a disabled locale, inaccessible fields and media exist.
**When:** Anonymous users request any sitemap or an agent requests another user's inaccessible context.
**Then:** Public sitemap output contains only approved public candidates; authenticated endpoints enforce their own role/field permissions. Public responses never include exclusion explanations for private records.

### CUJ 7: Restore a previous SEO revision

**Given:** A writer saved accepted proposal fields plus new focus keywords/robots controls.
**When:** They restore an older revision.
**Then:** The restore produces a new revision under existing rules, restores authoring SEO state and preserves slug/publication state. It neither recreates a proposal nor publishes a draft.

## Technical Plan (Architecture)

### 1 Shared contracts and ownership

New pure models live in `opendash_core::seo`. SQLite work lives only in server `storage`. A server service composes persisted snapshots, permission-filtered authoring snapshots and pure calculations. Routes perform guards and limits. The Admin uses its API client and existing draft store.

```text
Stored entry/term/home + profiles + active extension projections + route claims
  -> shared effective route facts -> pure resolved SEO + provenance
       -> final HTML / hreflang / XML / image / HTML sitemap
       -> authorized Editor/API/MCP context and sitemap diagnosis
Editor buffer -> private authoring snapshot -> same template/checklist functions
MCP saved snapshot -> proposal row -> Editor field diff -> local buffer -> existing save
```

The new types are `SeoProfile`, `RobotsPolicy`, `SeoMetadataPatch`, `ResolvedSeo`, `SeoSource`, `SeoRouteDecision`, `SeoAnalysisInput`, `SeoAnalysisResult`, `SeoProposalInput` and `SeoProposalDto`. All serialized types use snake_case keys, reject unknown input fields and expose a `schema_version: 1` at profile/context/analysis/proposal envelopes.

### 2 Metadata inheritance and templates

Profiles have scope `site`, `home`, `cpt_single`, `cpt_archive` or `taxonomy`; scope_key is empty for site/home and the registered key otherwise. `taxonomy` applies to term archive pages, not every entry assigned that term. Entry templates use CPT scope, never an arbitrary category's template. Scope selection is exact locale; unset values fall back to that locale's site profile and then existing built-in fallback. No implicit cross-language copy.

For nullable scalar title/description, resolve in this order: manual target value; active plugin projection; active theme projection; most-specific configured profile template; locale site template; current built-in fallback. For a static homepage preserve the current combination of entry and homepage explicit metadata and the current homepage noindex guard; document it in the resolved source list rather than treating the same entry as a second sitemap URL. For a posts page its public archive continues to be the canonical route, not a duplicate ordinary Page item.

Existing projection ordering remains theme first then enabled plugins by ascending package id, with the last non-null scalar winning. Disabled/removed owners do not participate. noindex remains the OR of applicable restrictions and is never undone by a later extension or a false entry flag.

Templates accept only `{title}`, `{site_name}`, `{excerpt}`, `{type_name}`, `{term_name}`, `{page}`. `term_name` is allowed only in taxonomy scope; excerpt is sanitized public excerpt/summary, not an automatic dump of body/custom fields. Title is the target's display label; page is the positive pagination number. Empty optional values become empty strings, collapse whitespace and trim separators at the edges. Unknown/malformed tokens return 422 with a field error. No expressions, nested substitutions, HTML or custom-field lookups.

Template strings are at most 512 Unicode scalars; expanded title/description are safely truncated to the existing storage/display budgets 120/320 Unicode scalars, with a truncation warning. Explicit manually entered values keep existing 120/320 validation and reject overflow. Counts shown to users distinguish storage limits from illustrative search-result width. Existing unconfigured sites keep existing fallback output; no migration fills every entry with derived strings.

Canonical is either a validated manual/projection HTTP(S) override or the permalink authority's public path joined to configured public_origin. Canonical is not a free-form profile template. Root URLs compare as equivalent with/without the final slash; other URLs compare their normalized absolute serialization. No HTTP request follows or validates an external canonical. Pagination self-canonicalizes each supported page; filter canonical behavior retains the existing PublicQuery policy and is covered in tests.

OG title/description follow effective metadata; keep the existing explicit OG image and public reference gate. This feature does not add a site-wide default OG image or grant a private image merely because it appears in a proposal. Source records identify manual/profile/extension/default and target key, never extension settings or secrets. Current JSON-LD limits remain unchanged.

### 3 Robots semantics

Keep existing `noindex` booleans as the existing explicit restriction. New `RobotsPolicy` contains optional `nofollow`, `nosnippet` and `max_image_preview` (`none|standard|large`); profiles additionally accept `noindex`. Missing means inherit. False is not an override of a true restriction from another applicable layer. Combine noindex/nofollow/nosnippet by OR; choose the most restrictive image preview (`none < standard < large`), treating an absent limit as no additional restriction. The UI labels inherited restrictions and links Admins to their source; writers cannot force indexing against a site/profile/extension restriction.

Preview/error routes remain noindex,nofollow and private/no-store. Search remains noindex,follow unless a stronger safety guard applies. Do not change the current global indexing switch or robots.txt generation in this feature. When indexing is disabled, explain that robots blocking and noindex are different mechanisms; do not claim this removes already indexed URLs. New controls operate on robots metadata, not arbitrary robots.txt text.

Term authoring retains its current Admin-only SEO authority. Extend `TermSeoInput` with `robots: PatchField<RobotsPolicy>` using the existing three-state deserializer: omitted preserves `seo_robots_json`, null resets it to `{}`, object sets the validated local override. Existing term `seo: null` clears all explicit term SEO including new robots; `seo: {legacy fields only}` preserves the new robots override while retaining the existing replacement semantics for the five legacy fields. Term GET returns a normalized robots object; `TermSeoFields` adds the Advanced controls and Use default action, disabled for Editors. Storage validates and merges it in the existing term CAS transaction; no keyword/proposal workflow is added to terms. Home robots use the corresponding Admin-only settings transaction with the same omitted/preserve and null/clear rules. Keep legacy `SeoMetadataInput` unchanged; introduce extended wrappers for these authoring endpoints instead of forcing all older replacement clients to send new keys. Adapt the term-to-server metadata validation constructor without losing term robots.

### 4 Database and migration

Reserve one forward-only migration, 0071. It creates these tables and indexes, adds three `robots_json TEXT NOT NULL DEFAULT '{}'` columns to `entry_seo`, `taxonomy_terms` (named `seo_robots_json`) and `site_home_seo`, and adds no migration-time data backfill other than the singleton state. Existing data and applied migrations are untouched.

| Table | Exact logical schema and constraints |
| --- | --- |
| `seo_site_state` | `id INTEGER PRIMARY KEY CHECK(id=1)`, `version INTEGER NOT NULL CHECK(version>=1)`; initialize `(1,1)` |
| `seo_profiles` | `scope_kind TEXT`, `scope_key TEXT`, `locale TEXT REFERENCES site_locales(code)`, nullable `title_template`, `description_template`, `include_in_sitemap INTEGER CHECK IN(0,1)`, `robots_json TEXT NOT NULL DEFAULT '{}'`; composite PK `(scope_kind,scope_key,locale)` WITHOUT ROWID; validate scope enum and JSON object in storage |
| `entry_seo_authoring` | `entry_id INTEGER PRIMARY KEY REFERENCES content_entries(id) ON DELETE CASCADE`, `focus_keywords_json TEXT NOT NULL DEFAULT '[]'`; shares entry CAS, no independent version |
| `seo_proposals` | `id TEXT PRIMARY KEY` random unguessable 32-byte token encoded hex; `entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE`; `base_entry_version INTEGER NOT NULL`, `base_settings_version INTEGER NOT NULL`, `base_context_digest TEXT NOT NULL`; `before_json TEXT NOT NULL`, `patch_json TEXT NOT NULL`, `rationale TEXT NOT NULL`; `creator_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL`, `creator_token_id TEXT NOT NULL` audit identifier only; `client_request_id TEXT NOT NULL`; `status TEXT CHECK IN('pending','accepted','dismissed')`; `version INTEGER NOT NULL DEFAULT 1`; `created_at`, `expires_at`, nullable `resolved_at` UTC text; nullable `accepted_fields_json` |

Add indexes `idx_seo_proposals_entry_status(entry_id,status,created_at)` and `idx_seo_proposals_expiry(expires_at)`. The four tables plus three explicit indexes (including proposal idempotency) and the proposal text-primary-key autoindex add eight schema objects. These objects must remain within the repository schema-object ceiling, checked against the migrated database during implementation verification. Owner subsequently approved and authorized the [1,024-object schema amendment](seo-schema-budget-amendment.md), preserving256KiB SQL/object and2MiB total SQL plus exact fingerprints. Future ceiling changes still require a reviewed amendment. Backup-volume expansion remains a separate design.

Profile writes replace only the addressed profile under global `seo_site_state.version` CAS and increment it once; deleting an existing profile is also a versioned mutation. Missing or inactive providers retain their profile rows. Deleted/disabled locales keep rows until existing explicit locale purge, which must delete these rows transactionally. No generic cascading deletion of another locale's data.

Authoring keywords: at most five trimmed phrases, each 1–80 Unicode scalars; normalize whitespace, deduplicate case-insensitively with Vietnamese marks retained, total JSON <=2 KiB. First phrase is primary. These are private editorial data, never meta keywords/public JSON fields. They use entry CAS, composite saves, autosaves and revisions. Existing revisions missing the new fields normalize to empty keywords/empty robots; restoring them clears only these new authoring overrides, not current profile defaults.

Robots JSON is limited to 512 bytes, validated against the declared keys. SQL validates json_valid; storage enforces types and semantic keys. Proposal before/patch JSON captures SEO fields only, not the body or private fields. Rationale <=1,000 characters and never rendered as HTML. Patch serialized budget 8 KiB; before_json <=8 KiB.

#### Exact authoring DTO and replacement compatibility

`SeoAuthoringPatch = {focus_keywords: PatchField<Vec<String>>, robots: PatchField<RobotsPolicy>}` with both keys defaulting to Omitted and unknown keys rejected. Add `seo_authoring: PatchField<SeoAuthoringPatch>` to composite-save and autosave inputs; omission preserves both properties, null clears both to `[]`/`{}`, an object patches each member separately. `focus_keywords:null` or `[]` clears keywords; `robots:null` or `{}` clears local advanced robots. Boolean nulls inside robots are invalid. GET/composite save results return `seo_authoring:{focus_keywords:[],robots:{}}` with values populated as saved. The separate `seo` field keeps its existing legacy replacement behavior. An old client sending only `seo` (including `seo:null`) does not clear new authoring fields; clearing both requires explicitly sending both patches. New UI Use default for metadata does not touch keywords.

Sparse `SeoMetadataPatch` accepts the five legacy metadata keys plus the two authoring keys. Map focus_keywords and robots to authoring storage, never into the legacy SeoMetadataInput. For composite saves, if both an authoring member and an overlapping acceptance patch are present, require the staged values to match; reject conflicting duplicate instructions with 422. REST legacy PUT remains the five-field input and preserves authoring; new PATCH is the extended sparse contract. Home PUT gets an extended compatibility wrapper with an optional three-state robots member; missing preserves advanced robots and old noindex semantics stay intact.

#### Revision and autosave serialization

Reuse existing `entry_revisions.seo_json` and `entry_autosaves.seo_json`; add no revision/autosave columns. Extend CanonicalRevisionSeo with `robots` (default empty object, skipped when empty) and `focus_keywords` (default empty list, skipped when empty). The five existing keys retain their names, serialization order and existing null/false representation. A populated stored object is `{title,description,og_image_id,canonical_url,noindex,robots?,focus_keywords?}`. The canonical hash envelope keeps the same outer `seo` member. Normalize an all-empty legacy SEO object plus empty new members to None exactly as before; omit the new keys completely when empty. Therefore canonical bytes and hashes for every old payload remain identical. A nonempty new member keeps the SEO object even if all legacy fields are empty. Do not recalculate old stored revision hashes on migration.

Autosave `seo_touched` is true if either legacy SEO or authoring changed. On upsert, construct the complete SEO snapshot by merging the two patch groups with current saved SEO; omitted authoring from older autosave clients preserves its saved value. Autosave reads return the normalized extended SEO object and authoring DTO. Admin recovery and revision restore map both groups explicitly. New fields participate in SEO diff rows using stable paths `seo.robots.*` and `seo.focus_keywords`; permissions filter them with the entry SEO permission. Restoring an older revision with absent keys clears local new overrides, while current profile defaults remain untouched. Accepted proposal ids/status are not part of seo_json or revision hashes. Browser autosave retains a staged proposal reference in the draft store only; it does not mark a proposal accepted.

#### HTML sitemap namespace and migration safety

Use the existing reserved `/sitemaps` namespace: `/sitemaps/html` for the default locale and `/sitemaps/html/{locale}` for an enabled secondary locale. Static html routes take precedence over the existing numeric-part route `/sitemaps/{part}.xml`; register both explicitly in app.rs. Unknown or disabled locale returns 404. Sitemap pagination remains a page query, not a content slug. `sitemaps` is already in core RESERVED_SYSTEM_ROOTS and all current route/rewrite validators delegate to it. No new reserved root, namespace takeover, history release, custom collision preflight or old-binary history-deletion procedure is introduced.

Ordinary migration and restore retain the existing integrity, foreign-key, schema/migration and reference checks; this feature adds schema support and pending-proposal expiration only. Existing reserved-root rejection is a write-time route/rewrite guard, not a promise that restore semantically validates every retained public-path row. This feature adds no reserved-namespace restore scan or preflight and never deletes content or automatic redirect history to release a namespace. Test the current shared write-time root validator and static-versus-part route dispatch; do not assert a new backup rejection behavior. This choice deliberately replaces the earlier `/sitemap` proposal because changing a published colliding URL preserves automatic history, which existing Admin cannot fully release. The first delivery still contains the full HTML sitemap feature.

### 5 One effective public route decision

Implement a shared parameterized SQL CTE generator `effective_route_facts_sql()` in `storage/seo/route_facts.rs`. All route-policy readers use it instead of independently reconstructing noindex/canonical conditions. It starts from the existing permalink claims and visibility predicates, includes reason flags for omitted/inactive/nonpublic candidates, and joins the applicable locale profiles, explicit SEO and active extension projections. It never invokes guest code during a public GET.

For extension scalars, select the last valid non-null canonical in the same active-owner order as the projection reader; OR noindex over all participating owners. Use the same stored projection JSON shape and active theme revision/plugin enablement checks. The CTE emits the effective policy facts and `reason_flags`; title template expansion remains a pure Rust step. `load_resolved_seo_in_conn(conn,target,context)` reads these facts and applies the exact scalar/template contracts above. HTML must not retain a separate older canonical/noindex implementation.

Use fixed candidate identity `(route_kind,target_key,locale)` in the existing order: home, entry id ascending, archive key stable order, term id ascending, then locale. Preserve the existing route-kind numerical ordering and map keys explicitly rather than sorting ids as strings. Public paths come exclusively from permalink authority. Count/list/diagnostic queries wrap the same CTE. Batch loading extension metadata and translations must not issue one query per URL.

`index_eligible = site_indexing_enabled AND public_route_exists AND active_locale/provider AND not private/pattern/section AND not trashed AND published AND not effective_noindex AND self_canonical`. `sitemap_included = index_eligible AND effective_include_in_sitemap AND existing_nonempty_archive_or_term_requirement`. Sitemap exclusion alone does not add noindex and does not remove otherwise valid hreflang. Hreflang includes only live, index-eligible members, uses reciprocal groups and emits x-default only when the current default-language member qualifies.

Existing `exclude_from_sitemap` CPT settings remain a restrictive guard. A profile's false inclusion excludes its scope; true cannot override existing hard visibility/exclusion restrictions. Missing profile inclusion preserves current behavior. General entry profiles are inherited site → CPT; term profiles site → taxonomy; homepage uses site → home, with assigned entry restrictions also applied.

Reason enum in stable order: `not_found`, `private_target`, `trashed`, `unpublished`, `locale_disabled`, `provider_inactive`, `nonpublic_type`, `no_public_route`, `missing_public_origin`, `site_indexing_disabled`, `noindex`, `nonself_canonical`, `sitemap_scope_excluded`, `empty_archive`. Return all applicable authorized reasons, with the first as `primary_reason`. For privacy/auth failures, return 404/403 before reasons and never reveal target existence. Missing origin permits normal HTML without absolute canonical; XML/image sitemap returns 503 and authenticated diagnostics reports the configuration cause.

### 6 Sitemap output and user controls

Keep `/sitemap.xml` and `/sitemaps/{part}.xml`, the existing 5,000 URLs/part and 1,000,000 URL total cap. Add image extensions to the existing XML URL entries (`image:image`/`image:loc`); this is the image sitemap delivery, not a second competing URL index. At most 1,000 images per URL, with omission counts visible only in authenticated diagnostics. Use current readable asset URLs; escape XML; emit no deprecated caption/license/title extension tags.

Add `/sitemaps/html` and `/sitemaps/html/{locale}` for HTML sitemap, page size 100, query `page` positive decimal only; page 1 is canonical without query. It is a native SSR page using the existing document/head/chrome pipeline, grouped by CPT and taxonomy with ordinary crawlable links. It is noindex,follow, excluded from XML and lists the same included content for its locale. When indexing is off it returns 200 with an empty-content explanation and stronger noindex,nofollow; it does not bypass publication privacy. Missing origin permits relative HTML links and a configuration warning only in Admin.

Image extraction uses public entry body, supported Builder image/gallery/banner blocks, public media fields (including nested group/repeater) and eligible term images. Reuse public exposure and existing public-media gates. OG-only references may be included when already publicly granted; a media id appearing in a proposal never grants access. Include only same-site managed raster images whose lifecycle state is active; ignore unresolvable external URLs and hidden/secret fields. Deduplicate by canonical asset URL per page. Identify a page's content images rather than adding every header/logo to every entry. Unknown dynamic blocks cause `image_coverage: partial`, not an unbounded runtime renderer or remote fetch.

Serialization buffers are capped at 48 MiB UTF-8 per XML part (below the protocol 50 MiB ceiling). A deterministic part planning pass over the shared candidate query computes both URL-count and byte boundaries, including image and alternate markup; index and part endpoints use the same plan. Cache the immutable part plan by current SiteCacheEpoch plus persisted SEO settings version and public origin; include content/locale/projection/media changes in existing epoch invalidation paths. Build within one read snapshot; if a concurrent epoch change occurs before publication discard the plan. If XML would exceed budget after deterministic truncation of excess images, split the part, never silently omit the URL. Part count remains <=200; exceeding cap returns 503 with Admin diagnosis.

The part planner has one in-flight builder per site, guarded by a semaphore; at most 16 waiters, each waits at most 2 seconds, then receives 503 with Retry-After: 5. The builder reads keyset batches of at most 256 candidates in one read transaction/connection, releases transient image/text batches after counting their serialized bytes, and stores only part boundaries, URL/image counts and generation identifiers. It never stores every page or full XML in the plan. Plan construction has an 8 MiB working-memory cap, 64 MiB cumulative decoded content input budget and 3-second wall deadline per attempt; limit violations return `sitemap_plan_budget_exceeded` 503 without publishing a partial plan. A generation change permits one rebuild retry only (6 seconds maximum computation), after which `sitemap_generation_changed` 503 is returned. Cancelled/disconnected final waiters cancel the builder; release its transaction/permits on every path.

Cache one successful immutable plan per site, at most 1 MiB, with a 30-minute TTL and replace-on-generation-change eviction. Never serve an older-generation plan or old XML after a privacy-affecting change. To serialize a part, reopen a read snapshot matching its generation, repeat the shared keyset range, enforce the 48 MiB output cap, and recheck epoch before returning. At most one part serializer and eight bounded waiters per site, with the same 2-second wait/503 rule, prevent concurrent large buffers from multiplying. The 1,000,000 URL/200 part values are safety ceilings, not promises that every site can build within the smaller resource budgets. Extremely large/dynamic sites may receive a clear 503 and Admin diagnostic; eliminating this cold-path limitation would require a separately approved persistent sitemap-index design. Tests must include simultaneous cold requests and continuous writes; neither may start unlimited builders, serve stale private URLs or monopolize all five database connections.

Admin SEO settings at existing `#/settings/seo` gain tabs `Homepage`, `Metadata defaults`, `Sitemaps`. Keep sidebar position under Site Tools. Defaults select locale/scope; sitemap UI configures inclusion via profiles and shows URLs, origin/indexing state and paginated diagnostic rows (50 default, 100 max). No count claims for Google indexing. A per-entry Editor indicator links to its own explanation; Editors do not see Admin settings or sitewide diagnostics.

### 7 Analysis and Editor UX

Extend the existing entry SEO panel with three sections: `Search appearance`, `Content checks`, `Agent suggestions`; canonical/robots are under an `Advanced` disclosure. Use Admin primitives, keyboard labels, normal text contrast, and English msgids with Vietnamese translations. Display inherited values as placeholders/preview plus a source label; typing creates an override, `Use default` clears only that override. Do not populate defaults into stored entry fields on load.

The panel stays in its configured editor region and uses the existing save bar. No second Save or Publish action. A published entry prominently keeps the current warning that Save updates its public content. Show pending proposal count and a manual Refresh action; no polling service or notification automation is required. When the browser window regains focus, a single best-effort refresh is allowed; concurrent responses are fenced by entry id and request sequence.

Pure `analyze_seo(input)` accepts a normalized `SeoAnalysisDocument` containing main-title, resolved metadata, heading hierarchy, image alt states, links, text and explicit coverage flags. The server builds it from permission-filtered effective fields and saved/posted AST. Reuse ACL/traversal helpers from search, but do not use truncated FTS text for structural analysis. Parse sanitized rich text using a bounded tokenizer; ignore script/style/template content, never execute it. Walk schema-known public text/heading/image/gallery/link fields, local pattern refs once with cycle protection and AST max depth. Do not render theme JS, contact submissions, secret fields, template chrome or content-list items. Unknown/dynamic blocks yield partial coverage for affected check families.

Maximum authoring snapshot body is 512 KiB; <=2,000 block nodes and <=100,000 Unicode scalars of analyzed text. Above those limits, return coverage partial and mark the corresponding checks unknown; do not score missing/truncated material as absent. No more than 100 findings, 200 headings, 1,000 images and 1,000 links returned. Inputs are parsed within existing AST/schema limits and a 250 ms computation target; this is a target to measure, not existing measured performance.

Checks use stable rule ids and `pass|warning|unknown|not_applicable`, severity, i18n message key/params and optional field/block JSON pointer. Rules: missing effective title; missing description; long display title/description (soft suggestions, not Google requirements); effective noindex; external/nonself canonical; main heading missing/multiple; skipped heading level; informative image missing alt (explicit decorative alt="" exempt); no internal content link; primary phrase absent from title/description/main text. No density score, minimum word-count quota, numeric overall score, English-only readability formula or requirement to put a phrase in every heading. Keywords are a writer aid, never sent to Google.

Case/Unicode whitespace normalization retains Vietnamese diacritics. Phrase matching is Unicode case-insensitive substring matching after space normalization; do not claim linguistic stemming or semantic relevance. For CJK and unknown locale tokenization, phrase presence still works but word-boundary checks are not added. Main H1 coverage excludes the theme shell: if the entry title is known to be rendered by the active single layout, count it as the main heading; otherwise label main-heading assessment partial and link to public-preview review rather than asserting missing H1.

Unsaved Editor checks use a read-only POST carrying the current buffer to the server (350 ms debounce, AbortController and monotonically increasing request sequence). No autosave or public writes occur. New unsaved entries use a separate scope-based analysis endpoint without a reserved id. No buffer is automatically shared with an external agent. MCP context/analysis always names `source: saved` and entry version. Users can save a draft before requesting a new agent proposal; do not suggest saving a published article as a harmless draft operation.

### 8 Proposal lifecycle and concurrency

Agent tools create SEO-only proposals for saved entries. Allowed patch keys are `title`, `description`, `canonical_url`, `og_image_id`, `noindex`, `robots`, `focus_keywords`. No entry title/body/slug/status or arbitrary path patch. Reuse PatchField: omitted preserves; null clears nullable overrides/keyword list/robots object; null boolean is invalid; false explicitly removes only that entry's noindex restriction, not inherited restrictions. Empty strings normalize to clear for nullable text. Before values come from the server, not the agent.

Create takes `base_entry_version`, `base_context_digest`, `patch`, `rationale`, and `client_request_id` UUID. The digest covers saved entry version, current settings version, schema token, public origin/locale, effective route, active theme/plugin generation identifiers and applied SEO values. Compute in server code using existing pinned SHA256 implementation; no hashing dependency enters core. Recheck in a single transaction after obtaining mutation admission. Persist an idempotency mapping through `(creator_token_id,client_request_id)` on the proposal row (both required; add the composite UNIQUE index), returning the same id for identical requests and 409 for reused keys with a different patch. Do not store a body snapshot.

Proposal creation increments neither entry version nor settings version and never changes publication/media ACL. It is allowed in maintenance only according to existing mutation admission, and forbidden in Safe Mode. Limits: 20 pending per entry, 2,000 pending per site, 7-day expiry; opportunistic expiry/pruning on proposal mutations only, not scheduler. Accepted/dismissed rows are retained 30 days. GET treats expired pending proposals as `expired` derived state without writing. A persisted proposal cannot outlive permission checks: every read/stage/dismiss/save rechecks current user role, token status when applicable, live entry and field access. Deleting a creator token does not publish or delete content; it marks pending proposals unavailable for staging, with an authorized explanation.

The Editor stages selected fields only after displaying before/after and current source. It checks entry version, digest and each selected field's original saved value against the current local buffer. A field already edited locally cannot be overwritten; the user can explicitly copy suggested text. Any digest/version conflict marks the proposal stale; no automatic rebase. Staging is local state and remains in EditorDraftStore, including proposal id/version and selected field names. Dismissing makes an independent versioned proposal mutation and never saves the entry.

Composite save adds optional `seo_authoring` and `seo_proposal_acceptance {id,version,selected_fields,base_context_digest}`. The transaction checks normal entry/schema CAS before proposal checks, validates live pending/not-expired/creator still permitted and base dependency digest, merges permitted SEO values with the entire existing editor save, writes one revision, marks proposal accepted and records selected fields atomically. The selected fields must match the values staged from that proposal; if the writer subsequently changes a selected value, remove it from the acceptance list and treat it as a manual change. Empty selected list omits acceptance entirely. Unselected fields preserve local edits. Failed save leaves proposal pending and browser buffer intact. If the entry is immediate/published, only the ordinary human save performs the public update.

The existing MCP `update_seo` remains an explicitly direct-write tool, but changes to sparse semantics; its schema must expose every supported field and warn that it writes saved metadata. For a published/immediate entry require `allow_public_update:true`, otherwise return `public_update_confirmation_required` without writing. This is a deliberate safety tightening and must be called out in release notes. Existing REST PUT replacement remains for compatibility; add PATCH for sparse updates. Existing homepage MCP metadata update receives the same omission-preserving handling and explicit public-update confirmation. Default guidance tells agents to use proposals. These safeguards do not claim that a token with other existing content-write tools is technically unable to edit a live page.

### 9 API and MCP contract

Session routes use existing session/CSRF/Origin guards; read-only POST analysis also requires CSRF to avoid cross-site compute abuse. Mutations use AdmittedMutation/SiteCoordinator, Safe Mode checks and audit. Bearer routes reuse scope checks and existing user role/field gates. No new all-powerful SEO token scope.

| Method and path | Input/output and authority |
| --- | --- |
| GET `/api/admin/seo/profiles?locale=...` | Admin; profile list, built-in fallbacks, `settings_version`; no-store |
| PUT/DELETE `/api/admin/seo/profiles/{scope_kind}/{scope_key}` | Admin+CSRF; locale explicit query; If-Match settings_version; empty scope_key encoded as `site` for site/home route segment and normalized internally |
| POST `/api/admin/seo/profile-preview` | Admin+CSRF; scope, locale, candidate profile and target sample id; no write, 16 KiB |
| GET `/api/admin/content-types/{type_key}/entries/{id}/seo/context` | Existing Editor/Admin access; saved metadata, authoring settings, resolved values/sources, route decision, versions/digest and permission-filtered analysis document; body cap response 512 KiB |
| POST `/api/admin/content-types/{type_key}/entries/{id}/seo/analyze` | Editor/Admin+CSRF; expected_version/schema_token plus unsaved snapshot or source=saved; no write, 512 KiB |
| POST `/api/admin/seo/analyze-new/{type_key}` | Editor/Admin+CSRF; schema token, locale and candidate fields; no persistence; tentative route, 512 KiB |
| GET `/api/admin/seo/sitemap-diagnostics` | Admin; locale/type/reason filters, limit 1..100 and opaque keyset cursor; items+next_cursor, no full-site scan for a filtered page |
| GET `/api/admin/content-types/{type_key}/entries/{id}/seo/proposals` | Current Editor/Admin access; paged proposals, 20 default, 50 max; explicit Refresh |
| POST `/api/admin/seo/proposals/{id}/dismiss` | Current Editor/Admin+CSRF; proposal If-Match, no entry mutation |
| GET `/api/v1/seo/entries/{type_key}/{id}/context` | `content:read` plus current user role/field checks; same saved context |
| POST `/api/v1/seo/entries/{type_key}/{id}/analyze` | `content:read`; saved context only, no supplied body/private draft buffer; 8 KiB |
| POST `/api/v1/seo/entries/{type_key}/{id}/proposals` | `content:read`+`content:write`; create contract above, 16 KiB |
| POST `/api/v1/seo/explain-url` | `site:read` plus Admin; `{url:string}` <=8 KiB, same-origin HTTP(S), normalized via permalink authority; single `{requested_url,resolved_target,redirected_from,canonical_url,index_eligible,sitemap_included,reasons,sources,context_digest}` decision, no network fetch |
| GET `/api/v1/seo/sitemap-diagnostics` | `site:read` and Admin role; same diagnostic contract |
| PATCH `/api/v1/entries/{type_key}/{id}/seo` | `content:write`+current entry gates; If-Match and sparse patch; published/immediate requires explicit public-update confirmation |

All errors follow ApiError/ApiV1Error: 400 malformed/unknown keys, 401 unauthenticated, 403 permission, 404 inaccessible target, 409 stale schema/context/proposal state or reused idempotency key, 412 entry/settings/proposal CAS mismatch, 413 body limit, 422 semantic validation, 428 missing CAS, 429 proposal quota, 503 maintenance/origin/sitemap capacity. On conflict, return current version/digest only when the caller can read it, never another user's proposal content. MCP emits isError plus structured `{code,message,data}` in text JSON consistently with these codes.

New HTTP and stdio MCP tools: `get_seo_context`, `analyze_seo`, `propose_seo_changes`, `explain_sitemap_url`. `get_seo_context` requires content_type/id, returns saved source/version/digest. `analyze_seo` accepts content_type/id only. `propose_seo_changes` wraps the create contract and same guards. `explain_sitemap_url` accepts a target entry identity for content:read; arbitrary URL/sitewide mode requires site:read+Admin and same-origin URL resolution. URL mode forwards to POST `/api/v1/seo/explain-url`; entry mode forwards to the entry context GET and returns its route decision only. Normalize away fragments and tracking queries, reject auth/preview URLs and unsupported filter queries with 422, and never follow redirects over HTTP. Internal permalink aliases resolve directly to their target and populate redirected_from; unknown paths return 404. Refuse mismatched scheme/host/effective port against public_origin; missing origin returns 503. No SSRF fetch. Tool schemas, handler inputs, OpenAPI and stdio live-server forwarding must agree; use readOnlyHint only for the three read/analysis tools, never proposal creation. Stdio uses OPENDASH_URL/TOKEN and authenticated v1 routes, not direct local database writes.

### 10 Cache, lifecycle and recovery

Profile mutations bump settings_version and SiteCacheEpoch after commit. New authoring changes use existing entry/public epoch invalidation. Test all already-existing invalidation paths for publication/trash/purge, locale toggle/delete, provider enable/disable, theme switch, media replacement/quarantine and projection recompute; extend missing ones in the owning file listed below. Cached contexts include permission identity and never reuse an Admin view for another user; simplest initial policy is private/no-store for all authoring APIs and no cross-request analysis cache.

Draft and trash keep durable manual SEO/keywords and pending proposals, but proposals cannot be staged on trash. Restore to draft marks old proposals stale through entry version. Purge cascades authoring/proposals. Content translation copy carries SEO/keywords consistent with existing copy-on-create, not proposal history; locale-specific defaults are resolved afresh. Locale purge removes profile rows and proposal rows belonging to purged entries in its transaction. Backup contains authoring/profile/proposal data in the existing database snapshot. Restore-to-new-root preserves manual data, expires all pending proposals and changes context digest; no outgoing job or agent session is launched. No new public media reference source is introduced.

## Alternatives Considered

1. **Keep metadata, sitemap and Editor calculations separate.** Lower initial change count, but preserves conflicting canonical/noindex decisions and duplicates inheritance. Proposed rejection: one parameterized facts source and pure resolver give testable shared behavior.
2. **Materialize a new full SEO index and introduce background rebuilds.** Could speed complex reporting, but adds invalidation/recovery and scheduler work outside the chosen five-group first delivery. Proposed rejection: shared SQL policy facts and bounded batch reads; measure query plans and response limits before adding an index feature.
3. **Let an agent write metadata immediately by default.** Reuses existing tools, but affects published entries and cannot protect unsaved browser changes. Proposed rejection: proposal inbox plus explicit direct-write confirmation; retain compatible REST replacement for existing clients.
4. **Use a browser-local AI key and embedded provider.** Could analyze unsaved text directly, but introduces credentials, billing and privacy into this feature. Proposed rejection: deterministic local checklist and external MCP agent, with saved snapshot boundaries explicit.
5. **Make every profile override loosen earlier robots restrictions.** More flexible, but changes existing noindex safety and permits accidental re-indexing. Proposed rejection: restrictive merge and source explanations; Admin changes the restricting source explicitly.
6. **Add a Studio HTML-sitemap block now.** Useful placement control, but expands registry/render/schema scope. Proposed rejection for this delivery: native SSR HTML routes under the already-reserved `/sitemaps` namespace, ordinary menu links and existing theme chrome; a native block can be a later scoped feature. The HTML sitemap remains included in the first delivery.

## Non-Functional Requirements

- No dependency version changes, guest ABI changes, external service, cron or mandatory cloud account. New source files stay below 600 LOC; existing source ratchets remain enforced. Extract feature-owned helpers rather than increasing locked oversized modules.
- All new writers use existing admission, CAS and role gates; no SQL outside storage. No new public grant for draft/proposal data. Read analysis POSTs have request limits and per-session/token throttle 30/minute (additional to existing MCP transport limits), with bounded cleanup of idle limiter keys.
- Sitemaps use a read snapshot and bounded XML buffers; measure 10k/100k route fixtures, plugin projections and multiple locales. Acceptance targets: no per-route SQL pattern; representative page query EXPLAIN uses route/profile/projection indexes; configured maximum XML parts/buffer budgets are enforced. Record timings rather than promise unmeasured latency. Full part-plan rebuild is a known cold-path cost and must be reported for the 100k fixture.
- Old backups restore with default empty new authoring fields. SQL migration rollback means restoring a pre-migration snapshot with its matching older binary; never edit applied migrations or drop new tables from a live site. Feature-level rollback on the newer binary clears profiles under CAS or disables new UI paths while keeping durable metadata.
- No browser screenshot, build, runtime test or migration application is part of this drafting task. These are implementation acceptance requirements below.

## Detailed Implementation Plan

### Target Files to Create/Modify

The following is the intended implementation allowlist, not authorization to implement. `N` means create and `M` means modify. Related files are grouped by exact path, with no production glob. Any additional owner must be added to this spec before implementation. Generated translation catalog output is limited to the two named catalogs.

| ID | Files and ownership | Contract/change |
| --- | --- | --- |
| F01 | N `cms/crates/opendash-core/src/seo/mod.rs`, `cms/crates/opendash-core/src/seo/types.rs`, `cms/crates/opendash-core/src/seo/templates.rs`, `cms/crates/opendash-core/src/seo/policy.rs`, `cms/crates/opendash-core/src/seo/analysis.rs`, `cms/crates/opendash-core/src/seo/extract.rs`, `cms/crates/opendash-core/src/seo/tests.rs`; M `cms/crates/opendash-core/src/lib.rs`, `cms/crates/opendash-core/src/content/taxonomy.rs` | Pure DTOs/validators, resolve_templates/merge_robots/analyze_seo, bounded structural extraction; expose seo module |
| F02 | N `cms/migrations/0071_seo_editor_mcp_foundation.sql`; M `cms/migrations/README.md` | Reserved additive schema and documented backup compatibility |
| F03 | N `cms/crates/opendash-server/src/storage/seo/profiles.rs`, `cms/crates/opendash-server/src/storage/seo/route_facts.rs`, `cms/crates/opendash-server/src/storage/seo/resolved.rs`, `cms/crates/opendash-server/src/storage/seo/authoring.rs`, `cms/crates/opendash-server/src/storage/seo/proposals.rs`; M `cms/crates/opendash-server/src/storage/seo/mod.rs` | `get/put/delete_profile`, `effective_route_facts_sql`, `load_resolved_seo_in_conn`, keyword and proposal transactions, digest and idempotency |
| F04 | M `cms/crates/opendash-server/src/routes/seo.rs`, `cms/crates/opendash-server/src/seo.rs`, `cms/crates/opendash-server/src/storage/seo/home_seo.rs`, `cms/crates/opendash-server/src/storage/seo/entry_routes.rs`, `cms/crates/opendash-server/src/storage/seo/view_context/resolve_public_entry_path_in_tx.rs`, `cms/crates/opendash-server/src/storage/seo/route_validation/resolve_custom_or_redirect_path.rs`, `cms/crates/opendash-server/src/content_render/document_integrations.rs` | Adapt all entry/home/archive/term HTML to shared facts; additional robots, source-aware DTOs, preserve existing signature adapters |
| F05 | M `cms/crates/opendash-server/src/storage/sitemap.rs`, `cms/crates/opendash-server/src/routes/sitemap.rs`; N `cms/crates/opendash-server/src/storage/seo/sitemap_images.rs`, `cms/crates/opendash-server/src/storage/seo/sitemap_parts.rs`, `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs`; M `cms/crates/opendash-server/src/routes/public_content/mod.rs` | Shared candidate CTE, image extraction, byte-aware part planner, locale HTML pages under the existing reserved namespace |
| F06 | N `cms/crates/opendash-server/src/seo_authoring/mod.rs`, `cms/crates/opendash-server/src/seo_authoring/context.rs`, `cms/crates/opendash-server/src/seo_authoring/analysis.rs`; M `cms/crates/opendash-server/src/main.rs` | Permission-filtered context builder, saved/unsaved analysis service and throttling; expose service module |
| F07 | N `cms/crates/opendash-server/src/routes/seo_authoring.rs`; M `cms/crates/opendash-server/src/routes/mod.rs`, `cms/crates/opendash-server/src/app.rs` | Session profile/context/analysis/proposal/diagnostic endpoints and body limits; register public HTML sitemap routes |
| F08 | N `cms/crates/opendash-server/src/routes/api_v1/seo.rs`, `cms/crates/opendash-server/src/routes/mcp_http/tools_seo.rs`; M `cms/crates/opendash-server/src/routes/api_v1/mod.rs`, `cms/crates/opendash-server/src/routes/api_v1/openapi.rs`, `cms/crates/opendash-server/src/routes/api_v1/design.rs`, `cms/crates/opendash-server/src/routes/mcp_http/mod.rs`, `cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs`, `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`, `cms/crates/opendash-server/src/routes/mcp_http/tools_site.rs`, `cms/crates/opendash-server/src/mcp/tools.rs`, `cms/crates/opendash-server/src/mcp/prompts.rs` | v1 contracts, HTTP/stdio catalogs, sparse direct writes, public-update acknowledgement and saved-snapshot/proposal guidance |
| F09 | M `cms/crates/opendash-server/src/storage/entries/slug_resolution/translationlinksummary.rs`, `cms/crates/opendash-server/src/storage/entries/body_and_refs/prepare_composite_entry_save.rs`, `cms/crates/opendash-server/src/storage/entries/body_and_refs/commit_composite_entry_save.rs`, `cms/crates/opendash-server/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs`, `cms/crates/opendash-server/src/routes/entries/crud.rs` | Composite authoring DTO/preflight/commit/response, one-transaction proposal acceptance and entry revision |
| F10 | M `cms/crates/opendash-core/src/revisions/types.rs`, `cms/crates/opendash-core/src/revisions/canonical.rs`, `cms/crates/opendash-server/src/storage/revisions/types.rs`, `cms/crates/opendash-server/src/storage/revisions/snapshot_queries.rs`, `cms/crates/opendash-server/src/storage/revisions/capture.rs`, `cms/crates/opendash-server/src/storage/revisions/read_and_diff.rs`, `cms/crates/opendash-server/src/storage/revisions/diff_builder.rs`, `cms/crates/opendash-server/src/storage/revisions/autosave_merge.rs`, `cms/crates/opendash-server/src/storage/revisions/restore.rs`, `cms/crates/opendash-server/src/storage/revisions/restore_preflight.rs`, `cms/crates/opendash-server/src/storage/revisions/autosave.rs` | Version-tolerant keywords/robots snapshots, diff and restore, preserve old hashes via default normalization |
| F11 | M `cms/crates/opendash-server/src/storage/taxonomy/meta.rs`, `cms/crates/opendash-server/src/storage/settings/locales/orphans.rs`, `cms/crates/opendash-server/src/storage/restore.rs`, `cms/crates/opendash-server/src/storage/plugin_projections/read/spawn_recompute_owner_projections_batched.rs`, `cms/crates/opendash-server/src/storage/media/metadata.rs` | Locale purge/restore proposal expiration; audit/repair epoch invalidation in existing mutation owners only |
| F12 | M `cms/admin/src/api/revisions.ts`, `cms/admin/src/features/revisions/useSingleEditRevisions.ts`, `cms/admin/src/api/taxonomy.ts`, `cms/admin/src/features/taxonomy/TermSeoFields.tsx`, `cms/admin/src/features/revisions/types.ts`, `cms/admin/src/features/revisions/RevisionSnapshotView.tsx`, `cms/admin/src/api/seo.ts`, `cms/admin/src/features/content/types.ts`, `cms/admin/src/features/editor/EditorDraftStore.ts`, `cms/admin/src/features/editor/EntrySeoPanel.tsx`, `cms/admin/src/features/editor/SingleEditWorkspace.tsx`, `cms/admin/src/features/editor/PanelRegionRenderer.tsx`; N `cms/admin/src/features/seo/EntrySeoWorkspace.tsx`, `cms/admin/src/features/seo/SeoSearchAppearance.tsx`, `cms/admin/src/features/seo/SeoChecklist.tsx`, `cms/admin/src/features/seo/SeoProposalInbox.tsx`, `cms/admin/src/features/seo/seoDraft.ts`, `cms/admin/src/features/seo/useSeoAnalysis.ts` | Shared DTOs, field-level drafts, source labels, debounce/abort, proposal staging and save acceptance; entry integration stays small |
| F13 | M `cms/admin/src/features/seo/SeoPanel.tsx`; N `cms/admin/src/features/seo/SeoProfilesPanel.tsx`, `cms/admin/src/features/seo/SeoSitemapsPanel.tsx`; M `cms/l10n/opendash.pot`, `cms/l10n/vi.po` | Existing SEO route tabs, Admin-only defaults/sitemap diagnostics and localized messages |
| F14 | N `cms/crates/opendash-server/tests/seo_authoring_foundation.rs`, `cms/crates/opendash-server/tests/seo_sitemap_consistency.rs`, `cms/crates/opendash-server/tests/seo_mcp_proposals.rs`, `cms/admin/scripts/test-seo-authoring.mjs`, `cms/scripts/seo_editor_mcp_e2e.py` | Meaningful resolver/privacy/contract/concurrency/browser acceptance tests, isolated site root/port |
| F15 | M `docs/contracts/M7_SITE_FEATURES.md`, `docs/contracts/M8_WRITER_INVENTORY.md`, `docs/designs/SITEMAP.md`, `docs/product/PRODUCT_REQUIREMENTS.md`, `cms/sdk/js/opendash.d.ts`; N `docs/verification/seo-editor-mcp-foundation.md` | Scope supersession, writer inventory, new HTML sitemap URLs and API/tool documentation; SDK changes only if existing SEO input documentation is exposed there |

Every allowlist item is repository-relative. Before approval, verify every M path against the baseline; path corrections do not authorize unrelated refactors. New files exceeding 600 LOC must be split by actual SEO responsibility and recorded here.

### Slice S01: Pure contracts and additive storage

**Dependencies:** Owner approval of the complete spec; migration reservation checked; no implementation during drafting.
**File Ownership:** F01, F02, F03 (profile/authoring/proposal DTO/storage scaffolding), F06 module declaration.
**Acceptance Criteria:** Typed patch/default/robots/keyword validation is defined; migration preserves old values; empty settings preserve old output; no new API is enabled; schema object and existing namespace checks are specified in migration tests.
**Rollback:** Revert code before deployment; after migration use snapshot+matching binary. Do not drop live authoring data.

### Slice S02: Effective metadata and route policy

**Dependencies:** S01.
**File Ownership:** F03 route_facts/resolved, F04, F11 projection invalidation.
**Acceptance Criteria:** Scalar order, restrictive robots, static home/posts archive and active extension facts are shared by render and diagnostics; no Wasm/JS on public GET; no public draft media grant.
**Rollback:** Keep additive schema, revert callers to old resolver only before release; any temporary behavior difference must not be deployed as a standalone feature.

### Slice S03: XML image and HTML sitemaps

**Dependencies:** S02.
**File Ownership:** F05, F07 public route registration.
**Acceptance Criteria:** Shared count/list decisions and reciprocal hreflang; image extraction respects public ACL; byte boundaries/index agree; HTML pages follow locale and pagination policy; static HTML routes do not interfere with numeric sitemap parts or content routes.
**Rollback:** Revert the new HTML routes and sitemap adapters together before deployment; the existing sitemaps root reservation remains unchanged.

### Slice S04: Read APIs and deterministic analysis

**Dependencies:** S02.
**File Ownership:** F01 analysis/extract, F06, F07, F08 read contracts, F14 test definitions.
**Acceptance Criteria:** Authenticated context carries saved version/digest; unsaved analysis never persists; structural rules and unknown coverage work for rich text/AST/locale; private fields stay excluded.
**Rollback:** Disable new read APIs and panel integration, preserve saved authoring data.

### Slice S05: Composite saves and revision recovery

**Dependencies:** S01, S04.
**File Ownership:** F03 authoring, F09, F10, F11 locale cleanup.
**Acceptance Criteria:** Old clients omit new fields safely; keywords/robots participate in one entry CAS/revision/autosave; copy-on-create and purge/restore preserve the stated lifecycle.
**Rollback:** Keep new columns/data; revert feature clients and preserve stored values with absent-field normalization. Old binary rollback requires snapshot.

### Slice S06: MCP proposals and safe direct writes

**Dependencies:** S04, S05.
**File Ownership:** F03 proposals, F08, F09 acceptance, F11 restore expiration, F15 tool documentation.
**Acceptance Criteria:** HTTP and stdio schemas agree; missing/null/false semantics verified; proposal creation never writes entry; context/CAS/idempotency/expiry/permissions enforced; published direct write requires explicit acknowledgement.
**Rollback:** Disable new proposal creation, retain inbox history, and expire pending rows; do not silently restore destructive replacement semantics for optional MCP fields.

### Slice S07: Editor and settings experience

**Dependencies:** S03–S06.
**File Ownership:** F12, F13, F14 Admin behavior tests.
**Acceptance Criteria:** Panel preview and checklist reflect current buffer; source labels and Advanced controls are usable; proposal diff/staging protects local edits; Admin settings and sitemap explanations work without exposing them to Editors; 401/412 recovery intact.
**Rollback:** Restore old UI paths while retaining durable data; no profile deletion or content overwrite as rollback.

### Slice S08: Feature verification and documentation closure

**Dependencies:** S01–S07 complete.
**File Ownership:** F14, F15, this spec and its review/verification reports.
**Acceptance Criteria:** Run one Tier-1 batch plus targeted E2E and drift review; record exact feature SHA, results and NOT RUN items; open one feature PR only after implementation is separately authorized and complete.
**Rollback:** Fix affected behavior and rerun scoped checks; do not merge with unresolved security/privacy/CAS failures.

### Verification Plan

During this drafting task run only documentation checks: check-plans and self-test, agent-artifact validation, diff check, documentation index. Do not run migration, cargo build/test, Admin build or a live server. The commands below are future implementation gates.

Between intermediate S01–S07 checkpoints: `python3 cms/scripts/run-tests.py --check`; additionally `npm --prefix cms/admin run typecheck` when Admin changes; then checkpoint commit. No intermediate binary build, tests or slice PR.

At S08 run the required single Tier-1 batch:

```bash
python3 cms/scripts/check-standards.py
python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run build
node cms/scripts/check-i18n.mjs --strict
python3 cms/scripts/run-tests.py --changed
node cms/admin/scripts/test-seo-authoring.mjs
python3 cms/scripts/seo_editor_mcp_e2e.py
git diff --check
node cms/scripts/codegraph-index-docs.mjs
```

The E2E harness accepts `--binary` and `--artifact-dir`; it creates a disposable site root internally and selects a free local port. Never use the live demo's port/database/runtime. Its run must explicitly exercise browser behavior using available browser tooling in addition to HTTP contracts; document which browser/version was used. If automation cannot drive the browser, mark that part NOT RUN and do not claim UI verification.

Required assertions:

| Area | Cases |
| --- | --- |
| Migration/compatibility | Existing populated DB and clean DB; 0070 numbering not reused; object ceiling; clean/early/current database migration and restore compatibility; no new namespace collision preflight; old payload/revision canonical bytes and hashes preserved; old metadata PUT/composite/autosave preserve nonempty new authoring fields |
| Templates | Locale/site/CPT/taxonomy specificity; explicit clear; unsupported token/scope; Unicode bounds; manual > plugin > theme > configured default; no mutation of saved defaults |
| Policy consistency | Plugin-only noindex/canonical; disabled owner/theme switch; static homepage and posts page; term/archive emptiness; pagination; missing origin; restrictive robots; sitemap exclusion independent of noindex/hreflang |
| Sitemap | All draft/trash/private/provider/locale paths absent; image ACL and replacement; XML escaping; URL/byte/part boundaries; deterministic index/part plans; concurrent cold requests, cancellation, bounded waiters, memory/deadline caps and continuous-write failure without stale output; HTML locale/page/navigation; existing reserved-namespace write validators and static HTML/numeric-part dispatch; unchanged restore validation with no new reserved-path rejection assertion |
| Checklist | Vietnamese phrases; decorated empty alt; rendered title H1 coverage; rich text and recursive AST; public nested fields; unknown dynamic blocks/pattern cycle; quotas mark unknown; no network/script execution |
| Agent/MCP | Saved source/version; field ACL; tool schema/handler/OpenAPI parity; REST PUT backward compatibility; sparse PATCH missing/null/false; public-update acknowledgement; identical/different idempotency retry |
| Proposal workflow | Pending/expired/stale/revoked-token/role-downgrade/trash; 401/412 retain buffer; staged fields versus local edits; atomic revision+acceptance; failed save leaves pending; no live change on propose/stage/dismiss |
| Operations | Maintenance/Safe Mode guards; no secret/body in proposal/audit logs; locale purge; backup/restore expiration; schema/profile/provider changes stale the digest; accepted history stays recoverable |
| UX | Keyboard/mobile-width labels; English/Vietnamese; no inherited values written on open; unsaved checks request race; Admin/Editor separation; manual refresh and focus refresh do not lose edits |

After any fix or final main sync, rerun affected checks and record SHA/scope. Tier 2 remains a separate release batch (`run-tests.py --group all --release` covers Rust only), not required by this spec's drafting task. Spec approval and merge approval remain separate Owner gates.

## External References

- [Rank Math metadata](https://rankmath.com/kb/titles-and-meta/) and [MCP tools](https://rankmath.com/kb/mcp-tools/) motivate workflow coverage, not compatibility with WordPress plugins.
- [Google sitemap guidance](https://developers.google.com/search/docs/crawling-indexing/sitemaps/build-sitemap) and [image extensions](https://developers.google.com/search/docs/crawling-indexing/sitemaps/image-sitemaps) support XML delivery; HTML sitemap is an OpenDash navigation choice.
- [Google robots metadata](https://developers.google.com/search/docs/crawling-indexing/robots-meta-tag) and [noindex crawl requirements](https://developers.google.com/search/docs/crawling-indexing/block-indexing) distinguish crawl control from removal guarantees.

*Drafted with EGM. Owner scope approval is not implementation approval.*

## Delivery lifecycle and Owner gates

Owner approved implementation on 2026-12-03. Execute S01–S08 sequentially on this feature worktree. Report completed behavior, actual SHA-scoped checks, remaining limits and one Feature PR to Owner after implementation and review. Do not merge until separate Owner approval. At that later gate, sync origin/main once if needed, rerun affected verification, merge one PR, update SITEMAP and verification evidence, index docs, then remove the feature branch/worktree and its build cache.
