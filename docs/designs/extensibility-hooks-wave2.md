# Wave 2 — Content Trash/Restore, Body Render, Navigation, Media/Taxonomy Lifecycles & SEO/Public Edge Hooks

- **Document ID:** extensibility-hooks-wave2
- **Parent Master Plan:** [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md)
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt") · 2026-12-25
- **Reserved Migration:** None (0 SQL migrations)
- **Scope:** Core, Engine, Server, Template Sec, Plugin SDK, JS SDK, Contracts
- **Goldfish Review:** Round 1 & Round 2 (egm-structural, egm-style, egm-design, egm-implementation-readiness, egm-codebase-details) · 2026-12-25 · baseline c86eb1b1 · all R1/R2 findings resolved in Draft (0 Blockers, 0 Majors remaining)

---

## Overview

Wave 2 delivers the second milestone of [`extensibility-hooks-master-plan.md`](extensibility-hooks-master-plan.md), adding **13 boundary `HookEvent` variants** (`7` synchronous filters + `6` async post-commit hooks) across three core subsystems with **zero SQLite migrations**:

1. **Domain 4 — Content Trash/Restore, Body Render & Navigation (`2` async hooks + `2` core filters):** `content/after_trash`, `content/after_restore`, `filter:content/render_html` (epoch-cached rendered HTML transform with post-transform sanitization and safe nonce handling), and `filter:nav/menu_items` (path-independent batch menu tree filter cached per `(SiteCacheEpoch, origin_host, menu_key, locale, is_customer_logged_in)`).
2. **Domain 5 — Media & Taxonomy Lifecycles (`2` core filters + `4` async hooks):** `filter:media/before_upload` (metadata-only validation after magic-byte/MP4 inspection and before writer lease acquisition), `media/after_upload`, `media/after_delete`, `filter:taxonomy/prepare_save`, `taxonomy/after_save`, and `taxonomy/after_delete`.
3. **Domain 6B — SEO & Public Edge Interception (`3` core filters):** `filter:seo/robots_txt` (RFC 9309 group-hardened), `filter:seo/sitemap_entries` (materialized asynchronously inside `sitemap_index_worker` into `sitemap_index_rows`—zero live worker IPC on `GET /sitemap.xml` or `/sitemaps/{part}`), and `filter:public/not_found` (cached fallback 404 redirect interceptor).

Together with Wave 1 (`19` events) and the existing `18` core + `7` commerce custom events, Wave 2 brings OpenDash to **50 core `HookEvent` variants (`57` total including commerce custom hooks)** prior to Wave 3's `16` storefront convention slots and `5` extended commerce hooks.

---

## The Problem

### Codebase Audit Findings on `main` (`c86eb1b1`)

| Component | Current Implementation on `main` | Gap for Wave 2 |
| --- | --- | --- |
| Hook registry, modes & JS dispatch | [`hooks.rs`](../../cms/crates/opendash-core/src/hooks.rs#L70-L224) (`37` `HookEvent`, `13` `HookExecutionMode`), [`routes_actions.rs`](../../cms/crates/opendash-core/src/plugin/routes_actions.rs#L135-L191), [`field_access.rs`](../../cms/crates/opendash-core/src/plugin/field_access.rs#L75-L170), [`bootstrap_js.rs`](../../cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs#L107-L125) | Missing Wave 2 events and read-only execution modes (`FilterPublicEdge`, `FilterSeoSitemap`, `FilterMediaBeforeUpload`, `FilterTaxonomyPrepareSave`); `field_access.rs` only gates on `content_read`/`content_write` (not `taxonomy_read`/`taxonomy_write`); `_CORE_FILTERS` omits the 7 Wave 2 filters; [`registration.rs`](../../cms/crates/opendash-engine/src/plugin/manager/subscriptions/registration.rs) (`723 / 730` LOC) and [`theme/enqueue.rs`](../../cms/crates/opendash-core/src/theme/enqueue.rs) (`590 / 600` LOC) sit near `check-standards.py` LOC caps. |
| Content trash/restore parity | [`definitions.rs`](../../cms/crates/opendash-engine/src/hooks/types/definitions.rs#L435-L521), [`api_v1/entries.rs`](../../cms/crates/opendash-server/src/routes/api_v1/entries.rs#L326-L404), [`tools_content.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_content.rs#L258-L311) | `Trash` only emits `ContentAfterUnpublish` (if previously published) and `Restore` only emits `ContentAfterPublish` (if immediately published); draft trash/restore emit zero events; `/api/v1/.../{trash,restore}` and MCP `lifecycle_entry` skip `enqueue_entry_lifecycle_hooks`. |
| Content HTML render & menus | [`render_entry_response_with_cache.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L186-L310), [`nonces.rs`](../../cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs#L1-L45), [`resolve_and_build_menu_view.rs`](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs#L176-L270), [`public_content/types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs#L210-L295) | Classic RichText allocates an `OD_RT_*` nonce during `field_hydrate` before leaving `render_entry_response_with_cache.rs`; `normalize_public_document_with_options(..., true)` disables script/event checks; menus resolved via public/commerce/extension routes, Builder `entry_builder_body.rs`, and `TemplateQueryBridge::od_menu` cannot be filtered as sanitized batch trees. |
| Media & taxonomy lifecycles | [`routes/media/upload_and_read.rs`](../../cms/crates/opendash-server/src/routes/media/upload_and_read.rs#L114-L405), [`media/replace.rs`](../../cms/crates/opendash-engine/src/media/replace.rs#L35-L65), [`routes/taxonomy/terms.rs`](../../cms/crates/opendash-server/src/routes/taxonomy/terms.rs#L200-L347), [`routes/api_v1/site_ops.rs`](../../cms/crates/opendash-server/src/routes/api_v1/site_ops.rs#L142-L215), [`storage/taxonomy/meta.rs`](../../cms/crates/opendash-engine/src/storage/taxonomy/meta.rs#L350-L390) | Upload, replace, and delete routes have no metadata-only preflight or post-commit media hooks, and `execute_replace_swap_and_commit` drops its `MutationLease` internally; taxonomy create/patch/delete (HTTP, API v1, MCP) lack preflight/after hooks, while `api_v1`/`mcp` call `create_term` instead of `create_term_full` and `write_term_meta_and_seo_in_tx` requires `schema_token` whenever `values.is_some()`. |
| `robots.txt`, sitemap & 404 edge | [`routes/sitemap.rs`](../../cms/crates/opendash-server/src/routes/sitemap.rs#L33-L76), [`sitemap_index_worker.rs`](../../cms/crates/opendash-engine/src/storage/seo/sitemap_index_worker.rs#L62-L320), [`sitemap_index_read.rs`](../../cms/crates/opendash-engine/src/storage/seo/sitemap_index_read.rs#L203-L217), [`routes/seo.rs`](../../cms/crates/opendash-server/src/routes/seo.rs#L155-L456) (`597 / 600` LOC), [`services.rs`](../../cms/crates/opendash-server/src/routes/public_content/services.rs#L78-L91) | `robots_txt` ignores extensions; `sitemap_index_worker` enumerates only tables `1..=4`, has a `2s` tx deadline (`128` rows/chunk), requires non-null `public_label`/`public_group` in `html_in_budget`, and needs leased rebuild triggers on settings edits; `manual_public_redirect` maps `307`/`308` to `301`, `canonicalize_public_query` strips `?p=123` params, and `routes/seo.rs` sits at `597 / 600` LOC. |

---

## Goals

1. **Full Domain 4/5/6B Hook Coverage with Zero Migrations:** Ship all 13 hooks/filters (`content/after_{trash,restore}`, `filter:content/render_html`, `filter:nav/menu_items`, `filter:media/before_upload`, `media/after_{upload,delete}`, `filter:taxonomy/prepare_save`, `taxonomy/after_{save,delete}`, `filter:seo/{robots_txt,sitemap_entries}`, `filter:public/not_found`) with zero schema changes.
2. **Cache Efficiency Without `AppState` Churn:** Extend [`ExtensionRenderCache`](../../cms/crates/opendash-engine/src/cache.rs#L98-L165) (via `cache_wave2.rs`) with bounded epoch- and host-keyed caches for rendered HTML, navigation menu trees, `robots.txt`, and 404 decisions so `AppState` and all 14 server test fixtures remain unchanged.
3. **Zero Binary IPC on Media & Zero Live Worker IPC on Sitemaps:** Pass only host-verified media metadata to `filter:media/before_upload`, and run `filter:seo/sitemap_entries` exclusively inside `sitemap_index_worker` after dropping SQLite connections and `MutationLease`, committing `ext:*` rows in `<= 128`-row chunks under fresh `2s` deadlines.
4. **Strict XSS, RFC 9309, Redirect & Safe Mode Hardening:** Never pass untrusted `filter:content/render_html` output to `allow_trusted_theme_markup = true` or allow forged `OD_*` sentinel tokens; enforce RFC 9309 directive isolation across all `User-agent:` groups in `robots.txt`; validate normalized redirect schemes/reserved roots on `filter:public/not_found`; block outbound HTTP (`http_request`), Argon2, `plugin_secret_get`, writes, and SQLite log inserts on public/sitemap edge modes; bypass all Wave 2 filters in `--safe-mode`.
5. **SDK & ABI Parity Under LOC Ratchets:** Expose typed DTOs and JS definitions (`opendash-plugin-sdk/src/wave2_hooks.rs`, `cms/sdk/js/opendash.d.ts`, `PLUGIN_ABI.md`) while keeping every touched source file within `loc-baseline.json` and `<= 600` LOC.

---

## Non-Goals

- **No Wave 3 Storefront Slots or Commerce Hooks:** The 16 `od_hook` template slots in `opendash-starter`/`opendash-storefront`/`commerce/*.html` and the 5 `commerce` custom hooks belong to Wave 3.
- **No SQLite Migrations:** No new tables or columns are introduced.
- **No Loop-Item Hooks:** Per-item menu filters or inline shortcode-in-loop filters remain excluded; `filter:nav/menu_items` runs once per `(SiteCacheEpoch, origin_host, menu_key, locale, is_customer_logged_in)`.
- **No Hook Recursion from Internal Plugin Host-Ops or Batch Importers:** `od.media.{upload,delete}` / `od.taxonomy.{create,update,delete}` (`host_read_ext.rs`) and `SiteBlueprintV1` / `CloudLibraryV1` / `DataImport` bulk pipelines bypass extension media/taxonomy hooks to avoid worker IPC deadlocks and queue saturation.

---

## Open Questions

None.

---

## Critical User Journeys (CUJs)

### CUJ-1: Editorial Shortcode/TOC Injection & Customer-Aware Navigation (`Domain 4`)
- **Given** a TOC plugin subscribing to `filter:content/render_html` and a membership theme `functions.js` subscribing to `filter:nav/menu_items` (both declaring `min_host_version >= "0.7.1"`).
- **When** a visitor requests a published single post or article (`content_mode = "editor"` or `"builder"`), and later visits `/shop` or an extension theme-layout page as a logged-in storefront customer.
- **Then** `filter:content/render_html` receives un-tokenized HTML (with no `OD_RT_*` nonces), transforms markup stripped of `<script>`/`<iframe>`/`on*` and forged `OD_*` markers, updates the single RichText nonce slot in place (for Classic) or normalizes Builder HTML (`allow_trusted_theme_markup = false`), and caches nonce-free outputs in `ExtensionRenderCache`; `filter:nav/menu_items` adjusts menu trees based on `is_customer_logged_in` across standard, Builder `od_menu`, commerce, and extension surfaces, and the host recomputes `depth` (`1..=8`) plus `is_active` / `is_ancestor` per request path.
- **And When** an Admin trashes or restores a draft or published entry (via Admin UI, REST API v1, or MCP), `content/after_trash` or `content/after_restore` fires post-commit alongside existing publication hooks.

### CUJ-2: Media Metadata Preflight, Atomic Replace & Taxonomy Governance (`Domain 5`)
- **Given** a DAM/quota plugin declaring `media_read` + `filter:media/before_upload` + `media/after_{upload,delete}`, and a governance plugin declaring `taxonomy_read` (+ `taxonomy_write` for `values_patch`) + `filter:taxonomy/prepare_save` + `taxonomy/after_{save,delete}`.
- **When** an author uploads an image or MP4 video exceeding custom filename/policy rules (or replaces an existing media file), `filter:media/before_upload` receives verified `mime_type`, `extension`, `byte_size`, `width`, `height`, `duration_ms`, and `content_sha256` with **zero binary bytes sent over IPC** and rejects invalid requests with HTTP `422` before acquiring a `MutationLease` (with staging files automatically cleaned up); valid uploads/replaces apply normalized `filename`/`title`/`alt_text` overrides atomically in one transaction (and deduplicated SHA-256 uploads preserve stored metadata while emitting `media/after_upload` with `deduplicated: true`), while deletions emit `media/after_delete` after finalization.
- **When** an admin or editor creates, updates, or deletes a taxonomy term across Admin HTTP, API v1, or MCP, `filter:taxonomy/prepare_save` inspects normalized fields and ACL-filtered `candidate_values`, enforces `Editor` core-column immutability (`403`) and `plugin_can_write_term_field_for_owner` (`422` fail-closed on errors/invalid patches), supplies server-derived `schema_token` when only plugin `values_patch` writes custom meta, and emits `taxonomy/after_save` or `taxonomy/after_delete` post-commit.

### CUJ-3: `robots.txt` Extensions, Materialized Sitemaps & Fallback 404 Redirects (`Domain 6B`)
- **Given** an SEO plugin subscribing to `filter:seo/robots_txt`, `filter:seo/sitemap_entries`, and `filter:public/not_found`.
- **When** search engine indexing is enabled (`indexing_enabled = true`) and a crawler fetches `/robots.txt`, `filter:seo/robots_txt` appends custom directives while RFC 9309 group enforcement strips conflicting `Allow:` overrides and guarantees `/admin`, `/builder`, `/api`, `/auth` disallows across every `User-agent:` block plus canonical `Sitemap:` lines; when `indexing_enabled = false` or `--safe-mode` is active, the host returns the default `Disallow: /` directive without invoking extensions.
- **When** `sitemap_index_worker` rebuilds (triggered by DB package triggers or leased settings/theme-file hooks), it cleans stale rows first, releases its DB connection and `MutationLease`, collects validated plugin routes (including sanitized `label`/`group`) from `filter:seo/sitemap_entries`, and commits them in `<= 128`-row chunks into `sitemap_index_rows` (`route_kind = 3, numeric_id = 1, entity_key = "ext:..."`), so public `GET /sitemap.xml`, `/sitemaps/{part}.xml`, and `/sitemaps/html` incur **zero** worker IPC and zero NULL decode errors.
- **When** an unauthenticated visitor hits a non-reserved unmatched URL (including percent-encoded paths, unpublished permalinks, or unconfigured archives), `filter:public/not_found` returns a validated `301`/`302`/`307`/`308` redirect (blocking plain `http://` external targets, `/%61dmin`-style decoded reserved paths, and self-redirects) and caches the decision without inflating 404 logs.

---

## Technical Plan (Architecture)

### Architecture Overview

```mermaid
flowchart TB
    subgraph Core["opendash-core (Pure Rust)"]
        H1["hooks.rs: +13 HookEvent + 4 HookExecutionMode + requires_v071_host()"]
        H2["field_access.rs (taxonomy ACLs) + routes_actions.rs + permissions_validate.rs + theme gate"]
    end

    subgraph Engine["opendash-engine & opendash-template-sec"]
        T1["template_sec/policy/nonces.rs: RichTextNonceTable::replace_sanitized"]
        C1["cache_wave2.rs -> ExtensionRenderCache (HTML, nav_menus, robots_txt, not_found)"]
        P1["host_ops/{wave1_policy,policy,customer_ops}.rs + bootstrap_js.rs (_CORE_FILTERS)"]
        Q1["plugin/manager/subscriptions/wave2_queries.rs + hooks/content_hooks.rs"]
        D1["hooks/types/{definitions,dispatch_wave2_content_nav,dispatch_wave2_media_taxonomy,dispatch_wave2_seo_edge}.rs"]
        S1["storage/seo/sitemap_index_worker.rs + seo_sitemap_worker.rs + media/{ingest,replace}.rs + menu/bridge/overrides"]
    end

    subgraph Server["opendash-server"]
        R1["public_content/{render_entry_response_with_cache,types,template_data,services,html_sitemap*}.rs"]
        R2["commerce/* + extensions/* (theme_layout, handlers, response_fmt, root_fallback, api_handlers, mod, types)"]
        R3["routes/{media/*,taxonomy/terms,api_v1/*,mcp_http/*,plugin/*,themes/*,sitemap,not_found_filter,seo,operations/diagnostics}.rs"]
    end

    Core --> Engine --> Server
```

### 1. Core Hook Events, Version Gate, Modes & Policy (`S01`)

#### 1.1 13 New `HookEvent` Variants (`cms/crates/opendash-core/src/hooks.rs`)

Update `define_hook_events!` to carry a 5th tuple flag (`$wave2:expr`) and add `is_wave2_v071(self) -> bool` + `requires_v071_host(self) -> bool { self.is_wave1_v071() || self.is_wave2_v071() }`:

| Variant | Wire Name (`as_str`) | `is_filter()` | `is_async_hook()` | `HookExecutionMode` | Allowed Owners | Permission Gate |
| --- | --- | --- | --- | --- | --- | --- |
| `ContentAfterTrash` | `content/after_trash` | `false` | `true` | `AsyncPostCommit` | Plugin, Theme | `manifest.can_read_content_type(type_key)` |
| `ContentAfterRestore` | `content/after_restore` | `false` | `true` | `AsyncPostCommit` | Plugin, Theme | `manifest.can_read_content_type(type_key)` |
| `FilterContentRenderHtml` | `filter:content/render_html` | `true` | `false` | `FilterRender` | Plugin, Theme | `manifest.can_read_content_type(type_key)` + healthy |
| `FilterNavMenuItems` | `filter:nav/menu_items` | `true` | `false` | `FilterPublicEdge` | Plugin, Theme | Healthy enabled owner |
| `FilterMediaBeforeUpload` | `filter:media/before_upload` | `true` | `false` | `FilterMediaBeforeUpload` | Plugin, Theme | `manifest.permissions.media_read` + healthy |
| `MediaAfterUpload` | `media/after_upload` | `false` | `true` | `AsyncPostCommit` | Plugin, Theme | `manifest.permissions.media_read` |
| `MediaAfterDelete` | `media/after_delete` | `false` | `true` | `AsyncPostCommit` | Plugin, Theme | `manifest.permissions.media_read` |
| `FilterTaxonomyPrepareSave` | `filter:taxonomy/prepare_save` | `true` | `false` | `FilterTaxonomyPrepareSave` | Plugin, Theme | `manifest.permissions.taxonomy_read` (+ `taxonomy_write` for `values_patch`; excludes Theme if `!TaxonomyDefinition.public`) |
| `TaxonomyAfterSave` | `taxonomy/after_save` | `false` | `true` | `AsyncPostCommit` | Plugin, Theme | `manifest.permissions.taxonomy_read` (+ excludes Theme if `!TaxonomyDefinition.public`) |
| `TaxonomyAfterDelete` | `taxonomy/after_delete` | `false` | `true` | `AsyncPostCommit` | Plugin, Theme | `manifest.permissions.taxonomy_read` (+ excludes Theme if `!TaxonomyDefinition.public`) |
| `FilterSeoRobotsTxt` | `filter:seo/robots_txt` | `true` | `false` | `FilterPublicEdge` | Plugin, Theme | Healthy enabled owner |
| `FilterSeoSitemapEntries` | `filter:seo/sitemap_entries` | `true` | `false` | `FilterSeoSitemap` | Plugin, Theme | Healthy enabled owner |
| `FilterPublicNotFound` | `filter:public/not_found` | `true` | `false` | `FilterPublicEdge` | Plugin, Theme | Healthy enabled owner |

- **Manifest Version Gate (`cms/crates/opendash-core/src/{plugin/routes_actions,plugin/permissions_validate,theme/manifest,theme/enqueue}.rs`):**
  - Replace `is_wave1_v071()` checks with `requires_v071_host()` across plugin & theme validation so plugins subscribing to any Wave 1 or Wave 2 event must declare `manifest_schema: 4` and `min_host_version >= "0.7.1"`, and active themes promote `to_runtime_manifest().manifest_schema` to `4` (+ enforce `"0.7.1"` when `min_host_version` is specified). Replacing `.is_wave1_v071()` with `.requires_v071_host()` in `theme/enqueue.rs#L270` adds `0` net lines (`590 / 600` LOC preserved).
- **Dedicated Taxonomy Field ACLs (`cms/crates/opendash-core/src/plugin/field_access.rs`):**
  - Existing `plugin_can_read_field_for_owner` and `plugin_can_write_field_for_owner` check `can_read_content_type` / `can_write_content_type` and only govern Content Types. Add dedicated helpers `plugin_can_read_term_field_for_owner` and `plugin_can_write_term_field_for_owner` taking `(owner_kind, manifest, schema: &EffectiveTermSchema, actor_role, key, taxonomy_public)`:
    - Reject `Theme` owners whenever `!taxonomy_public`.
    - For `Plugin` owners, read requires `manifest.permissions.taxonomy_read`; write requires `manifest.permissions.taxonomy_write` (note `ScopedFieldGrant` is CPT-only, so foreign `PublicExposure::Private` term fields remain inaccessible to other plugins).
    - Enforce `actor_role >= read_role`/`write_role`, `evaluate_location_rules`, and `PublicExposure` / owner matching identically to CPT field rules.
- **JS `_CORE_FILTERS` Sync (`cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs`):**
  - Add all 7 Wave 2 filter names (`filter:content/render_html`, `filter:nav/menu_items`, `filter:media/before_upload`, `filter:taxonomy/prepare_save`, `filter:seo/robots_txt`, `filter:seo/sitemap_entries`, `filter:public/not_found`) to `_CORE_FILTERS`.

#### 1.2 New `HookExecutionMode` Variants & Complete `HostPolicy` Matrix

| `HookExecutionMode` | `skips_db_execution_logs()` | Semaphore Pool (`runtime_lifecycle.rs`) | Host Call Cap / HTTP Cap | Read-Only Op Allowlist (`wave1_policy.rs` + `policy.rs` + `customer_ops.rs`) |
| --- | --- | --- | --- | --- |
| `FilterPublicEdge` | **`true`** | `public_render_semaphore` (`200ms` wait) | `128` calls · `kv_list <= 50` · **`0` HTTP** | `kv_get`, `kv_list`, `content_get`, `content_list`, `taxonomy_list`, `media_get`, `site_options_get`, `plugin_settings_get`, `db_query`, `l10n_translate*`, non-Argon2 `crypto_*`. Blocks `http_request`, `plugin_secret_get`, Argon2, `customer_*`, `commerce_*`, `job_*`, `template_render`, `custom_hook_*`, all writes. |
| `FilterSeoSitemap` | **`true`** | `background_public_semaphore` | `512` calls · `kv_list <= 100` · **`0` HTTP** | Same local read-only op allowlist as `FilterPublicEdge`. Blocks `http_request`, `plugin_secret_get`, Argon2, `customer_*`, `commerce_*`, `job_*`, `template_render`, `custom_hook_*`, all writes. |
| `FilterMediaBeforeUpload` | **`true`** (pre-`admit_mutation()`) | `admin_semaphore` (Admin/Editor) or `background_public_semaphore` | `512` calls · `kv_list <= 100` · **`1` HTTP** | `kv_get`, `kv_list`, `media_get`, `site_options_get`, `plugin_settings_get`, `plugin_secret_get`, `db_query`, `l10n_*`, non-Argon2 `crypto_*`, `http_request` (`<= 1`, manifest allowlist enforced). Blocks `content_*`, `taxonomy_*`, Argon2, `customer_*`, `commerce_*`, `job_*`, `template_render`, `custom_hook_*`, all writes. |
| `FilterTaxonomyPrepareSave` | **`true`** (permits pre-lease execution on `api_v1`/`mcp`) | `admin_semaphore` | `512` calls · `kv_list <= 100` · **`0` HTTP** | `kv_get`, `kv_list`, `content_get`, `content_list`, `taxonomy_list`, `media_get`, `site_options_get`, `plugin_settings_get`, `db_query`, `l10n_*`, non-Argon2 `crypto_*`. Blocks `http_request`, `plugin_secret_get`, Argon2, `customer_*`, `commerce_*`, `job_*`, `template_render`, `custom_hook_*`, all writes. |

- Update all 7 helpers in `wave1_policy.rs` (`max_host_calls`, `kv_list_max_limit`, `http_call_cap`, `check_http_request_mode`, `check_read_policy_mode`, `argon2_allowed`, `is_wave1_readonly_mode`), add all 4 modes to `HostReadRequest::KvList` + `PluginSecretGet` (`FilterMediaBeforeUpload` only) in `policy.rs`, and reject `Customer*` ops for all 4 modes in `customer_ops.rs`.
- `registration.rs`, `custom_hooks.rs`, and `runtime_exec.rs` already branch on `execution_mode.skips_db_execution_logs()`, requiring **0 changes** to `registration.rs` (`723 / 730` LOC).
- `plugin/manager/subscriptions/wave2_queries.rs` (wired in `subscriptions/mod.rs`) implements healthy subscription queries:
  - `owner_render_content_filter_subscriptions(type_key)` (`RenderFilterSubscriber` for `FilterContentRenderHtml` gated by healthy enabled state + `can_read_content_type(type_key)`).
  - `owner_media_filter_subscriptions` / `owner_media_hook_subscriptions(event)` (`permissions.media_read` + healthy enabled state for filter).
  - `owner_taxonomy_filter_subscriptions(is_public)` / `owner_taxonomy_hook_subscriptions(event, is_public)` (`permissions.taxonomy_read`; excludes `ExtensionOwnerKind::Theme` when `!is_public`).
  - `owner_healthy_filter_subscriptions(event)` (healthy enabled plugins + active theme declaring `event`).
- Update `hooks/content_hooks.rs::run_async_hook_job` to route `ContentAfterTrash | ContentAfterRestore` -> `owner_content_hook_subscriptions`, `MediaAfterUpload | MediaAfterDelete` -> `owner_media_hook_subscriptions`, and `TaxonomyAfterSave | TaxonomyAfterDelete` -> `owner_taxonomy_hook_subscriptions` using payload `"taxonomy_public": bool`.
- Update `routes/operations/diagnostics.rs` so `FilterContentRenderHtml` maps to `owner_render_filter_subscriptions` alongside existing render filters for global admin subscriber diagnostics.

---

### 2. Bounded Host- & Epoch-Keyed Cache Extension (`S02`, `S04` — Zero `AppState` Changes)

Extend [`ExtensionRenderCache`](../../cms/crates/opendash-engine/src/cache.rs#L98-L165) via `cms/crates/opendash-engine/src/cache_wave2.rs` (`<= 240` LOC):

| Sub-Cache inside `ExtensionRenderCache` | Key Struct / Fields | Max Entries | Max Value Size | Invalidation & Bypass Rules |
| --- | --- | --- | --- | --- |
| `entries` (existing `LruState`) | `RenderCacheKey { owner_id: "__content_render_html__", revision_digest: sub_chain_fingerprint, hook_or_slot_name: "filter:content/render_html", arg_hash: "{content_mode}:{allow_unfiltered_0_or_1}", canonical_route: "{type_key}:{entry_id}:v{version}", locale, origin_host, site_data_epoch }` | `512` | `256 KiB` | `SiteCacheEpoch::global().current()`, `origin_host`, `entry_allow_unfiltered`, `version`, and `SHA-256` hex `sub_chain_fingerprint` of sorted `(owner_kind, owner_id, revision_key)`. Skipped when transformed HTML still holds any request-scoped `OD_*` or `__OD_*` nonce (Builder embed/icon/image blocks), when raw HTML `> 256 KiB`, in Dev Mode, or in `--safe-mode`. |
| `nav_menus` | `NavMenuCacheKey { site_data_epoch, origin_host, menu_key, locale, is_customer_logged_in }` | `128` | `64 KiB` | Cleared on `SiteCacheEpoch::bump()`. Bypassed in Dev Mode, `--safe-mode`, and `preview_theme.is_some()`. |
| `robots_txt` | `RobotsTxtCacheKey { site_data_epoch, origin_host }` -> `String` | `8` | `32 KiB` | Cleared on `SiteCacheEpoch::bump()`. Bypassed in Dev Mode, `--safe-mode`, and `!indexing_enabled`. |
| `not_found_redirects` | `NotFoundCacheKey { site_data_epoch, origin_host, locale, lookup_path, normalized_raw_query }` -> `Option<(u16, String)>` | `256` | `4 KiB` | `normalized_raw_query` preserves ALL sorted query pairs (do not use `canonicalize_public_query`, which drops unknown keys like `?p=123`). Cached only when `lookup_path.len() <= 512 && raw_query.len() <= 256`; cleared on `SiteCacheEpoch::bump()`; bypassed in Dev Mode & `--safe-mode`. |

`ExtensionRenderCache::clear(&self)` clears all 4 stores so `POST /api/admin/system/cache-clear` (`diagnostics.rs#L130`) and `dev_mode/watcher.rs` clear every Wave 2 cache automatically without adding fields to `AppState` (`state.rs`, `cli_main.rs`, and the 14 test `AppState` literals remain untouched).

---

### 3. Domain 4 — Content Trash/Restore, Body Render & Navigation (`S02`)

#### 3.1 `content/after_trash` & `content/after_restore`
- In [`definitions.rs`](../../cms/crates/opendash-engine/src/hooks/types/definitions.rs#L435-L521) (`HookDispatcher::enqueue_plugin_action_hooks`):
  - `EntryMutationKind::Trash`: retain conditional `ContentAfterUnpublish` (`lease.clone()`) when `publication_before == Some("published")`, and always enqueue `HookEvent::ContentAfterTrash` with `lease` and `{ type_key, id: receipt.id, entry_id: receipt.id, version: receipt.version_after, locale: receipt.locale, publication_before: receipt.publication_before, publication_status: receipt.publication_after, translation_group_id: receipt.translation_group_id, trashed_at: receipt.trashed_at, detached_parent_id: receipt.detached_parent_id }`.
  - `EntryMutationKind::Restore`: retain conditional `ContentAfterPublish` (`lease.clone()`) when `publication_after == Some("published")`, and always enqueue `HookEvent::ContentAfterRestore` with `lease` and `{ type_key, id: receipt.id, entry_id: receipt.id, version: receipt.version_after, locale: receipt.locale, publication_status: receipt.publication_after, translation_group_id: receipt.translation_group_id, published_at: receipt.published_at }`.
- Parity across API v1 & MCP:
  - [`routes/api_v1/entries.rs`](../../cms/crates/opendash-server/src/routes/api_v1/entries.rs#L326-L404): pass `&state` into `run_lifecycle` (from `trash_entry`/`restore_entry`) to acquire `lease = state.coordinator.admit_mutation()`, run `recompute_projections_nonfatal` on published `Restore`, and invoke `state.hooks.enqueue_entry_lifecycle_hooks(principal, &receipt, lease)`.
  - [`routes/mcp_http/tools_content.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_content.rs#L258-L311): forward active `lease` into `state.hooks.enqueue_entry_lifecycle_hooks(principal, &receipt, lease)` (+ `recompute_projections_nonfatal` on published `Restore`).

#### 3.2 `filter:content/render_html` (`dispatch_wave2_content_nav.rs` & `RichTextNonceTable::replace_sanitized`)
- Add `pub fn replace_sanitized(&mut self, nonce: &str, sanitized_html: String) -> bool` on `RichTextNonceTable` in [`cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs`](../../cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs#L1-L45) so an existing `OD_RT_*` slot is replaced in place without allocating an orphan nonce against `MAX_RICHTEXT_NONCES_PER_REQUEST = 1024`.
- Executes in [`render_entry_response_with_cache.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L186-L310) when `!is_safe_mode()`, healthy subscribers match `type_key`, and pre-filter input bytes `<= MAX_RENDER_SUBSCRIBER_OUTPUT_BYTES` (`256 KiB`; larger `4 MiB` bodies bypass the filter unchanged rather than truncating).
- **Timeout & Sentinel Guards:** `1000ms`/call, `1500ms`/phase (`RENDER_HOOK_CALL_TIMEOUT` / `RENDER_HOOK_PHASE_BUDGET`), max `8` subscribers, max subscriber output `256 KiB` (`\x00` or invalid output fails open to the prior HTML string; `null`/`undefined` keeps current HTML; `string` or `{ "html": string }` replaces HTML).
- **Strict XSS & Nonce Contracts (never pass untrusted plugin output to `normalize_public_document_with_options(..., true)`):**
  - **Classic `content_mode = "editor"` (`entry_body.is_none()`):**
    - Executes on `view.richtext_html.get("body")` (with `existing_nonce` from `view.fields["body"]`, already present in `view.fields["body"]` and `view.field_list`) **before** `default_product_section` prepend (`L233`) and **before** `fallback_html` rendering (`L251`).
    - Compute `RenderCacheKey` (`origin_host`, `arg_hash = "editor:{0|1}"`, `revision_digest = sub_chain_fingerprint`). On cache hit (unless Dev Mode), store cached sanitized HTML via `richtext_nonces.replace_sanitized(&existing_nonce, cached_html)` and set `view.richtext_html.insert("body", cached_html)`.
    - On cache miss, invoke `dispatch_content_render_html`. Any subscriber output containing `\x00` or any `OD_*` / `__OD_*` sentinel prefix (`OD_RT_`, `OD_RICHTEXT_`, `OD_IMG_`, `OD_ICON_`, `OD_HOOK_`, `OD_BLOCK_`, `OD_COMMERCE_`, `__OD_CHILDREN_NONCE_`, `__OD_`) is rejected (fails open to prior HTML).
    - If `modified == true`, sanitize the final HTML via `opendash_core::richtext::sanitize_richtext_with_limits` (never propagating author `entry_allow_unfiltered` privilege to plugin-generated markup), replace the single slot via `richtext_nonces.replace_sanitized(&existing_nonce, sanitized_html)`, update `view.richtext_html.insert("body", sanitized_html.clone())` (preserving `EntryView`'s contract: `richtext_html` holds sanitized HTML while `view.fields["body"]`, `view.field_list`, and `classic_body_fragment` hold `existing_nonce`), and cache `sanitized_html` in `ExtensionRenderCache`.
  - **Builder `content_mode = "builder"` (`entry_body.is_some()`):**
    - Keep `parts.authorized_styles` strictly host-owned, and pass a candidate copy of `parts.body_fragment` with `entry_render_budget.richtext_nonces` (`OD_RT_*`), `OD_ICON_*`, `OD_IMG_*`, and `__OD_*` placeholders left unexpanded (because `core/embed` `<iframe>` and `allow_unfiltered_html` `core/text` live inside `richtext_nonces`, while standard sanitized `core/text` HTML is emitted inline in `body.html`).
    - Record the exact input multiset of `OD_*` and `__OD_*` (`BLOCK_CHILDREN_NONCE_PREFIX`) sentinel tokens (`BTreeMap<String, usize>`) before calling subscribers; reject (fail open) any subscriber output introducing a new/forged sentinel token, increasing any token count above its input count, or containing `\x00`.
    - When `modified == true`, sanitize the transformed fragment via `sanitized_parts = normalize_public_document_with_options(&candidate_out, false)` (`allow_trusted_theme_markup = false`, rejecting `<script>`, `<iframe>`, `<svg>`, `<object>`, `<embed>`, `<base>`, and `on*`, failing open on error), discard `sanitized_parts.authorized_styles` (blocking plugin `<style>` injection), and reconstruct both `builder_body_fragment` and `fallback_html` as `parts.authorized_styles.concat() + &sanitized_parts.body_fragment`.
    - Insert into `ExtensionRenderCache` **only** when the sanitized Builder fragment contains zero `OD_*` or `__OD_*` nonce tokens (preventing stale request-scoped embed/image/icon nonces across requests).

#### 3.3 `filter:nav/menu_items` (`dispatch_wave2_content_nav.rs` & Unified Menu Surfaces)
- Export `pub fn recompute_menu_active_flags(items: &mut [MenuItemView], current_path: Option<&str>)` in [`resolve_and_build_menu_view.rs`](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs#L176-L240), reusing `normalize_menu_path`, `item_has_non_empty_query`, and `normalized_path_preserving_query`.
- `HookDispatcher::filter_public_menu_map(...)`:
  - Skipped in `--safe-mode` or when no subscriber registers `FilterNavMenuItems`.
  - `FilterPublicEdge` (`800ms`/call, `1500ms`/phase, max `8` subscribers). Payload (`OdNavMenuItemsPayload`): `{ menu_id, menu_key, title, locale, is_customer_logged_in, items }` where each item carries `{ id, label, url, is_external, children }` (omitting `is_active`/`is_ancestor` so cached trees remain path-independent). Subscribers return `{ items: [...] }` or `[...]` (`null`/`undefined` keeps current tree).
  - Recursive tree validation: recompute `1`-based `MenuItemView.depth` (`1..=MAX_MENU_DEPTH` = `8`) from actual tree nesting, reject trees whose total descendant count across all depths exceeds `MAX_MENU_ITEMS` (`200` per menu), validate `label` (`1..=160` chars, no control chars) and `url` (`opendash_core::id::valid_blueprint_menu_url`), compute `is_external = !url.starts_with('/')`, assign unique deterministic negative IDs (`-1, -2, ...`) when omitted/`<= 0`/duplicate, zero `is_active`/`is_ancestor` in cache, fail open on validation errors, cache under `NavMenuCacheKey { site_data_epoch, origin_host, menu_key, locale, is_customer_logged_in }`, and run `recompute_menu_active_flags(&mut view.items, current_path)`.
- Wire all engine and server menu surfaces uniformly:
  - Define `PublicMenuFilterCtx` (callback/arc wrapper on `TemplateQueryBridge` via `.with_menu_filter(...)`) in `storage/template_queries/bridge.rs` so `handle_od_menu` cache misses run `filter_public_menu_map` identically when `!is_preview`;
  - Pass `Option<&PublicMenuFilterCtx>` into `storage/public_content/entry_lookup.rs` (bundling `(cart_token_hash, cart_used, menu_filter)` into `EntryVisitorOptions` keeps `entry_lookup.rs` under `594 / 600` LOC) -> `entry_builder_body.rs` (filters `slot_menus` & `state.menus` post-`tx.commit()`, attaches `.with_menu_filter(...)`) and `storage/overrides/{public_render.rs, root_render.rs, resolve_2axis/render_public_builder.rs}` (`overlay_filtered_menus(&mut state.menus, template_data)` post-`tx.commit()`, keeping `render_public_builder.rs` within `595 / 600` LOC);
  - Pass `services: Option<&'a PublicRenderServices>` on `PublicRouteContext` (`public_content/types.rs`) + `build_public_template_data` (`template_data.rs`) and wire every caller: `render_entry_response_with_cache.rs`, `not_found_render.rs`, `enqueued_for_route.rs`, `search_render.rs`, `taxonomy_render.rs`, `index_home_render.rs`, `html_sitemap.rs` -> `html_sitemap_chrome.rs`;
  - Wire commerce routes (`public_storefront.rs`, `storefront_taxonomy.rs`, `storefront_document.rs` passing `services` into `storefront_render.rs`, `shop_builder_render.rs` -> `storage/overrides/commerce_shop_template.rs` filtering `menus_by_key` & `state.menus` post-`tx.commit()`);
  - Wire extension layout routes by replacing `allow_theme_layout: bool` on `RouteOutputOptions` (`routes/extensions/types.rs`) with `theme_layout: Option<ThemeLayoutMenuCtx<'a>>` (providing a 1-line `ThemeLayoutMenuCtx::from_app_state(state, &headers, path)` constructor computing `origin_host` and Dev Mode internally so all 3 `RouteOutputOptions` sites in `root_fallback.rs` swap 1 field in-place under `rustfmt` and stay at `595 / 600` LOC) across `extensions/{mod, handlers, response_fmt, root_fallback, api_handlers, theme_layout}.rs`.

---

### 4. Domain 5 — Media & Taxonomy Lifecycles (`S03`)

#### 4.1 Media Hooks (`filter:media/before_upload`, `media/after_upload`, `media/after_delete`)
- **`filter:media/before_upload` (`HookExecutionMode::FilterMediaBeforeUpload`, pre-`admit_mutation()`):**
  - Invoked across all 5 upload/replace paths (`POST /api/admin/media`, `POST /api/admin/media/video`, `PUT /api/admin/media/{id}/file`, `POST /api/v1/media`, MCP `upload_media`) **strictly after** magic-byte image decode or MP4 container validation + SHA-256 calculation, so plugins inspect host-verified metadata with **0 binary bytes transmitted over IPC**. Skipped in `--safe-mode`.
  - Exact input payload (`OdMediaBeforeUploadPayload`): `{ operation: "upload" | "replace", media_id: Option<String>, kind: "image" | "video", filename, title: Option<String>, alt_text: Option<String>, mime_type, extension, byte_size, width: Option<i64>, height: Option<i64>, duration_ms: Option<i64>, content_sha256, actor_user_id: Option<i64> }`.
  - Extract shared `upload_image_bytes_with_hooks` inside [`cms/crates/opendash-engine/src/media/ingest.rs`](../../cms/crates/opendash-engine/src/media/ingest.rs#L138-L185) returning `(MediaAsset, bool)` (`deduplicated = !newly_owned`); expose `allocate_with_ownership` as **`pub`** in `storage/media/queries.rs#L357`. Keep `State(coordinator)` in `routes/media/upload_and_read.rs::media_upload` (`writer_barrier.rs#L397-L429` compatibility) and bind `actor: SessionContext` across `upload_and_read.rs`, `routes/media/replace.rs`, and `routes/media/metadata.rs` for `principal` + `actor_user_id`.
  - Output (`OdMediaBeforeUploadDecision`):
    - `{ decision: "reject", code?, message? }` -> returns `422 Unprocessable Entity`, while `StagingCleanupGuard` / `ReplaceStagingGuard` automatically deletes staged temp files without ever acquiring `MutationLease`.
    - `null`/`undefined` or `{ decision?: "allow", filename?, title?, alt_text? }`: multiple subscribers chain `filename`, `title`, and `alt_text` sequentially (`Some("")` clears optional `title`/`alt_text` to `None`; non-empty values are normalized via `media::sanitize_filename` preserving host-verified `extension`/`mime_type`, `sanitize_plain_text` `title <= 200`, and unified `alt_text <= 500` matching `ingest.rs` and `host_ops/media_ops.rs`). Runtime errors/timeouts log structured `eprintln!` diagnostics and fail open (`allow`, documented explicitly as an availability boundary alongside network allowlist checks on `1` optional HTTP call).
  - **Deduplicated Uploads & Atomic `media_replace`:**
    - When `newly_owned == false` (`deduplicated: true`), preserve existing stored `MediaAsset` metadata unchanged in SQLite and still emit `media/after_upload` with `"deduplicated": true`.
    - Extend `StagedReplaceContent` in `cms/crates/opendash-engine/src/media/replace.rs` and `commit_replace_job_tx2` in `cms/crates/opendash-engine/src/storage/media/replace_jobs.rs` to accept optional `title_override` / `alt_text_override`, apply metadata inside the same atomic replace transaction (`1` tx, `1` updated `ETag`, zero CAS race), and add `execute_replace_swap_and_commit_with_lease` returning `(MediaAssetDetails, MutationLease)` for `media/after_upload`.
- **`media/after_upload` & `media/after_delete` (`HookExecutionMode::AsyncPostCommit`):**
  - `media/after_upload`: enqueued post-commit with `MutationLease` carrying `{ operation, media_id, kind, filename, title, alt_text, mime_type, extension, byte_size, width, height, duration_ms, content_sha256, generation, version, deduplicated, actor_user_id }`.
  - `media/after_delete`: enqueued post-finalization (`MediaDeletePhase::Finalized`) in [`upload_and_read.rs::media_delete`](../../cms/crates/opendash-server/src/routes/media/upload_and_read.rs#L354-L405) and [`metadata.rs::media_bulk_delete`](../../cms/crates/opendash-server/src/routes/media/metadata.rs#L79-L139) with pre-tombstone snapshot (`{ media_id, kind, filename, mime_type, byte_size, content_sha256, actor_user_id }`).

#### 4.2 Taxonomy Hooks (`filter:taxonomy/prepare_save`, `taxonomy/after_save`, `taxonomy/after_delete`)
- **`filter:taxonomy/prepare_save` (`HookExecutionMode::FilterTaxonomyPrepareSave`):**
  - Runs across `POST /api/admin/taxonomy`, `PATCH /api/admin/taxonomy/{id}`, `POST /api/v1/taxonomies/{kind}/terms`, and MCP `create_term_tool`. Skipped in `--safe-mode`. Runs pre-`admit_mutation()` in `api_v1::terms_create` and `mcp::create_term_tool`, and preserves `AdmittedMutation` in `routes/taxonomy/terms.rs` (`writer_barrier.rs#L266-L273`; zero DB log writes via `skips_db_execution_logs() == true`).
  - Gate `create` on `editor_can_create_terms` (`403`) before invoking `filter:taxonomy/prepare_save`. Expose `pub async fn prepare_taxonomy_save_preflight(...)` inside `storage/taxonomy/prepare_save.rs` (`mod.rs`, leaving `storage/taxonomy/meta.rs` untouched at `577 / 600` LOC by calling `pub(in crate::storage)` helpers inside `meta.rs`): it loads `TaxonomyDefinition` + `EffectiveTermSchema`, loads `prior_term` and stored `prior_values` via `meta::load_stored_term_values_and_seo_in_conn` on `update`, inspects `merged_values = input.values.as_ref().or(input.extensions.as_ref())` on `PatchTaxonomyTerm`, pre-validates client `(merged_values, schema_token)` when `merged_values.is_some()`, and precomputes `preflight.server_schema_token` (`meta::compute_term_schema_token`). Filter `candidate_values` (`prior_values` overlaid with validated client `merged_values`) using `plugin_can_read_term_field_for_owner` against `TaxonomyDefinition.public`.
  - **Immutable Columns & Decision Contract:** `kind`, `parent_id`, `locale`, and `source_term_id` are immutable and excluded from `OdTaxonomyPrepareSaveDecision` (`{ decision?, name?, slug?, description?, sort_order?, featured_image_media_id?, values_patch? }`).
  - **Fail-Closed Policy (`422` / `503`, matching `filter:content/prepare_save`):** `null`/`undefined` is a no-op; `{ decision: "reject" }`, malformed non-null plugin output, subscriber timeout/runtime error, or unauthorized `values_patch` key (`plugin_can_write_term_field_for_owner`, which checks `permissions.taxonomy_write`) returns `422 Unprocessable Entity` (`503` on semaphore saturation).
  - **Editor Core-Column Guard & Server `schema_token`:** Collapse unchanged core fields (`name`, `slug`, `description`, `sort_order`, `featured_image_media_id`) matching `prior_term` back to `None` before `patch_term_full` (preserving `editor_extension_only`); reject actual `Editor` modifications to core columns with `403`. Preserve any explicit client-supplied `schema_token: Some(...)`; only pass server-computed `Some(preflight.server_schema_token)` into `create_term_full` / `patch_term_full` when plugin `values_patch` writes custom fields and the client supplied `schema_token: None`.
  - Switch `api_v1::terms_create` (`site_ops.rs`) and `mcp_http::create_term_tool` (`tools_site.rs`) to `create_term_full`.
- **`taxonomy/after_save` & `taxonomy/after_delete` (`HookExecutionMode::AsyncPostCommit`):**
  - `taxonomy/after_save` (`operation: "create" | "update"`): enqueued post-commit with `MutationLease` carrying `{ operation, term_id, kind, public, locale, translation_group_id, name, slug, parent_id, sort_order, version, actor_user_id }` (`"taxonomy_public": is_public` verified against `TaxonomyDefinition.public`).
  - `taxonomy/after_delete`: load `prior_term = taxonomy::get_term(&db, id)` + `TaxonomyDefinition` prior to `delete_term` across `taxonomy_delete`, `api_v1::terms_delete`, and `mcp_http::delete_term_tool`, then enqueue post-commit with `lease`.

---

### 5. Domain 6B — SEO & Public Edge Interception (`S04`)

#### 5.1 `filter:seo/robots_txt` (`dispatch_wave2_seo_edge.rs` + `routes/sitemap.rs`)
- `routes/sitemap.rs::robots_txt` extracts `State(db)`, `State(hooks): State<Arc<HookDispatcher>>`, and `State(render_cache): State<Arc<ExtensionRenderCache>>` (`app.rs` untouched).
- **Mandatory RFC 9309 Group Hardening:**
  1. When `hooks.is_safe_mode()` or `!pub_settings.indexing_enabled`: return `render_robots_txt(&pub_settings)` immediately without invoking extensions (the default `User-agent: *\nDisallow: /` directive stays immutable).
  2. When `indexing_enabled == true`: check `render_cache.get_robots_txt(epoch, &origin_host)` (unless Dev Mode). On miss, start with `render_robots_txt(&pub_settings)` and run `FilterSeoRobotsTxt` (`FilterPublicEdge`, `800ms`/call, `1500ms`/phase, max `8` subscribers). Invalid/oversized (`> 32 KiB`, `> 500` lines, NUL/control bytes) or errored subscriber outputs fail open to the last valid text.
  3. Parse lines into RFC 9309 `User-agent` groups + `Sitemap:` lines: strip any `Allow:` directive in **any** `User-agent` group whose normalized/percent-decoded path prefix overlaps `/admin`, `/builder`, `/api`, or `/auth`; ensure **every** `User-agent` block (plus a guaranteed `User-agent: *` block) contains `Disallow: /admin`, `Disallow: /builder`, `Disallow: /api`, and `Disallow: /auth`; strip foreign `Sitemap:` URLs outside `public_origin` and append canonical `Sitemap: <public_origin>/sitemap.xml` when `public_origin` is set. Cache under `RobotsTxtCacheKey`.

#### 5.2 `filter:seo/sitemap_entries` (`sitemap_index_worker.rs` Chunked Materialization)
- **Schema-Free Materialization into `sitemap_index_rows`:**
  - Extension routes materialize with **`route_kind = 3`**, **`numeric_id = 1`**, and **`entity_key = "ext:<owner_kind>:<sanitized_owner_id>:<sha256_16_of_locale_colon_canonical_path>"`**, linking `dependencies = [(IndexScope::new("global_policy", ""), global_rev)]`.
  - Validate every `OdSeoSitemapEntry { path, lastmod?, changefreq?, priority?, locale?, label?, group? }`: `locale` defaults to `default_locale` and must belong to `enabled_locales`; `path` must match `^/[^?#\s]*$` without `//`, control chars, or reserved prefixes (`/admin`, `/api`, `/auth`, `/builder`, `/preview`, `/mcp`, `/oauth`, `/sitemap.xml`, `/sitemaps`, `/robots.txt`), `<= 2047` bytes with origin; validate W3C `lastmod`, `changefreq` in `always|hourly|daily|weekly|monthly|yearly|never`, finite `priority` `0.0..=1.0`; first-wins deduplication on `(locale, canonical_path)`; populate **non-null** `PreparedIndexRow.label = Some(sanitize_plain_text(label.unwrap_or(canonical_path), 200))` and `PreparedIndexRow.group = Some(sanitize_plain_text(group.unwrap_or("Extensions"), 80))` so `html_in_budget` (`sitemap_index_read.rs#L206`, `Vec<(String, String, String)>`) never encounters `NULL`. Serialize optional `<changefreq>` and `<priority>` elements directly inside `PreparedIndexRow.fragment` in `dispatch_wave2_seo_edge.rs` so `sitemap_index_worker.rs` writes complete `xml_fragment` entries into `sitemap_index_rows` (served verbatim by `prepared_sitemap_part` -> `part_in_budget` without touching `seo.rs`).
- **Chunked Worker State Machine Without Holding Locks Over IPC:**
  - Preserve `pub async fn run_sitemap_index_chunk` for existing tests and add `pub async fn run_sitemap_index_chunk_with_hooks` called by `seo_sitemap_worker.rs` & `cli_main.rs`, backed by worker-local `StagedExtSitemapBatch { policy_revision, rows }`:
    1. **`enum_kind == 5 && enum_cursor == "null"`:** Finish all `<= 128`-row stale cleanup (`policy_revision != state.policy_revision`) first. Once `keys.is_empty()`, transition `enum_cursor` to `"\"ext_fetch\""` if `indexing_enabled && origin.is_some() && !safe_mode` and subscribers exist (else set `phase = 'ready'`).
    2. **`enum_cursor == "\"ext_fetch\""`:** Read `pub_settings`, `enabled_locales`, `default_locale`, `global_policy_rev`, and `policy_revision`; close DB conn and **drop `lease`**; execute `dispatch_seo_sitemap_entries` (`FilterSeoSitemap`, `1500ms`/call, `3000ms`/phase, max `8` subscribers, max `500` items/sub, `2000` total); stage `StagedExtSitemapBatch`; re-acquire short `lease` + fresh `2s` deadline conn; confirm `policy_revision` still matches and set `enum_cursor = "\"ext_0\""`.
    3. **`enum_cursor == "\"ext_<offset>\""`:** Under a fresh `2s` deadline conn and `MutationLease`, publish **`<= 128` rows per chunk** (resetting `enum_cursor` to `"\"ext_fetch\""` if worker restarted), deduplicating `(locale, canonical_path)` against both `sitemap_index_rows (policy_revision = state.policy_revision AND canonical_path IS NOT NULL)` and live `permalink_route_claims`; handle `sitemap_capacity_exceeded` by stopping chunk extension inserts and finalizing `phase = 'ready', enum_cursor = 'null'` with a diagnostic warning.
- **Leased Rebuild Triggers:** DB triggers already fire on `plugins` enable/disable/install/uninstall and `theme_revisions` reload/dev-sync. Invoke `seo::request_sitemap_rebuild(&db)` synchronously **while holding `MutationLease`** in [`plugin/settings_and_actions.rs#L195-L215`](../../cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs#L195-L215) (`+2` LOC -> `590 / 600` LOC), [`api_v1/plugin_ops.rs#L150-L170`](../../cms/crates/opendash-server/src/routes/api_v1/plugin_ops.rs#L150-L170), [`mcp_http/tools_plugin_ops.rs#L130-L155`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_plugin_ops.rs#L130-L155), `theme_functions_put_settings` (`theme_functions_get_settings.rs`, called **before** `hooks.enqueue_async` moves `lease`), `sync_theme_metadata_after_disk_change` (`file_editor_helpers.rs`, covering manual `execute_reload_theme` and `functions.js`/`theme.json` write/delete), and `dev_mode/watcher.rs` (binding `let Ok(_lease) = coordinator.admit_mutation()` so the lease spans `request_sitemap_rebuild`).

#### 5.3 `filter:public/not_found` (`services.rs`, `not_found_filter.rs` & `routes/seo.rs`)
- Update `manual_public_redirect(status_code: u16, location: String)` in [`services.rs`](../../cms/crates/opendash-server/src/routes/public_content/services.rs#L78-L91) to preserve `301 | 302 | 307 | 308`.
- Extract the 404 tail into `cms/crates/opendash-server/src/routes/not_found_filter.rs` (`<= 160` LOC) and invoke `not_found_filter::finish_not_found` across all 4 non-root 404 exits in [`routes/seo.rs#L220-L456`](../../cms/crates/opendash-server/src/routes/seo.rs#L220-L456) (percent-encoded `decoded_path` miss, `resolved.is_none()` excluding `"/"` and `is_secondary_root`, unpublished `Entry`, and `ReadingPageState::Missing` archive), dropping `routes/seo.rs` below `555 / 600` LOC.
- Skipped in `--safe-mode`; runs sequentially up to `8` subscribers (`FilterPublicEdge`, `800ms`/call, `1500ms`/phase), short-circuiting on the first valid `"redirect"` (`location` is used verbatim after normalization without auto-appending request query params).
- **Redirect Target Hardening:** Reject `location.len() > 2048`; normalize via `normalize_redirect_target_url`; permit only relative `/...` targets or `https://` external URLs without credentials (reject external plain `http://`); decode & run `is_reserved_system_root` on the post-normalization path (plus host-matched `public_origin` / request `Host` URLs, blocking `/%61dmin` -> `/admin` bypasses); reject normalized `(path, query)` self-redirects; skip `record_404` and cache validated outcomes in `NotFoundCacheKey { site_data_epoch, origin_host, locale, lookup_path, normalized_raw_query }` when `lookup_path.len() <= 512 && raw_query.len() <= 256`.

---

### 6. SDK Parity & `PLUGIN_ABI.md` (`S05`)

- `cms/crates/opendash-plugin-sdk/src/wave2_hooks.rs` + `lib.rs`: constant wire names and serde DTO structs for all 13 Wave 2 hooks/filters.
- `cms/sdk/js/opendash.d.ts` + byte-for-byte mirror `cms/packages/opendash-sdk/index.d.ts` (`@opendash/sdk` test `4/4` parity).
- `docs/contracts/PLUGIN_ABI.md` Section `8. Wave 2 Content, Navigation, Media, Taxonomy & SEO/Public Edge Hooks (v0.7.1)`.

---

## Alternatives Considered

| Alternative | Why Rejected |
| --- | --- |
| **Add Wave 2 caches directly as 3 new fields on `AppState`** | Forces edits across `state.rs`, `cli_main.rs`, and 14 server/engine test `AppState` literals; nesting inside `ExtensionRenderCache` keeps `state.rs` untouched and inherits automatic `cache-clear` & dev-watcher invalidation. |
| **Stream raw media bytes into `filter:media/before_upload` over worker IPC** | Saturates `8 MiB` IPC frames and `6 MiB` JS buffers for 100 MiB MP4 videos; passing host-verified metadata after image decode / MP4 inspection achieves equivalent metadata validation with ~300 B payloads. |
| **Execute `filter:seo/sitemap_entries` live on `GET /sitemaps/{part}.xml`** | Exposes public sitemap fetches to `--plugin-worker` timeouts, memory growth, and 5000-row cap splits; materializing in `<= 128`-row chunks inside `sitemap_index_worker` preserves O(1) SQLite XML streaming. |
| **Allow outbound HTTP inside `filter:public/not_found` and `filter:nav/menu_items`** | Lets 404 scanner floods trigger outbound HTTP amplification / worker pool exhaustion; blocking `http_request` in `FilterPublicEdge` keeps edge latency strictly bounded to local KV/DB/CPU reads. |

---

## Non-Functional Requirements

- **LOC & Ratchet Guarantees:**
  - `cms/crates/opendash-core/src/theme/enqueue.rs` (`590 / 600` LOC): `0` net lines added (`.is_wave1_v071()` -> `.requires_v071_host()`).
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/registration.rs` (`723 / 730` LOC), `hooks/types/dispatch_core.rs` (`799 / 828` LOC), `storage/taxonomy/meta.rs` (`577 / 600` LOC), `state.rs`, `app.rs` (`869 / 873` LOC): untouched.
  - `cms/crates/opendash-server/src/routes/extensions/root_fallback.rs` (`595 / 600` LOC): `0` net lines added (in-place field replacement on `RouteOutputOptions`).
  - `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs` (`588 / 600` LOC): `+2` LOC (`590 / 600`).
  - `cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs` (`594 / 600` LOC): `EntryVisitorOptions` struct refactor keeps it `<= 595` LOC; `storage/overrides/resolve_2axis/render_public_builder.rs` (`590 / 600` LOC): `+1..3` LOC (`<= 595` LOC).
  - `cms/crates/opendash-server/src/routes/seo.rs` (`597 / 600` LOC): extracts 404 tails into `not_found_filter.rs` (`<= 160` LOC), dropping `seo.rs` below `555` LOC.
  - Every new `.rs` file stays strictly `<= 600` LOC.
- **Safety & Fail-Open/Closed Boundaries:** `--safe-mode` bypasses all Wave 2 filters; `filter:content/render_html` rejects `allow_trusted_theme_markup = true` and forged `OD_*` markers; `filter:taxonomy/prepare_save` fails closed (`422`/`503`) with `Editor` RBAC preservation while `filter:content/render_html`, `filter:nav/menu_items`, `filter:media/before_upload`, `filter:seo/robots_txt`, `filter:seo/sitemap_entries`, and `filter:public/not_found` fail open on individual subscriber timeouts/errors.
- **Layer Boundaries:** `opendash-core` stays pure Rust (zero I/O/SQL); all SQL queries stay in `opendash-engine/src/storage/`; `opendash-server` coordinates HTTP extraction, guards, `AdmittedMutation`, and response mapping.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | Responsibility / Exact Target Mapping |
| --- | --- | --- | --- |
| `cms/crates/opendash-core/src/hooks.rs` | Modify | S01 | Add 13 Wave 2 `HookEvent` variants, `is_wave2_v071`, `requires_v071_host`, and 4 `HookExecutionMode` variants (`skips_db_execution_logs`) |
| `cms/crates/opendash-core/src/plugin/routes_actions.rs` | Modify | S01 | Replace `is_wave1_v071` with `requires_v071_host` in `validate_v4_manifest_gate` |
| `cms/crates/opendash-core/src/plugin/permissions_validate.rs` | Modify | S01 | Enforce `min_host_version >= "0.7.1"` for Wave 1 and Wave 2 plugin hooks/filters |
| `cms/crates/opendash-core/src/plugin/field_access.rs` | Modify | S01 | Add `plugin_can_read_term_field_for_owner` & `plugin_can_write_term_field_for_owner` using `taxonomy_read`/`taxonomy_write` & `taxonomy_public` |
| `cms/crates/opendash-core/src/theme/manifest.rs` | Modify | S01 | Enforce `min_host_version >= "0.7.1"` when specified alongside Wave 1/2 hooks in `ThemeFunctionsSpec::validate` |
| `cms/crates/opendash-core/src/theme/enqueue.rs` | Modify | S01 | Replace `.is_wave1_v071()` with `.requires_v071_host()` in `to_runtime_manifest` (+0 net LOC) |
| `cms/crates/opendash-core/src/hooks_tests.rs` | Modify | S01 | Unit tests for all 50 `HookEvent` variants, Wave 2 metadata helpers, taxonomy field ACLs, and `0.7.1` manifest gates |
| `cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs` | Modify | S01 | Add the 7 Wave 2 filters to `_CORE_FILTERS` in `OD_BOOTSTRAP_JS` |
| `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs` | Modify | S01 | Enforce `FilterPublicEdge`, `FilterSeoSitemap`, `FilterMediaBeforeUpload`, `FilterTaxonomyPrepareSave` across all 7 policy helpers |
| `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs` | Modify | S01 | Delegate `KvList` and `PluginSecretGet` checks for Wave 2 modes to `wave1_policy` |
| `cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs` | Modify | S01 | Block `Customer*` ops inside all 4 Wave 2 execution modes |
| `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs` | Modify | S01 | Route Wave 2 modes in `acquire_exec_permit` (`FilterPublicEdge` -> `public_render_semaphore` with timeout) |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/mod.rs` | Modify | S01 | Declare `mod wave2_queries;` |
| `cms/crates/opendash-engine/src/plugin/manager/subscriptions/wave2_queries.rs` | Create | S01 | Healthy owner queries (`owner_render_content_filter_subscriptions`, `owner_media_*`, `owner_taxonomy_*`, `owner_healthy_filter_subscriptions`) |
| `cms/crates/opendash-engine/src/hooks/content_hooks.rs` | Modify | S01 | Dispatch `ContentAfterTrash`, `ContentAfterRestore`, `MediaAfter*`, and `TaxonomyAfter*` through permission-gated subscription queries |
| `cms/crates/opendash-server/src/routes/operations/diagnostics.rs` | Modify | S01 | Categorize `FilterContentRenderHtml` via `owner_render_filter_subscriptions` in `system_diagnostics` |
| `cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs` | Modify | S02 | Add `RichTextNonceTable::replace_sanitized(&mut self, nonce, sanitized_html)` for in-place Classic nonce updates |
| `cms/crates/opendash-engine/src/lib.rs` | Modify | S02 | Declare `pub(crate) mod cache_wave2;` |
| `cms/crates/opendash-engine/src/cache_wave2.rs` | Create | S02 | Implement `Wave2Caches`, `NavMenuCacheKey`, `RobotsTxtCacheKey`, `NotFoundCacheKey`, and `render_html` cache helpers (`<= 240` LOC) |
| `cms/crates/opendash-engine/src/cache.rs` | Modify | S02 | Embed `wave2: Wave2Caches` on `ExtensionRenderCache` and clear in `ExtensionRenderCache::clear` |
| `cms/crates/opendash-engine/src/hooks/types/mod.rs` | Modify | S02 | Declare `dispatch_wave2_content_nav`, `dispatch_wave2_media_taxonomy`, and `dispatch_wave2_seo_edge` submodules |
| `cms/crates/opendash-engine/src/hooks/types/definitions.rs` | Modify | S02 | Enqueue `ContentAfterTrash` / `ContentAfterRestore` (`lease.clone()`) alongside publication events in `enqueue_plugin_action_hooks` |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_wave2_content_nav.rs` | Create | S02 | Dispatch `filter:content/render_html` (strict sanitization, `OD_*` guard) and `filter:nav/menu_items` (recursive tree validator + `Wave2Caches`) |
| `cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs` | Modify | S02 | Export `recompute_menu_active_flags` and `overlay_filtered_menus` reusing path-normalization helpers |
| `cms/crates/opendash-engine/src/storage/template_queries/bridge.rs` | Modify | S02 | Add `PublicMenuFilterCtx` and `.with_menu_filter(...)` so `handle_od_menu` cache misses run `filter:nav/menu_items` when `!is_preview` |
| `cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs` | Modify | S02 | Group visitor/filter params into `EntryVisitorOptions` and forward `menu_filter` into `render_public_entry_builder_body` |
| `cms/crates/opendash-engine/src/storage/public_content/entry_builder_body.rs` | Modify | S02 | Filter `slot_menus` and `state.menus` post-`tx.commit()` and wire `.with_menu_filter(...)` on Builder body `TemplateQueryBridge` |
| `cms/crates/opendash-engine/src/storage/overrides/public_render.rs` | Modify | S02 | Overlay filtered `template_data` menus onto `state.menus` after `tx.commit()` |
| `cms/crates/opendash-engine/src/storage/overrides/root_render.rs` | Modify | S02 | Overlay filtered `template_data` menus onto `state.menus` after `tx.commit()` |
| `cms/crates/opendash-engine/src/storage/overrides/resolve_2axis/render_public_builder.rs` | Modify | S02 | Overlay filtered `template_data` menus onto `state.menus` after `tx.commit()` (all 2-axis page/archive render paths) |
| `cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs` | Modify | S02 | Accept `Option<&PublicMenuFilterCtx>` to filter `menus_by_key`, `state.menus`, and `TemplateQueryBridge` on `/shop` Builder |
| `cms/crates/opendash-server/src/routes/api_v1/entries.rs` | Modify | S02 | Pass `&state` into `run_lifecycle`, acquire `admit_mutation` lease, recompute projections on published restore, and emit lifecycle hooks |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_content.rs` | Modify | S02 | Forward admitted `lease` to `enqueue_entry_lifecycle_hooks` (and projection recompute on published restore) in `lifecycle_entry` |
| `cms/crates/opendash-server/src/routes/public_content/types.rs` | Modify | S02 | Carry `services` on `PublicRouteContext`, share `PublicMenuFilterCtx` builder, and apply `filter_public_menu_map` on `menus` |
| `cms/crates/opendash-server/src/routes/public_content/template_data.rs` | Modify | S02 | Apply `filter_public_menu_map` on `menus_by_key` and attach `.with_menu_filter(...)` in `build_public_template_data` |
| `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs` | Modify | S02 | Apply `filter:content/render_html` pre-nonce (Classic) / unexpanded-sentinel Builder, rebuild `builder_body_fragment` + `fallback_html` keeping `parts.authorized_styles`, and pass `PublicRouteContext` |
| `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/not_found_render.rs` | Modify | S02 | Pass `services: Some(svc)` in `PublicRouteContext` literal for filtered 404 page chrome menus |
| `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs` | Modify | S02 | Pass `services` in `PublicRouteContext` literal for archive chrome menus |
| `cms/crates/opendash-server/src/routes/public_content/search_render.rs` | Modify | S02 | Pass `services` in `PublicRouteContext` literal for search chrome menus |
| `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs` | Modify | S02 | Pass `services` in `PublicRouteContext` literal + apply `filter_public_menu_map` on fallback & taxonomy chrome menus |
| `cms/crates/opendash-server/src/routes/public_content/index_home_render.rs` | Modify | S02 | Pass `services` in `PublicRouteContext` literal for home archive chrome menus |
| `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs` | Modify | S02 | Extract `hooks` / `render_cache` / `Host` / Dev Mode and pass to `html_sitemap_chrome::sitemap_document` |
| `cms/crates/opendash-server/src/routes/public_content/html_sitemap_chrome.rs` | Modify | S02 | Apply `filter_public_menu_map` for HTML sitemap chrome menus and `TemplateQueryBridge` |
| `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs` | Modify | S02 | Apply `filter_public_menu_map` on storefront `menus` and forward `services` into `shop_builder_render` / `storefront_render` |
| `cms/crates/opendash-server/src/routes/commerce/storefront_render.rs` | Modify | S02 | Apply `filter_public_menu_map` on `menus_by_key` and attach `.with_menu_filter(...)` in `render_commerce_root_template` |
| `cms/crates/opendash-server/src/routes/commerce/storefront_document.rs` | Modify | S02 | Forward `services` to `render_commerce_root_template` and attach `.with_menu_filter(...)` on commerce query bridge |
| `cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs` | Modify | S02 | Apply `filter_public_menu_map` on fallback taxonomy shell `menus` |
| `cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs` | Modify | S02 | Accept `Option<&PublicMenuFilterCtx>` and pass through to `render_public_commerce_shop_root` |
| `cms/crates/opendash-server/src/routes/extensions/types.rs` | Modify | S02 | Replace `allow_theme_layout: bool` on `RouteOutputOptions` with `theme_layout: Option<ThemeLayoutMenuCtx<'a>>` and `from_app_state` helper |
| `cms/crates/opendash-server/src/routes/extensions/mod.rs` | Modify | S02 | Pass `theme_layout: None` in `RouteOutputOptions` literals |
| `cms/crates/opendash-server/src/routes/extensions/handlers.rs` | Modify | S02 | Pass `ThemeLayoutMenuCtx` (`hooks`, `render_cache`, `request_path`) into `format_route_output` & `theme_layout` |
| `cms/crates/opendash-server/src/routes/extensions/response_fmt.rs` | Modify | S02 | Forward `opts.theme_layout` into `theme_layout::render_extension_html_document` |
| `cms/crates/opendash-server/src/routes/extensions/root_fallback.rs` | Modify | S02 | Swap `allow_theme_layout: true` field in-place to `theme_layout` (`+0` net LOC, stays `595 / 600`) |
| `cms/crates/opendash-server/src/routes/extensions/api_handlers.rs` | Modify | S02 | Swap `allow_theme_layout: false` -> `theme_layout: None` in `RouteOutputOptions` literals |
| `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` | Modify | S02 | Filter `menus`, `menus_by_key`, and `.with_menu_filter(...)` with `Some(request_path)` on extension theme layouts |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_wave2_media_taxonomy.rs` | Create | S03 | Dispatch `filter:media/before_upload`, `media/after_{upload,delete}`, `filter:taxonomy/prepare_save`, and `taxonomy/after_{save,delete}` (`<= 440` LOC) |
| `cms/crates/opendash-engine/src/media/ingest.rs` | Modify | S03 | Add `upload_image_bytes_with_hooks` sharing decode/stage, `filter:media/before_upload`, `admit_mutation`, `newly_owned`, and `media/after_upload` |
| `cms/crates/opendash-engine/src/media/replace.rs` | Modify | S03 | Support optional `title_override` / `alt_text_override` inside `StagedReplaceContent` + `execute_replace_swap_and_commit_with_lease` |
| `cms/crates/opendash-engine/src/storage/media/replace_jobs.rs` | Modify | S03 | Commit optional `title` / `alt_text` overrides inside `commit_replace_job_tx2` in the same transaction |
| `cms/crates/opendash-engine/src/storage/media/queries.rs` | Modify | S03 | Change `allocate_with_ownership` visibility from `pub(crate)` to `pub` (`queries.rs#L357`) for cross-crate `upload_and_read.rs` callers |
| `cms/crates/opendash-engine/src/storage/taxonomy/mod.rs` | Modify | S03 | Declare `mod prepare_save;` and `pub use prepare_save::*;` |
| `cms/crates/opendash-engine/src/storage/taxonomy/prepare_save.rs` | Create | S03 | Expose `prepare_taxonomy_save_preflight` calling `pub(in crate::storage)` `meta.rs` helpers without modifying `meta.rs` (`577 / 600` LOC) |
| `cms/crates/opendash-server/src/routes/media/upload_and_read.rs` | Modify | S03 | Wire `filter:media/before_upload` + `media/after_{upload,delete}` keeping `State(coordinator)` and binding `actor: SessionContext` |
| `cms/crates/opendash-server/src/routes/media/replace.rs` | Modify | S03 | Wire `filter:media/before_upload` + atomic `execute_replace_swap_and_commit_with_lease` + `media/after_upload` with `actor` |
| `cms/crates/opendash-server/src/routes/media/metadata.rs` | Modify | S03 | Emit `media/after_delete` per finalized asset inside `media_bulk_delete` with `actor_user_id` |
| `cms/crates/opendash-server/src/routes/api_v1/media.rs` | Modify | S03 | Delegate `media_upload` to `upload_image_bytes_with_hooks` passing `&state.hooks` and actor ID |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs` | Modify | S03 | Delegate `upload_media` to `upload_image_bytes_with_hooks` passing `&state.hooks` and actor ID |
| `cms/crates/opendash-server/src/routes/taxonomy/terms.rs` | Modify | S03 | Enforce `editor_can_create_terms`, client `schema_token` when provided, `filter:taxonomy/prepare_save` fail-closed + `values_patch`, Editor guard, and `taxonomy/after_*` |
| `cms/crates/opendash-server/src/routes/api_v1/site_ops.rs` | Modify | S03 | Run `filter:taxonomy/prepare_save` pre-lease, switch `terms_create` to `create_term_full`, load `prior_term` on delete, and emit `taxonomy/after_*` |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_site.rs` | Modify | S03 | Run `filter:taxonomy/prepare_save` pre-lease, switch `create_term_tool` to `create_term_full`, load `prior_term` on delete, and emit `taxonomy/after_*` |
| `cms/crates/opendash-engine/src/hooks/types/dispatch_wave2_seo_edge.rs` | Create | S04 | Dispatch `filter:seo/robots_txt` (RFC 9309 hardening), `filter:seo/sitemap_entries` (serializing optional `<changefreq>`/`<priority>` into `PreparedIndexRow.fragment`), and `filter:public/not_found` (`<= 480` LOC) |
| `cms/crates/opendash-engine/src/storage/seo/sitemap_index_worker.rs` | Modify | S04 | Add `run_sitemap_index_chunk_with_hooks` with `ext_fetch`/`ext_<offset>` `<= 128`-row chunk state machine and live claim deduplication |
| `cms/crates/opendash-engine/src/storage/seo/mod.rs` | Modify | S04 | Re-export `run_sitemap_index_chunk_with_hooks` and `StagedExtSitemapBatch` |
| `cms/crates/opendash-engine/src/seo_sitemap_worker.rs` | Modify | S04 | Hold `StagedExtSitemapBatch` and pass `Arc<HookDispatcher>` into `run_sitemap_index_chunk_with_hooks` |
| `cms/crates/opendash-engine/src/dev_mode/watcher.rs` | Modify | S04 | Hold `let Ok(_lease) = coordinator.admit_mutation()` across `seo::request_sitemap_rebuild` when watched plugin/theme manifests change `FilterSeoSitemapEntries` |
| `cms/crates/opendash-server/src/cli_main.rs` | Modify | S04 | Pass `state.hooks.clone()` to `spawn_sitemap_index_worker` |
| `cms/crates/opendash-server/src/routes/sitemap.rs` | Modify | S04 | Wire `filter:seo/robots_txt` + `RobotsTxtCacheKey` into `robots_txt` |
| `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs` | Modify | S04 | Call `request_sitemap_rebuild(&db)` synchronously under `lease` when `FilterSeoSitemapEntries` subscriber settings change (`+2` LOC -> `590 / 600`) |
| `cms/crates/opendash-server/src/routes/api_v1/plugin_ops.rs` | Modify | S04 | Call `request_sitemap_rebuild(&state.db)` synchronously under `lease` when API v1 saves plugin settings |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_plugin_ops.rs` | Modify | S04 | Call `request_sitemap_rebuild(&state.db)` synchronously under `lease` when MCP saves plugin settings |
| `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs` | Modify | S04 | Call `request_sitemap_rebuild(&db)` synchronously under `lease` before `hooks.enqueue_async` moves `lease` in `theme_functions_put_settings` |
| `cms/crates/opendash-server/src/routes/themes/file_editor_helpers.rs` | Modify | S04 | Call `request_sitemap_rebuild(&state.db)` inside `sync_theme_metadata_after_disk_change` (covering `execute_reload_theme` and `functions.js`/`theme.json` edits) |
| `cms/crates/opendash-server/src/routes/public_content/services.rs` | Modify | S04 | Extend `manual_public_redirect` to emit `301`, `302`, `307`, and `308` status codes |
| `cms/crates/opendash-server/src/routes/mod.rs` | Modify | S04 | Register `mod not_found_filter;` |
| `cms/crates/opendash-server/src/routes/not_found_filter.rs` | Create | S04 | Extract 404 tails from `seo.rs` + wire `filter:public/not_found`, scheme/decoded reserved-root/self-redirect guards & `NotFoundCacheKey` (`<= 160` LOC) |
| `cms/crates/opendash-server/src/routes/seo.rs` | Modify | S04 | Route all 4 non-root 404 paths through `not_found_filter::finish_not_found`, reducing `seo.rs` below `555 / 600` LOC |
| `cms/crates/opendash-plugin-sdk/src/wave2_hooks.rs` | Create | S05 | Rust guest constants and DTO structs for all 13 Wave 2 hooks/filters (`<= 300` LOC) |
| `cms/crates/opendash-plugin-sdk/src/lib.rs` | Modify | S05 | Export `pub mod wave2_hooks;` |
| `cms/sdk/js/opendash.d.ts` | Modify | S05 | Add TS event unions and payload/decision interfaces for all 13 Wave 2 hooks/filters |
| `cms/packages/opendash-sdk/index.d.ts` | Modify | S05 | Synchronize byte-for-byte with `cms/sdk/js/opendash.d.ts` |
| `docs/contracts/PLUGIN_ABI.md` | Modify | S05 | Document Wave 2 Section 8 (`v0.7.1`, 13 hooks/filters, 4 execution modes, cache/media/sitemap/robots invariants) |
| `cms/crates/opendash-engine/src/plugin/tests/mod.rs` | Modify | S05 | Register `mod wave2_hooks;` |
| `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/mod.rs` | Create | S05 | Shared fixture helpers for Wave 2 integration tests (`<= 220` LOC) |
| `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/content_nav_tests.rs` | Create | S05 | Tests for `content/after_{trash,restore}`, `filter:content/render_html` (XSS/nonce/cache), and `filter:nav/menu_items` (Builder/`od_menu`/commerce/extensions) |
| `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/media_taxonomy_tests.rs` | Create | S05 | Tests for `filter:media/before_upload` metadata/422/atomic replace, `media/after_*`, `filter:taxonomy/prepare_save` fail-closed/RBAC/`schema_token`, and `taxonomy/after_*` |
| `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/seo_edge_tests.rs` | Create | S05 | Tests for `filter:seo/robots_txt` RFC 9309, `sitemap_index_worker` chunked `filter:seo/sitemap_entries`, and `filter:public/not_found` (`307`/`308`/`/%61dmin`/query cache) |

### Slice S01: Core Events, Version Gate, Execution Modes & Taxonomy Field ACLs

- **Goal:** Register the 13 `HookEvent` variants, `requires_v071_host()` manifest/theme gates, `plugin_can_{read,write}_term_field_for_owner`, 4 `HookExecutionMode` variants, JS `_CORE_FILTERS`, HostPolicy isolation rules across `wave1_policy`/`policy`/`customer_ops`, semaphore routing, diagnostics mapping, and permission-filtered subscription queries.
- **Dependencies:** None.
- **File Ownership:**
  - `cms/crates/opendash-core/src/hooks.rs`
  - `cms/crates/opendash-core/src/plugin/routes_actions.rs`
  - `cms/crates/opendash-core/src/plugin/permissions_validate.rs`
  - `cms/crates/opendash-core/src/plugin/field_access.rs`
  - `cms/crates/opendash-core/src/theme/manifest.rs`
  - `cms/crates/opendash-core/src/theme/enqueue.rs`
  - `cms/crates/opendash-core/src/hooks_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/wave1_policy.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/policy.rs`
  - `cms/crates/opendash-engine/src/plugin/host_ops/customer_ops.rs`
  - `cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/subscriptions/wave2_queries.rs`
  - `cms/crates/opendash-engine/src/hooks/content_hooks.rs`
  - `cms/crates/opendash-server/src/routes/operations/diagnostics.rs`
- **Acceptance Criteria:**
  - [ ] All 50 `HookEvent` variants round-trip (`as_str`/`from_str`), `requires_v071_host()` gates both Wave 1 & Wave 2 declarations (`manifest_schema: 4` + `min_host_version >= "0.7.1"`), `plugin_can_{read,write}_term_field_for_owner` enforce taxonomy permissions and public-exposure exclusions, and `theme/enqueue.rs` stays `<= 590` LOC.
  - [ ] `FilterPublicEdge`, `FilterSeoSitemap`, `FilterMediaBeforeUpload`, and `FilterTaxonomyPrepareSave` enforce exact read-only/HTTP allowlists across all 7 helpers in `wave1_policy.rs` (`max_host_calls`, `kv_list_max_limit`, `http_call_cap`, `check_http_request_mode`, `check_read_policy_mode`, `argon2_allowed`, `is_wave1_readonly_mode`) plus `policy.rs` and `customer_ops.rs`, and return `skips_db_execution_logs() == true`.
  - [ ] `bootstrap_js.rs` includes all 7 Wave 2 filters in `_CORE_FILTERS`, `wave2_queries.rs` + `content_hooks.rs` enforce `media_read`/`taxonomy_read`/private-taxonomy exclusions, and `python3 cms/scripts/run-tests.py --check` passes.
- **Rollback:** Revert Slice S01 commit on `feat/extensibility-hooks-wave2`.

### Slice S02: Domain 4 — `Wave2Caches`, Trash/Restore Hooks, Content Render HTML & Nav Menu Filters

- **Goal:** Add `RichTextNonceTable::replace_sanitized` and `cache_wave2.rs` inside `ExtensionRenderCache`, emit `content/after_{trash,restore}` across Admin/API v1/MCP, implement `dispatch_wave2_content_nav.rs`, wire `filter:content/render_html` pre-nonce with post-transform sanitization, and wire `filter:nav/menu_items` + `recompute_menu_active_flags` across public, Builder, `od_menu`, commerce, and extension surfaces.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs`
  - `cms/crates/opendash-engine/src/lib.rs`
  - `cms/crates/opendash-engine/src/cache_wave2.rs`
  - `cms/crates/opendash-engine/src/cache.rs`
  - `cms/crates/opendash-engine/src/hooks/types/mod.rs`
  - `cms/crates/opendash-engine/src/hooks/types/definitions.rs`
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_wave2_content_nav.rs`
  - `cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs`
  - `cms/crates/opendash-engine/src/storage/template_queries/bridge.rs`
  - `cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs`
  - `cms/crates/opendash-engine/src/storage/public_content/entry_builder_body.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/public_render.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/root_render.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/resolve_2axis/render_public_builder.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/commerce_shop_template.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/entries.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_content.rs`
  - `cms/crates/opendash-server/src/routes/public_content/types.rs`
  - `cms/crates/opendash-server/src/routes/public_content/template_data.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/not_found_render.rs`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs`
  - `cms/crates/opendash-server/src/routes/public_content/search_render.rs`
  - `cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs`
  - `cms/crates/opendash-server/src/routes/public_content/index_home_render.rs`
  - `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs`
  - `cms/crates/opendash-server/src/routes/public_content/html_sitemap_chrome.rs`
  - `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_render.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_document.rs`
  - `cms/crates/opendash-server/src/routes/commerce/storefront_taxonomy.rs`
  - `cms/crates/opendash-server/src/routes/commerce/shop_builder_render.rs`
  - `cms/crates/opendash-server/src/routes/extensions/types.rs`
  - `cms/crates/opendash-server/src/routes/extensions/mod.rs`
  - `cms/crates/opendash-server/src/routes/extensions/handlers.rs`
  - `cms/crates/opendash-server/src/routes/extensions/response_fmt.rs`
  - `cms/crates/opendash-server/src/routes/extensions/root_fallback.rs`
  - `cms/crates/opendash-server/src/routes/extensions/api_handlers.rs`
  - `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs`
- **Acceptance Criteria:**
  - [ ] Draft and published Trash/Restore operations across Admin routes, API v1, and MCP emit `content/after_trash` and `content/after_restore` alongside existing publication events without breaking `writer_barrier.rs`.
  - [ ] `filter:content/render_html` keeps `allow_trusted_theme_markup = false` / `sanitize_richtext_with_limits` on modified HTML, keeps Builder `richtext_nonces` (`OD_RT_*`) unexpanded for `core/embed` safety, rejects forged `OD_*` / `__OD_*` tokens, updates existing Classic nonce slots in place (`replace_sanitized` leaving `view.richtext_html["body"]` as HTML), discards plugin `authorized_styles` and reconstructs both `builder_body_fragment` and `fallback_html` with host `parts.authorized_styles`, and caches nonce-free outputs keyed by `origin_host` + `allow_unfiltered`.
  - [ ] `filter:nav/menu_items` validates labels/URLs/depth (`1..=8`)/total descendants (`<= 200`), caches sanitized trees per `(SiteCacheEpoch, origin_host, menu_key, locale, is_customer_logged_in)`, and filters public, Builder, `od_menu`, commerce, and extension layout surfaces while keeping `root_fallback.rs` at `595 / 600` LOC; `python3 cms/scripts/run-tests.py --check` passes.
- **Rollback:** Revert Slice S02 commit on `feat/extensibility-hooks-wave2`.

### Slice S03: Domain 5 — Media & Taxonomy Preflight Filters and Post-Commit Hooks

- **Goal:** Implement `dispatch_wave2_media_taxonomy.rs`, extract `upload_image_bytes_with_hooks`, enable atomic replace metadata overrides, and wire `filter:media/before_upload` + `media/after_{upload,delete}` and `filter:taxonomy/prepare_save` + `taxonomy/after_{save,delete}` across HTTP Admin, REST API v1, and MCP routes while bypassing internal plugin host-ops and bulk importers.
- **Dependencies:** `Slice S01`, `Slice S02` *(shares `hooks/types/mod.rs` submodule declarations).*
- **File Ownership:**
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_wave2_media_taxonomy.rs`
  - `cms/crates/opendash-engine/src/media/ingest.rs`
  - `cms/crates/opendash-engine/src/media/replace.rs`
  - `cms/crates/opendash-engine/src/storage/media/replace_jobs.rs`
  - `cms/crates/opendash-engine/src/storage/media/queries.rs`
  - `cms/crates/opendash-engine/src/storage/taxonomy/mod.rs`
  - `cms/crates/opendash-engine/src/storage/taxonomy/prepare_save.rs`
  - `cms/crates/opendash-server/src/routes/media/upload_and_read.rs`
  - `cms/crates/opendash-server/src/routes/media/replace.rs`
  - `cms/crates/opendash-server/src/routes/media/metadata.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/media.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`
  - `cms/crates/opendash-server/src/routes/taxonomy/terms.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/site_ops.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_site.rs`
- **Acceptance Criteria:**
  - [ ] `filter:media/before_upload` sends zero binary bytes, executes pre-`admit_mutation` after image/MP4 decoding, cleans up temp files on `422` rejection, preserves stored metadata on `deduplicated == true` while emitting `media/after_upload`, commits `media_replace` metadata atomically with `MutationLease`, and preserves `State(coordinator)` on `media_upload`.
  - [ ] `media/after_upload` and `media/after_delete` fire post-commit/post-finalization across all 5 upload/replace routes and single/bulk delete routes with `actor_user_id`.
  - [ ] `filter:taxonomy/prepare_save` runs pre-lease on `api_v1`/`mcp`, uses `prepare_taxonomy_save_preflight` (`storage/taxonomy/prepare_save.rs`) inspecting `merged_values` (`values` or `extensions`), enforces `editor_can_create_terms` (`403`) & `Editor` core-column immutability (`403`), fails closed (`422`/`503`) on errors/invalid output/unauthorized `values_patch` writes, preserves explicit client `schema_token` while supplying server-derived `schema_token` when client omitted it, switches `api_v1`/`mcp` `create` to `create_term_full`, and pairs with `taxonomy/after_{save,delete}`; `python3 cms/scripts/run-tests.py --check` passes.
- **Rollback:** Revert Slice S03 commit on `feat/extensibility-hooks-wave2`.

### Slice S04: Domain 6B — `robots.txt`, Chunked Sitemap Materialization & Fallback 404 Redirects

- **Goal:** Implement `dispatch_wave2_seo_edge.rs`, integrate chunked `filter:seo/sitemap_entries` materialization into `sitemap_index_worker`, wire RFC 9309 `filter:seo/robots_txt` into `routes/sitemap.rs`, add leased `request_sitemap_rebuild` triggers on settings/theme-file edits, extend `manual_public_redirect` (`301`/`302`/`307`/`308`), and extract `routes/not_found_filter.rs` for `filter:public/not_found`.
- **Dependencies:** `Slice S02` *(reuses `Wave2Caches` & `hooks/types/mod.rs`).*
- **File Ownership:**
  - `cms/crates/opendash-engine/src/hooks/types/dispatch_wave2_seo_edge.rs`
  - `cms/crates/opendash-engine/src/storage/seo/sitemap_index_worker.rs`
  - `cms/crates/opendash-engine/src/storage/seo/mod.rs`
  - `cms/crates/opendash-engine/src/seo_sitemap_worker.rs`
  - `cms/crates/opendash-engine/src/dev_mode/watcher.rs`
  - `cms/crates/opendash-server/src/cli_main.rs`
  - `cms/crates/opendash-server/src/routes/sitemap.rs`
  - `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs`
  - `cms/crates/opendash-server/src/routes/api_v1/plugin_ops.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_plugin_ops.rs`
  - `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs`
  - `cms/crates/opendash-server/src/routes/themes/file_editor_helpers.rs`
  - `cms/crates/opendash-server/src/routes/public_content/services.rs`
  - `cms/crates/opendash-server/src/routes/mod.rs`
  - `cms/crates/opendash-server/src/routes/not_found_filter.rs`
  - `cms/crates/opendash-server/src/routes/seo.rs`
- **Acceptance Criteria:**
  - [ ] `GET /robots.txt` skips plugins in Safe Mode or `!indexing_enabled`, enforces RFC 9309 `/admin`/`/builder`/`/api`/`/auth` protections across every `User-agent:` group plus canonical `Sitemap:` directives, and caches per `(SiteCacheEpoch, origin_host)`.
  - [ ] `sitemap_index_worker` cleans stale rows first, releases SQLite + `MutationLease` before running `filter:seo/sitemap_entries`, commits `<= 128` rows per `2s` chunk (`public_label`/`public_group` non-null, `<changefreq>`/`<priority>` pre-serialized in `PreparedIndexRow.fragment`) deduplicated against `sitemap_index_rows` and live `permalink_route_claims`, and receives leased rebuild triggers across plugin/theme settings/file routes.
  - [ ] `routes/not_found_filter.rs` keeps `routes/seo.rs <= 555` LOC, intercepts all 4 non-root 404 exits, enforces `301`/`302`/`307`/`308` (`manual_public_redirect`), `https://`/relative-only targets, decoded `is_reserved_system_root`, self-redirect rejection, and full-query `NotFoundCacheKey`; `python3 cms/scripts/run-tests.py --check` passes.
- **Rollback:** Revert Slice S04 commit on `feat/extensibility-hooks-wave2`.

### Slice S05: Rust & JS SDK Parity, `PLUGIN_ABI.md` & Wave 2 Integration Suites

- **Goal:** Create `opendash-plugin-sdk/src/wave2_hooks.rs`, update `opendash.d.ts` + `@opendash/sdk` parity, document Section 8 in `PLUGIN_ABI.md`, and build Rust integration tests covering all 13 Wave 2 hooks/filters and invariants.
- **Dependencies:** `Slice S03`, `Slice S04`.
- **File Ownership:**
  - `cms/crates/opendash-plugin-sdk/src/wave2_hooks.rs`
  - `cms/crates/opendash-plugin-sdk/src/lib.rs`
  - `cms/sdk/js/opendash.d.ts`
  - `cms/packages/opendash-sdk/index.d.ts`
  - `docs/contracts/PLUGIN_ABI.md`
  - `cms/crates/opendash-engine/src/plugin/tests/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/mod.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/content_nav_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/media_taxonomy_tests.rs`
  - `cms/crates/opendash-engine/src/plugin/tests/wave2_hooks/seo_edge_tests.rs`
- **Acceptance Criteria:**
  - [ ] `wave2_hooks.rs`, `cms/sdk/js/opendash.d.ts`, and `cms/packages/opendash-sdk/index.d.ts` expose matching wire names/types and pass `node cms/packages/opendash-sdk/test.mjs` (`4/4`).
  - [ ] `docs/contracts/PLUGIN_ABI.md` Section 8 documents all 13 hooks/filters, 4 execution modes, and security/cache invariants; `check-plans.py` and `check_public_docs.py` pass.
  - [ ] `wave2_hooks` Rust integration tests verify `content/after_{trash,restore}` (HTTP, API v1, MCP), `filter:content/render_html` (XSS stripping, nonce preservation, caching), `filter:nav/menu_items` (customer isolation, path active recomputation, Builder/`od_menu`/commerce/extension parity), `filter:media/before_upload` (metadata-only `422` cleanup, deduplicated, atomic replace), `filter:taxonomy/prepare_save` (`Editor` RBAC, fail-closed `422`, server `schema_token`), `filter:seo/robots_txt` (RFC 9309), `sitemap_index_worker` chunked `filter:seo/sitemap_entries` + HTML sitemap safety, and `filter:public/not_found` (`307`/`308`, `/%61dmin`, `?p=` query cache).
  - [ ] Full Tier 1 (`check-tier1-fast.py`, `run-tests.py --changed`, `git diff --check`) passes.
- **Rollback:** Revert Slice S05 commit on `feat/extensibility-hooks-wave2`.

---

### Verification Plan

| Stage | Verification Commands | Required Pass Criteria |
| --- | --- | --- |
| Intermediate Slices (`S01..S04`) | `python3 cms/scripts/run-tests.py --check` | Zero compilation errors across workspace crates; no full builds or tests run mid-feature. |
| Final Feature Gate (`S05`) | `python3 cms/scripts/check-tier1-fast.py` ; `python3 cms/scripts/run-tests.py --changed` ; `git diff --check` | All 19 CI gates (including `check-standards.py` LOC limits, `check-plans.py`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `sdk-package-parity` `4/4`), `opendash-core`, `opendash-plugin-sdk`, `wave2_hooks` integration tests, `writer_barrier`, and affected `opendash-engine`/`opendash-server` tests pass. |
| Targeted Smoke Verification | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib wave2_hooks` ; `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops writer_barrier` | All Wave 2 integration cases and M8 writer admission invariants pass on macOS. |
