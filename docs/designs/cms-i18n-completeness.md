# CMS-wide i18n completeness and regression prevention

**Date:** 2026-12-04
**Author:** Codex / Elephant
**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner approved this reviewed spec with “duyệt” in chat on 2026-12-04, following delivery of docs commit2214f275208e118bd93bb62876d91c7cc107d6cb. Owner subsequently explicitly authorized all five implementation slices, tests and code review on2026-12-04, without merge.
**Goldfish Review:** Design + implementation-readiness; initial review and targeted follow-up completed on 2026-12-04, including confirmation of the final fixture-derivation correction; 0 remaining Blocker/Major. Results recorded in [review report](reviews/cms-i18n-completeness/goldfish_review_report.md).
**Baseline SHA:** b956d3ac822b53a3fc6a8ecdef52253802649124
**Execution Gate:** Owner authorized all five implementation slices, tests and implementation Goldfish in chat on2026-12-04; Owner subsequently authorized CI completion, merge and main-demo rollout on2026-12-04; final-head CI gates apply.
**Migrations:** None; no change to SQL schema, backup format or capacity.
**Implementation checkpoint:** S01–S05 implemented. Initial production closure `1443fa3c7`; final integration `779dcbeac` includes main PR674/675, their scoped i18n coverage and canonical PO normalization. See [verification](../verification/cms-i18n-completeness.md) and [independent code review](reviews/cms-i18n-completeness/code-review-summary.md) for actual executed scopes, performance disposition and limits. Owner authorized merge/demo rollout on2026-12-04; final-head CI gates apply.
**Delivery:** One feature branch/worktree `feat/cms-i18n-completeness`, five sequential internal slices, one feature PR, separate Owner approval before coding and before merging.

## Overview

Finish the existing gettext implementation across Core-generated Editor metadata, Admin screens, server messages, package metadata and public templates. English is the system source language; Vietnamese is the first complete translation. Admin language and content language remain independent.

This is a coverage and correctness repair, not a replacement localization engine. It extends the current CatalogRegistry, gettext helpers and existing package lifecycle. It preserves raw editable schemas, authored values, provider ownership, permissions and machine-readable identifiers.

## The Problem

On the audited main/demo baseline, an English Admin still shows Core labels such as “Tóm tắt” and “Cấu hình SEO”. The effective Editor API contains 10 Vietnamese label positions. Six Starter blocks contain 58 Vietnamese metadata positions. Native Admin extraction found 103 keys absent from the committed POT; 85 static keys and nine dynamic date/time labels lack Vietnamese translations. A rejected token returns a Vietnamese system error in English Admin. Several successful job DTOs expose untranslated errors. The current `check-i18n --strict` passes despite these holes.

These are observed snapshot counts, not future fixed quotas. Lexical candidates include logs, technical tokens and user content; they must not be counted as confirmed defects. [Audit baseline and source evidence](reviews/cms-i18n-completeness/audit-baseline.md) define the starting scope.

Existing specifications remain authoritative for gettext lookup, content locales, field ACL, storage format 2 and draft/publish behavior. This document refines coverage, display projection and verification of [gettext localization](gettext-pot-po-mo-localization.md), [English defaults](english-default-l10n.md), [Admin localization](admin-i18n-and-multilingual-settings.md), and [date/time formatting](site-datetime-format.md). It does not declare those historical features wholly unimplemented.

## Goals

- G1: System-owned visible text, accessible labels, hints, validation and task messages follow the effective Admin locale on all shipped Admin surfaces, including login and error states.
- G2: Every classified system string has a stable English msgid, the correct text domain and a non-empty Vietnamese translation where human language is required.
- G3: Display translation never alters author content, editable labels, stored option values, schema tokens, ETags used for writes, revision history or publication state.
- G4: Public system text follows the resolved public content/site locale, independently of Admin locale.
- G5: Deterministic guards fail when known coverage defects return. Coverage reports enumerate unsupported/opaque extension text rather than claiming arbitrary third-party packages are fully translated.

## Non-Goals

No new locale picker, per-user language preference, translation service, dependency upgrade, Plugin ABI/worker change, new language pack format, new public API, SQL migration, backup-limit uplift or automatic theme replacement. No automatic translation of article bodies, SEO titles/descriptions, taxonomy names, user labels, custom CSS, URLs, identifiers, logs or default/sample content already saved by users. Complete translations for the other language-picker locales and full RTL certification are not part of this feature; existing English fallback remains.

## Critical User Journeys (CUJs)

| ID | Given / When | Then |
|---|---|---|
| CUJ-01 | English Admin edits a Vietnamese post | Excerpt, SEO settings and Clear value labels are English; post text and SEO values stay Vietnamese. |
| CUJ-02 | Vietnamese Admin edits an English post | System panels, field types, condition operators, SEO proposal states and date/time setting labels are Vietnamese; English author values stay unchanged. |
| CUJ-03 | User-owned field is deliberately named “Tóm tắt”, “Save” or “New Field” | Its literal label is preserved in both locales, including after save/reload. |
| CUJ-04 | Starter six affected block schemas are inserted or inspected | Package metadata uses its package domain; existing block props, keys, presets, defaults and overrides are unchanged. |
| CUJ-05 | Invalid token, validation failure, CAS 412 or failed/cancelled/interrupted operation | Known human messages use Admin locale; HTTP status, error code, retry headers, field paths and draft recovery remain identical. |
| CUJ-06 | Admin switches en→vi→en while a form has dirty values | All display text refreshes; no implicit save, content locale change or loss of dirty state. |
| CUJ-07 | A translation override is uploaded/deleted or provider is disabled/switched A/B/A | Current catalog precedence applies; display refreshes, preserved inactive schemas stay editable as allowed, no stale-domain text leaks. |
| CUJ-08 | English and Vietnamese public routes render Core social-follow/example metadata | System ARIA/hints/reading-time words follow the public locale; author text and saved badge values do not change. |

## Technical Plan (Architecture)

### 1. Classify strings by ownership and purpose

Create a checked-in inventory with stable IDs, exact file/symbol or JSON Pointer, owner/domain, purpose, extraction method, consumer, test assertion and disposition. Dispositions are `translate`, `technical`, `authored`, `opaque-provider`, `internal-only`. Every non-translate disposition has a reason; no wildcard directory exemptions for production UI. Both English and Vietnamese literals are audited.

| Source | Display handling | Persistence |
|---|---|---|
| Generated Core panels/fields and built-in UI enum labels | Explicit English msgid, Core `opendash` catalog | Generated values remain locale-neutral. |
| Persisted Core/provider schema metadata | Trusted ownership + reference provenance; display overlay only | Original descriptor remains the editing/write source. |
| User-owned/customized label or authored value | Literal, escaped as ordinary text | Byte-preserved through locale change. |
| Known system HTTP/job message | Registered code + English reference + existing placeholder mapping | Historical message stays raw; localize the view. |
| Opaque plugin/user output | Literal; do not pass through Core error matcher | No rewrite or implicit translation. |
| Public system template text | Existing gettext with Core/package domain and public locale | No content translation. |

Core remains pure Rust. SQL stays in `storage/`; translation registry access belongs to server/view or Admin. No translated string participates in schema validation, schema_token, CAS comparison, media reference calculation, URL generation or content hashing.

### 2. S01 — Core defaults and a display-only metadata overlay

Change generated titles in `cms/crates/opendash-core/src/content/roles/editor_panels.rs` and body/featured-image/excerpt labels in `cms/crates/opendash-core/src/content/roles/effective_schema.rs` to English source. An explicit identity table associates generated Core panel IDs and Core-synthesized fields with msgids. It must require Core ownership and generated provenance, not merely the key `excerpt` or an English-looking label. User/provider fields with the same text never enter this table.

Use a server-side view overlay instead of localizing editable schema objects. Add optional `display_i18n` to Admin response DTOs that contain schema metadata. Its contract is `{ locale, catalog_version, labels }`, with `labels` a map from RFC6901 JSON Pointer (relative to the nearest object carrying this sidecar, excluding this sidecar) to localized display text. Escape `~` and `/` normally. Arrays are addressed by response indexes; map and raw DTO are returned atomically, never reused across a different DTO ordering. Missing entries mean render the raw value. Only approved human metadata leaves may be included: titles, labels, descriptions/help, button/confirmation text and choice display labels. Never traverse `default`, `default_children`, `presets[].props`, values, keys, validation patterns or option values as translatable leaves.

Proposed server function `project_admin_metadata(raw: &impl Serialize, sources: &MetadataSources, view: &AdminLocaleView) -> DisplayI18n`. `MetadataSources` contains trusted owner/reference bindings from the loaded registry, not client-supplied domain claims. `AdminLocaleView` captures one CatalogRegistry snapshot and effective UI locale for the response. The pure resolver enumerates only allowlisted leaves and returns a map; it never edits the input object.

The [producer/consumer ownership contract](reviews/cms-i18n-completeness/ownership-contract.md) fixes endpoint, existing wire shape, sidecar placement, trusted loader and consumer for every affected resource family. Object responses gain an optional sidecar; array-root responses remain arrays and gain a sidecar on each item. Existing wrappers retain their original keys; each item of an `items` array owns its own map. Raw fields and ordering are unchanged. Never wrap an array in a new `{items, display_i18n}` object. The sidecar pointer is relative to its owning object, so an item-level `/descriptor/label` and an object-level `/schema/fields/0/label` cannot be confused.

Admin helper `metadataLabel(display, pointer, raw): string` only resolves the sidecar; it must not run a second `__()` over resolved text. Thread the overlay through shared field controls, panel headings and catalog cards. Form controls that edit labels use raw schema values; only their surrounding display uses the overlay. Do not store display_i18n in local content/schema draft buffers or send it in mutation requests. Missing sidecar supports older server payloads.

**Persisted Core defaults:** bind legacy Core descriptors only when owner is Core and a reference descriptor is positively matched to a versioned shipped default. Compare the complete raw `ContentTypeDefinition` JSON value, never just its key or label. Version/token/count/owner wrappers are not part of that descriptor and are not silently normalized inside it; no descriptor field is excluded. Exact known legacy signatures can map old “Bài viết”/“Trang” to Posts/Pages in the view. A modified or unknown descriptor is left literal and reported as `ambiguous-legacy` in the verification inventory. This is an intentional preservation boundary, not an assertion that an untouched descriptor can prove a human never re-entered the same label. No write or SQL migration is used to normalize history.

### 3. S02 — Extraction, catalogs and dynamic key tables

Keep current `__`, `_x`, `_n`, `_nx` and Rust/template gettext APIs. Add an extraction-only TS marker `N__(msgid)` that returns the English source unchanged; it does not bind a locale at module initialization. Dynamic option tables (date/time, field types, statuses) mark their literal msgids with it and translate at render time. Native extractor recognizes this marker and preserves existing context/plural handling. Do not evaluate arbitrary code during extraction.

Package JSON extraction uses an explicit metadata leaf walker shared in behavior with the overlay inventory. Catalog entries carry `(scope, domain, context, singular, plural)` identity. Templates and SDK source use their existing literal gettext calls. A deterministic merger combines extraction results with registered system-error English references and generated Core identity tables. Preserve legacy keys explicitly inventoried for historical messages/dynamic calls; extraction does not prune them automatically.

Regenerate `cms/l10n/opendash.pot`, update `cms/l10n/vi.po` and bundled package catalogs. Close all audited 103 POT gaps, 85 static Vietnamese gaps and nine dynamic date/time gaps by classification or valid entries; counts are recomputed after code changes. Package translations remain in the owning package domain, never flattened into Core. Compile checks validate duplicate identity, placeholders, msgctxt, plural forms and fuzzy/untranslated active entries. Technical terms can have identical en/vi text with an explicit inventory reason.

### 4. S03 — System errors, validators and operation jobs

Retain existing `ApiError(StatusCode, Cow<str>)` and current HTTP text/JSON formats; do not refactor its tuple ABI across the server. Register every classified first-party human error/validator in `cms/l10n/error_codes.json` using existing stable codes and English msgids, adding codes only where absent. Convert newly touched system literals to English references. Keep the existing exact/template compatibility mapping for historical Vietnamese and English messages. Interpolation treats captured user values as opaque data, not another translatable message. A known code must not map two incompatible parameter shapes.

System recognition must happen at a trusted origin, not solely because an arbitrary plugin message equals a catalog string. Baseline JSON handling DOES translate some guest messages by phrase; the existing `i18n.rs` plugin.validation known-phrase test must be changed. This feature adds the following internal response-extension contract without changing the ApiError tuple or wire envelope:

- `ErrorLocalizationPolicy::CoreText`, `CoreJson { pointers: Vec<String> }`, or `Opaque` is server-only Rust response metadata. `ApiError::into_response` stamps CoreText because its standard constructors are for host-owned system errors; all guest-to-ApiError conversion boundaries are removed or intercepted by the opaque response adapter before IntoResponse. A guest code, message or HTTP header never constructs this extension.
- `core_json_error(response, pointers)` explicitly marks only host-generated text leaves, including escaped field-error pointers supplied by the host validator. `opaque_error_response(response)` marks all guest text/JSON opaque. Mixed plugin envelopes mark host-generated wrapper messages only; `/data/message`, guest `/message`, `/error` and guest field_errors stay opaque even if they contain a known Core code or exact phrase.
- Middleware honors existing PrelocalizedErrorResponse first. For eligible Admin/auth/host-origin errors, CoreText enables the existing exact/template mapping; CoreJson enables it only at the specified existing string leaves. Opaque or missing provenance never triggers content-based recognition. HostOriginRejected and host-generated empty method/body-limit rejection paths get an explicit host policy; framework fallback messages are generated by the host helper. Preserve existing status-code fallback headers even for opaque bodies. Unknown registered messages and missing template parameters retain raw text.
- Parameter transport stays the existing English message plus exact/template matcher at a trusted host boundary. No dynamic data is recursively reinterpreted as msgid; no new tuple member or persisted params column is introduced. Strict guard rejects a dynamic guest error value passed to standard ApiError constructors unless a documented host-generated generic wrapper replaces it with no guest message exposure.
- Required source adapters and exact write ownership are in the ownership contract: Core JSON response builders, HookVeto conversion, plugin/theme action result adapters, entry provider actions and arbitrary extension route output. PluginManager execution failures must be classified as host-generated transport errors versus guest-returned payload before conversion; host transport errors remain Core, guest payload is returned via opaque adapter. HTTP200 guest payloads are unchanged. The contrary baseline JSON test becomes an opaque-collision regression, with a separate explicit-CoreJson translation test. Do not expand localization middleware to arbitrary public payloads. Admin/auth/known settings errors follow effective UI locale; `/api/v1`, MCP and CLI keep existing machine envelopes, identifiers and locale behavior. Human-facing errors in these paths are registered for reuse, but no blanket Admin-locale rewrite or new protocol header is introduced there.

For HTTP200 jobs, preserve `OperationJob.error_message` and `error_code` as raw historical data. Admin job responses add `error_message_display: string | null` and `display_locale: string`; `localize_operation_job(job, view)` is a view adapter. A trusted known job code chooses the registered message/template; missing params or unknown codes fall back to the raw error_message. Legacy known messages may use compatibility exact/template matching only for Core-created job kinds and known system codes; unknown reason/summary_json/plugin payloads are never traversed. UI renders `error_message_display ?? error_message`, with no second translation. Add a `last_job` view adapter to search-index diagnostics as well as operation detail/list/create responses.

Cancellation and restart-interruption messages, restore/backup failures and search-index maintenance failures are mandatory cases. No DB history rewrite, no new persisted fields or job state transitions. Error classification and locale lookup must preserve the nonblocking exhausted-pool fallback to English, 401/403/412 semantics, Retry-After and X-OpenDash-Error-Code. No auth/CSRF or writer-lease changes.

### 5. S04 — Package domains, shipped UI and public templates

Resolve package metadata at the server overlay using `ResourceOwner`, the installed package manifest text_domain (or existing manifest fallback), the registry's scope and one snapshot. Admin receives display strings only, not an unauthenticated endpoint exposing whole private package schemas or catalogs. Do not merge package catalogs into the pre-auth Core Admin catalog. No new plugin host call, quota or capability is required.

`MetadataSources` is implemented as server-only `MetadataBinding` values `{ pointer, scope, domain, msgid }`. Owner, generated-origin and complete frozen-reference equality are checked by the trusted source loader before producing a binding; they are not duplicated in every leaf. Current metadata has no contextual msgids. User-owned fields have no binding. DeclaredPackage uses the installed validated manifest/schema and trusted package owner, never request JSON. Frozen references are versioned immutable fixtures; KnownShippedReference requires full equality, as defined below. Locale/cached translation is not part of a binding.

Trusted source loaders use existing `cms/crates/opendash-server/src/storage/content/type_catalog.rs` ownership, `cms/crates/opendash-server/src/storage/page/read.rs` RegisteredBlockDef and installed package manifests, plus settings/extension schemas from their validated providers. Resolve package manifest version/domain from `storage/package_installations` and the current package manager snapshot once per owner, batching storage reads; do not treat a block ID prefix or revision_digest alone as package identity. No new durable provenance registry is added. Disabled provider with a still-installed valid manifest can supply its domain; translation uses only catalog snapshots actually loaded by current registry. If its catalog is unavailable, use a matched shipped English reference when available, otherwise preserve literal raw text and report `opaque-provider`. Missing/removed provider or stale/mismatched manifest cannot provide DeclaredPackage provenance. No promise of retained inactive catalogs is made.

Existing domain/locale precedence stays: site override → dev overlay → bundled/embedded pack → parent locale → English msgid. A missing/disabled provider uses a retained trusted reference/domain if available; otherwise preserve raw labels as `opaque-provider`. Do not borrow another package's translation merely because msgids match. Source bindings use a bounded single-site cache keyed by coordinator identity and site epoch; schemas are shared through Arc. Translated labels are not cached across responses. A response-local memo keys scope/domain/msgid within one captured locale/catalog snapshot. Invalidate source data on catalog reload, package activation/deactivation/update and restore via current cache epoch mechanisms. Responses with these overlays remain no-store; locale changes refetch display projections without clearing author drafts. Capture versions before/after projection and retry once on generation change; if still changing return the existing raw view without a sidecar and let the next refresh resolve it.

Correct the six Starter block source schemas and add package POT/VI catalogs. New bundled Starter package version is `1.2.1` relative to baseline `1.2.0`. Do not silently overwrite an installed package. For unchanged known shipped `1.2.0` metadata, a versioned compatibility table supplies English reference metadata for the Admin view only: require exact owner, package identity and full normalized registered block-schema fingerprint from the audited shipped reference. Reference data and equality are fixed in the ownership contract. Match full schema structural equality against the embedded baseline fixture after parsing; no title/label removal or default/value exclusion is allowed in this match. Object member order is irrelevant, array order and JSON scalar types are significant. Custom or nonmatching schemas are excluded. If a digest is used for caching, hash UTF-8 compact JSON with object keys sorted recursively, no insignificant whitespace, arrays unchanged, no Unicode normalization and serde_json number serialization; equality remains authoritative, so a digest alone never establishes eligibility. A fingerprint mismatch is never bypassed by matching one label. This overlay changes only human metadata leaves, not render templates or persisted schema.

Use the normal explicit theme package update path to install `1.2.1`; test it on isolated sites with customized block props, theme options and Studio overrides. The feature does not bypass existing package-update protections or reset data. Existing installations with modified package templates remain their owners' content; they are reported distinctly rather than overwritten. Applying the new theme on the main demo requires a later authorized deployment; it is not done by this spec.

Wrap field-type/group/operator/position labels, SEO proposal states/field names and Robots choice labels in static-key render-time translation maps. Keep enum values such as `canonical_url`, `none`, `main_top`, `pending` unchanged. Unknown enum display falls back to raw code so forward-compatible data remains diagnosable. Translate a human label around protocols (`noindex`, `nofollow`, XML, HTML); do not change those protocol tokens.

Change ThemesPanel date display to `formatSiteDate` using current site timezone/date preset and effective Admin locale; do not modify UTC storage or deliberate machine/input parsers. Core public social-follow ARIA/hints use Core gettext. Sample theme reading-time text and plugin system labels use their own domain and public locale; sample/default badge source may become `New` for fresh creation, but existing `Mới` values remain authored data. Tests distinguish display metadata from block message-content defaults.

### 6. S05 — Guard behavior and completion evidence

`node cms/scripts/check-i18n.mjs --strict` must actually parse `--strict`; reject unknown flags. Strict mode fails on any unclassified visible candidate or active missing catalog entry. Non-strict mode reports the same classes without turning newly discovered ambiguous candidates into misleading confirmed-defect counts; malformed catalogs and unsafe manifests remain failures.

Use the pinned TypeScript compiler AST for JSX text/human attributes, gettext arguments and static marked tables. Scan Rust human-message constructors/generated identity tables, template gettext calls, nested package JSON metadata and SDK/example UI sources. Lexical scans are discovery aids: each candidate must have a stable inventory disposition, consumer/source evidence and a reason. Renamed or edited sites invalidate their disposition; unused suppressions fail. Do not exempt a literal merely because it is ASCII/English. Comments, CSS classes, URLs, example authored content, internal logs and protocol constants are excluded by syntax/explicit disposition, not a Vietnamese-character-only rule.

Strict assertions: extracted active key set is contained in the matching domain POT; required VI keys are non-empty/non-fuzzy; placeholder identities/counts and context/plural shapes match; every dynamic translation call has a declared finite table or a typed system/provider boundary; metadata sinks use the overlay or an authored/opaque literal boundary; built-in Rust/JSON default references have registered identity. Third-party opaque output is reported, not failed for lacking first-party VI translations. The guard does not claim to prove all possible runtime strings through static analysis.

Publish a machine-readable coverage report and reviewed inventory alongside test evidence. Acceptance requires zero unresolved first-party `translate` items and zero unclassified visible candidates in shipped source; explicit `ambiguous-legacy`/`opaque-provider` entries remain listed with fallback behavior, never hidden as translated. A clean guard is supplemented by the runtime matrix below.

## Alternatives Considered

| Alternative | Trade-off and decision |
|---|---|
| Wrap every schema label in Core `__()` in React | Easy patch, but translates user labels and merges package domains. Reject. |
| Rewrite localized labels in DB or localize editable DTO fields | Makes screens look consistent but loses author intent, changes schema hashes and can persist a viewing locale on save. Reject. |
| Expand pre-auth Admin catalog to include all package domains | Avoids view projection but broadens exposure/cache lifecycle and requires a new package-catalog protocol. Use authenticated display overlays instead. |
| Force installed package update or infer legacy labels by string equality | Replaces customized package data or misclassifies author text. Use exact reference matching and explicit package updates. |
| Replace ApiError across the entire server with a new error struct | Could support typed descriptors, but expands a coverage repair into a cross-server ABI/refactor. Keep the tuple and complete registered system references; jobs already have stable error codes. |
| Fail on every Vietnamese/non-ASCII literal | Misses English omissions and blocks legitimate content/logs. Use syntax + ownership inventory + runtime assertions. |

## Non-Functional Requirements

- Security: Same authentication, role filtering, CSRF, Safe Mode, plugin capabilities and public sanitization. Sidecars contain only labels from the already authorized DTO, never hidden field names, values, secrets, templates or provider paths. Preserve plain text escaping and existing public attribute/HTML escaping.
- Data integrity: Locale switching and metadata reads perform no writes. No SQL migration or package installation at startup. Save payload and persisted author values are invariant across locale switches.
- Performance: One catalog snapshot per projection; no network/SQL lookup per label. Reuse already loaded registry bindings and batched storage reads where needed. Work is O(number of approved metadata leaves) and bounded by existing schema/package limits. Record overlay key count, bytes, latency and additional query count for 73-block baseline and maximum-valid nested schemas; no N+1 query increase. Compare p50/p95 with raw baseline; >10% p95 regression requires investigation and documented resolution before merge, not an assumed capacity claim.
- Resource use: Respect existing field/package/locale limits and catalog upload caps. No arbitrary recursive translation of JSON; use existing bounded schema traversal depth. Split new source modules before 600 LOC and respect existing ratchets.
- Rollback: Revert the feature binary/Admin together; optional wire fields are ignored by old clients. No DB rollback is necessary. Keep installed package version rollback separate and use existing package backups/update workflow; never claim code rollback undoes an explicit package update or user content write.

## Detailed Implementation Plan

### Target Files to Create/Modify

The table below and [exact ownership contract](reviews/cms-i18n-completeness/ownership-contract.md) are the design allowlist; no code is changed in this spec. The [coverage source manifest](reviews/cms-i18n-completeness/coverage-source-files.json) enumerates existing audited files permitted for literal/catalog coverage repairs only, with candidate origins; it does not authorize architecture or adjacent refactors. Inventory entries classify known source candidates using section1 rules. A source outside these exact lists requires a spec amendment before edits; discovery is not permission to expand the feature silently.

| Paths | Planned responsibility / signature |
|---|---|
| `cms/crates/opendash-core/src/content/roles/editor_panels.rs`, `cms/crates/opendash-core/src/content/roles/effective_schema.rs` | English generated Core source; pure identity/provenance references. |
| `cms/crates/opendash-server/src/l10n/metadata_projection.rs` (new), `metadata_references.rs` (new), `mod.rs`, `registry.rs` | `DisplayI18n`, `AdminLocaleView`, `project_admin_metadata`, reference and snapshot lookup; immutable inputs. |
| `cms/crates/opendash-server/src/routes/content.rs`, `builder.rs`, `l10n.rs` | Attach authorized display sidecars; retain existing wire raw fields and no-store behavior. |
| `cms/crates/opendash-server/src/storage/content/builtins/contenttypeapiitem.rs`, `cms/crates/opendash-server/src/storage/content/type_catalog.rs`, `cms/crates/opendash-server/src/storage/page/types.rs`, `cms/crates/opendash-server/src/storage/page/read.rs` | Expose trusted ownership/reference context to view layer, no locale-specific SQL writes. |
| `cms/admin/src/i18n/metadata.ts` (new), `index.tsx`, `format.ts`, `cms/admin/src/api/builder.ts`, `cms/admin/src/features/content/types.ts`, `cms/admin/src/fields/types.ts` | Optional overlay types, `metadataLabel`, `N__`, locale refresh and raw draft separation. |
| `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`, `cms/admin/src/fields/controls/BasicControls.tsx`, `cms/admin/src/fields/controls/ChoiceControls.tsx`, `cms/admin/src/studio/StudioBlockCatalog.tsx` | Shared display-only consumers and literal editing controls. |
| `cms/crates/opendash-server/src/l10n/extract.rs`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po`, `cms/l10n/error_codes.json` | Marker/metadata/error extraction and complete catalog merge. |
| `cms/crates/opendash-server/src/i18n.rs`, `cms/crates/opendash-server/src/error.rs`, `cms/crates/opendash-server/src/l10n/error_catalog.rs`, `auth.rs`, `cms/crates/opendash-server/src/routes/operations/restore_and_maintenance.rs`, `cms/crates/opendash-server/src/routes/operations/restore_create.rs`, `cms/crates/opendash-server/src/storage/operations.rs`, `cms/crates/opendash-server/src/routes/operations/types.rs`, `cms/crates/opendash-server/src/routes/operations/backup.rs`, `cms/crates/opendash-server/src/routes/search.rs`, `routes/operations/job_i18n.rs` (new) | Known system messages, `localize_operation_job`, additive job view fields; no historical updates. |
| `cms/admin/src/features/operations/RestoreJobResult.tsx`, `cms/admin/src/features/operations/SearchIndexToolsPanel.tsx`, `cms/admin/src/api/operations.ts` | Display-message consumption; preserve raw diagnostic data. |
| `cms/admin/src/features/field-groups/fieldBuilderHelpers.ts`, `cms/admin/src/features/field-groups/FieldConditionalLogicEditor.tsx`, `cms/admin/src/features/field-groups/FieldSpecEditorCard.tsx`, `cms/admin/src/features/system/GeneralDateTimeFields.tsx`, `cms/admin/src/features/editor/SeoProposalInbox.tsx`, `cms/admin/src/features/seo/RobotsFields.tsx`, `cms/admin/src/features/themes/ThemesPanel.tsx` | Marked static maps, render-time enum labels and site date helper. |
| `cms/crates/opendash-server/src/builtin_themes/opendash-starter/theme.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/feature-list/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/icon-box/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/logo-strip/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/quote-box/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/stats-bar/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/testimonial/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/languages/opendash-starter.pot`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/languages/opendash-starter-vi.po` | First-party package metadata, 1.2.1 and per-domain catalogs; MO generated at packaging only. |
| `cms/crates/opendash-server/src/builtin_blocks/social-follow/render.html`, `cms/examples/themes/sample-theme/template-part/entry-meta.html`, `cms/examples/plugins/rust-seo-plugin/src/lib.rs`, `cms/fixtures/admin-review/plugin/plugin.json` | Correct public domain/source and example metadata; no rewrite of saved values. |
| `cms/scripts/check-i18n.mjs`, `check-i18n-inventory.json` (new), `i18n-inventory.mjs` (new), `README.md`, `cms/admin/scripts/test-i18n-completeness.mjs` (new), `cms/scripts/cms_i18n_completeness_e2e.py` (new), `cms/crates/opendash-server/src/l10n/completeness_tests.rs` (new), `cms/crates/opendash-server/src/l10n/metadata_benchmark_tests.rs` (new), existing `l10n::` domain registration in `cms/scripts/run-tests.py` | Deterministic guards, focused tests and runtime matrix. |
| `docs/designs/cms-i18n-completeness.md`, `SITEMAP.md`, `docs/verification/cms-i18n-completeness.md` (future evidence) | Status, drift, verification evidence and truthful limitations. |

### Slice S01: Core default labels and safe display projection

**Dependencies:** Owner-approved spec; baseline rebased once before implementation only if required.
**File Ownership:** Core role files, new metadata projection/reference modules, content/Builder DTO adapters, Admin metadata helper/shared controls listed above.
**Acceptance Criteria:** CUJ-01/02/03 pass for generated Core labels; optional sidecar never enters save payload; schema_token/version/CAS unchanged by locale; all metadata producers traced into inventory with exact paths.
**Rollback:** Revert display adapters and generated defaults together; existing DB/schema values remain intact.

Build pure reference tables, attach the sidecar after role filtering, thread it to display consumers, preserve raw label-editing input. Implement the producer/consumer rows in the ownership contract; each row has fixed shape, source and consumer ownership.

### Slice S02: Catalog completeness and deterministic extraction

**Dependencies:** S01 identity and metadata inventory.
**File Ownership:** Extractor, Admin gettext marker, static option tables, Core/package POT/PO, error-reference extraction, inventory scripts listed above.
**Acceptance Criteria:** All observed missing key classes resolved; context/plural/placeholders preserved; changing locale after module load changes table labels; unrelated historical registered keys retained.
**Rollback:** Revert marker call sites, extractor and catalog changes together; no runtime language packs deleted.

Add N__ extraction and finite table declaration; merge catalogs deterministically with stable ordering and no date-only churn. Record source/POT/VI membership separately.

### Slice S03: Errors, validation and operation-job views

**Dependencies:** S02 registered system references.
**File Ownership:** Error catalog/middleware, known auth/validator sites as enumerated in inventory, operations view adapter, operations Admin consumers.
**Acceptance Criteria:** CUJ-05 passes both locales for HTTP and JSON200; opaque collisions preserved; raw job DB rows and error codes unchanged; nonblocking locale fallback, draft recovery and retry headers preserved.
**Rollback:** Remove optional display fields and revert consumer fallback; historical raw values still render.

Classify each discovered human error path. Include actual rejected-token message, Entry changed., Proposal not found., explicit-locale errors and parameterized schema validation. A lexical match is not completion without a producer/consumer assertion.

### Slice S04: Package metadata, remaining Admin UI and public strings

**Dependencies:** S01 projection; S02 domain catalogs; S03 boundary rules.
**File Ownership:** Exact first-party package/example paths, Field Group/SEO/date screens and dynamic metadata producers fixed in the ownership contract.
**Acceptance Criteria:** CUJ-04/07/08 pass; six known old schemas show correct display through validated compatibility references; customized labels/values remain literal; explicit package update/disable/A-B-A preserve props/options/overrides; public text follows public locale.
**Rollback:** Revert source/projection; do not automatically downgrade installed packages or erase author changes.

Finish domain adapters for all classified sources. Package upgrades are tested explicitly on temporary sites, never automatically performed by opening an editor or starting the server.

### Slice S05: Guards, runtime matrix and final verification

**Dependencies:** S01–S04 complete; run heavy verification once here.
**File Ownership:** Guard/inventory/test files, verification report, spec and Sitemap.
**Acceptance Criteria:** Strict checker mutation fixtures detect each defect class; complete runtime matrix passes with no unresolved first-party translation items; data checks prove preservation; final drift and independent implementation Goldfish complete before Owner merge gate.
**Rollback:** Keep findings visible and block feature release; do not relax suppressions to obtain a pass.

### Verification Plan

**During S01–S04:** only `python3 cms/scripts/run-tests.py --check`, plus `npm --prefix cms/admin run typecheck` for Admin edits, then checkpoint commit. No intermediate binary build, tests or slice PRs.

**At end of S05:**

```sh
python3 cms/scripts/check-standards.py
python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run typecheck
npm --prefix cms/admin run build
node cms/scripts/check-i18n.mjs --strict
node cms/admin/scripts/test-i18n-completeness.mjs
# Isolated optimized adapter qualification (separate from the workspace sweep):
CARGO_PROFILE_TEST_OPT_LEVEL=1 OPENDASH_I18N_BENCH_PROFILE=test-opt-level-1 RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash qualify_metadata_response_with_real_catalogs_and_observed_source_queries -- --include-ignored --nocapture
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/cms_i18n_completeness_e2e.py --help
git diff --check
```

The new E2E runner must accept `--binary`, `--site-root`, `--port` and `--output` and run against the freshly built candidate on a temporary site root and dynamic port. A `--help` check only verifies its interface, never counts as E2E. The actual run supplies all four arguments and captures SHA, binary/Admin hashes, locales, assertions and cleanup. Include test registration in existing domain runner; no Tier2 requirement is added to this feature. If a schema change becomes necessary, stop and amend the approved design/migration reservation before coding it; none is planned here.

| Test area | Required assertions |
|---|---|
| Inventory/guard fixtures | Unwrapped English JSX, Vietnamese Core title, nested package label, missing static/dynamic key, wrong domain, empty/fuzzy VI, context/plural/placeholder mismatch and stale exemption each fail strict mode. Authored text/technical tokens/opaque provider pass with traceable classification. |
| Metadata unit/integration | Core vs User same key/text; nested options/groups; JSON Pointer escaping; raw object identical before/after; overlay contains only authorized visible leaves; exact old-reference match, near-match and unknown legacy fallback. |
| Catalog/format | en, vi, parent locale, missing-pack English fallback; current site override precedence; plural counts 0/1/2; user interpolation unchanged; date crosses browser/site timezone midnight boundary with configured presets. |
| Error/job | 401 invalid PAT, 403 role denial, 412 stale save with draft retained, validator params, missing proposals, required locale; failed/cancelled/interrupted jobs and search last_job; legacy system vs opaque collision; unchanged status/code/headers/raw rows. |
| Admin routes | Login, Dashboard/Activity, Posts/Pages/CPT Editor, Media, Contact, Content Models (types/fields/taxonomies/options), Themes, Studio, Patterns, SEO, Redirects/404, Utilities/backup/restore/search, Users/tokens/plugins, Settings and language packs. Run en UI+vi content and vi UI+en content, supported Admin/Editor access, success/empty/loading/error states from fixtures. |
| Package lifecycle | Fresh 1.2.1; known unchanged 1.2.0; modified old schema; missing text domain/fallback; same msgid in two domains; disabled/withdrawn provider; site override upload/delete; theme A/B/A; restore reload; explicit package update preserving data. |
| Persistence/public | Capture DB values/revisions/AST/options/overrides/SEO before locale switch and after; compare excluding intentional fixture writes/audit/session fields. Public en/vi labels/ARIA are correct while article/term titles/default content remain unchanged. Verify public auth/media/SEO behavior not broadened. |
| Performance | Baseline73 block catalog and maximum-valid nested fixture; p50/p95 latency, bytes, overlay keys, query count; no per-label queries and resolve >10% p95 regression. |

After failures or final main sync, rerun only affected checks with SHA/scope. Record NOT RUN explicitly. A source scan or translation compile is not an E2E pass. Goldfish design approval is not Owner implementation approval, and implementation completion is not merge approval.
