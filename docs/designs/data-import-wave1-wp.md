# Core Data Import Pipeline & WordPress WXR Migration (Wave 1)

- **Document ID:** data-import-wave1-wp
- **Date:** 2026-12-25
- **Author:** Orion
- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approval in session chat ("duyệt.", 2026-12-25)
- **Reserved Migration:** 0003_data_import_pipeline.sql
- **Scope:** Core, Migrations, Engine, Server, Admin, Contracts, L10n
- **Goldfish Review:** Round 1 & Round 2 (`egm-structural`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) · 2026-12-25 · baseline `98ae064a` · Approved (0 Blockers, 0 Majors remaining); resolved canonical `/media/{id}/file` RichText `<img>` storage & pin refs, two-step `'draft' -> 'published'` trigger compliance, flat `page` (`hierarchical: false`, no `Excerpt`) handling + `301` redirect preservation, auth-first raw-`Body` XML streaming (`DefaultBodyLimit::disable()`, `app.rs` 1-line `.merge(...)`, `check-standards.py` + `run-tests.py`), SSRF/redirect/`.no_proxy()`/`BindMode::Loopback` hardening + CDN format sniffing, Wave-2-ready `0003` FKs & hashed `source_external_id`, per-chunk `sync_claims_in_tx`, tombstone-free rollback + `delete_locale` active-job guard, full DTO & `error_codes.json` tables, flat Style A UI, and 1:1 Target/Slice file symmetry.

---

## Overview

OpenDash CMS v0.7.1 ships native blueprint and CSV primitives (`SiteBlueprintV1`, native OpenDash Product CSV, and Manual Redirects CSV) alongside calendar media storage (`/uploads/YYYY/MM/...`), internal RichText media references (`/media/{id}/file`), and DNS-pinned SSRF egress guards. Site owners migrating existing editorial blogs or corporate websites from WordPress still lack a cohesive importer that ingests WordPress XML exports (`WXR`), downloads legacy media safely, rewrites inline images to OpenDash canonical media links, preserves categories/tags and page metadata, creates automatic `301` redirects when permalink structures change, and avoids duplicates across re-runs.

This Wave 1 specification introduces:
1. **A source-agnostic Core Data Import Pipeline** (`0003_data_import_pipeline.sql` + `storage::data_import` + cooperative background worker + Admin UI under `Site Tools → Utilities → Data import`, `#/tools/import`), explicitly structured so Wave 2 importers (WooCommerce CSV, Shopee Seller Center `.xlsx`/`.csv`, and Universal CSV Column Mapper) reuse the same job state machine, idempotency ledger, media sideloader, and rollback mechanism.
2. **The WordPress WXR (`1.0`–`1.2`) Importer** built in pure Rust inside `opendash-core::import` with zero new Cargo or npm dependencies.

---

## The Problem

### Codebase Audit Findings on `main` (`98ae064a`)

| Capability | Existing Implementation in `cms/` | Constraint / Gap for Wave 1 Import |
| --- | --- | --- |
| Background operations | `operation_jobs` in [`0001_v1_baseline.sql`](../../cms/migrations/0001_v1_baseline.sql) (`CHECK (kind IN ('backup', 'restore', 'reconcile', 'purge', 'media_delete', 'media_regenerate', 'search_reindex'))`) and `SiteCoordinator::begin_maintenance` in [`operations.rs`](../../cms/crates/opendash-engine/src/operations.rs). | `operation_jobs.kind` is schema-locked to maintenance tasks, and `begin_maintenance()` freezes public/admin writes (`503`). Imports must run asynchronously outside maintenance drain using short per-chunk `coordinator.admit_mutation()` leases. |
| RichText inline images & pinning | [`richtext/media.rs`](../../cms/crates/opendash-core/src/richtext/media.rs) (`sanitize_image`, `extract_richtext_media_ids_with_limits`), [`field_hydrate/media_and_links.rs`](../../cms/crates/opendash-engine/src/field_hydrate/media_and_links.rs) (`render_richtext_media`), [`field_media_refs.rs`](../../cms/crates/opendash-engine/src/storage/entries/body_and_refs/field_media_refs.rs), [`media_delivery.rs`](../../cms/crates/opendash-server/src/routes/public_content/media_delivery.rs). | Stored RichText `<img>` elements MUST use canonical `/media/{64-hex-id}/file` with `data-od-media-id="{id}"`; `sanitize_image` strips any other `<img src>` (e.g., raw `/uploads/...`), `collect_pins_in_tx` skips assets without `entry_builder_media_refs`, and `/uploads/...` returns `404` when unreferenced. `render_richtext_media` automatically projects `/media/{id}/file` to readable `/uploads/YYYY/MM/...` (or preview endpoints) at render time. |
| Core entry triggers & CPT rules | `content_entries_core_insert_draft` trigger in [`0001_v1_baseline.sql`](../../cms/migrations/0001_v1_baseline.sql), [`ContentTypeSettings::builtin_page`](../../cms/crates/opendash-core/src/content/editor_projection/types.rs), [`hierarchy.rs`](../../cms/crates/opendash-engine/src/storage/entries/hierarchy.rs), [`forbid_generic_pattern_write.rs`](../../cms/crates/opendash-engine/src/storage/entries/body_and_refs/forbid_generic_pattern_write.rs), [`sync_terms.rs`](../../cms/crates/opendash-engine/src/storage/entries/sync_terms.rs). | `post`/`page` rows must insert as `'draft'` first before upgrading to `'published'` in the same transaction. Built-in `page` has `hierarchical = false` and no `Excerpt` support, while `post.excerpt` enforces `<= 2,000` chars. |
| Media sideload & SSRF guard | `find_active_image_by_sha256` in [`state_and_counts.rs`](../../cms/crates/opendash-engine/src/storage/hub/state_and_counts.rs), `upload_image_bytes_for_host` in [`media/ingest.rs`](../../cms/crates/opendash-engine/src/media/ingest.rs), and `PinnedDnsResolver` + egress checks in [`plugin/egress.rs`](../../cms/crates/opendash-engine/src/plugin/egress.rs). | Existing sideload helper [`cloud_import.rs`](../../cms/crates/opendash-engine/src/hub/cloud_import.rs) is internal to Hub ZIP import and lacks bounded streaming HTTP fetching with redirect DNS re-pinning, `.no_proxy()`, per-job URL caching, or `503` maintenance backoff. |
| Upload parsing, CSRF & LOC ratchets | Raw-stream `upload_restore_archive` ([`routes/operations/mod.rs`](../../cms/crates/opendash-server/src/routes/operations/mod.rs)), [`check-standards.py`](../../cms/scripts/check-standards.py), [`loc-baseline.json`](../../cms/scripts/loc-baseline.json). | Axum `multipart` feature is not enabled in [`cms/Cargo.toml`](../../cms/Cargo.toml), `AdmittedMutation` extractor runs before auth/CSRF checks, and `app.rs` (`868 / 873` LOC cap) permits only a 1-line sub-router merge checked by `check-standards.py`. |

### Why Wave 1 Comes First

Shipping the shared `0003` job tables, SSRF-hardened sideloader, idempotency ledger, and `#/tools/import` workspace in Wave 1 avoids duplicating upload staging, progress tracking, deduplication, and batch rollback when adding WooCommerce and Shopee catalog importers in Wave 2.

---

## Goals

1. **Additive, Wave-2-Ready Schema (`0003_data_import_pipeline.sql`):** Add `data_import_jobs` and `data_import_source_map` cleanly (`~7` new schema objects added to `402` current objects, safely below `MAX_SCHEMA_OBJECTS = 1024`), including optional Wave 2 `target_variant_id` and `target_discount_id` columns so Wave 2 needs zero `data_import_source_map` table rebuilds.
2. **Bounded, Zero-Dependency WXR Parser (`opendash-core::import`):** Stream-parse WXR `1.0`–`1.2` XML files from staged disk up to `64 MiB` (`<= 10,000` items, `<= 5,000` terms, nesting depth `<= 64`, rejecting `<!ENTITY` / DTD declarations), decode UTF-8 BOM, XML comments, CDATA, numeric/named XML entities, and legacy control chars safely, and normalize Vietnamese diacritics + `%XX` UTF-8 slugs into valid `[a-z][a-z0-9-]{0,63}` segments.
3. **Fidelity-Preserving WordPress Content, Taxonomy & SEO Mapping:**
   - Import `<wp:category>` (two-pass parent linking up to `MAX_CATEGORY_DEPTH = 8`) and `<wp:tag>` terms (`taxonomy_terms.name` clamped `1..=120` chars) for `target_locale`.
   - Import `post` and `page` items using the two-step `'draft' -> 'published'` transaction pattern, preserving `published_at` when `preserve_publish_dates = true`, respecting taxonomy publish rules (`Single`, `required_on_publish`), writing clean HTML into `content_mode = 'editor'` (`values["body"]`), inspecting effective `ContentTypeSettings` (`excerpt` `<= 2,000` chars on `post`; omitting unsupported `excerpt` / non-hierarchical `parent_id` on flat `page` with informational warnings and `menu_order` preserved), stripping Gutenberg comments + optional shortcodes, and neutralizing all 11 `FORBIDDEN_INTERNAL_MARKERS` plus `<!-- od:` / `<!-- /od:` and NUL bytes.
   - Extract Yoast > RankMath > AIOSEO metadata (title `<= 120`, description `<= 320`, safe `http/https` canonical `<= 2048` with no fragment/userinfo, `noindex`, OG image by attachment ID or URL) into `entry_seo` + `seo_public_media_refs`.
4. **Canonical RichText Media Sideloading (`/media/{id}/file`) & Redirect Generation:**
   - Download `jpeg`/`png`/`webp` images outside `MutationLease` via hardened `PinnedDnsResolver` + `.no_proxy()`, rewrite inline `<img>` tags to canonical `<img src="/media/{id}/file" data-od-media-id="{id}" alt="...">` (plus matching wrapping attachment `<a href="/media/{id}/file">`), strip stale `srcset`/`sizes`/`data-attachment-id`/`data-*-file`, pin media refs cleanly, and auto-create loop-checked `301` redirects in `manual_redirects` whenever legacy WP paths differ from post-chunk OpenDash canonical paths (including flattened nested WP `/parent/child` page paths).
5. **Deterministic Re-Import Idempotency & Safe Batch Rollback:** Reuse deterministic `source_external_id` keys (`<= 255` bytes, SHA-256 hashed for media URLs and redirect paths), support `upsert` vs `skip`, guard active/parked locales against mid-job deletion, purge only `created_by_job_id` redirects -> entries (also removing rollback-generated `permalink_route_redirects`) -> terms leaves-first, and emit `activity_logs` audit events.
6. **Flat Style A v1.1 Admin UI (`#/tools/import`):** Deliver Upload & Preflight Analysis, Run Configuration, Live Progress Polling, Warning Inspector, and One-Click Rollback inside `Site Tools → Utilities → Data import`.

---

## Non-Goals

- **No Wave 2 Commerce Importers in Wave 1:** WooCommerce CSV (`product`/`product_variation`), Shopee Seller Center `.xlsx`/`.csv`, and Universal CSV Column Mapper are deferred to Wave 2 (`data-import-wave2-commerce`). Preflight reports counts of ignored post types (such as `product`, `shop_order`) with a clear notice.
- **No Built-in `page` Data-Model Mutation:** OpenDash keeps built-in `page` flat (`hierarchical: false`, no `excerpt`); legacy nested WP page URLs stay intact via automatic `301` redirects rather than altering core `builtin_page()` settings.
- **No Live WP REST Crawling, Comments, Users/Passwords, Navigation Menus, or Arbitrary WP CPTs:** Comments, `phpass`/bcrypt user passwords (imported entries assign `author_user_id` to the importing Admin), `nav_menu_item`, and undeclared third-party CPTs/ACF schemas are excluded.
- **No Lossy Gutenberg-to-Studio AST Conversion:** Content stores cleanly in `content_mode = 'editor'` RichText HTML; authors can switch individual pages to Studio afterward.
- **No New Cargo or npm Crates:** Zero changes to [`cms/Cargo.toml`](../../cms/Cargo.toml) or [`cms/admin/package.json`](../../cms/admin/package.json).

---

## Open Questions

None. All design, schema, security, and UI decisions are resolved below.

---

## Critical User Journeys (CUJs)

### CUJ-1: Preflight Analysis & Full WordPress WXR Import
- **Given** an Admin on `Site Tools → Utilities → Data import` (`#/tools/import`) selecting a `wordpress-export.xml` (`<= 64 MiB`) and an active `target_locale`.
- **When** the Admin clicks **Upload & Analyze**, OpenDash authenticates Admin + CSRF before streaming the raw XML payload (`<= 64 MiB`) directly to `runtime/staging/imports/{job_id}.xml`, stream-parses it in `spawn_blocking`, checks enabled locales / `data_import_source_map` / slug collisions, stores a `staged` row, and displays preflight counts, ignored types, sample items, and warnings.
- **When** the Admin chooses options and clicks **Start Import**, OpenDash acquires a short post-auth lease, transitions `staged -> queued`, wakes the background worker, and returns `202 Accepted`.
- **Then** the UI polls live progress (`terms` -> `entries` -> `finalizing`), public pages immediately resolve live permalink claims and serve responsive `/uploads/YYYY/MM/...` images hydrated from canonical `/media/{id}/file` references, Yoast/RankMath/AIOSEO metadata populates `<head>`, legacy `/...` paths issue `301` redirects, and the job ends `succeeded`.

### CUJ-2: Idempotent Re-Import (`Skip` vs `Upsert`)
- **Given** an already-imported WP site scope whose updated WXR file re-includes existing posts alongside newly published posts.
- **When** the Admin imports the new XML using the same normalized `source_scope` and `target_locale`:
  - `skip` skips existing mapped entries (`entries_skipped += 1`), adopts existing mapped terms so new posts still receive category/tag links, reuses mapped/SHA-256 media, and inserts only new posts and redirects.
  - `upsert` updates mapped active entries in place (preserving original `created_by_job_id`, original `author_user_id`, and non-core custom field keys in `values_json`, capturing a baseline if absent + `RevisionSource::Import` + clearing `entry_autosaves`, and updating `last_job_id`).

### CUJ-3: Partial Media Failure, SSRF Blocking & Cooperative Maintenance Pause
- **Given** a WXR post with one valid WP-host image, one unsupported `.svg` or `404` URL, and one SSRF target (`http://127.0.0.1/admin.png`), or an Admin starting a Backup mid-import.
- **When** `sideload_external_images = false` (default), images on the source WP domain/subdomains/`*.wp.com`/declared `<wp:attachment_url>` hosts download with `.no_proxy()`, `PinnedDnsResolver`, and 3-hop DNS re-pinning; private/loopback targets emit `media_ssrf_blocked`, and `404`/oversize/unsupported formats (`.svg`, `.gif`, `.avif`, corrupt images) emit `media_sideload_failed`.
- **Then** entry creation still succeeds (`warnings` logs each skipped image): when `resolve_caller_unfiltered_html_in_conn` is `true`, un-sideloaded `http(s)` `<img>` tags remain intact; when `false` (`UnfilteredHtmlPolicy::None`), `sanitize_richtext` strips external `<img>` tags by policy and notes this in the warning. If Backup/maintenance activates (`coordinator.is_maintenance_active()` or `upload_image_bytes_for_host` returns `503`), the sideloader and worker pause cleanly (`1s` poll) without dropping the image or failing the job.

### CUJ-4: One-Click Safe Rollback of Job-Created Items
- **Given** a terminal (`succeeded`, `cancelled`, `failed`, or `interrupted`) job with newly created items (`created_by_job_id = job.id`).
- **When** the Admin clicks **Rollback Created Items** and confirms in the Style A `ModalDialog`.
- **Then** short per-batch transactions delete created `manual_redirects`, delete created `content_entries` (also purging rollback-induced `permalink_route_redirects` / `entry_redirects` while skipping with warning any page in `site_reading_settings`, `site_menu_items`, `content_entries.parent_id` from outside the job, or entries subsequently modified by a newer job `last_job_id != created_by_job_id`), delete created `taxonomy_terms` topologically leaves-first (skipping any term referenced in `entry_terms`, `site_menu_items`, `taxonomy_definitions.settings.default_term_id`, or surviving children), run `permalinks::sync_claims_in_tx` + `SiteCacheEpoch::bump()`, record an `activity_logs` receipt, mark the job `rolled_back`, and report `media_retained_count` cleanly.

---

## Technical Plan (Architecture)

### Pipeline State Machine & Execution Flow

```mermaid
flowchart LR
    Upload["POST /imports/wxr/preflight (Auth+CSRF+Quota -> Stream Raw XML <= 64 MiB)"] --> Stage["Save runtime/staging/imports/{job_id}.xml + Stream-Parse in spawn_blocking -> state='staged'"]
    Stage -->|"POST /imports/{id}/start (CAS)"| Queued["state='queued' + Notify DataImportWakeup"]
    Queued --> Worker["Background Import Worker (short per-chunk MutationLease)"]
    Worker -->|"Outside lease: PinnedDnsResolver + .no_proxy()"| Sideload["SHA-256 dedup / calendar uploads + yield on 503"]
    Sideload -->|"Short BEGIN IMMEDIATE chunk"| Commit["Terms -> Draft-then-Publish Entries -> SEO -> FTS5 -> Revisions -> sync_claims -> 301s -> source_map"]
    Commit -->|"Next chunk / pause on maintenance"| Worker
    Commit -->|"Finished + cache bump + activity log"| Done["state='succeeded' (unlink staged XML)"]
    Stage -->|"POST /cancel"| Cancelled["state='cancelled' (unlink staged XML)"]
    Worker -->|"Cancel / Safe Mode / Actor Demoted / Fatal"| Terminal["state='cancelled' | 'failed' | 'interrupted'"]
    Done -->|"POST /imports/{id}/rollback"| RolledBack["Delete created_by_job_id redirects -> entries (+tombstones) -> leaf-first terms -> state='rolled_back'"]
    Terminal -->|"POST /imports/{id}/rollback"| RolledBack
```

### Database Schema & Lifecycle Integration (`cms/migrations/0003_data_import_pipeline.sql`)

All SQLite DDL stays additive in `cms/migrations/0003_data_import_pipeline.sql`, leaving `0001_v1_baseline.sql` and `0002_commerce_wave3_wishlist_flash_sales.sql` untouched (`402 -> ~409` non-internal objects, well within `MAX_SCHEMA_OBJECTS = 1024`).

```sql
CREATE TABLE data_import_jobs (
    id TEXT PRIMARY KEY CHECK (length(id) = 64),
    source_kind TEXT NOT NULL CHECK (
        length(source_kind) BETWEEN 1 AND 64
        AND source_kind GLOB '[a-z][a-z0-9_]*'
    ),
    source_scope TEXT NOT NULL CHECK (length(source_scope) BETWEEN 1 AND 255),
    target_locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE CASCADE,
    actor_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    state TEXT NOT NULL CHECK (state IN (
        'staged', 'queued', 'running', 'succeeded', 'failed', 'cancelled', 'interrupted', 'rolled_back'
    )),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    original_filename TEXT NOT NULL DEFAULT '',
    file_sha256 TEXT NOT NULL DEFAULT '',
    file_bytes INTEGER NOT NULL DEFAULT 0 CHECK (file_bytes >= 0),
    staged_rel_path TEXT,
    options_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(options_json) AND json_type(options_json) = 'object'),
    preflight_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(preflight_json) AND json_type(preflight_json) = 'object'),
    progress_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(progress_json) AND json_type(progress_json) = 'object'),
    summary_json TEXT,
    warnings_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(warnings_json) AND json_type(warnings_json) = 'array'),
    cancel_requested INTEGER NOT NULL DEFAULT 0 CHECK (cancel_requested IN (0, 1)),
    error_code TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    started_at TEXT,
    finished_at TEXT,
    rolled_back_at TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX idx_data_import_jobs_single_active
    ON data_import_jobs ((1))
    WHERE state IN ('queued', 'running');

CREATE INDEX idx_data_import_jobs_state_created
    ON data_import_jobs (state, created_at DESC, id DESC);

CREATE TABLE data_import_source_map (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_kind TEXT NOT NULL CHECK (
        length(source_kind) BETWEEN 1 AND 64
        AND source_kind GLOB '[a-z][a-z0-9_]*'
    ),
    source_scope TEXT NOT NULL CHECK (length(source_scope) BETWEEN 1 AND 255),
    target_locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE CASCADE,
    source_entity_kind TEXT NOT NULL CHECK (
        source_entity_kind IN ('term', 'entry', 'media', 'redirect', 'commerce_variant', 'commerce_discount')
    ),
    source_external_id TEXT NOT NULL CHECK (length(source_external_id) BETWEEN 1 AND 255),
    target_entry_id INTEGER REFERENCES content_entries(id) ON DELETE CASCADE,
    target_term_id INTEGER REFERENCES taxonomy_terms(id) ON DELETE CASCADE,
    target_media_id TEXT REFERENCES media_assets(id) ON DELETE CASCADE,
    target_redirect_id INTEGER REFERENCES manual_redirects(id) ON DELETE CASCADE,
    target_variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE CASCADE,
    target_discount_id INTEGER REFERENCES commerce_discounts(id) ON DELETE CASCADE,
    created_by_job_id TEXT REFERENCES data_import_jobs(id) ON DELETE SET NULL,
    last_job_id TEXT REFERENCES data_import_jobs(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (source_kind, source_scope, target_locale, source_entity_kind, source_external_id),
    CHECK (
        (CASE WHEN target_entry_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_term_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_media_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_redirect_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_variant_id IS NOT NULL THEN 1 ELSE 0 END)
        + (CASE WHEN target_discount_id IS NOT NULL THEN 1 ELSE 0 END)
        = 1
    )
);

CREATE INDEX idx_data_import_source_map_created_job
    ON data_import_source_map (created_by_job_id, source_entity_kind)
    WHERE created_by_job_id IS NOT NULL;

CREATE INDEX idx_data_import_source_map_entry
    ON data_import_source_map (target_entry_id)
    WHERE target_entry_id IS NOT NULL;
```

**Bounded Keys & Lifecycle Rules:**
1. **`source_external_id` Key Format (`1..=255` bytes):**
   - `term`: `<taxonomy>:<wp_term_id>` (or `<taxonomy>:slug:<normalized_slug>` when inline fallback lacks numeric ID).
   - `entry`: `<type_key>:<wp_post_id>`.
   - `media`: `url_sha256:<64-hex-sha256-of-canonical-url>`.
   - `redirect`: `path_sha256:<64-hex-sha256-of-normalized-source-path>`.
2. **`source_scope` Resolution & Determinism:** Derived from WXR `<wp:base_site_url>` (else `<channel><link>`) by normalizing scheme-less `host[:port][/trimmed_subpath]` lowercase; if exceeding `255` bytes, compacted to `<host>#<sha256_16>`. When XML lacks both tags and the request omits `?source_scope=`, preflight fails cleanly (`422 import.source_scope_required`) rather than keying off `file_sha256`, guaranteeing repeatable `CUJ-2` re-imports. Both `target_locale` and `source_scope` are locked at preflight and immutable during `/start`.
3. **Locale Deletion Protection (`storage/settings/locales/{orphans,mutations}.rs`):** `count_locale_data_in_conn` includes active non-terminal `data_import_jobs` (`staged`, `queued`, `running`) for that locale in `counts.total`, and `delete_locale` rejects deleting any locale with active non-terminal import jobs (`409` conflict) so empty secondary locales cannot be hard-deleted mid-import via `ON DELETE CASCADE`.
4. **Restore & Startup Hygiene:** `storage/restore.rs:validate_and_rebase_copy` (executing *after* `compiled_migrator().run()` upgrades pre-`0003` snapshots) deletes `staged` rows, marks `queued`/`running` rows `interrupted`, and sets `staged_rel_path = NULL` across all rows. `cli_main.rs` marks leftover `queued`/`running` rows `interrupted`, deletes stale `staged` rows older than `24` hours, and sweeps unreferenced files from `runtime/staging/imports/`. Terminal receipt retention keeps up to `100` rows ordered by `COALESCE(finished_at, created_at) DESC, id DESC`, preserving `data_import_source_map` rows via `ON DELETE SET NULL`.

### Pure-Rust WXR Parser & Domain Logic (`cms/crates/opendash-core/src/import/`)

Pure Rust (`serde`, `serde_json`, `url` only; zero I/O, zero `jiff`), organized into compact modules (`<= 450` LOC each):

| Module (`opendash-core/src/import/`) | Responsibility & Invariants |
| --- | --- |
| `mod.rs` & `types.rs` | Defines `ImportSourceKind`, `ImportConflictMode` (`upsert`, `skip`), `WxrRunOptions`, `WxrPreflightReport`, `WxrPreflightSampleItem`, `ImportProgressSnapshot`, `ImportExecutionSummary`, `ImportRollbackSummary`, `ImportWarningItem`, `WxrParsedExport`, `WxrTermRecord`, `WxrAttachmentRecord`, `WxrEntryRecord`, `WxrSeoFields`, and bounded constants (`MAX_WXR_BYTES = 64 MiB`, `MAX_WXR_ITEMS = 10_000`, `MAX_WXR_TERMS = 5_000`, `MAX_WXR_DEPTH = 64`, `MAX_IMPORT_WARNINGS_STORED = 200`). |
| `slug.rs` | Percent-decodes UTF-8 `%XX`, folds Vietnamese/Latin diacritics (`đ/Đ -> d`), sanitizes to lowercase `[a-z0-9-]`, prefixes non-alpha starts (`p-` for entries, `t-` for terms) so every slug satisfies `valid_kebab_segment_with_limit(..., 64)`, implements `fit_slug_with_suffix(base, n, 64)`, clamps entry titles (`1..=200`, `"Untitled (#<id>)"` fallback), entry excerpts (`<= 2,000` chars), and term names (`1..=120`, `"Term (#<id>)"` fallback). |
| `wxr.rs` | Streaming `BufRead` state-machine XML parser accepting `u8` stream up to `64 MiB`: strips optional UTF-8 BOM (`\u{FEFF}`), parses `<?xml ...?>`, skips XML comments (`<!-- ... -->`) outside `<content:encoded>`, rejects any `<!ENTITY` / DTD declarations (`WxrParseError::EntityForbidden`), strips invalid XML control chars (`0x00`–`0x08`, `0x0B`, `0x0C`, `0x0E`–`0x1F`), decodes `<![CDATA[...]]>` and numeric/named XML entities safely, filters `<wp:term>` strictly to `category`/`post_tag`, parses valid `YYYY-MM-DD HH:MM:SS` GMT strings into RFC3339 `...Z` (leaving invalid/zero dates `None` for timezone-aware `jiff` fallback in `opendash-engine`), and tracks ignored `<wp:post_type>` counts. |
| `seo_meta.rs` | Precedence `Yoast > RankMath > AIOSEO`; resolves `%%title%%` / `%title%` and strips unresolved tokens; resolves OG image numeric attachment ID before URL fallback; clamps SEO title (`<= 120` chars) and description (`<= 320` chars); validates canonical URLs (`http`/`https`, `<= 2,048` bytes, no `#fragment`, no userinfo, no control chars per [`seo.rs`](../../cms/crates/opendash-engine/src/seo.rs)). |
| `wxr_html.rs` | (1) Strips Gutenberg `<!-- wp:... -->` & `<!-- /wp:... -->` block comments; (2) converts/strips shortcodes when `strip_shortcodes = true`; (3) strips NUL bytes and neutralizes `<!-- od:`, `<!-- /od:`, and all `11` `FORBIDDEN_INTERNAL_MARKERS` ([`richtext/entities.rs`](../../cms/crates/opendash-core/src/richtext/entities.rs)) before validation; (4) extracts candidate image URLs from `<img src>` (with `data-src`/`data-lazy-src` fallback when `src` is a `data:` placeholder); (5) rewrites matched `<img ...>` tags to canonical `<img src="/media/{id}/file" data-od-media-id="{id}" alt="...">` (clamped `<= 300` chars, control chars stripped, omitting `srcset`, `sizes`, `width`, `height`, `data-attachment-id`, `data-*-file`), plus wrapping attachment `<a href="/media/{id}/file">`; (6) implements `extract_wp_path` stripping `base_site_url` subpath on matching host, stripping trailing `/`, rejecting `"/"`, `?query`, `#fragment`, unsafe `%XX`, and `RESERVED_SYSTEM_ROOTS`. |

**Deterministic Conflict & Collision Matrix (Zero Ambiguity):**

| Case | Scenario | `conflict_mode = skip` | `conflict_mode = upsert` |
| --- | --- | --- | --- |
| 1 | Existing `data_import_source_map` points to active non-trashed target | Skip entry (`entries_skipped += 1`). For terms, reuse mapped `term_id` so imported posts still link cleanly. | Update entry/term in place (`last_job_id = current`, `created_by_job_id` preserved). Entries in `content_mode = 'builder'` are skipped with warning `entry_in_builder_mode_skipped`; existing `author_user_id` and non-core custom field keys in `values_json` are preserved; calls `capture_baseline_if_missing_in_tx`, `clear_all_entry_autosaves_in_tx`, and `capture_import_revisions_in_conn`. |
| 2 | Existing `data_import_source_map` points to a Trashed entry (`trashed_at IS NOT NULL`) | Skip entry + warning `mapped_entry_in_trash_skipped`. | Skip entry + warning `mapped_entry_in_trash_skipped` (never resurrect or mutate trashed items automatically). |
| 3 | Unmapped item matches an active `(kind, locale, slug)` or `(content_type_key, locale, slug)` | For terms: adopt existing `term_id` into `source_map` with `created_by_job_id = NULL` so entries keep term links. For entries: skip + warning `entry_slug_conflict_skipped`. | For terms: adopt & update metadata keeping `created_by_job_id = NULL`. For entries: allocate deterministic `<slug>-2` suffix (`fit_slug_with_suffix`) + warning `entry_slug_suffixed` (never silently overwriting unrelated CMS entries). |
| 4 | Intra-WXR duplicate, Trashed slug collision, or reserved root/locale/archive/commerce route collision | Allocate deterministic `<slug>-2` suffix + warning for new items (`term` / `entry`). | Same: allocate deterministic `<slug>-2` suffix + warning (`RESERVED_SYSTEM_ROOTS`, active locale codes, `/posts`, commerce paths). |

### Engine Storage, SSRF Sideloader & Cooperative Worker (`cms/crates/opendash-engine/`)

**Storage Layer (`cms/crates/opendash-engine/src/storage/data_import/` — 100% SQLite queries):**
- `mod.rs` & `jobs.rs`: `insert_staged_job` (enforcing `MAX_STAGED_IMPORT_JOBS = 5`, pruning stale `staged > 24h` first), `list_import_jobs` (`<= 50`), `get_import_job_detail`, `start_import_job_cas` (CAS on `expected_version`, re-checks `list_enabled_locales_in_conn`, handles `idx_data_import_jobs_single_active` -> `409 import.job_already_running`), `claim_next_queued_import_job`, `update_running_progress`, `finish_import_job` (clears `staged_rel_path` on `succeeded`/`cancelled`/`failed`, retains `<= 100` terminal rows), `request_cancel_import_job` (`staged` -> immediate `cancelled`; `queued`/`running` -> `cancel_requested = 1`), startup crash recovery (`interrupted`).
- `source_map.rs`: `load_scope_source_map`, `upsert_source_map_in_tx` (`ON CONFLICT DO UPDATE` preserving `created_by_job_id` while updating `last_job_id`), deterministic hashed keys for `media`/`redirect`.
- `wxr_preflight.rs`: Read-only analysis comparing parsed WXR items/terms against `list_enabled_locales_in_conn`, `data_import_source_map`, `taxonomy_terms`, and `content_entries` (`active` vs `trashed`).
- `wxr_write.rs`:
  - Verifies initiating `actor_user_id` still has active `Role::Admin` and `target_locale` passes `list_enabled_locales_in_conn` in every chunk (`25` entries / `100` terms).
  - Taxonomy write (`upsert_term_chunk_in_tx`): Pass 1 inserts/updates terms (`parent_id = NULL` on insert); Pass 2 resolves hierarchy enforcing `MAX_CATEGORY_DEPTH = 8` and cycle breaking (flattening excess depth to `NULL` with warning `term_depth_clamped`).
  - Entry write (`upsert_imported_entry_in_tx`): Inspects active `EffectiveContentSchema` & `ContentTypeSettings`: clamps `entry_terms` (`<= 32` `category`, `<= 64` `tag`, `<= 96` total), runs `enforce_taxonomy_publish_rules_in_tx` semantics cleanly (clamping `Single` or downgrading missing `required_on_publish` to `'draft'` with warning), runs `resolve_caller_unfiltered_html_in_conn` (`&state.runtime_config.portable`, `state.recovery.is_safe_mode()`, `Role::Admin`) + `sanitize_disallowed_entry_values`, creates new `post`/`page` rows as `'draft'` first before `'published'` `UPDATE` (`published_at` preserved if requested) in the same `BEGIN IMMEDIATE` tx, handles `page.parent_id = NULL` (`page_hierarchy_flattened` warning when `<wp:post_parent> != 0`), omits `excerpt` on `page` (`page_excerpt_ignored` warning), links `entry_seo` + `sync_entry_seo_media_ref_in_tx`, calls `sync_entry_field_media_refs_in_conn`, `capture_import_revisions_in_conn`, and `sync_entry_search_index_in_conn`.
  - Per-chunk route & `301` redirect sync: Executes `permalinks::sync_claims_in_tx` at the end of every entry chunk BEFORE calling `canonical_entry_path_in_tx` and validating candidate `301` rules via a shared `pub(in crate::storage)` redirect-graph helper refactored from `storage::redirects::graph_and_import` (skipping self-redirects after normalization, active `find_live_claim_kinds_for_paths_in_conn` collisions, existing `manual_redirects` conflicts, loops/hop > `3`, and `MAX_MANUAL_REDIRECTS_TOTAL = 20_000` with warnings). Also invokes `sync_claims_in_tx` + `SiteCacheEpoch::global().bump()` cleanly if a job exits early (`cancelled` / `failed`) with already-committed entries.
- `rollback.rs`: Requires `require_admin_with_csrf` + `expected_version` CAS + `confirm = true` on terminal jobs; batches in short `BEGIN IMMEDIATE` per-step leases: (1) deletes created `manual_redirects`; (2) reads live `version` inside tx and deletes created `content_entries` (skipping with warning & setting `created_by_job_id = NULL` if referenced by `site_reading_settings`, `site_menu_items`, external child `content_entries.parent_id`, or modified by another import job `last_job_id != job_id`), purging generated `permalink_route_redirects` / `entry_redirects` / `seo_public_media_refs` / `entry_search_fts` so zero tombstone `301`s survive; (3) deletes created `taxonomy_terms` topologically leaves-first (skipping & detaching if referenced by `entry_terms`, `site_menu_items`, `taxonomy_definitions.settings.default_term_id`, or surviving child terms); (4) runs `permalinks::sync_claims_in_tx`, transitions job `rolled_back`, records `activity_logs` (`category = 'system'`, `action = 'data_import.rollback'`), bumps `SiteCacheEpoch`.

**Sideloader & Worker (`cms/crates/opendash-engine/src/data_import/`):**
- `sideload.rs`:
  - `sideload_external_images = false` (default) allows WP base host, subdomains, `*.wp.com`, and `<wp:attachment_url>` hosts declared in XML; `true` allows external CDN image hosts while keeping SSRF blocks active.
  - Outbound `reqwest::Client`: `.no_proxy()`, `redirect::Policy::none()`, `http`/`https` only, rejects userinfo (`user:pass@host`), fragments, and `is_forbidden_internal_path`, resolves DNS with `5s` timeout via `resolve_and_pin_addrs_async` + `PinnedDnsResolver`, re-pins DNS across max `3` redirect hops, enforces `10s` transfer timeout and `8 MiB` (`MAX_MEDIA_BYTES`) body cap, sniffs actual decoded raster bytes via `image::guess_format` so `declared_content_type` passed to `upload_image_bytes_for_host` matches the real format even when CDNs serve WebP under `image/jpeg` or `application/octet-stream` (`.svg`/`.gif`/`.avif` emit non-fatal warnings), caps per-job downloads (`2,000` fetches, `1 GiB` total) and trips a per-host circuit breaker after `5` consecutive timeouts.
  - `OPENDASH_IMPORT_ALLOW_LOOPBACK` is enabled **only** when `runtime_cfg.bind_mode == BindMode::Loopback && runtime_cfg.bind_addr.is_loopback()`.
  - Three-tier deduplication: in-memory job URL map -> `data_import_source_map` (`media`) -> `find_active_image_by_sha256` -> `upload_image_bytes_for_host`. If `upload_image_bytes_for_host` returns `503 ServiceUnavailable` during Backup/maintenance, pause until maintenance clears instead of counting a media failure.
- `worker.rs`: `DataImportWakeup` (`Arc<Notify>`) + `spawn_data_import_worker(state, wakeup, shutdown_rx)` started in `cli_main.rs`. Re-verifies staged file SHA-256 and `ensure_no_reparse_or_symlink` before starting; yields (`1s` backoff) cleanly on `coordinator.is_maintenance_active()` or `recovery.is_safe_mode()` between chunks; removes staged file upon `succeeded`/`cancelled`/`failed` transition.

### HTTP Contracts, Error Catalog & Router Safety (`cms/crates/opendash-server/` & `cms/l10n/`)

Mount `crate::routes::operations::data_import_router()` with a single `.merge(...)` line in `cms/crates/opendash-server/src/app.rs` (staying under the `873` LOC ratchet; route expressions inside `data_import_router()` use qualified `crate::routes::operations::data_import::<fn>` paths matching `routes/operations/blueprint.rs`) and register `routes/operations/data_import.rs` in `router_files` inside [`cms/scripts/check-standards.py`](../../cms/scripts/check-standards.py). All test/support `AppState { ... }` literals alongside `cli_main.rs` are updated cleanly when adding `data_import_wakeup`, and non-test `ApiError` strings match `cms/l10n/error_codes.json` so `check-i18n.mjs --strict` passes without exemption churn. Every handler authenticates `require_admin` / `require_admin_with_csrf` + `forbid_bearer_token` + Safe Mode check **before** acquiring a `MutationLease` or reading request body streams (`Cache-Control: no-store`).

| Method & Path | Payload / Query Schema | Success Response & Status |
| --- | --- | --- |
| `POST /api/admin/operations/imports/wxr/preflight` | Query: `target_locale` (required), `source_scope` (optional). Raw stream body (`application/xml`, `text/xml`, or `application/octet-stream`), `X-File-Name`, `DefaultBodyLimit::disable()`, `64 MiB` max stream, `120s` upload timeout, semaphore `2`. | `201 Created` `DataImportJobDetailDto` (`state = "staged"`) |
| `GET /api/admin/operations/imports` | Query: none | `200 OK` `{ active_job: DataImportJobListItemDto | null, recent_jobs: DataImportJobListItemDto[], default_locale: string, enabled_locales: [{ code, label, bcp47_tag, is_default }] }` |
| `GET /api/admin/operations/imports/{id}` | Path: `id` (64 hex) | `200 OK` `DataImportJobDetailDto` |
| `POST /api/admin/operations/imports/{id}/start` | JSON `{ expected_version: number, options: WxrRunOptions }` (`conflict_mode`, `sideload_media`, `sideload_external_images`, `generate_redirects`, `force_draft`, `strip_shortcodes`, `preserve_publish_dates`) | `202 Accepted` `DataImportJobDetailDto` (`state = "queued"`) |
| `POST /api/admin/operations/imports/{id}/cancel` | JSON `{ expected_version?: number }` | `200 OK` `DataImportJobDetailDto` |
| `POST /api/admin/operations/imports/{id}/rollback` | JSON `{ expected_version: number, confirm: boolean }` | `200 OK` `DataImportJobDetailDto` (`state = "rolled_back"`) |

**Core DTO Shapes (`DataImportJobDetailDto`):** `{ id, source_kind, source_scope, target_locale, version, state, original_filename, file_bytes, options, preflight: { site_title, base_site_url, resolved_source_scope, target_locale, counts: { posts, pages, categories, tags, attachments, seo_entries, existing_mapped_entries, unmapped_slug_collisions, trashed_slug_collisions }, ignored_post_types, sample_items, warnings, total_warnings }, progress: { phase, terms_done, terms_total, entries_done, entries_total, media_downloaded, media_reused, redirects_created, warnings_count }, summary: { terms_created, terms_reused, entries_created, entries_updated, entries_skipped, media_downloaded, media_reused, media_failed, redirects_created, warnings_count } | null, rollback_summary: { redirects_deleted, entries_deleted, entries_skipped_protected, terms_deleted, terms_skipped_referenced, media_retained_count, warnings_count } | null, warnings: [{ code, severity, external_id, message }], warnings_total, can_rollback, rollback_created_counts: { redirects, entries, terms, media }, error_code, error_message, error_message_display, created_at, started_at, finished_at, rolled_back_at }`.

**Error Catalog (`cms/l10n/error_codes.json` `"exact"` pairs matching raw `ApiError` strings):**

| Code ID | HTTP | VI Raw `ApiError` String | EN Translated String |
| --- | --- | --- | --- |
| `import.wxr_invalid_xml` | `422` | `"Tệp XML WordPress WXR không hợp lệ hoặc bị hỏng."` | `"The WordPress WXR XML file is invalid or malformed."` |
| `import.wxr_entity_forbidden` | `422` | `"Tệp XML chứa khai báo DTD hoặc ENTITY không được phép."` | `"The XML file contains forbidden DTD or ENTITY declarations."` |
| `import.wxr_quota_exceeded` | `422` | `"Tệp WXR vượt quá giới hạn mục hoặc dung lượng cho phép."` | `"The WXR export exceeds the maximum allowed item or size limit."` |
| `import.source_scope_required` | `422` | `"Tệp WXR thiếu URL nguồn; vui lòng nhập mã định danh nguồn."` | `"The WXR export is missing a source site URL; please provide a source scope identifier."` |
| `import.locale_unavailable` | `422` | `"Ngôn ngữ đích chưa được bật hoặc không hợp lệ."` | `"The selected target locale is disabled or unavailable."` |
| `import.staged_quota_exceeded` | `429` | `"Có quá nhiều tệp import đang chờ xử lý; hãy xóa bớt trước khi tải thêm."` | `"Too many staged import files are pending; discard one before uploading another."` |
| `import.job_already_running` | `409` | `"Đang có một tiến trình import khác hoạt động."` | `"Another data import job is currently running."` |
| `import.job_invalid_state` | `409` | `"Trạng thái tiến trình import không cho phép thực hiện thao tác này."` | `"The import job state does not allow this action."` |
| `import.staged_file_missing` | `409` | `"Tệp XML tạm đã bị xóa hoặc không còn nguyên vẹn; vui lòng tải lại."` | `"The staged XML file is missing or corrupted; please upload it again."` |
| `import.rollback_conflict` | `409` | `"Không thể hoàn tác tiến trình import đang chạy hoặc thiếu xác nhận."` | `"Cannot roll back an active import job or missing confirmation."` |

### Admin UI (`cms/admin/src/` — Strict Flat Style A v1.1)

- **Navigation & Command Palette:** `router.ts` already parses `#/tools/import` cleanly with zero changes. [`AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx) adds `{ label: __("Data import"), hash: '#/tools/import' }` under `Utilities` and `'import': __("Data import")` in `getAdminSubLabel`; [`AdminCommandPalette.tsx`](../../cms/admin/src/shell/AdminCommandPalette.tsx) automatically indexes all `visibleMenu` children without requiring code edits.
- **API Client (`cms/admin/src/api/dataImport.ts`):** Uses `requestJson` (`uploadFilename` + raw `File` body for `/preflight`, JSON bodies for `/start`, `/cancel`, `/rollback`), never raw `fetch`, re-exported via [`index.ts`](../../cms/admin/src/api/index.ts).
- **Flat Style A v1.1 Components:** Rendered inside `.od-admin-card` via `AdminToolsOutlet` (`sub === 'import'`):
  - `DataImportPanel.tsx` (`AdminPageHeader`, `UploadFileButton`, target locale + source scope inputs, live 1.5s progress bar, rollback confirmation `ModalDialog`, translated enum badges, `formatMediaDate` timestamps).
  - `DataImportPreflightPanel.tsx` (`AdminSubPanel` flat layout only — zero `rounded-xl`, `border-zinc-200`, or `bg-white shadow-*` wrappers per [`check_admin_style_a.py`](../../cms/scripts/check_admin_style_a.py) — showing preflight summary counts, ignored CPT alert, option toggles including `sideload_external_images` opt-in & `preserve_publish_dates`, and Start/Cancel actions).
  - `DataImportHistoryTable.tsx` (recent runs table, expandable/modal warning inspector translating warning codes cleanly, and one-click Rollback trigger).

---

## Alternatives Considered

| Alternative | Reason Rejected |
| --- | --- |
| Reuse `operation_jobs` + `begin_maintenance()` | `operation_jobs.kind` is locked by SQLite `CHECK`, and `begin_maintenance()` shuts down normal CMS traffic (`503`) for the entire duration of remote downloads. |
| Add `quick-xml` / `roxmltree` / Axum `multipart` feature | [`cms/Cargo.toml`](../../cms/Cargo.toml) freezes crates and license manifests (`release_licenses.py`). A bounded streaming scanner (~400 LOC) + raw-stream upload matching `upload_restore_archive` keeps the build dependency-free and avoids double-buffering `64 MiB`. |
| Rewrite inline `<img>` to `/uploads/YYYY/MM/...` | `sanitize_image`, `field_media_refs`, `media_is_referenced`, and `media_readable` require canonical `/media/{id}/file` + `data-od-media-id` for storage, pinning, and `render_richtext_media` projection. |
| Force `hierarchical = true` / `Excerpt` onto `page` | Alters built-in CMS content-model defaults; inspecting `ContentTypeSettings` dynamically + auto-generating `301` redirects preserves URLs cleanly without altering core `page` schema. |

---

## Non-Functional Requirements

1. **Security & SSRF Defense:** Reject DTD/`<!ENTITY` declarations; authenticate Admin + CSRF + Safe Mode before reading bodies or touching `SiteCoordinator`; enforce `.no_proxy()`, `PinnedDnsResolver`, 3-hop redirect re-pinning, `BindMode::Loopback` gating on test loopback toggles, and `11` internal marker neutralization on imported HTML.
2. **Performance & Responsiveness:** Stream-parse `<= 64 MiB` WXR without multi-hundred-MiB memory spikes; run zero network fetches inside `MutationLease` / `BEGIN IMMEDIATE` transactions; commit in small bounded chunks (`25` entries / `100` terms) and sync permalink claims per chunk.
3. **Code Standards & Module Caps:** Zero SQL outside `cms/crates/opendash-engine/src/storage/`; every new `.rs`/`.ts`/`.tsx` file `<= 600` LOC; 1-line `.merge(...)` in `app.rs` (`<= 873` LOC cap); strict Style A v1.1 flat components (`check-standards.py`).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Main Symbols |
| --- | --- | --- |
| `cms/migrations/0003_data_import_pipeline.sql` | Create | `data_import_jobs`, `data_import_source_map` (with Wave 2 `target_variant_id`/`target_discount_id` FKs), indexes. |
| `cms/crates/opendash-core/src/import/mod.rs` | Create | Module exports and shared WXR/import bounds constants (`MAX_WXR_BYTES`, `MAX_WXR_ITEMS`, etc.). |
| `cms/crates/opendash-core/src/import/types.rs` | Create | Serde domain structs for WXR AST, options, preflight, progress, summary, rollback, and warnings. |
| `cms/crates/opendash-core/src/import/slug.rs` | Create | UTF-8 percent-decoding, Vietnamese/Latin transliteration, `[a-z][a-z0-9-]{0,63}` enforcement, `fit_slug_with_suffix`, title/name/excerpt clamping. |
| `cms/crates/opendash-core/src/import/wxr.rs` | Create | Streaming pure-Rust WXR `1.0`–`1.2` XML parser with DTD/entity rejection, CDATA/BOM/comment handling, and unit tests. |
| `cms/crates/opendash-core/src/import/seo_meta.rs` | Create | `Yoast > RankMath > AIOSEO` extractor enforcing `120`/`320`/`2048`-byte canonical/no-fragment SEO constraints. |
| `cms/crates/opendash-core/src/import/wxr_html.rs` | Create | Gutenberg/shortcode stripping, internal marker neutralization, `<img src="/media/{id}/file">` canonical rewriter, and `extract_wp_path`. |
| [`cms/crates/opendash-core/src/lib.rs`](../../cms/crates/opendash-core/src/lib.rs) | Modify | Export `pub mod import;`. |
| `cms/crates/opendash-engine/src/storage/data_import/mod.rs` | Create | Re-exports + storage-level import DTOs. |
| `cms/crates/opendash-engine/src/storage/data_import/jobs.rs` | Create | Job CRUD, CAS transitions, staged quota GC, startup crash recovery, receipt pruning (`<= 100`). |
| `cms/crates/opendash-engine/src/storage/data_import/source_map.rs` | Create | Scope map loader, hashed `media`/`redirect` keys, `upsert_source_map_in_tx` (`created_by_job_id` preservation). |
| `cms/crates/opendash-engine/src/storage/data_import/wxr_preflight.rs` | Create | Active/trashed slug, `data_import_source_map`, and locale availability inspection. |
| `cms/crates/opendash-engine/src/storage/data_import/wxr_write.rs` | Create | Transactional term two-pass writes, draft-then-published entries, SEO, `capture_import_revisions_in_conn`, FTS5, per-chunk `sync_claims_in_tx` + `301` redirect creation. |
| `cms/crates/opendash-engine/src/storage/data_import/rollback.rs` | Create | Transactional child-before-parent rollback + tombstone cleanup + `activity_logs` recording. |
| [`cms/crates/opendash-engine/src/storage/redirects/graph_and_import.rs`](../../cms/crates/opendash-engine/src/storage/redirects/graph_and_import.rs) | Modify | Expose shared `pub(in crate::storage)` redirect-graph validation helper for `wxr_write`. |
| [`cms/crates/opendash-engine/src/storage/settings/locales/orphans.rs`](../../cms/crates/opendash-engine/src/storage/settings/locales/orphans.rs) | Modify | Count non-terminal `data_import_jobs` in `count_locale_data_in_conn`. |
| [`cms/crates/opendash-engine/src/storage/settings/locales/mutations.rs`](../../cms/crates/opendash-engine/src/storage/settings/locales/mutations.rs) | Modify | Reject `delete_locale` (`409`) when active non-terminal import jobs target that locale. |
| `cms/crates/opendash-engine/src/data_import/mod.rs` | Create | Module exports and `DataImportWakeup`. |
| `cms/crates/opendash-engine/src/data_import/sideload.rs` | Create | DNS-pinned SSRF image downloader, `.no_proxy()`, redirect re-pinning, per-job caps/circuit breaker, `503` maintenance yield, `BindMode::Loopback` guard. |
| `cms/crates/opendash-engine/src/data_import/worker.rs` | Create | `spawn_data_import_worker`, cooperative maintenance/Safe Mode pausing, staged SHA-256 verification. |
| [`cms/crates/opendash-engine/src/storage/mod.rs`](../../cms/crates/opendash-engine/src/storage/mod.rs) | Modify | Export `pub mod data_import;`. |
| [`cms/crates/opendash-engine/src/lib.rs`](../../cms/crates/opendash-engine/src/lib.rs) | Modify | Export `pub mod data_import;`. |
| [`cms/crates/opendash-engine/src/state.rs`](../../cms/crates/opendash-engine/src/state.rs) | Modify | Add `pub data_import_wakeup: Arc<crate::data_import::DataImportWakeup>` to `AppState`. |
| [`cms/crates/opendash-engine/src/storage/restore.rs`](../../cms/crates/opendash-engine/src/storage/restore.rs) | Modify | Sanitize `data_import_jobs` in `validate_and_rebase_copy`. |
| [`cms/crates/opendash-engine/src/storage/restore/budget_tests.rs`](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs) | Modify | Extend restore verification test versions `[1]` -> `[1, 2, 3]` and assert `0003` budget/restore cleanup. |
| `cms/crates/opendash-engine/src/data_import/tests.rs` | Create | Engine unit/integration tests (sideload SSRF/redirect/dedup, WXR collision matrix, rollback, `delete_locale` guard). |
| `cms/crates/opendash-server/src/routes/operations/data_import.rs` | Create | `data_import_router()` + 6 Admin HTTP handlers (`Body` stream preflight, `list`, `get`, `start`, `cancel`, `rollback`, localized job views). |
| [`cms/crates/opendash-server/src/routes/operations/mod.rs`](../../cms/crates/opendash-server/src/routes/operations/mod.rs) | Modify | Export `pub use data_import::router as data_import_router;`. |
| [`cms/crates/opendash-server/src/app.rs`](../../cms/crates/opendash-server/src/app.rs) | Modify | Add single-line `.merge(crate::routes::operations::data_import_router())` within `873` LOC limit. |
| [`cms/crates/opendash-server/src/cli_main.rs`](../../cms/crates/opendash-server/src/cli_main.rs) | Modify | Recover interrupted imports + prune stale staged XML, wire `OPENDASH_IMPORT_ALLOW_LOOPBACK` (`BindMode::Loopback` only), spawn `spawn_data_import_worker`. |
| `cms/crates/opendash-server/tests/ops/data_import_wxr.rs` | Create | HTTP integration tests (Auth/CSRF/Bearer/Safe Mode guards, 64 MiB/DTD limits, preflight -> start -> poll -> public HTML/media/SEO/301 -> rollback). |
| [`cms/crates/opendash-server/tests/ops.rs`](../../cms/crates/opendash-server/tests/ops.rs) | Modify | Register `#[path = "ops/data_import_wxr.rs"] mod data_import_wxr;`. |
| [`cms/scripts/check-standards.py`](../../cms/scripts/check-standards.py) | Modify | Add `routes/operations/data_import.rs` to `router_files` CSRF/SQL guard list. |
| [`cms/scripts/run-tests.py`](../../cms/scripts/run-tests.py) | Modify | Map `import/`, `data_import/`, `storage/data_import/`, `0003_data_import_pipeline.sql` prefixes for `--changed` routing. |
| [`cms/l10n/error_codes.json`](../../cms/l10n/error_codes.json), [`cms/l10n/opendash.pot`](../../cms/l10n/opendash.pot), [`cms/l10n/vi.po`](../../cms/l10n/vi.po) | Modify | Register all `import.*` error tuples and EN/VI translations. |
| `cms/admin/src/api/dataImport.ts` | Create | Typed API client (`requestJson` + raw `File` upload with `X-File-Name`). |
| [`cms/admin/src/api/index.ts`](../../cms/admin/src/api/index.ts) | Modify | Re-export `dataImport.ts` types and functions. |
| `cms/admin/src/features/operations/DataImportPanel.tsx` | Create | Main `#/tools/import` Style A panel, upload trigger, live polling, rollback modal. |
| `cms/admin/src/features/operations/DataImportPreflightPanel.tsx` | Create | Flat `AdminSubPanel` preflight metrics, ignored CPT notice, option controls. |
| `cms/admin/src/features/operations/DataImportHistoryTable.tsx` | Create | Recent jobs table, translated warnings inspector, rollback action. |
| [`cms/admin/src/features/operations/AdminToolsOutlet.tsx`](../../cms/admin/src/features/operations/AdminToolsOutlet.tsx) | Modify | Render `<DataImportPanel />` when `sub === 'import'`. |
| [`cms/admin/src/shell/AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx) | Modify | Add `{ label: __("Data import"), hash: '#/tools/import' }` under `Utilities` and `'import'` label. |
| `cms/admin/scripts/test-data-import-ui.mjs` | Create | Node unit test for `api/dataImport.ts` and `DataImportPanel` helpers. |
| [`cms/admin/scripts/test-admin-navigation.mjs`](../../cms/admin/scripts/test-admin-navigation.mjs) | Modify | Assert `#/tools/import` inside `Utilities` nav, active menu ID, and command palette. |
| `cms/scripts/e2e/admin/data_import_wxr_e2e.py` | Create | Live browser/API E2E against mock WP media HTTP server (preflight -> run -> public `/uploads/...` + SEO + `301` -> rollback). |
| [`docs/contracts/CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md), [`docs/contracts/M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md), [`cms/migrations/README.md`](../../cms/migrations/README.md), [`cms/crates/opendash-core/README.md`](../../cms/crates/opendash-core/README.md), [`cms/crates/opendash-engine/src/storage/README.md`](../../cms/crates/opendash-engine/src/storage/README.md), [`cms/admin/src/api/README.md`](../../cms/admin/src/api/README.md), [`cms/scripts/e2e/README.md`](../../cms/scripts/e2e/README.md), [`.agents/skills/opendash-elephant/SKILL.md`](../../.agents/skills/opendash-elephant/SKILL.md) | Modify | Synchronize contracts, migration list, crate/storage/API/E2E READMEs before `/egm-drift-report`. |

### Slice S01 — Additive Migration (`0003`), Restore Hygiene & Pure-Rust WXR Parser (`opendash-core`)

- **Goal:** Ship `0003_data_import_pipeline.sql`, update `restore.rs` & `budget_tests.rs`, and build pure-Rust WXR parsing, slug/title/excerpt clamping, SEO extraction, and `/media/{id}/file` HTML rewriting in `opendash_core::import`.
- **Dependencies:** None (baseline `main@98ae064a`).
- **File Ownership:**
  - `cms/migrations/0003_data_import_pipeline.sql`
  - `cms/crates/opendash-core/src/import/mod.rs`
  - `cms/crates/opendash-core/src/import/types.rs`
  - `cms/crates/opendash-core/src/import/slug.rs`
  - `cms/crates/opendash-core/src/import/wxr.rs`
  - `cms/crates/opendash-core/src/import/seo_meta.rs`
  - `cms/crates/opendash-core/src/import/wxr_html.rs`
  - `cms/crates/opendash-core/src/lib.rs`
  - `cms/crates/opendash-engine/src/storage/restore.rs`
  - `cms/crates/opendash-engine/src/storage/restore/budget_tests.rs`
- **Acceptance Criteria:**
  - `0003` upgrades clean DBs and `0001`/`0002` backups cleanly (`compiled_schema_budget` `<= 450 / 1024`, `budget_tests.rs` `[1, 2, 3]` passes, `restore` sanitizes `data_import_jobs`).
  - Inline unit tests in `opendash_core::import` verify BOM, comments, CDATA, XML entities, `<!ENTITY` rejection, size/item/term/depth quotas, Vietnamese + `%XX` transliteration (`[a-z][a-z0-9-]{0,63}`), Gutenberg/shortcode cleaning, 11-marker neutralization, Yoast > RankMath > AIOSEO precedence, canonical `<img src="/media/{id}/file" data-od-media-id="{id}">` rewrite, and `extract_wp_path` normalization.
  - Tier 0 (`python3 cms/scripts/run-tests.py --check`) passes.
- **Rollback:** Revert `S01` commit cleanly (`0001` & `0002` untouched).

### Slice S02 — Storage Layer, SSRF Media Sideloader & Cooperative Worker (`opendash-engine`)

- **Goal:** Build `storage::data_import`, shared redirect-validation & locale-delete guards, `data_import` (`sideload` + `worker`), `AppState.data_import_wakeup`, and `run-tests.py` prefix routing.
- **Dependencies:** `Slice S01`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/data_import/mod.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/jobs.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/source_map.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/wxr_preflight.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/wxr_write.rs`
  - `cms/crates/opendash-engine/src/storage/data_import/rollback.rs`
  - `cms/crates/opendash-engine/src/storage/redirects/graph_and_import.rs`
  - `cms/crates/opendash-engine/src/storage/settings/locales/orphans.rs`
  - `cms/crates/opendash-engine/src/storage/settings/locales/mutations.rs`
  - `cms/crates/opendash-engine/src/data_import/mod.rs`
  - `cms/crates/opendash-engine/src/data_import/sideload.rs`
  - `cms/crates/opendash-engine/src/data_import/worker.rs`
  - `cms/crates/opendash-engine/src/data_import/tests.rs`
  - `cms/crates/opendash-engine/src/storage/mod.rs`
  - `cms/crates/opendash-engine/src/lib.rs`
  - `cms/crates/opendash-engine/src/state.rs`
  - `cms/scripts/run-tests.py`
- **Acceptance Criteria:**
  - `data_import/tests.rs` verifies: preflight collision reporting, `source_scope` required error on URL-less XML, two-pass terms (`<= 8` depth), two-step `draft -> published` entry creation, `page` flat fallback (`parent_id = NULL`, `excerpt` ignored with warning), `upsert`/`skip`/trash-skip collision matrix, SSRF IP/redirect/`.no_proxy()` blocking + `503` maintenance yield, per-chunk `sync_claims_in_tx` + auto-`301`, clean rollback removing `permalink_route_redirects` while protecting `site_reading_settings`/`entry_terms`/`default_term_id`/`last_job_id != job_id`, and `delete_locale` `409` guard while non-terminal jobs exist.
  - Every file `<= 600` LOC; Tier 0 passes.
- **Rollback:** Revert `S02` commit cleanly.

### Slice S03 — HTTP API Routes, Startup Recovery, L10n, Standards & Contracts (`opendash-server` & Docs)

- **Goal:** Expose `data_import_router()` merged via 1 line in `app.rs`, register `routes/operations/data_import.rs` in `check-standards.py`, wire startup recovery + `OPENDASH_IMPORT_ALLOW_LOOPBACK` + worker spawn in `cli_main.rs`, register `error_codes.json` + `.pot`/`.po`, add HTTP integration tests, and update Core/M8/Crate docs.
- **Dependencies:** `Slice S02`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/routes/operations/data_import.rs`
  - `cms/crates/opendash-server/src/routes/operations/mod.rs`
  - `cms/crates/opendash-server/src/app.rs`
  - `cms/crates/opendash-server/src/cli_main.rs`
  - `cms/crates/opendash-server/tests/ops/data_import_wxr.rs`
  - `cms/crates/opendash-server/tests/ops.rs`
  - `cms/scripts/check-standards.py`
  - `cms/l10n/error_codes.json`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `docs/contracts/CORE_FOUNDATION.md`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
  - `cms/migrations/README.md`
  - `cms/crates/opendash-core/README.md`
  - `cms/crates/opendash-engine/src/storage/README.md`
  - `.agents/skills/opendash-elephant/SKILL.md`
- **Acceptance Criteria:**
  - `ops/data_import_wxr.rs` verifies: pre-stream Auth/CSRF/Bearer/Safe Mode enforcement (`403`/`503`), `> 64 MiB` `413` streaming reject, `409 import.job_already_running`, preflight -> start -> background finish -> public HTML rendering responsive `/uploads/YYYY/MM/...` images + SEO tags + `301` redirect -> rollback restoring pre-import public URLs cleanly (`404`).
  - `check-standards.py` (`app.rs <= 873` LOC), `node cms/scripts/check-i18n.mjs --strict`, and Tier 0 pass cleanly.
- **Rollback:** Revert `S03` commit cleanly.

### Slice S04 — Admin Data Import UI (`#/tools/import`), Navigation & Full Tier-1 E2E

- **Goal:** Build the flat Style A Admin UI under `Site Tools → Utilities → Data import`, wire nav + tests (`test-admin-navigation.mjs`, `test-data-import-ui.mjs`, `e2e/admin/data_import_wxr_e2e.py`), sync Admin/E2E READMEs, and execute full Tier-1 verification + `/egm-drift-report`.
- **Dependencies:** `Slice S03`.
- **File Ownership:**
  - `cms/admin/src/api/dataImport.ts`
  - `cms/admin/src/api/index.ts`
  - `cms/admin/src/features/operations/DataImportPanel.tsx`
  - `cms/admin/src/features/operations/DataImportPreflightPanel.tsx`
  - `cms/admin/src/features/operations/DataImportHistoryTable.tsx`
  - `cms/admin/src/features/operations/AdminToolsOutlet.tsx`
  - `cms/admin/src/shell/AdminShellMenu.tsx`
  - `cms/admin/scripts/test-data-import-ui.mjs`
  - `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/scripts/e2e/admin/data_import_wxr_e2e.py`
  - `cms/admin/src/api/README.md`
  - `cms/scripts/e2e/README.md`
- **Acceptance Criteria:**
  - Passes Style A lint (`check_admin_style_a.py`), `npm --prefix cms/admin run typecheck`, `npm --prefix cms/admin run test`, `npm --prefix cms/admin run build`, `<= 600` LOC per file, `check-i18n.mjs --strict`, and `run-e2e.py --check-imports`.
  - After one `git fetch origin main && git merge origin/main`, final Tier-1 verification passes completely (19-gate `check-tier1-fast.py`, `compiled_schema_budget`, `run-tests.py --changed`, `data_import_wxr_e2e.py`, and `/egm-drift-report`).
- **Rollback:** Revert `S04` commit and rebuild `cms/admin/dist/`.

### Verification Plan

- **Tier 0 between intermediate Slices (`S01..S03`):** `python3 cms/scripts/run-tests.py --check` (+ `node cms/scripts/check-i18n.mjs --strict` after `S03`, `npm --prefix cms/admin run typecheck` when touching `cms/admin/`).
- **Single Tier 1 Verification Batch at End of Step 5 (after syncing `origin/main` once):**
  1. `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  2. `python3 cms/scripts/check-tier1-fast.py` (all 19 gates: `check-standards.py`, `check-plans.py`, `.agents/scripts/check-agent-artifacts.py`, Admin unit suites including `test-admin-navigation.mjs` & `test-data-import-ui.mjs`, Style A lint, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`)
  3. `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
  4. `python3 cms/scripts/run-tests.py --changed` (covers `opendash-core::import`, `opendash-engine::data_import`, `restore`, and `ops/data_import_wxr`)
  5. `python3 cms/scripts/e2e/admin/data_import_wxr_e2e.py` (live server E2E with local mock WP media HTTP server under `OPENDASH_IMPORT_ALLOW_LOOPBACK=1`, browser upload -> preflight -> run -> public `/uploads/...` + SEO + `301` verify -> rollback)
  6. `/egm-drift-report` confirming exact file/contract alignment before opening 1 Feature PR.
