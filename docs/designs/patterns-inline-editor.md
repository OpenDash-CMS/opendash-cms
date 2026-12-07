# Patterns Inline Editor, Hub Consolidation & Style A Redesign (`patterns-inline-editor`)

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("merge PR #717 và duyệt cả 2 spec để /swarm triển khai", 2026-12-07)
- **Goldfish Review:** 1 round (external `@verifier` Goldfish review · 0 Blocker / 3 Major / 2 Minor resolved · 2026-12-07 · baseline `3b4bf942`) ([report](reviews/patterns-inline-editor/goldfish_review_report.md))
- **Author:** Nova / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `3b4bf942`
- **SQL Migrations:** `0` *(`0` net `sqlite_schema` changes; reuses `content_entries`, `entry_builder_documents`, `entry_pattern_refs`, `entry_builder_media_refs`, and `entry_revisions`)*
- **New Dependencies:** `0` *(zero new Rust crates or npm packages)*
- **Feature Branch:** `feat/patterns-inline-editor`
- **Related Contracts & Specs:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md) · [Core Foundation](../contracts/CORE_FOUNDATION.md) · [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md) · [Admin Navigation & Edit Screen](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) · [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md) · [Cloud Template Library](cloud-template-library.md)

---

## Overview

In OpenDash CMS, **Patterns** are private, reusable layout/content blocks (`content_type_key = 'pattern'`) inserted into Pages, Posts, and custom content types via `core/pattern-ref`, so editing one Pattern updates every referencing entry synchronously. Although the backend Builder APIs ([builder.rs](../../cms/crates/opendash-server/src/routes/builder.rs#L386-L505)) already support opening, previewing, and saving `type_key = "pattern"` documents (`core/text`, `core/html`, and full `BuilderDocument` v1 ASTs), the current Admin UI ([PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx)) provides no inline content editor, no live preview, no visibility into referencing entries, and forces new patterns straight into fullscreen Visual Studio with an empty `BuilderDocument`.

This specification upgrades the end-to-end Pattern authoring and management experience into a cohesive **Style A Patterns Hub** and **2-Column Inline Pattern Editor** with `0` SQL migrations and `0` external dependencies:

1. **2-Column Style A Pattern Create & Edit Workspace (`#/patterns/new`, `#/patterns/:id/edit`):**
   - Renders directly on the `#fafafa` Admin canvas (`AdminPageHeader` + `xl:grid-cols-12`, flat white cards without `shadow-*`).
   - Exposes an editable **Private slug** field on `#/patterns/new` (auto-derived via `slugFromTitle` until manually modified, resolving `409` slug conflicts cleanly in place), optional starter content (`Content / HTML`, `Builder JSON`, or copying from a Theme Pattern), and a primary **`Create pattern`** CTA that keeps the author in `#/patterns/:id/edit` (alongside a secondary **`Create & open in Visual Studio`** CTA).
   - Provides 3 inline workspace tabs on `#/patterns/:id/edit`:
     - **`Content / HTML`:** Directly edits `core/html` (`props.html`) or `core/text` (`props.content`) via `<textarea>` for empty or single-root `core/text` / `core/html` patterns while respecting `useUnfilteredHtmlEnabled()`, and shows a friendly Block Structure Summary + Studio/JSON shortcuts for multi-block patterns.
     - **`Builder JSON`:** Directly edits the full `BuilderDocument` (`schema_version: 1`) AST with live client-side schema/context/limit validation and formatting.
     - **`Live Preview`:** Debounced (`350ms`) server-rendered preview via `previewEntryBuilder('pattern', id, doc, csrfToken)` inside `BuilderPreviewFrame` with Desktop / Tablet / Mobile viewport switching.
   - Places **Status & Actions** (`Save changes` with `Ctrl/Cmd+S` via `useEditorSaveShortcut`, `Discard changes`, `Open in Visual Studio`, `Duplicate pattern`, `Export Cloud ZIP` preserving `PR #718`'s `exportCloudPackageZip('pattern', id)` from `../../api/cloudLibrary.ts`, and non-deadlocked `Delete pattern`) plus a clickable **Referenced by** entry list (`#/pages/:id/edit`, `#/posts/:id/edit`, `#/cpt/:type/:id/edit`) in the right sidebar (`xl:col-span-4`), fixing error alerts to `<AdminAlert tone="error">`.
2. **Targeted Backend Improvements (`0` migrations):**
   - Return `referencing_entries` (top 50 `{ id, type_key, title }`) on `GET /api/admin/patterns/{id}` (`PatternRecord`).
   - Support optional `document: Option<BuilderDocument>` on `POST /api/admin/patterns` (`PatternInput`), validated against `BuilderContextTarget::Pattern`, unfiltered HTML policy, nested `core/pattern-ref` / `core/list` prohibitions, dynamic block options, and active media references at `v1`.
   - Add `POST /api/admin/patterns/{id}/duplicate` (`AdmittedMutation` + `require_admin_with_csrf`) to clone metadata, `entry_builder_documents`, media/pattern refs, and revision #1 with a unique `-copy` slug.
   - Standardize RFC3339 millisecond UTC timestamps (`strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`) in [patterns.rs](../../cms/crates/opendash-engine/src/storage/patterns.rs).
3. **Patterns Hub Consolidation, List Upgrade & Style A Modernization:**
   - Upgrade `#/patterns` (`My patterns`) with `AdminPageHeader`, search/usage-filter/sort toolbar, `Updated` date formatted via `formatSiteDate`, `AdminEmptyState`, and quick row actions (`Edit`, `Visual Studio`, `Duplicate`, `Delete`).
   - Consolidate `Appearance -> Patterns` into one **Patterns Hub** with 3 tabs (`My patterns` at `#/patterns`, `Theme patterns` at `#/patterns/theme` powered by `listThemePatterns` + preview modal + 1-click `"Save copy to My Patterns"`, and `Cloud library` at `#/patterns/cloud`).
   - Retire the duplicate `Synced patterns` tab from [TemplateLibraryPage.tsx](../../cms/admin/src/features/library/TemplateLibraryPage.tsx) (`#/appearance/library`), move `Template library` under `Appearance -> Themes` in [AdminShellMenu.tsx](../../cms/admin/src/shell/AdminShellMenu.tsx) / [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx#L141-L143) (preserving `#/appearance/library` for `Theme templates` & `Site overrides` with a redirect from `?tab=patterns` and a cross-link to `#/patterns`), and modernize [SyncedPatternsTab.tsx](../../cms/admin/src/builder/SyncedPatternsTab.tsx) by removing legacy `.btn-primary` and its cap in [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L43).

---

## The Problem

Code inspection against baseline `3b4bf942` confirms five concrete UX and contract gaps across `Patterns` and `Template library`:

| Gap | Verified Code Location | Impact |
| :--- | :--- | :--- |
| **No inline content editor, no preview, and `409` trap on create** | [PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx#L96-L103), [PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx#L255-L271) | `#/patterns/new` hides `Private slug` (trapping users on `409` slug collisions) and redirects unconditionally to fullscreen Studio with an empty document; `#/patterns/:id/edit` only exposes `Pattern title` + `Private slug`. |
| **Dirty delete deadlock, missing `Discard changes`, and wrong error alert tone** | [PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx#L106-L109), [PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx#L215), [PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx#L267-L270) | Editing title/slug disables `Delete pattern`, yet the form has no `Discard changes` button; API failures (`412`/`409`/network) render in `<AdminAlert tone="info">` (blue) instead of `tone="error"` (red). |
| **Missing referencing entry links, single-request create AST, and duplicate API** | [patterns.rs](../../cms/crates/opendash-engine/src/storage/patterns.rs#L20-L166), [patterns.rs](../../cms/crates/opendash-server/src/routes/patterns.rs#L60-L152), [app.rs](../../cms/crates/opendash-server/src/app.rs#L243-L254) | `GET /api/admin/patterns/{id}` returns only `referencing_count` (hiding which entries use the pattern until delete `409`); `POST /api/admin/patterns` omits `document` (and `app.rs` caps body at `4096` bytes); no `/duplicate` endpoint exists; SQL writes `datetime('now')` instead of `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`. |
| **Duplicated `Patterns` vs `Template library` IA and hidden `Theme patterns`** | [AdminShellMenu.tsx](../../cms/admin/src/shell/AdminShellMenu.tsx#L250-L263), [TemplateLibraryPage.tsx](../../cms/admin/src/features/library/TemplateLibraryPage.tsx#L36-L155) | `Appearance -> Patterns` links to `Template library` (`#/appearance/library`), whose default `Synced patterns` tab duplicates `#/patterns`, while active-theme patterns (`listThemePatterns`) are invisible outside Studio. |
| **Style A exemptions & legacy `.btn-primary` debt** | [SyncedPatternsTab.tsx](../../cms/admin/src/builder/SyncedPatternsTab.tsx#L27), [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L25-L45), [BuilderPreviewFrame.tsx](../../cms/admin/src/builder/BuilderPreviewFrame.tsx#L189) | `SyncedPatternsTab` uses banned `.btn-primary` (pinned in `FROZEN_BTN_CLASS_CAPS`); `patterns/` & `library/` sit in `BASELINE_FEATURE_DIRS`; `BuilderPreviewFrame` appends trusted `<script>` tags even when `interactive={false}` (`sandbox=""`). |

---

## Goals

1. **Zero-Context-Switch Pattern Authoring:** Admins can create, edit HTML/text or `BuilderDocument` v1 JSON, preview across Desktop/Tablet/Mobile viewports, duplicate, inspect referencing entries, and delete patterns directly inside `#/patterns/*`, while retaining 1-click access to Visual Studio (`#/studio/entry/pattern/:id`).
2. **Coherent Single-Version CAS & Safe HTML Policy:** Saving both metadata (`title`/`slug`) and content (`BuilderDocument`) from a single `Save changes` button chains CAS versions cleanly without leaving stale `If-Match` tokens on partial failure, preserves `401` unsaved drafts across re-login, and honors `useUnfilteredHtmlEnabled()` + backend `sanitize_disallowed_builder_doc`.
3. **One Unified Patterns Hub:** Consolidate `My patterns` (`#/patterns`), `Theme patterns` (`#/patterns/theme`), and `Cloud library` (`#/patterns/cloud`) under `Appearance -> Patterns`, eliminate duplicate `Synced patterns` from `TemplateLibraryPage` (`#/appearance/library`), and move `Template library` (`Theme templates` + `Site overrides`) cleanly under `Appearance -> Themes`.
4. **Strict Style A & Zero-Debt Compliance:** Migrate `patterns/`, `library/`, and `SyncedPatternsTab.tsx` to Style A primitives, clear `SyncedPatternsTab.tsx` from `FROZEN_BTN_CLASS_CAPS` and `patterns`/`library` from `BASELINE_FEATURE_DIRS` in `check_admin_style_a.py`, and keep every `.ts`/`.tsx`/`.rs` file `<= 600` LOC.
5. **Zero Schema or Dependency Bloat:** `0` SQL migrations, `0` new external Rust crates or npm dependencies, `100%` of production SQL confined to `cms/crates/opendash-engine/src/storage/`.

---

## Non-Goals

- **No changes to Pattern visibility or Editor RBAC:** Patterns remain private, Admin-only writable (`require_admin_with_csrf`), never exposed on public URLs (`/content/pattern/*` stays `404`), and excluded from generic `/api/admin/content-types/pattern/entries*` writes.
- **No Studio Mode 1/Mode 2 redesign or new visual canvas inside `#/patterns/:id/edit`:** Full drag-and-drop/inspector editing remains in `#/studio/entry/pattern/:id`.
- **No Theme Pattern write-back or Cloud Library protocol changes:** `Theme patterns` remain immutable theme copy sources (`listThemePatterns` / `getThemePattern`); saving copies them into site-owned `My patterns`.
- **No overlap with concurrent feature lanes:** No edits to `fields/controls/*`, `field-groups/*`, `Content Models`, `styles.css`, `features/settings/*`, or `features/users/*`.

---

## Critical User Journeys (CUJs)

### CUJ-01: Create Pattern with Starter HTML/Text & Slug Conflict Recovery (`#/patterns/new`)
- **Given** an Admin navigates to `#/patterns/new`,
- **When** the Admin enters `Pattern title` (`"Promo Banner"`), observes `Private slug` (`"promo-banner"`) visible and editable immediately, types an HTML snippet into `Content / HTML` (defaulting to `core/html` when `useUnfilteredHtmlEnabled()` is true, or `core/text` when false), and clicks **`Create pattern`**,
- **Then** if `"promo-banner"` already exists (`409`), the Admin sees `<AdminAlert tone="error">`, adjusts `Private slug` in place without losing the typed title or starter HTML, and resubmits; on `201 Created`, `POST /api/admin/patterns` persists both metadata and the validated `BuilderDocument` at `v1` and navigates to `#/patterns/:id/edit`.
- **And** clicking **`Create & open in Visual Studio`** creates the pattern (with starter content if entered) and navigates to `#/studio/entry/pattern/:id`.

### CUJ-02: Inline Edit, Debounced Live Preview & Combined Save (`#/patterns/:id/edit`)
- **Given** an Admin opens `#/patterns/:id/edit` for an empty or single-root `core/text` / `core/html` pattern,
- **When** the Admin edits the content in `Content / HTML` (or switches to `Builder JSON` to edit `BuilderDocument` v1 directly), switches to **`Live Preview`** and toggles `Desktop` / `Tablet` / `Mobile`, and presses `Ctrl/Cmd+S` or clicks **`Save changes`**,
- **Then** `previewEntryBuilder('pattern', id, doc, csrfToken)` renders inside `BuilderPreviewFrame` at the selected viewport width, and **`Save changes`** saves metadata (if dirty) and AST (if dirty) sequentially while propagating the updated `version` between steps; on `412`, `<AdminAlert tone="error">` retains unsaved edits and offers `Reload latest`.

### CUJ-03: Multi-Block Pattern Inspection & Referenced Entry Navigation
- **Given** an Admin opens `#/patterns/:id/edit` for a multi-block pattern (e.g., `core/section -> core/row -> core/column -> ...`) referenced by two Pages and one Post,
- **When** `#/patterns/:id/edit` loads `GET /api/admin/patterns/{id}` and `GET /api/admin/entries/pattern/{id}/builder`,
- **Then** `Content / HTML` displays a readable block structure summary (`N` blocks, tree hierarchy) with **`Open in Visual Studio`** and **`Edit Builder JSON`** actions instead of flattening the layout, `Builder JSON` enables safe AST edits with live schema validation, and the right **Referenced by (3)** panel renders clickable links to `#/pages/:id/edit` and `#/posts/:id/edit`.

### CUJ-04: Discard Edits, Duplicate & Non-Deadlocked Delete
- **Given** an Admin has unsaved edits on `#/patterns/:id/edit`,
- **When** the Admin clicks **`Discard changes`** (or clicks **`Delete pattern`** directly without discarding first),
- **Then** **`Discard changes`** reverts title, slug, content, JSON, and dirty state to the last loaded/saved baseline; clicking **`Delete pattern`** while dirty prompts explicitly to discard unsaved edits and delete (or force-delete with affected entry list on `409`) without ever trapping the button in a disabled state.
- **And** clicking **`Duplicate pattern`** (either in the editor sidebar or a row in `#/patterns`) calls `POST /api/admin/patterns/{id}/duplicate` and creates an independent `v1` copy.

### CUJ-05: Unified Patterns Hub (`#/patterns*`) & Deduplicated `Template library` (`#/appearance/library`)
- **Given** an Admin opens **Appearance → Patterns**,
- **When** the Admin switches across **`My patterns`** (`#/patterns`), **`Theme patterns`** (`#/patterns/theme`), and **`Cloud library`** (`#/patterns/cloud`),
- **Then** `My patterns` supports search, `All` / `In use` / `Unused` filtering, sorting, `Updated` date formatting, and row actions (`Edit`, `Visual Studio`, `Duplicate`, `Delete`); `Theme patterns` browses active-theme patterns, opens a modal preview, and saves an editable copy to `My patterns`; and **Appearance → Themes → Template library** (`#/appearance/library`) shows only `Theme templates` and `Site overrides` without duplicating `Synced patterns`.

---

## Technical Plan (Architecture)

### 1. Backend API & Storage Contracts (`0` SQL Migrations)

1. **`GET /api/admin/patterns` & `GET /api/admin/patterns/{id}` ([storage/patterns.rs](../../cms/crates/opendash-engine/src/storage/patterns.rs), [routes/patterns.rs](../../cms/crates/opendash-server/src/routes/patterns.rs)):**
   - Extend `PatternRecord` with:
     ```rust
     #[serde(skip_serializing_if = "Option::is_none")]
     pub referencing_entries: Option<Vec<ReferencingEntry>>,
     ```
   - `list(&db)` continues returning `referencing_entries: None` (omitted in JSON, keeping list payloads compact and preserving [pattern_library.rs](../../cms/crates/opendash-server/tests/builder/pattern_library.rs#L166)).
   - `get(&db, id)` runs `query_referencing_entries_in_tx(&mut tx, id)` (top `50` referencing rows from `entry_pattern_refs r JOIN content_entries e ON e.id = r.source_entry_id WHERE r.target_pattern_id = ? ORDER BY e.id ASC LIMIT 50`) and populates `referencing_entries: Some(rows)` (`Vec::new()` when zero references). Extract `query_referencing_entries_in_tx` as a shared helper used by both `get` and `delete`.

2. **`POST /api/admin/patterns` with Optional `BuilderDocument` ([storage/patterns.rs](../../cms/crates/opendash-engine/src/storage/patterns.rs), [routes/patterns.rs](../../cms/crates/opendash-server/src/routes/patterns.rs), [app.rs](../../cms/crates/opendash-server/src/app.rs#L243-L262), [check-standards.py](../../cms/scripts/check-standards.py#L807-L816)):**
   - Extend `PatternInput`:
     ```rust
     #[derive(Debug, Clone, Deserialize)]
     #[serde(deny_unknown_fields)]
     pub struct PatternInput {
         pub title: String,
         pub slug: String,
         #[serde(default)]
         pub document: Option<BuilderDocument>,
     }
     ```
   - Introduce `PatternUpdateInput { pub title: String, pub slug: String }` (`#[serde(deny_unknown_fields)]`) for `PUT /api/admin/patterns/{id}` (`update` / `update_for_actor`), keeping metadata updates metadata-only with a `4096`-byte body limit.
   - Because [app.rs](../../cms/crates/opendash-server/src/app.rs) currently sits at `874` LOC against a `883`-line ratchet cap in [loc-baseline.json](../../cms/scripts/loc-baseline.json#L22), extract the `/api/admin/patterns*` routes (`app.rs:243-262`) into `pub(crate) fn router() -> axum::Router<crate::app::AppState>` inside [routes/patterns.rs](../../cms/crates/opendash-server/src/routes/patterns.rs), mount `.merge(crate::routes::patterns::router())` in `app.rs` (shrinking `app.rs` well below `883`), and register `'routes/patterns.rs'` in `router_files` of [check-standards.py](../../cms/scripts/check-standards.py#L807-L816) (referencing full handler paths `crate::routes::patterns::...` so CSRF/method checks remain enforced).
   - Inside `routes::patterns::router()`, use a single Axum 0.8 `MethodRouter` `.route("/api/admin/patterns", get(crate::routes::patterns::pattern_list).post(crate::routes::patterns::pattern_create).layer(DefaultBodyLimit::max(opendash_core::builder::MAX_BUILDER_JSON_BYTES + 16 * 1024)))` (not two separate `.route()` calls on the same path).
   - Change `pattern_create` ([routes/patterns.rs](../../cms/crates/opendash-server/src/routes/patterns.rs#L80-L94)) from `State(db): State<SqlitePool>` to `State(state): State<crate::app::AppState>`, forwarding `&state.db`, `&state.runtime_config.portable`, and `state.recovery.is_safe_mode()` into `create_for_actor_with_html_policy(db, input, actor, cfg, safe_mode)` (with `create_for_actor` delegating using default runtime config / non-safe mode).
     - Require `Role::Admin` when `actor` is `Some`.
     - If `input.document` is `Some(raw_doc)`, normalize and validate inside the transaction before inserting/committing:
       1. Resolve `allow_unfiltered_html = entries::resolve_caller_unfiltered_html_in_conn(&mut *tx, cfg, safe_mode, actor_role).await`.
       2. Clone and run `entries::sanitize_disallowed_builder_doc(&mut clean_doc, None, allow_unfiltered_html)`.
       3. Load `block_catalog = crate::storage::page::load_unified_block_catalog_in_conn(&mut *tx).await?`.
       4. Validate `clean_doc.validate_for_save_with_html_policy(&block_catalog, &BuilderContextTarget::Pattern, None, allow_unfiltered_html)` (mapping errors to `ApiError::bad_request`).
       5. Reject nested pattern/list blocks via `crate::storage::builder::has_nested_pattern_or_list_with_schemas(&clean_doc, &block_catalog)` (`ApiError::bad_request`, reusing existing registered error `"Pattern cannot contain PatternRef or ContentList (depth = 1)."`).
       6. Strip defaults via `crate::storage::builder::strip_document_default_props(&clean_doc, &block_catalog)`.
       7. Validate block refs with default locale (`crate::storage::fields::validate_document_block_refs_in_conn(&mut *tx, &normalized, None, &block_catalog, Some(&default_locale), Some(&[])).await?`, matching [cloud_library/commit.rs](../../cms/crates/opendash-engine/src/storage/cloud_library/commit.rs#L128-L136)).
     - Insert `content_entries` with explicit `created_at` and `updated_at` set to `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`, insert `entry_builder_documents` (`strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`), run `crate::storage::builder::replace_entry_builder_refs(&mut tx, id, Some(&normalized)).await?` when `input.document` is `Some` (which already resolves and validates active media refs via `resolve_document_media_refs_in_conn`, avoiding a redundant second media query), and capture `RevisionSource::PatternSave`.
     - Populate `referencing_entries: Some(Vec::new())` on the returned `PatternRecord` (`version = 1`, `ETag: "v1"`).

3. **`POST /api/admin/patterns/{id}/duplicate` ([storage/patterns.rs](../../cms/crates/opendash-engine/src/storage/patterns.rs), [routes/patterns.rs](../../cms/crates/opendash-server/src/routes/patterns.rs), [writer_barrier.rs](../../cms/crates/opendash-server/tests/ops/writer_barrier.rs)):**
   - Route registration in `routes::patterns::router()`:
     `.route("/api/admin/patterns/{id}/duplicate", post(crate::routes::patterns::pattern_duplicate).layer(DefaultBodyLimit::max(4096)))`
   - Handler `pattern_duplicate`:
     - Extract `AdmittedMutation`, `State(db)`, `headers`, `HostPath(id)`.
     - Guard via `require_admin_with_csrf(&headers, &db).await?`.
     - Returns `201 Created`, `private_headers(Some(record.version))` (`ETag: "v1"`), `Json(record)`.
   - Storage `duplicate_for_actor(&db, id, Some(&actor))`:
     - Calls `reserve_writer(&mut tx)` after `id <= 0` validation (`Pattern ID phải dương.`).
     - Loads source row via `LEFT JOIN entry_builder_documents d ON d.entry_id = e.id` (`content_type_key='pattern' AND publication_status='draft'`); returns `404` (`Pattern không tồn tại.`) if missing, and maps `NULL` `document_json` safely to `BuilderDocument::empty()`.
     - Computes unique title (`format!("{} (Copy)", source_title.chars().take(193).collect::<String>().trim_end())`) and unique kebab slug: take up to `54` chars of `source_slug`, trim trailing `-`, append `-copy`, and check `content_entries WHERE content_type_key='pattern' AND slug=?` appending `-2`..`-99` on collision (reusing the suffix-resolution strategy from [commit.rs](../../cms/crates/opendash-engine/src/storage/cloud_library/commit.rs#L40-L61), bounded to `64` chars).
     - Inserts new `content_entries` row (`version = 1`, `created_at` & `updated_at` via `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`), inserts cloned `BuilderDocument` into `entry_builder_documents`, syncs `replace_entry_builder_refs(&mut tx, new_id, Some(&doc))` (preserving media pins on the duplicate), captures `RevisionSource::PatternSave` revision #1, bumps `SiteCacheEpoch`, and returns `PatternRecord` (`referencing_count: 0`, `referencing_entries: Some(vec![])`).
   - Register `"pattern_duplicate"` in [writer_barrier.rs](../../cms/crates/opendash-server/tests/ops/writer_barrier.rs#L192-L194) and [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md#L21).

4. **Timestamp Standardization in [storage/patterns.rs](../../cms/crates/opendash-engine/src/storage/patterns.rs#L126-L197):**
   - Replace `datetime('now')` in `INSERT INTO entry_builder_documents` and `UPDATE content_entries` and explicit `created_at`/`updated_at` in `INSERT INTO content_entries` with `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`.

---

### 2. Frontend Client, Preview Sandbox Fix & Document Helpers

1. **API Client ([patterns.ts](../../cms/admin/src/api/patterns.ts)):**
   - Add `referencing_entries?: PatternReferencingEntry[]` to `PatternRecord`.
   - Add `document?: BuilderDocument` to `PatternInput`.
   - Export `duplicatePattern(id: number, csrfToken: string): Promise<PatternRecord>` posting to `/api/admin/patterns/${id}/duplicate`.

2. **Preview Sandbox Fix ([BuilderPreviewFrame.tsx](../../cms/admin/src/builder/BuilderPreviewFrame.tsx#L45-L189), [StudioPreviewPane.tsx](../../cms/admin/src/studio/StudioPreviewPane.tsx#L102-L105)):**
   - Currently `preparePreviewMarkup` collects external trusted scripts (`/assets/opendash-blocks.js`, `/assets/opendash-tailwind-runtime.js`) and calls `appendCollectedPreviewScripts` unconditionally (line 189), even when `interactive={false}` renders `sandbox=""` (which causes browser console CSP/sandbox blocks on patterns using Tailwind runtime).
   - Add `allowTrustedScripts?: boolean` to `PreparePreviewOptions` and `BuilderPreviewFrameProps` (default `false`).
   - Only run `appendCollectedPreviewScripts` and emit `script-src` external script URLs when `interactive || options.allowTrustedScripts` is true; otherwise set `script-src 'none'` and do not inject `<script>` tags into `sandbox=""`.
   - Update `BuilderPreviewFrame.tsx:310` `useEffect` deps to `[html, interactive, allowTrustedScripts]` and `BuilderPreviewFrame.tsx:433` `iframe` `key` to `${interactive ? 'interactive' : 'static'}-${allowTrustedScripts ? 'scripts' : 'noscripts'}` so `sandbox={interactive || allowTrustedScripts ? 'allow-scripts' : ''}` never goes stale.
   - Pass `allowTrustedScripts={true}` on `<BuilderPreviewFrame>` in [StudioPreviewPane.tsx](../../cms/admin/src/studio/StudioPreviewPane.tsx#L92-L113) (so Studio Mode 1 panels where `interactive === false`, such as `identity`, `options`, `menus`, `reading`, and `root`, continue loading `/assets/opendash-tailwind-runtime.js` and `/assets/opendash-blocks.js`), while [PatternPreviewPane.tsx](../../cms/admin/src/features/patterns/PatternPreviewPane.tsx#L109-L117) omits `allowTrustedScripts` (`false` by default with `interactive={false}`), rendering an opaque-origin `sandbox=""` non-scripted preview (`script-src 'none'`, NO `allow-same-origin`, NO Studio gear bridge, and NO `allow-top-navigation`).

3. **Pure Inline Document Helpers (`cms/admin/src/features/patterns/patternDocumentHelpers.ts`):**
   - `InlinePatternMode`: `'empty' | 'text' | 'html' | 'complex'`
   - `detectInlinePatternMode(doc: BuilderDocument | null)`:
     - Returns `'empty'` if `!doc || doc.blocks.length === 0`.
     - Returns `'html'` if `doc.blocks.length === 1 && doc.blocks[0].block_id === 'core/html' && (!doc.blocks[0].children || doc.blocks[0].children.length === 0)`.
     - Returns `'text'` if `doc.blocks.length === 1 && doc.blocks[0].block_id === 'core/text' && (!doc.blocks[0].children || doc.blocks[0].children.length === 0)`.
     - Otherwise returns `'complex'`.
   - `extractInlineSourceText(doc: BuilderDocument | null)`: returns `String(node.props?.html ?? '')` for `'html'`, `String(node.props?.content ?? '')` for `'text'`, or `''` for `'empty'`.
   - `buildInlinePatternDocument(baseDoc: BuilderDocument, preferredKind: 'core/html' | 'core/text', rawText: string)`:
     - When `baseDoc.blocks.length === 0`: if `!rawText.trim()`, returns `EMPTY_DOCUMENT`; otherwise creates `{ schema_version: 1, blocks: [{ id: newNodeId(preferredKind, baseDoc), block_id: preferredKind, props: preferredKind === 'core/html' ? { html: rawText } : { content: rawText } }] }`.
     - When single-root `core/html` or `core/text`: preserves existing node `id`, `block_id`, `meta`, and unrelated `props` (such as `font_size`, `align`, `tone`, `color`, `max_width` on `core/text`), updating only `props.html` or `props.content`. (Note: if single-root is emptied to `""`, keeps the node with `""` or allows switching to `EMPTY_DOCUMENT` via Builder JSON so existing block metadata/styles are never unexpectedly dropped.)
   - `validatePatternBuilderJson(rawText: string, catalog: BlockCatalogItemDto[])`:
     - Parses JSON cleanly, checks plain object + `schema_version === 1` + `Array.isArray(blocks)` + `withinBuilderLimits(doc)`.
     - Walks all nodes verifying unique node IDs matching `/^[a-z0-9][a-z0-9-]{0,63}$/`, valid `block_id` (`<ns>/<name>`), depth `<= 8`, zero `core/pattern-ref` or `core/list` blocks, and context/parent compatibility (`matchesContextTarget({ kind: 'pattern' }, schema.allowed_contexts)` & `canParentAcceptChild`) when `catalog.length > 0`. Returns `{ document: BuilderDocument; error: null }` or `{ document: null; error: string }`.
   - `summarizePatternBlocks(doc: BuilderDocument, catalog: BlockCatalogItemDto[])`: returns flattened indented tree summary entries `{ id, depth, label, blockId }` for the multi-block summary view.
   - `slugFromThemePatternKey(key: string)` & `nextAvailablePatternSlug(baseSlug: string, existingSlugs: Set<string>)`: generates valid `[a-z][a-z0-9-]*` (`<= 64` chars) slugs when copying a Theme pattern to `My patterns`.

4. **Shared Entry Route Helper ([singleEditHelpers.ts](../../cms/admin/src/features/editor/singleEditHelpers.ts), [useStudioMode2Actions.ts](../../cms/admin/src/features/revisions/useStudioMode2Actions.ts#L23-L28)):**
   - Move `singleEditHashForEntry(entryTypeKey, entryId)` into `singleEditHelpers.ts` and re-export from `useStudioMode2Actions.ts` so `PatternEditorWorkspace` reuses the exact same route resolver (`#/pages/:id/edit`, `#/posts/:id/edit`, `#/cpt/:type/:id/edit`) with zero duplication.

---

### 3. Two-Column Pattern Create & Edit UI (`#/patterns/new` & `#/patterns/:id/edit`)

Render `<PatternEditorWorkspace>` directly on the `#fafafa` canvas (no `.od-admin-card` outer wrapper) with `<AdminPageHeader>` (`Appearance / Patterns`, `Create pattern` or `Edit pattern: {title}`, action `← All patterns`):

```text
┌────────────────────────────────────────────────────────────────────────────┐
│ APPEARANCE / PATTERNS                                     [← All patterns] │
│ Edit pattern: Newsletter CTA Banner                                        │
├──────────────────────────────────────────────────────┬─────────────────────┤
│ LEFT (xl:col-span-8, flat white cards on #fafafa)    │ RIGHT (xl:col-span-4)│
│                                                      │                     │
│ ┌──────────────────────────────────────────────────┐ │ ┌─────────────────┐ │
│ │ Pattern title *                                  │ │ │ Status & Actions│ │
│ │ [ Newsletter CTA Banner                        ] │ │ │ #14 · v4        │ │
│ │ Private slug                                     │ │ │ Updated: ...    │ │
│ │ [ newsletter-cta-banner                        ] │ │ │ [ Save changes ]│ │
│ │ Helper: No public URL; shared via Pattern block. │ │ │   (Ctrl/Cmd+S)  │ │
│ └──────────────────────────────────────────────────┘ │ │ [Discard changes]│ │
│                                                      │ │ [Open in Visual │ │
│ ┌──────────────────────────────────────────────────┐ │ │  Studio ↗]      │ │
│ │ Pattern Content                                  │ │ │ [Duplicate]     │ │
│ │ (On /new: optional "Start from Theme pattern")   │ │ │ [Delete pattern]│ │
│ │ Tabs: [Content / HTML] [Builder JSON] [Live Prev]│ │ └─────────────────┘ │
│ │                                                  │ │                     │
│ │ - Content/HTML: <textarea> (single core/html or  │ │ ┌─────────────────┐ │
│ │   core/text, respecting useUnfilteredHtmlEnabled)│ │ │ Referenced by(3)│ │
│ │   OR friendly block tree summary + Studio/JSON   │ │ │ • #12 Page Home │ │
│ │   CTAs for multi-block ASTs                      │ │ │ • #18 Page Docs │ │
│ │ - Builder JSON: live-validated BuilderDocument   │ │ │ • #24 Post News │ │
│ │   v1 <textarea> + "Format JSON" button           │ │ └─────────────────┘ │
│ │ - Live Preview (/edit): Desktop/Tablet/Mobile    │ │                     │
│ │   + Refresh + debounced BuilderPreviewFrame      │ │                     │
│ └──────────────────────────────────────────────────┘ │                     │
└──────────────────────────────────────────────────────┴─────────────────────┘
```

#### Combined Save & CAS Protocol (`#/patterns/:id/edit`)
1. Track separate dirty flags `metaDirty` (`title.trim() !== savedMeta.title || slug !== savedMeta.slug`) and `docDirty` (`jsonText !== savedJsonText` — normalized against `savedDoc`), plus combined `dirty = metaDirty || docDirty` forwarded to `onDirtyChange(dirty)` and `hasJsonError`.
2. **Initial load synchronization:** Fetch `Promise.all([patterns.getPattern(id), builder.getEntryBuilder('pattern', id), builder.getBlockSchemas().catch(() => [])])`. If a concurrent edit occurred between the two GETs (`patternRes.version !== builderRes.version`), re-fetch the stale side once so baseline `version`, `savedMeta`, and `savedDoc` come from a single consistent version.
3. **Combined `save()` flow:**
   - Reject if `!canWrite`, `saving`, invalid `title`/`slug`, or `hasJsonError` (showing `<AdminAlert tone="error">`).
   - Let `workingVersion = current.version`.
   - **If `metaDirty`:** Call `const updatedMeta = await patterns.updatePattern(current.id, { title: title.trim(), slug }, workingVersion, csrfToken)`. Immediately commit `updatedMeta` into `current` and `savedMeta` (`workingVersion = updatedMeta.version`, clearing `metaDirty`) so if the subsequent AST save fails, the user never loses the metadata save state or retries `updatePattern` with a stale `If-Match`.
   - **If `docDirty`:** Parse `nextDoc` from `jsonText` (already synced from `Content / HTML` when editing inline), call `const updatedBuilder = await builder.saveEntryBuilder('pattern', current.id, nextDoc, workingVersion, csrfToken)`, and commit `updatedBuilder` (`version`, `updated_at`, `savedDoc`, formatted `savedJsonText`, clearing `docDirty`).
   - **Error handling:** Show `<AdminAlert tone="error">` on every failure (`400`, `409`, `412`, `401`, network). On `412 Precondition Failed`, keep the user's unsaved inputs intact and render a **`Reload latest`** button right inside the alert (confirming before discarding local edits if dirty).
4. **401 Reauthentication Quarantine:** Retain `title`, `slug`, `activeTab`, `inlineBlockKind`, `inlineText`, `jsonText`, `current` (with original CAS `version`), and `dirty` when `user`/`csrfToken` drop to null during `401`, restoring with `AdminAlert tone="info"` when the same user logs back in, and resetting if another account logs in.
5. **Unfiltered HTML Policy Handling (`useUnfilteredHtmlEnabled()`):**
   - On `#/patterns/new` or an empty pattern: offer block kind selector `HTML code (core/html)` vs `Rich text / safe HTML (core/text)`. When `unfilteredHtmlEnabled === true`, default to `core/html`; when `false` (disabled policy or Recovery Safe Mode), default to `core/text` and show `<AdminAlert tone="warning">` explaining that raw `<script>`/`<style>`/`on*` attributes will be sanitized on save.
   - When opening an existing single-root `core/html` pattern while `unfilteredHtmlEnabled === false`, show the same clear `<AdminAlert tone="warning">` notice above the `<textarea>` (matching backend `sanitize_disallowed_builder_doc` behavior).
6. **Delete & Discard Semantics:**
   - `Discard changes` (`AdminButton variant="secondary"`, disabled when `!dirty || saving`) prompts via `useAdminConfirm` if `dirty`, then restores `title`, `slug`, `doc`, `jsonText`, `inlineText`, clears `metaDirty`/`docDirty`, and refreshes `previewHtml`.
   - `Delete pattern` (`AdminButton variant="danger"`, disabled only when `saving || !canWrite`) stays **enabled even when `dirty`**. If `dirty`, confirmation explicitly warns that unsaved edits will be discarded and the pattern permanently deleted; if referenced (`409` with `referencing_entries`), prompts with the affected entry list for `?force=true`.
7. **Preserved `PR #718` Cloud Export Action (`PatternEditorWorkspace`):**
   - `PatternEditorWorkspace` sidebar actions (`#/patterns/:id/edit`) MUST preserve `PR #718`'s `Export Cloud ZIP` action (`exportCloudPackageZip('pattern', id)` from `../../api/cloudLibrary.ts`).

---

### 4. Patterns Hub, List Upgrade, IA Consolidation & Style A Cleanup

1. **Routes (`router.ts`, `AdminShellMenu.tsx`, `AdminShell.tsx`):**
   - In [router.ts](../../cms/admin/src/shell/router.ts#L194-L241): support `#/patterns/theme` and `#/appearance/patterns/theme` returning `{ view: 'patterns', sub: 'theme', rawHash: '#/patterns/theme' }` alongside `#/patterns`, `#/patterns/new`, `#/patterns/cloud`, and `#/patterns/:id/edit`. In `router.ts:311` (`sub === 'library'`), inspect `params.get('tab') === 'patterns'` and return `{ view: 'themes', sub: 'library', rawHash: hash, redirectHash: '#/patterns' }` so `App.tsx:254,330` handles the legacy `?tab=patterns` redirect natively via `redirectHash`; otherwise keep `{ view: 'themes', sub: 'library', rawHash: '#/appearance/library' }`.
   - In [AdminShellMenu.tsx](../../cms/admin/src/shell/AdminShellMenu.tsx#L215-L263):
     - `Patterns` submenu contains **only** Patterns Hub links:
       - `All patterns` (`#/patterns`)
       - `Add pattern` (`#/patterns/new`)
       - `Theme patterns` (`#/patterns/theme`)
       - `Cloud library` (`#/patterns/cloud`)
     - `Template library` (`#/appearance/library`) moves out of `Patterns` into `Themes` (`themes.children` after `Theme code editor`), matching [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx#L141-L143) where `route.view === 'themes'` always maps `activeParentId` to `'themes'`.
     - Add `theme: __("Theme patterns")` in `getAdminSubLabel` (`AdminShellMenu.tsx:376-389`) so the Topbar displays `"Theme patterns"` on `#/patterns/theme`.
     - **Strict Style A rules ([check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L328-L359)):** Once `'patterns'` and `'library'` are removed from `BASELINE_FEATURE_DIRS`, every file in `patterns/` and `library/` must follow strict Style A: use `<a href=...>` (not raw `<button>`) for `Referenced by` links and table title links, use `<AdminButton>` (or `<AdminTabs>` / ARIA `role="tab"`/`"radio"`) for `"Format JSON"` and viewport switchers, and never combine `bg-white` with `shadow-*` on flat canvas cards.
2. **Unified Patterns Hub (`PatternsPage.tsx`, `PatternListTab.tsx`, `ThemePatternsTab.tsx`):**
   - Renders directly on `#fafafa` canvas with `<AdminPageHeader>` + `<AdminTabs wrap>` (`My patterns`, `Theme patterns`, `Cloud library`) + `Add pattern` CTA.
   - **`My patterns` (`#/patterns`, `PatternListTab.tsx`):**
     - Search (`ADMIN_TOOLBAR_INPUT_CLASS`, matches title, slug, or `#id`), usage filter (`ADMIN_TOOLBAR_SELECT_CLASS`: `all` | `in_use` | `unused`), sort (`ADMIN_TOOLBAR_SELECT_CLASS`: `updated_desc` | `newest` | `title_asc` | `most_used`).
     - Table (`overflow-x-auto rounded-xl border border-zinc-200 bg-white`, `<table className="w-full min-w-[640px]">`) showing `Title` (clickable link to `#/patterns/:id/edit` + `#id`), `Slug`, `In use` (`AdminBadge`), `Updated` (`formatSiteDate(item.updated_at)` with `formatSiteDateTime` tooltip), and row quick actions (`Edit`, `Visual Studio`, `Duplicate`, `Export Cloud ZIP` preserving `PR #718`'s `exportCloudPackageZip('pattern', id)` from `../../api/cloudLibrary.ts`, `Delete`).
     - Uses `<AdminEmptyState>` both when 0 patterns exist and when filters match 0 rows (with `"Reset filters"` action).
   - **`Theme patterns` (`#/patterns/theme`, `ThemePatternsTab.tsx`):**
     - Loads `listThemePatterns(category, debouncedQuery)` with `AbortController`, category `<select className={ADMIN_TOOLBAR_SELECT_CLASS}>`, search `<input className={ADMIN_TOOLBAR_INPUT_CLASS}>`, and empty-state reset button.
     - Displays flat white cards (`rounded-xl border border-zinc-200 bg-white overflow-hidden`) with `isThemeAssetPath(item.preview_url)` thumbnail + `onError` state fallback to `<StudioBlockWireframe kind={item.key} />`, category `AdminBadge`, **`Preview`** (`<ModalDialog>` + `<ModalDialogHeader>` loading `getThemePattern(item.key)` to display preview visual, block summary, and expandable JSON), and **`Save copy to My Patterns`** (`getThemePattern(item.key)` -> check `hasNestedPatternOrList` -> `createPattern` with unique `-2..` suffix -> `<AdminAlert tone="success">` + **`Edit pattern`** button).
3. **`TemplateLibraryPage.tsx` & `SyncedPatternsTab.tsx` Cleanup:**
   - Remove the duplicate `patterns` (`Synced patterns`) tab and `listPatterns()` fetch from [TemplateLibraryPage.tsx](../../cms/admin/src/features/library/TemplateLibraryPage.tsx); default `activeTab` to `'theme'`, render `'theme'` (`Theme templates`) and `'overrides'` (`Site overrides`) tabs with Style A `AdminPageHeader`, `ADMIN_TOOLBAR_INPUT_CLASS`, `AdminSubPanel`, `AdminEmptyState`, and add an **`Open Patterns Hub`** (`#/patterns`) header button.
   - Update [SyncedPatternsTab.tsx](../../cms/admin/src/builder/SyncedPatternsTab.tsx) inside Studio's `PatternLibraryModal` to use `<AdminButton variant="primary" size="sm">`, `<AdminAlert tone="error">`, and Style A card/empty styles (`0` `.btn-primary` occurrences).
   - Update [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L25-L45): delete `'cms/admin/src/builder/SyncedPatternsTab.tsx'` from `FROZEN_BTN_CLASS_CAPS` and delete `'patterns'` and `'library'` from `BASELINE_FEATURE_DIRS`.
4. **Parallel Lane Conflict Isolation:**
   - `settings-api-mcp` concurrently touches `App.tsx`, `AdminShellMenu.tsx`, `router.ts`, `cms/l10n/{opendash.pot,vi.po}`, and `ADMIN_NAVIGATION_AND_EDIT_SCREEN.md`; `field-controls-and-models-ux` touches `fields/*`, `field-groups/*`, `styles.css`, and `check_admin_style_a.py` (for `fields/`).
   - During Step 5 implementation, `patterns-inline-editor` restricts shared-file edits strictly to pattern/library entries (`PatternsPage` `themeRevision` prop in `App.tsx`, `patterns` & `themes` items in `AdminShellMenu.tsx`, `patterns` `'theme'` sub-route in `router.ts`, `SyncedPatternsTab.tsx`/`patterns`/`library` exemptions in `check_admin_style_a.py`, and pattern/library labels in `l10n/` + `ADMIN_NAVIGATION_AND_EDIT_SCREEN.md`) and performs a single `git fetch origin main && git merge origin/main` sync before final Tier 1 verification.

---

## Alternatives Considered

1. **Introducing a combined `PUT /api/admin/patterns/{id}/composite` endpoint vs. sequential client CAS (`PUT metadata` -> `PUT builder`):**
   - *Rejected composite endpoint:* Existing `PUT /api/admin/patterns/{id}` and `PUT /api/admin/entries/pattern/{id}/builder` share `content_entries.version` CAS, revision capture (`PatternSave` / `BuilderSave`), and `HookDispatcher` (`ContentBeforeSave` / `ContentAfterSave` inside `mutate_entry_builder`). Reusing both endpoints with explicit client-side baseline checkpointing after step 1 avoids duplicating `mutate_entry_builder`'s preflight, render-check, and hook pipeline while keeping API compatibility 100% intact.
2. **Adding a new `POST /api/admin/patterns/preview-unsaved` endpoint for `#/patterns/new` vs. unlocking `Live Preview` once created in `#/patterns/:id/edit`:**
   - *Rejected unsaved preview endpoint:* `previewEntryBuilder('pattern', id, ...)` already exists and requires a persisted entry ID; creating first (taking 1 click via `"Create pattern"` directly into `#/patterns/:id/edit`) unlocks full live server preview immediately with zero throwaway preview endpoints or unanchored media security surface.
3. **Removing `#/appearance/library` completely vs. retaining `#/appearance/library` under `Appearance -> Themes`:**
   - *Rejected deleting `#/appearance/library`:* Existing deep links and [cms_i18n_completeness_e2e.py](../../cms/scripts/cms_i18n_completeness_e2e.py#L128) navigate directly to `#/appearance/library`. Removing the duplicate `Synced patterns` tab while keeping `Theme templates` & `Site overrides` under `Appearance -> Themes` resolves IA duplication without breaking direct deep links.

---

## Non-Functional Requirements

- **Security & HTML Policy:**
  - All mutating pattern endpoints enforce `AdmittedMutation` + `require_admin_with_csrf` (Editor receives `403 Forbidden`).
  - `POST /api/admin/patterns` with `document` runs `sanitize_disallowed_builder_doc` when `allow_unfiltered_html` is false, validates against `BuilderContextTarget::Pattern`, blocks `core/pattern-ref` / `core/list` nesting (`depth = 1`), and validates media/block references before commit.
  - `BuilderPreviewFrame` enforces opaque-origin `sandbox` (`allow-scripts` only for trusted `/assets/opendash-blocks.js` and `/assets/opendash-tailwind-runtime.js`, no `allow-same-origin`, `form-action 'none'`, `object-src 'none'`).
- **Data Preservation & Fault Tolerance:**
  - `401` session expiry preserves unsaved edits and original `If-Match` CAS version in memory across same-account re-login.
  - `412` and `409` failures retain user inputs and render `<AdminAlert tone="error">` with actionable recovery (`Reload latest` or editable `Private slug`).
- **Responsive UI, Localization & File Budget:**
  - Zero horizontal overflow (`scrollWidth <= innerWidth`) across Desktop `1440x900` and Mobile `390x844`; tables wrapped with `min-w-[640px]`.
  - 100% UI strings translated via `__()`, `_x(...)` in `cms/l10n/{opendash.pot,vi.po}` (`check-i18n.mjs --strict` `0` failures); dates formatted via `formatSiteDate` / `formatSiteDateTime`.
  - Every new and modified `.ts`/`.tsx`/`.rs` file stays `<= 600` LOC (except existing baseline-ratcheted files `cms/admin/src/App.tsx <= 879` and `cms/crates/opendash-server/src/app.rs <= 883` per [loc-baseline.json](../../cms/scripts/loc-baseline.json#L2-L22)).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Planned Symbols |
| :--- | :--- | :--- |
| `cms/crates/opendash-engine/src/storage/patterns.rs` | Modify | `PatternInput` (`document?: BuilderDocument`), `PatternUpdateInput`, `PatternRecord.referencing_entries`, `query_referencing_entries_in_tx`, `create_for_actor_with_html_policy`, `duplicate_for_actor`, `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')` |
| `cms/crates/opendash-engine/src/storage/patterns/theme_library.rs` | Create | Split active-theme pattern library queries (`list_theme_patterns`, `get_theme_pattern`) so `storage/patterns.rs` stays `<= 600` LOC |
| `cms/crates/opendash-server/src/routes/patterns.rs` | Modify | `router()` (`MethodRouter` body limits), `pattern_create` (`AppState` HTML policy), `pattern_update` (`PatternUpdateInput`), `pattern_duplicate` (`AdmittedMutation` + `require_admin_with_csrf`) |
| `cms/crates/opendash-server/src/app.rs` | Modify | Mount `.merge(crate::routes::patterns::router())`, keeping `app.rs <= 883` LOC |
| `cms/crates/opendash-server/src/routes/README.md` | Modify | Register `pattern_duplicate` in Patterns routes documentation |
| `cms/scripts/check-standards.py` | Modify | Add `'routes/patterns.rs'` to `router_files` for automated mutating-route CSRF verification |
| `cms/crates/opendash-server/tests/ops/writer_barrier.rs` | Modify | Register `pattern_duplicate` in `patterns.rs` handler inventory |
| `docs/contracts/M8_WRITER_INVENTORY.md` | Modify | Add `pattern_duplicate` to Patterns writer inventory |
| `cms/crates/opendash-server/tests/builder/pattern_private_crud.rs` | Modify | Integration tests for `document` on `POST`, invalid context/media rejection, `referencing_entries` on `GET`, `POST /duplicate`, and `409` slug conflict |
| `cms/admin/src/api/patterns.ts` | Modify | Extend `PatternRecord` & `PatternInput`; add `duplicatePattern` |
| `cms/admin/src/features/editor/singleEditHelpers.ts` | Modify | Export shared `singleEditHashForEntry` |
| `cms/admin/src/features/revisions/useStudioMode2Actions.ts` | Modify | Re-export `singleEditHashForEntry` from `singleEditHelpers.ts` |
| `cms/admin/src/builder/BuilderPreviewFrame.tsx` | Modify | Add `allowTrustedScripts?: boolean` (updating `useEffect` deps & `iframe` `key`); prevent `<script>` tag emission inside `sandbox=""` |
| `cms/admin/src/studio/StudioPreviewPane.tsx` | Modify | Pass `allowTrustedScripts={true}` to `<BuilderPreviewFrame>` so Studio Mode 1 keeps Tailwind/block runtime scripts |
| `cms/admin/src/features/patterns/patternDocumentHelpers.ts` | Create | `detectInlinePatternMode`, `extractInlineSourceText`, `buildInlinePatternDocument`, `validatePatternBuilderJson`, `summarizePatternBlocks`, `slugFromThemePatternKey`, `nextAvailablePatternSlug` |
| `cms/admin/src/features/patterns/PatternEditorWorkspace.tsx` | Create | 2-column Style A create/edit workspace (`#/patterns/new`, `#/patterns/:id/edit`), combined CAS save, `Ctrl/Cmd+S`, `Discard changes`, `Duplicate`, `Export Cloud ZIP` (`exportCloudPackageZip('pattern', id)`), non-deadlocked `Delete`, `Referenced by` |
| `cms/admin/src/features/patterns/PatternContentSection.tsx` | Create | `Pattern Content` tabs (`Content / HTML`, `Builder JSON`, `Live Preview`) and Theme starter selector (`<= 220` LOC) |
| `cms/admin/src/features/patterns/PatternEditorSidebar.tsx` | Create | Right sidebar (`Status & Actions` incl. `Export Cloud ZIP` + `Referenced by` links, `<= 220` LOC) |
| `cms/admin/src/features/patterns/PatternPreviewPane.tsx` | Create | Debounced `Live Preview` tab with Desktop/Tablet/Mobile viewport switching (`<= 160` LOC) |
| `cms/admin/src/features/patterns/PatternListTab.tsx` | Create | Search, usage filter, sort toolbar, `formatSiteDate` `Updated` column, `AdminEmptyState`, quick row actions (preserving `PR #718` `Export Cloud ZIP` via `exportCloudPackageZip('pattern', id)`) |
| `cms/admin/src/features/patterns/ThemePatternsTab.tsx` | Create | Theme patterns catalog filter/grid, `StudioBlockWireframe` fallback, preview modal (`ModalDialogHeader`), 1-click `"Save copy to My Patterns"` |
| `cms/admin/src/features/patterns/PatternsPage.tsx` | Modify | Streamlined Patterns Hub shell (`My patterns`, `Theme patterns`, `Cloud library`) + `PatternEditorWorkspace` router (`<= 350` LOC) |
| `cms/admin/src/shell/router.ts` | Modify | Parse `#/patterns/theme` and `#/appearance/patterns/theme` (`sub: 'theme'`), plus `#/appearance/library?tab=patterns` `redirectHash: '#/patterns'` |
| `cms/admin/src/shell/AdminShellMenu.tsx` | Modify | Consolidate `Patterns` submenu (`All`, `Add`, `Theme patterns`, `Cloud library`), move `Template library` under `Themes`, add `theme` sub-label |
| `cms/admin/src/shell/AdminShell.tsx` | Modify | Route `themes` `library` sub-view `activeParentId` to `'themes'` |
| `cms/admin/src/App.tsx` | Modify | Pass `themeRevision` to `<PatternsPage />` (retaining `<= 879` LOC) |
| `cms/admin/src/features/library/TemplateLibraryPage.tsx` | Modify | Retire duplicate `Synced patterns` tab; keep `Theme templates` & `Site overrides` in Style A with cross-link to `#/patterns` |
| `cms/admin/src/features/README.md` | Modify | Update `patterns/` and `library/` feature inventory descriptions |
| `cms/admin/src/builder/SyncedPatternsTab.tsx` | Modify | Replace `.btn-primary` & raw alert with `AdminButton` & `AdminAlert` |
| `cms/scripts/check_admin_style_a.py` | Modify | Remove `SyncedPatternsTab.tsx` from `FROZEN_BTN_CLASS_CAPS`; remove `'patterns'` and `'library'` from `BASELINE_FEATURE_DIRS` |
| `cms/admin/scripts/test-admin-navigation.mjs` | Modify | Update navigation tests for `#/patterns/theme`, `#/appearance/library?tab=patterns` redirect, and moved `Template library` under `Themes` |
| `cms/l10n/{opendash.pot,vi.po,error_codes.json}` | Modify | Add/update English + Vietnamese translations and error messages (if any added) |
| `docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md` | Modify | Document unified Patterns Hub & moved Template Library under Themes |
| `cms/scripts/{admin_sidebar_ia_e2e.py,studio_ux_polish_e2e.py}` | Modify | Update sidebar & `#/patterns/new` CTA assertions (`Create & open in Visual Studio`, `Template library` under `Themes`) |
| `cms/scripts/patterns_inline_editor_e2e.py` | Create | Chrome Playwright E2E covering CUJ-01 through CUJ-05 on Desktop `1440x900` & Mobile `390x844` |

### Slice S01: Backend Pattern API Upgrades (`0` Migrations)

- **Dependencies:** None (baseline `3b4bf942`).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/patterns.rs`
  - `cms/crates/opendash-engine/src/storage/patterns/theme_library.rs`
  - `cms/scripts/run-tests.py` (register `storage/patterns/` -> `builder`)
  - `cms/crates/opendash-server/src/routes/patterns.rs`
  - `cms/crates/opendash-server/src/app.rs`
  - `cms/crates/opendash-server/src/routes/README.md`
  - `cms/scripts/check-standards.py`
  - `cms/crates/opendash-server/tests/ops/writer_barrier.rs`
  - `cms/crates/opendash-server/tests/builder/pattern_private_crud.rs`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
  - `cms/l10n/error_codes.json`
- **Acceptance Criteria:**
  - `GET /api/admin/patterns/{id}` returns `referencing_entries` (top `50` `{ id, type_key, title }`), while `GET /api/admin/patterns` omits `referencing_entries` and still omits `document`.
  - `POST /api/admin/patterns` (`pattern_create` with `State(state): State<AppState>`) accepts optional `document: BuilderDocument`, validates against `BuilderContextTarget::Pattern` + HTML policy + media/block refs (`Some(&default_locale)`) + no nested `core/pattern-ref`/`core/list`, persists normalized AST + media refs + revision #1 at `v1`, and enforces `DefaultBodyLimit::max(MAX_BUILDER_JSON_BYTES + 16 * 1024)` inside `routes::patterns::router()` single `MethodRouter`.
  - `PUT /api/admin/patterns/{id}` enforces `PatternUpdateInput` (metadata-only, `4096` byte limit).
  - `POST /api/admin/patterns/{id}/duplicate` enforces `AdmittedMutation` + `require_admin_with_csrf`, clones metadata & `BuilderDocument` (`NULL` document maps cleanly to `BuilderDocument::empty()`) with unique `... (Copy)` title and `...-copy[-N]` slug at `v1` (`201 Created`, `ETag: "v1"`), and passes `writer_barrier.rs`.
  - `app.rs` stays `<= 883` LOC and `check-standards.py` passes with `'routes/patterns.rs'` in `router_files`.
  - All timestamps written by `storage/patterns.rs` use `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`.
  - New tests in `pattern_private_crud.rs` pass.
- **Rollback:** Revert the Slice S01 commit; zero SQL schema changes exist to unwind.

### Slice S02: Frontend Pattern API, Pure Document Helpers & Preview Frame Hardening

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/api/patterns.ts`
  - `cms/admin/src/features/editor/singleEditHelpers.ts`
  - `cms/admin/src/features/revisions/useStudioMode2Actions.ts`
  - `cms/admin/src/builder/BuilderPreviewFrame.tsx`
  - `cms/admin/src/studio/StudioPreviewPane.tsx`
  - `cms/admin/src/features/patterns/patternDocumentHelpers.ts`
- **Acceptance Criteria:**
  - `api/patterns.ts` exports updated `PatternRecord`, `PatternInput`, and `duplicatePattern`.
  - `singleEditHashForEntry` lives once in `singleEditHelpers.ts` and is re-exported cleanly by `useStudioMode2Actions.ts`.
  - `BuilderPreviewFrame` supports `allowTrustedScripts` (including `useEffect` deps and `iframe` `key`) without injecting Studio editing bridges, emits zero `<script>` tags when `interactive={false} && !allowTrustedScripts`, and `StudioPreviewPane.tsx` passes `allowTrustedScripts={true}` so Studio Mode 1 retains runtime scripts.
  - `patternDocumentHelpers.ts` is pure TypeScript (`<= 300` LOC) handling single-block detection, AST preservation, JSON/schema/Pattern-context validation, block tree summarization, and slug resolution.
  - `npm --prefix cms/admin run typecheck` passes.
- **Rollback:** Revert the Slice S02 commit.

### Slice S03: 2-Column Style A Pattern Editor (`#/patterns/new` & `#/patterns/:id/edit`)

- **Dependencies:** Slice S02.
- **File Ownership:**
  - `cms/admin/src/features/patterns/PatternEditorWorkspace.tsx`
  - `cms/admin/src/features/patterns/PatternContentSection.tsx`
  - `cms/admin/src/features/patterns/PatternEditorSidebar.tsx`
  - `cms/admin/src/features/patterns/PatternPreviewPane.tsx`
- **Acceptance Criteria:**
  - `#/patterns/new` and `#/patterns/:id/edit` render directly on `#fafafa` canvas with `<AdminPageHeader>` + `xl:grid-cols-12` flat white cards (`bg-white` without `shadow-*`).
  - `Private slug` is visible & editable on both `#/patterns/new` and `#/patterns/:id/edit`, resolving `409` conflicts without losing input.
  - `Content / HTML` edits `core/html` or `core/text` inline (respecting `useUnfilteredHtmlEnabled()`) for empty or single-root patterns and shows a block summary + Studio/JSON shortcuts for multi-block patterns.
  - `Builder JSON` validates `BuilderDocument` v1 live, disables `Save changes` on errors, and syncs cleanly with `Content / HTML` and debounced (`350ms`) `Live Preview` (`BuilderPreviewFrame` + Desktop/Tablet/Mobile switcher).
  - `Save changes` (`Ctrl/Cmd+S`) chains metadata + builder CAS versions cleanly, `Discard changes` reverts unsaved edits, `Delete pattern` works even while dirty, `Referenced by` links via `singleEditHashForEntry`, `401` drafts survive re-login, and errors use `<AdminAlert tone="error">`.
  - `PatternEditorWorkspace.tsx` stays `<= 600` LOC (split preview subcomponent into `cms/admin/src/features/patterns/PatternPreviewPane.tsx` if approaching ~520 LOC).
- **Rollback:** Revert the Slice S03 commit.

### Slice S04: Patterns Hub, IA Deduplication, Style A Cleanup & E2E Acceptance

- **Dependencies:** Slice S03.
- **File Ownership:**
  - `cms/admin/src/features/patterns/PatternsPage.tsx`
  - `cms/admin/src/features/patterns/PatternListTab.tsx`
  - `cms/admin/src/features/patterns/ThemePatternsTab.tsx`
  - `cms/admin/src/shell/router.ts`
  - `cms/admin/src/shell/AdminShellMenu.tsx`
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/App.tsx`
  - `cms/admin/src/features/library/TemplateLibraryPage.tsx`
  - `cms/admin/src/features/README.md`
  - `cms/admin/src/builder/SyncedPatternsTab.tsx`
  - `cms/scripts/check_admin_style_a.py`
  - `cms/admin/scripts/test-admin-navigation.mjs`
  - `cms/l10n/{opendash.pot,vi.po}`
  - `docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md`
  - `cms/scripts/{admin_sidebar_ia_e2e.py,studio_ux_polish_e2e.py,patterns_inline_editor_e2e.py}`
- **Acceptance Criteria:**
  - `Appearance -> Patterns` houses the 3-tab hub (`My patterns`, `Theme patterns`, `Cloud library`) with search/filter/sort, `formatSiteDate`, `AdminEmptyState`, quick actions (`Edit`, `Visual Studio`, `Duplicate`, `Export Cloud ZIP` preserving `PR #718`'s `exportCloudPackageZip('pattern', id)` from `../../api/cloudLibrary.ts`, `Delete` — and preserving `Export Cloud ZIP` in `PatternEditorWorkspace` sidebar actions), and Theme Pattern preview + `"Save copy to My Patterns"`.
  - `TemplateLibraryPage` (`#/appearance/library`) removes duplicate `Synced patterns`, lives under `Appearance -> Themes`, redirects `?tab=patterns` -> `#/patterns`, and links to `#/patterns`.
  - `SyncedPatternsTab.tsx` uses `AdminButton`/`AdminAlert` (`0` `.btn-primary`); `SyncedPatternsTab.tsx`, `'patterns'`, and `'library'` are removed from `check_admin_style_a.py` exemptions, and `check_admin_style_a.py` passes `100%`.
  - Every new/modified `.tsx`/`.ts` file (except `App.tsx` within `879`) is `<= 600` LOC.
  - `check-i18n.mjs --strict` passes (`0` failures), `npm --prefix cms/admin run test:nav` passes, and Chrome Playwright E2E passes on `1440x900` & `390x844` with zero horizontal overflow, console errors, or CSP violations.
- **Rollback:** Revert the Slice S04 commit.

### Verification Plan

1. **Between Intermediate Slices (Tier 0 only — no full build/test):**
   - `python cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck`
2. **Final Feature Verification (single Tier 1 batch after `git fetch origin main && git merge origin/main`):**
   - `python cms/scripts/check-tier1-fast.py`
   - `python cms/scripts/check-standards.py --self-test`
   - `python cms/scripts/check-plans.py --self-test`
   - `python cms/scripts/check_admin_style_a.py --self-test`
   - `node cms/scripts/check-i18n.mjs --strict`
   - `npm --prefix cms/admin run build`
   - `npm --prefix cms/admin run test:nav`
   - `python cms/scripts/run-tests.py --changed --runner nextest` (covering `pattern_private_crud`, `pattern_library`, `pattern_references`, `writer_barrier`, `cloud_template_library`)
   - Chrome Playwright E2E on isolated site root & ephemeral port:
     - `python cms/scripts/patterns_inline_editor_e2e.py --binary ... --artifact-dir ...`
     - `python cms/scripts/admin_sidebar_ia_e2e.py --binary ... --artifact-dir ...`
     - `python cms/scripts/studio_ux_polish_e2e.py --binary ... --artifact-dir ...`
     - `python cms/scripts/cloud_template_library_e2e.py --binary ...`
   - Compact `/egm-drift-report` on `feat/patterns-inline-editor` and `git diff --check`.
3. **Tier 2 (`--release`):** Deferred to batched release verification per `AGENTS.md`.
