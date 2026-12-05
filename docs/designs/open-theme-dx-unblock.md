# Open Theme DX & Limits Unblock (WordPress-Parity Authoring)

**Status:** Draft
**Author:** Orion / Elephant
**Created:** 2026-12-05
**Last Updated:** 2026-12-05
**Approved By:** Pending Owner review
**Approval Evidence:** Pending Gate 4 Owner approval in conversation
**Goldfish Review:** Round 1 completed & resolved (`egm-design` + `egm-codebase-details` · 2026-12-05 · `0` remaining Blocker/Major; see [report](reviews/open-theme-dx-unblock/goldfish_review_report.md))
**Migrations:** 0 (zero SQL migrations / zero schema object delta)
**New Dependencies:** 0 (reuses existing workspace crates and internal helpers `crate::media::decode_base64` and `crate::storage::plugin_db::encode_base64`)
**Target Branch / Worktree:** `feat/open-theme-dx-unblock` (`../worktrees/orion-open-theme-dx-unblock`)

---

## 1. Context & Problem Statement

OpenDash CMS aims to deliver a **WordPress-parity open theme authoring experience** where both human developers and AI agents can build rich, multi-section, media-heavy themes freely without hitting artificial CMS bottlenecks. Although Package 1 unlocked trusted Jinja2 templates (`loader_templates`, `functions.js`, `od_query`, `theme.json` declarations), a deep codebase audit surfaced six sets of artificial limits and ergonomics gaps across `opendash-core` and `opendash-server`:

1. **Custom Theme Blocks Still Run Through Strict `csec`, Lack Loader Includes & Lack Owner Isolation:**
   - `cms/crates/opendash-server/src/theme/package.rs#L182,L286` (`collect_package_blocks` / `collect_package_blocks_detailed`) validates theme custom blocks via `validate_block_template_csec_with_policy(...)`. Meanwhile, `file_editor_validation.rs#L347,L403`, `storage/page/read.rs#L21,L251` (`sync_owner_blocks_with_policy_in_tx`), `storage/plugin/write.rs#L19`, and `page/render.rs#L45-L100` (`BlockTemplateCache::get_or_validate_with_policy` + `compile_block_template_base_env` in `template_sec/policy/block_render.rs#L155-L163`) compile without `loader_templates`, and `BlockTemplateCache` (`page/cache_types/cache.rs#L11-L18`) keys only on `(block_id, source_digest, epoch, supports_children, policy_digest)` without distinguishing `ResourceOwner::Theme` from `ResourceOwner::Plugin`.
   - `theme/types.rs#L160` and `file_editor_validation.rs#L140` also validate blocks **before** `collect_loader_templates` (`theme/auto_discover.rs#L159`), and `theme/types.rs#L221-L229,L497-L503` rejects auxiliary partial files in `blocks/<slug>/`.
2. **Tight Artificial Caps, Missing Route Limits & Naming Limits Blocking Real-World Themes:**
   - **Block IDs (`cms/crates/opendash-core/src/id.rs#L89-L96`):** `valid_namespaced_block_id` hardcodes `32` chars for both `namespace` and `name` (`theme/package.rs#L159,L229` & `file_editor_validation.rs#L315` also enforce `32`), even though `validate_package_id` (`id.rs#L109-L126`) permits `64`-char `theme_id`s.
   - **Custom Block Count (`theme/package.rs#L156,L222`, `plugin/package_stored.rs#L32`):** Hard cap of `32` blocks in `collect_package_blocks*` (must stay `32` for plugins while lifting for themes).
   - **Package Upload & File Caps (`cms/crates/opendash-server/src/package.rs#L13-L21`, `app.rs#L498,L504,L516,L854`, `cli_dev.rs#L14,L437`, `theme/package.rs#L3-L82,L314,L502`):** Although `V2_MAX_THEME_ZIP_BYTES` (`25 MiB`) exists at `package.rs#L17`, `parse_theme_zip_detailed`, `check_theme_path_detailed`, and `app.rs#L498,L504` enforce `V2_MAX_ZIP_BYTES` (`8 MiB`), while `cli_dev.rs#L14` enforces `MAX_THEME_PACK_BYTES = 32 MiB`. Root/partials/patterns `.html`/`.json` files are capped at `V2_MAX_TEXT_BYTES` (`256 KiB` — also repeated in `storage/patterns.rs#L411,L429`, `storage/theme/write.rs#L296`, `dev_mode/types.rs#L182`, `dev_mode/service.rs#L170,L483`). Meanwhile `routes/api_v1/themes.rs#L39-L52` sets **no** `DefaultBodyLimit`, so `/api/v1/themes/{slug}/files/{*path}` and `/files/batch` inherit `app.rs#L854`'s global **`MAX_ZIP_BYTES` (`64 KiB`, `theme/types.rs#L27`)**, breaking large CSS/JS/binary uploads! And `theme/auto_discover.rs#L83-L134` rejects non-dot root `*.md` / `*.txt` documentation files outside `README.md` / `CHANGELOG.md` / `LICENSE*`.
   - **Manifest / Design / Schema Caps:** `styles`/`scripts` (`enqueue.rs#L293`, `64`), `recent_posts_limit` (`enqueue.rs#L106`, `1..=24`), `ThemeDesignTokens` (`design_tokens.rs#L73`, `200`), `icons.rs#L204-L205` (`256` icons, `32 KiB`), `block_schema` (`mod.rs#L23-L25`, `12` presets / depth `2` / `8` nodes; `validate.rs#L121`, `32` tokens), `field_groups` (`theme/resolver.rs#L126`, `16`), and batch file writes (`storage/theme/batch_ops.rs#L22-L23`, `50` files / `4 MiB`). Note: all shared `V2_MAX_ZIP_BYTES`/`V2_MAX_TEXT_BYTES`/`V2_MAX_RASTER_BYTES`/`V2_MAX_THEME_ASSET_TEXT_BYTES` constants remain untouched for plugins/backups (`plugin/package.rs`, `snapshot_exec.rs`) to preserve Non-Goals.
3. **Missing WordPress Root Template Aliases:**
   - `parse_root_template_filename` (`cms/crates/opendash-core/src/theme/auto_discover.rs#L118-L186`) lacks `front-page.html`, `home.html`, `category.html`, `category-<slug>.html`, `tag.html`, and `tag-<slug>.html`.
4. **No Binary Theme File API & Silent Studio Override Shadowing:**
   - Theme file endpoints (`routes/themes/file_editor.rs`, `routes/api_v1/themes.rs`, `routes/mcp_http/tools_theme.rs`) reject reading binary assets (`415`) and reject binary writes in `validate_put_candidate_with_extra_loader` (`file_editor_validation.rs#L204-L235` fails if `!class.editable` or non-UTF-8), clamping reads to `V2_MAX_THEME_ASSET_TEXT_BYTES` (`2 MiB`).
   - Active `template_overrides` rows silently shadow disk edits (unconditionally for `Part`s in `resolve_template_2axis_on_connection.rs#L12-L16`, and whenever a root template/`page_layout` parses as a builder layout via `parse_optional_layout_region` in `root_render.rs#L70-L78`), with zero visibility in `list_files`/`put_file`/`batch_write_files` and no bulk reset endpoint.
5. **Limited `od_query` Filtering, Sorting & Pagination + Missing SQL Field-ACL Checks:**
   - `storage/template_queries/{args.rs,queries.rs,bridge.rs}` clamps `limit` to `(1, 100)` (`args.rs#L64`), offers 5 fixed sorts, lacks `where`/`field_filters`, `include_ids`/`exclude_ids`, custom field sorting, and `od_query_page`. Critically, `ENTRY_SELECT_FROM` (`queries.rs#L19-L33`) omits `t.declaration_state = 'declared'` and relies on post-query hydration (`entry_view.rs#L261-L316`) for `PublicExposure::Public`, so SQL filtering/sorting on `values_json` must explicitly validate fields against `EffectiveContentSchema` before building SQL.
6. **Stale Machine-Readable Schemas & AI Docs:**
   - `cms/crates/opendash-core/src/schemas.rs#L5-L54,L242`: `schema_json_for_kind("block")` lists nonexistent keys (`block_id`, `template`) instead of `BlockSchema` (`#[serde(deny_unknown_fields)]` in `block_schema/mod.rs#L70-L94`), and `schema_json_for_kind("theme")` omits most of `ThemeManifest` (`declarations.rs#L317-L385`). `.agents/skills/opendash-theme-authoring/` (`SKILL.md` + `references/*.md`) mirrors stale limits (`<= 32` block slug).

---

## 2. Architecture & Design

### Track A — Trusted Theme Custom Blocks, Helper Partials & Owner Isolation
- **Strict Owner Isolation (Plugin vs Theme):**
  - Keep **plugin** blocks (`ResourceOwner::Plugin`) strictly isolated via `validate_block_template_csec_with_policy` (`csec`) and loader-free `compile_block_template_base_env` (fix `storage/page/read.rs#L21,L251` and `storage/plugin/write.rs#L19` so `"plugin"` blocks never bypass `csec`, and ensure `page/render.rs#L45-L99` dispatches `Plugin` blocks through `csec` + loader-free compilation).
  - Parameterize `collect_package_blocks` & `collect_package_blocks_detailed` with `max_blocks: Option<usize>` (passing `Some(32)` from `plugin/package.rs#L415` / `plugin/package_stored.rs#L32` and `Some(256)` from themes).
- **Helper Partials Under `blocks/<slug>/` & Loader-First Pipeline:**
  - Allow `blocks/<slug>/block.json`, `blocks/<slug>/render.html`, plus helper **`blocks/<slug>/*.html`** partial templates (excluding nested subdirs or non-`.html` assets; static CSS/JS/images/SVG remain under `assets/` so `valid_theme_asset_path` & `readable_asset` stay uniform with zero unservable files).
  - Register `blocks/<slug>/*.html` across `theme_entry_cap_and_allowlist`, `theme/types.rs#L221-L229` (`declared`), `file_editor_fs.rs#L126` (`classify_file` as `"block_partial"`/`editable`), `file_editor.rs::load_syncable_disk_pkg`, `file_editor_validation.rs`, `storage/theme/live_bundle_builder.rs::strip_incomplete_blocks`, and `storage/theme/editor_sync.rs::prepare_theme_sync`.
  - Reverse validation order in `theme/types.rs#L160` and `file_editor_validation.rs#L140` so `collect_loader_templates` (`partials/`, `macros/`, `blocks/<slug>/*.html`) is built **before** validating blocks! Keep root route templates and `templates/plugins/` **excluded** from the custom block loader.
- **Trusted Block Validation & Render Wiring:**
  - Update `template_sec/block_validator.rs` with `validate_block_template_trusted_with_loader`: installs `install_trusted_loader` over scoped theme `loader_templates`, renders/compiles with `render_eval` depth bounds, and validates **every** reachable `blocks/<slug>/*.html` (and theme loader template) for `contains_forbidden_block_marker` (`OD_*` nonce prefix spoofing), `validate_trusted_rendered_style_tags` (`</style` breakout), and recursive `children_html` variable references when `supports_children == false`.
  - Extend `BlockTemplateCache` (`page/cache_types/cache.rs#L11-L18`) key tuple with `(owner_is_theme: bool, loader_digest: String)` (computed from `active_theme.revision_digest` + `loader_fingerprint_suffix` — NOT non-existent `content_digest`!) and add `BlockTemplateCache::clear(&self)`.
  - Extract helper `storage/builder/context_and_lists/builder_loader_ext.rs` (keeping `builderrendercontext.rs` below `599` LOC) to carry `block_loader_templates` + `block_loader_digest`, and thread them through `page/node_renderer.rs#L126`, `page/loop_declarative.rs#L67`, `dev_mode/types.rs#L351`, and `storage/page/read.rs#L236-L259` (`activate_revision.rs`, `editor_sync.rs`, `storage/theme/write.rs`).

### Track B — Dedicated Theme Caps, Body Limits & Naming Hygiene
All new limits use **dedicated theme constants** in `cms/crates/opendash-server/src/package.rs` & `theme/package_limits.rs` — **never mutating** plugin/backup constants (`V2_MAX_ZIP_BYTES`, `V2_MAX_TEXT_BYTES`, `V2_MAX_RASTER_BYTES`, `V2_MAX_THEME_ASSET_TEXT_BYTES`, `MAX_ACTIVE_ASSET_BYTES = 512 KiB` for `.svg`/`.webmanifest`):

| Surface | Target File(s) | Old Cap | New Theme Cap |
| --- | --- | --- | --- |
| Block ID namespace & name segment | `opendash-core/src/id.rs#L89-L96`, `theme/package.rs#L159,L229`, `file_editor_validation.rs#L315` | `32` chars | `64` chars (`valid_kebab_segment_with_limit(..., 64)`) |
| Custom blocks per theme (plugins stay `32`) | `theme/package_limits.rs`, `theme/package.rs#L156,L222` | `32` | `256` |
| Theme ZIP archive (`POST/PUT` + CLI pack) | `package.rs`, `app.rs#L498,L504`, `theme/package.rs#L314,L502`, `cli_dev.rs#L14` | `8 MiB` (`32 MiB` CLI) | `64 MiB` (`V2_MAX_THEME_ZIP_BYTES`) |
| Theme decoded total bytes & file count | `package.rs`, `theme/package.rs`, `file_editor_validation.rs` | `64 MiB` / `1024` files | `128 MiB` / `4096` files |
| Theme `.html`, `theme.json`, `block.json`, `functions.js`, `l10n/*.{pot,po}`, `patterns/*.json` | `package.rs`, `theme/package.rs`, `storage/patterns.rs`, `storage/theme/write.rs`, `dev_mode/{types,service}.rs`, `file_editor_fs.rs` | `256 KiB` (`V2_MAX_TEXT_BYTES`) | `2 MiB` (`V2_MAX_THEME_TEMPLATE_TEXT_BYTES`) |
| Theme `assets/*.{css,js,json,map}` text code | `package.rs`, `theme/package.rs`, `file_editor.rs`, `file_editor_fs.rs`, `api_v1/themes.rs`, `tools_theme.rs` | `2 MiB` | `8 MiB` (`V2_MAX_THEME_ASSET_CODE_BYTES`) |
| Theme binary assets (raster/font/ico/mp4/webm) | `package.rs`, `theme/asset_validation.rs`, `theme/package.rs` (`assets/*.svg`/`.webmanifest` stay `512 KiB`) | `8 MiB` (`16 MiB` video) | `16 MiB` (`V2_MAX_THEME_BINARY_BYTES`) |
| Enqueue `styles` & `scripts` / `recent_posts_limit` | `opendash-core/src/theme/enqueue.rs#L106,L293` | `64` / `1..=24` | `256` / `1..=200` |
| Design tokens / icons / block schema / field groups | `design_tokens.rs#L73`, `icons/`, `block_schema/{mod.rs,validate.rs}`, `theme/resolver.rs#L126` | `200` / `256` (`32 KiB`) / `12`, `d=2`, `n=8`, `32` / `16` | `1000` / `1024` (`128 KiB`) / `64`, `d=6`, `n=64`, `128` / `64` |
| Batch theme write | `storage/theme/batch_ops.rs#L22-L23` | `50` files / `4 MiB` | `200` files / `16 MiB` |
| HTTP `/api/v1/themes/*` & Admin file body caps | `routes/api_v1/themes.rs#L39-L52`, `app.rs#L516` (vs `app.rs#L854` `64 KiB` global!) | `64 KiB` (`/api/v1`) / `2 MiB+64K` (Admin) | `24 MiB` (`DefaultBodyLimit` explicit on file/batch routes) |
| `/mcp` JSON-RPC body limit | `routes/mcp_http/mod.rs#L29` | `4 MiB` | Unchanged `4 MiB` (binary MCP file I/O capped at `2.5 MiB` decoded; >`2.5 MiB` directs to REST `/api/v1`) |

- **Error Message & Case/Ignore Rules:** Update every hardcoded cap string alongside constants (and tests asserting them). Extend `is_ignored_theme_entry` (`theme/auto_discover.rs#L83-L106`) to ignore root-level `*.md` / `*.txt` strictly gated by `!norm.contains('/')` (preserving rejection of `assets/README.md`). Add canonical `to_ascii_lowercase()` path collision check in `theme/package.rs` while keeping case-preserving filenames under `assets/` and structural keys clean.

### Track C — WordPress Root Template Aliases (Zero SQL Migrations)
- **Read-Only `FrontPage` & `Home` Templates (Zero Migrations Constraint):**
  - Because `cms/migrations/0064_entry_author_and_override_scope.sql#L12-L17` enforces `CHECK (target_kind IN ('page', 'page_layout', 'single', 'single_custom', 'archive', 'taxonomy', 'singular', 'index', 'not_found', 'search', 'part'))`, **keep `0` SQL migrations** by explicitly marking `FrontPage` and `Home` as **non-Studio-overridable theme templates**:
    - `list_studio_targets.rs#L54-L62,L148-L169`, `template_document_in_tx`, `save_typed_override_outcome_fenced`, `template_overrides_put`, and `studio_preview` omit `FrontPage`/`Home` from Studio persistence targets and reject direct `override` saves on `front_page`/`home` with a clear `ApiError::bad_request` directing users to edit the Page/Parts instead (`template_overrides` table untouched!).
    - `resolve_template_2axis_on_connection` reads `active.templates["front_page"]` / `active.templates["home"]` directly from the verified theme revision.
- **`TemplateCandidateKind` & Auto-Discovery (`declarations.rs`, `wp_aliases.rs`, `auto_discover.rs`):**
  - Add `FrontPage` (`"front_page"`) and `Home` (`"home"`) to `TemplateCandidateKind` (`canonical_key()` returns `"front_page"` / `"home"`).
  - Add WP root filename parser helpers in `opendash-core/src/theme/wp_aliases.rs`:
    - `front-page.html` → `FrontPage`, `home.html` → `Home`
    - `category.html` → `Taxonomy { taxonomy: "category" }` (`taxonomy:key:category`), `category-<slug>.html` → `taxonomy:key:category:slug:<slug>`
    - `tag.html` → `Taxonomy { taxonomy: "tag" }`, `tag-<slug>.html` → `taxonomy:key:tag:slug:<slug>`
  - Enforce duplicate-target rejection (`category.html` + `taxonomy-category.html`, `tag.html` + `taxonomy-tag.html`, and `-<slug>` pairs) plus empty slug rejection (`category-.html`, `tag-.html`). Explicit `theme.json` declarations still take precedence.
- **Public Candidate Ordering, `EntryContentRule` & Enqueue Parity:**
  - `storage/overrides/candidates/publictemplatecontext.rs`: add `Homepage { page_layout_key }` (`[PageLayout?, FrontPage, Page]` used by `render_entry_response_with_cache.rs#L58-L67` when `is_home == true` and `entry_lookup.rs#L219` / `preview_resolution.rs`), update `Index` (`[FrontPage, Home, Archive("post"), Index]`), and update `Archive { content_type }` when `"post"` (`[Home, Archive("post"), Archive, Index]`).
  - Fix `enqueued_for_route.rs#L285-L312` so `Home` is NOT displaced after `Archive("post")` by `.partition(|c| c.content_type.is_some())`; derive `EnqueueCondition::Home` at `L542` when `home`/`front_page` resolved; set `PublicAdminBarContext.template_key` dynamically in `routes/public.rs#L249-L250` and `index_home_render.rs#L306`.
  - Set `TemplateEditPolicy::for_target` (`builder/template_edit_policy.rs#L66-L85`) for `FrontPage` to **`OptionalMaxOne`** (`0` content slots valid for blog-loop `front-page.html`, `1` valid for static front page `{{ od_content() }}`), `Home` matching `Index`/`Archive`.
  - Wire every exhaustive `TemplateCandidateKind` match site (`builder/validation/types.rs`, `block_schema/validate.rs`, `theme/{source_graph,part_sources,source_validation}.rs`, `storage/overrides/{part_sources,part_usage,root_render,preview_edit_context,template_preview_data,studio_preview,candidates/preview_placeholders,candidates/list_studio_targets}.rs`, `routes/seo.rs`).

### Track D — Secure Binary Theme File I/O, Batch Caps & Override Reset
1. **Binary Security & Validation (`theme/asset_validation.rs`, `routes/themes/binary_payload.rs`, `file_editor_validation.rs`):**
   - Implement `decode_base64_bounded(input, max_bytes)` checking encoded length upfront before calling/reusing `crate::media::decode_base64` (`media/ingest.rs#L170`), plus `crate::storage::plugin_db::encode_base64` (`exec.rs#L52`).
   - Refactor `validate_put_candidate_with_extra_loader` (`file_editor_validation.rs#L204-L235`) so `class.binary` inside `assets/*` (including `assets/screenshot.{png,jpg,jpeg,webp}` — NO root `screenshot.*`) routes to `validate_binary_asset_bytes` instead of failing `!class.editable` / `from_utf8`.
   - Enforce **magic-byte verification** across `.png`, `.jpg`/`.jpeg`, `.webp`, `.gif`, `.ico`, `.woff`, `.woff2`, `.ttf`, `.otf`, `.mp4`, `.webm`, `.mo` (both on upload & in `theme/package.rs` ZIP/folder checks!), keep `assets/*.svg` bounded at `MAX_ACTIVE_ASSET_BYTES` (`512 KiB`) with active XSS sanitization (`<script>`, `on*`, `javascript:`, `<foreignObject>`), and enforce `V2_MAX_THEME_BINARY_BYTES` (`16 MiB`).
2. **HTTP & MCP File I/O Consistency:**
   - Deduplicate `PutFileBody` (`file_editor_fs.rs#L34-L38` + `api_v1/themes.rs#L242-L246`) into `routes/themes/binary_payload.rs` (`{ content?: String, content_base64?: String }`, strict XOR).
   - Keep `"size"` unchanged in JSON read/write responses (`file_editor.rs#L161`, `api_v1/themes.rs#L234`, `tools_theme.rs#L258`) for 100% backwards compatibility, adding `"encoding": "base64"` + `"content_base64"` on binary reads (`class.binary` or `?encoding=base64`) instead of `415`.
   - Update `BatchFileOp` (`storage/theme/batch_ops.rs#L27-L31`) with `content_base64: Option<String>` (XOR with `content` & `delete`), caps `200` files / `16 MiB`. Attach `DefaultBodyLimit::max(24 * 1024 * 1024)` to `/api/v1/themes/{slug}/files/{*path}`, `/api/v1/themes/{slug}/files/batch`, and `/api/admin/themes/{theme_id}/files/{*path}` (`app.rs#L516`); leave `/mcp` at `4 MiB` with `2.5 MiB` decoded cap on MCP tools redirecting >`2.5 MiB` files to REST. Update `api_v1/themes.rs` & `tools_theme.rs` to call `*_with_extra_loader` cleanly and update MCP schemas in `routes/mcp_http/dispatch.rs#L196-L198` (remove non-applicable `mcp/tools.rs`).
3. **Studio Override Awareness & Scoped Transactional Reset (`storage/theme/override_awareness.rs`, `storage/overrides/theme_override_ops.rs`):**
   - Load active `template_overrides` for `base_theme_scope` inside `storage/` (preserving zero SQL in `routes/`). In `list_files`, load resolved manifest keys to map `rel_path` <-> `canonical_target_key`, accurately distinguishing unconditional `Part` shadowing (`resolve_template_2axis_on_connection.rs#L12-L16`) from layout-region root/`page_layout` shadowing (`root_render.rs#L70-L78`). Emit non-blocking `shadowed_by_studio_override` warnings on writes.
   - Add `POST /api/admin/themes/{theme_id}/overrides/reset`, `POST /api/v1/themes/{slug}/overrides/reset`, and MCP `reset_theme_studio_overrides` (`routes/mcp_http/dispatch.rs` + `tools_theme.rs` / `routes/api_v1/themes_overrides.rs`):
     - Require `AdmittedMutation`, `ApiScope::DesignWrite` + `record_bearer_audit` (on v1/MCP; admin session + origin/CSRF on `/api/admin`), AND explicit `{ confirm?: bool, target_keys?: string[] }` (`confirm == true` OR non-empty `target_keys`).
     - Run `BEGIN IMMEDIATE` inside `storage/overrides/theme_override_ops.rs` deleting rows strictly matching `base_theme_scope = ?` (`0064`; cascading `template_override_media_refs` via `0062`), commit, then bump `SiteCacheEpoch::global().bump()` + `BlockTemplateCache::global().clear()`.

### Track E — Secure Rich `od_query` & `od_query_page`
- **Fail-Closed Field ACL & JSON Path Safety (`storage/template_queries/field_filters.rs`):**
  1. Fix `ENTRY_SELECT_FROM` (`queries.rs#L25-L32`) to require `t.declaration_state = 'declared'`.
  2. Fail closed with explicit MiniJinja error if `where`/`field_filters` or `sort: "field:<key>"` is passed without `type_key: Some(...)`.
  3. Load `EffectiveContentSchema` via `load_effective_content_schema_in_tx` (`storage/content/type_catalog.rs#L3`) and authorize EVERY field key against the exact `ordered_public_field_defs_for_entry` predicate (`entry_view.rs#L261-L316`): matches `valid_snake_key`, `EffectiveFieldStatus::Active`, `!is_ui_only()`, non-`FieldType::Secret`, `PublicExposure::Public`, `min_view_role <= FieldRole::Editor`, and at least one group with `!is_restricted_to_admin_only(&grp.location)`.
  4. Validate operator compatibility with `FieldType`; support `eq`, `ne`, `lt`, `lte`, `gt`, `gte`, `in`, `not_in`, `contains`, `starts_with`, `exists` + flat scalar shorthand; bind JSON paths as `$."<key>"`; reuse existing `queries.rs#L104-L115` `escape_like_pattern` + `ESCAPE '\'`; cap at `8` filter clauses, `64` `in`/`not_in` items, `200` `include_ids`/`exclude_ids` (`include_ids == []` short-circuits empty).
- **Dynamic QueryBuilder, Sorting & Pagination:**
  - Switch `queries.rs` to `sqlx::QueryBuilder` sharing one filter builder between item queries and `od_query_page` `COUNT(*)`. Add `"title_desc"`, `"random"` (bypasses `TemplateQueryBridge::cached_or_query` so multiple calls stay random!), and `"field:<key>[:asc|:desc]"` (`NULLS LAST` + `e.id DESC` tie-breaker). Raise `limit` / `per_page` `.clamp(1, 200)` (`args.rs#L64`). Include all new args in `QueryEntriesSpec::cache_key`.

### Track F — Accurate Machine Schemas, OpenAPI & Skill Sync
- `cms/crates/opendash-core/src/{schemas.rs,schemas_theme_block.rs (new)}`:
  - Sync `schema_json_for_kind("block")` strictly to real `BlockSchema` (`#[serde(deny_unknown_fields)]`: `schema_version`, `id`, `title`, `category`, `icon`, `render`, `supports_children`, `allowed_parents`, `allowed_children`, `allowed_contexts`, `default_children`, `presets`, `fields`).
  - Sync `schema_json_for_kind("theme")` strictly to real `ThemeManifest` (`manifest_version`, `theme_id`, `name`, `version`, `default_locale`, `text_domain`, `templates`, `parts`, `part_formats`, `part_editor`, `page_layouts`, `patterns`, `assets`, `styles`, `scripts`, `options`, `menus`, `sample`, `declarations`, `field_groups`, `admin_extensions`, `description`, `author`, `homepage`, `license`, `tags`, `screenshot`, `core_tailwind`, `tailwind`, `recent_posts_limit`, `functions`, `design_tokens`).
  - Update `ai_docs_markdown()` (`schemas.rs#L242`) with `od_query`/`od_query_page` (`type_key` + `PublicExposure::Public` requirement), `FrontPage`/`Home` read-only Studio semantics, REST `24 MiB` vs MCP `2.5 MiB` binary limits, and `/overrides/reset`.
- `cms/crates/opendash-server/src/routes/api_v1/openapi.rs#L60-L69`: register `/api/v1/themes/{slug}/overrides/reset` (`x-scope: "design:write"`) and document `encoding`/`content_base64` on `/files/{*path}` and `/files/batch`.
- `.agents/skills/opendash-theme-authoring/{SKILL.md,references/*.md,scripts/*.py}`: sync all caps, block schemas, WP aliases, binary REST/MCP limits, override reset, and `od_query_page`.

---

## 3. Non-Goals & Tradeoffs
- **Non-Goals:** Zero changes to plugin WASM/Boa runtime caps, plugin `csec` (`ResourceOwner::Plugin` keeps `32`-block cap and no theme loader), PHP execution, SQLite schema (`0` migrations), or Admin SPA code editor UI.
- **Key Tradeoffs & Mitigations:**
  - *`FrontPage` & `Home` non-overridable in Studio:* Avoids adding migration `0078` and guarantees `0` SQL conflicts with parallel branches while unlocking full disk-based WP root templates; future migration can add `'front_page'`/`'home'` to `template_overrides` if Studio customization on those files is desired later.
  - *MCP `2.5 MiB` vs REST `24 MiB`:* Keeps `/mcp` memory/LLM-safe while unblocking up to `16 MiB` binary assets via `/api/v1/themes/{slug}/files/*`.
  - *`<= 600` LOC Ratchet:* Pre-planned Feature-First file splits prevent touching `600`-LOC ceilings (`icons.rs` 600, `builderrendercontext.rs` 599, `enqueued_for_route.rs` 588, `preview_studio` 587, `enqueue.rs` 581, `api_v1/themes.rs` 574, `theme/types.rs` 573, `file_editor_validation.rs` 568, `theme/package.rs` 556).

---

## 4. File Ownership & Conflict Matrix

| Slice | Crate / Area | Files Owned (Modified or New) |
| --- | --- | --- |
| `S01` | `opendash-core` | `cms/crates/opendash-core/src/{id.rs,schemas.rs,schemas_theme_block.rs (new)}`, `icons/{mod.rs,tests.rs}` (split from 600-LOC `icons.rs`), `block_schema/{mod.rs,validate.rs}`, `theme/{enqueue.rs,design_tokens.rs,declarations.rs,auto_discover.rs,wp_aliases.rs (new)}`, `builder/{template_edit_policy.rs,validation/types.rs}` |
| `S02` | `opendash-server` limits, trusted blocks & WP routing | `cms/crates/opendash-server/src/{package.rs,app.rs,cli_dev.rs,page/{render.rs,node_renderer.rs,loop_declarative.rs,cache_types/cache.rs}}`, `dev_mode/{types.rs,service.rs}`, `plugin/{package.rs,package_stored.rs}`, `theme/{package.rs,package_limits.rs (new),block_files.rs (new),asset_validation.rs (new),resolver.rs,auto_discover.rs,types.rs,part_sources.rs,source_graph.rs,source_validation.rs}`, `template_sec/{block_validator.rs,policy/block_render.rs}`, `storage/{patterns.rs,page/read.rs,plugin/write.rs,public_content/entry_lookup.rs,builder/context_and_lists/builder_loader_ext.rs (new),theme/{live_bundle_builder.rs,editor_sync.rs,write.rs,read/activate_revision.rs},overrides/{candidates/{publictemplatecontext.rs,preview_placeholders.rs,list_studio_targets.rs},part_sources.rs,part_usage.rs,root_render.rs,preview_resolution.rs,preview_edit_context.rs,template_preview_data.rs,studio_preview.rs}}`, `routes/{public.rs,seo.rs,public_content/{index_home_render.rs,assets_and_sitemap/{render_entry_response_with_cache.rs,enqueued_for_route.rs}}}` |
| `S03` | `opendash-server` binary I/O & override reset | `cms/crates/opendash-server/src/media/ingest.rs`, `storage/{theme/{mod.rs,batch_ops.rs,override_awareness.rs (new)},overrides/theme_override_ops.rs (new)}`, `routes/themes/{mod.rs,binary_payload.rs (new),file_editor.rs,file_editor_fs.rs,file_editor_validation.rs,packages_and_overrides/override_if_match.rs}`, `routes/api_v1/{themes.rs,themes_files.rs (new),themes_overrides.rs (new),openapi.rs}`, `routes/mcp_http/{mod.rs,dispatch.rs,tools_theme.rs}` |
| `S04` | `od_query`, tests & skill sync | `cms/crates/opendash-server/src/storage/template_queries/{mod.rs,args.rs,field_filters.rs (new),queries.rs,bridge.rs,tests.rs}`, `.agents/skills/opendash-theme-authoring/{SKILL.md,references/*.md,scripts/*.py}`, tests in `cms/crates/opendash-{core,server}/tests/theme/` |

*Parallel Check:* Zero file/migration overlap with `feat/opendash-commerce-core` (`commerce/*`, `0078_commerce_core.sql`); `app.rs` changes only touch lines `5`, `498`, `504`, `516`, `854` theme/body-limit wiring.

---

## 5. Detailed Implementation Plan

### Slice `S01` — Core Limits, Accurate Block/Theme Schemas & WP Template Aliases (`opendash-core`)
- Split `icons.rs` (`600` LOC) -> `icons/mod.rs` + `icons/tests.rs`; raise custom icons (`1024` / `128 KiB`), SVG error messages updated.
- Update `id.rs#L89-L96` (`64` char block segments), `block_schema/{mod.rs,validate.rs}` (presets `64`, depth `6`, nodes `64`, tokens `128`, updated error messages + `allowed_contexts` token support for `front_page`/`home`), `theme/{enqueue.rs,design_tokens.rs}` (`256` styles/scripts, `1..=200` `recent_posts_limit`, `1000` design tokens, updated error messages).
- Add `TemplateCandidateKind::{FrontPage, Home}` + `wp_aliases.rs` (`front-page.html`, `home.html`, `category*`, `tag*`, collision & empty-slug guards) + `TemplateEditPolicy::for_target` (`OptionalMaxOne` on `FrontPage`) + `BuilderContextTarget::matches_token`.
- Extract `schemas_theme_block.rs` so `schemas.rs` stays under `600` LOC, fix `schema_json_for_kind("block")` & `("theme")` to match actual `#[serde(deny_unknown_fields)]` structs, and update `ai_docs_markdown()`.
- **Tier 0 Check:** `python3 cms/scripts/run-tests.py --check`

### Slice `S02` — Server Limits, Isolated Trusted Block Includes & WP Resolution (`opendash-server`)
- Extract `theme/{package_limits.rs, block_files.rs, asset_validation.rs}` & `builder_loader_ext.rs` so zero files breach `600` LOC.
- Add dedicated theme constants (`64 MiB` ZIP / `128 MiB` decoded / `4096` files / `2 MiB` template text / `8 MiB` CSS-JS code / `16 MiB` binary media; keep `.svg`/`.webmanifest` at `512 KiB`) across `package.rs`, `app.rs`, `cli_dev.rs`, `theme/`, `storage/{patterns,theme/write}.rs`, `dev_mode/{types,service}.rs`, leaving plugin/backup caps untouched (`max_blocks: Some(32)` for plugins).
- Allow root-only `*.md`/`*.txt` in `is_ignored_theme_entry` (`!norm.contains('/')`), `to_ascii_lowercase()` collision checks, magic-byte + SVG XSS validation, and `blocks/<slug>/*.html` helper partial support across `theme/types.rs`, `live_bundle_builder.rs`, `editor_sync.rs`, `file_editor.rs`, `file_editor_fs.rs`, `file_editor_validation.rs`.
- Collect `loader_templates` **before** blocks; isolate `Plugin` (`csec` + no loader in `page/render.rs`, `storage/page/read.rs`, `storage/plugin/write.rs`) from `Theme` (`validate_block_template_trusted_with_loader` validating `blocks/<slug>/*.html` transitively + `BlockTemplateCache` keyed with `(owner_is_theme, loader_digest)` + `clear()`). Thread loader through `BuilderRenderContext` (`builder_loader_ext.rs`), `node_renderer.rs`, `loop_declarative.rs`, `dev_mode/types.rs`, `sync_owner_blocks_with_policy_in_tx` (`activate_revision`, `editor_sync`, `theme/write`).
- Wire `FrontPage` & `Home` (non-Studio-overridable) across `PublicTemplateContext`, `enqueued_for_route.rs` (preserving `Home` ahead of `Archive("post")` + dynamic `EnqueueCondition`), `public.rs` / `index_home_render.rs` admin bar context, `entry_lookup.rs`, `seo.rs`, and all `storage/overrides/` & `theme/` match sites.
- **Tier 0 Check:** `python3 cms/scripts/run-tests.py --check`

### Slice `S03` — Binary Theme File I/O, Body Limits, Override Visibility & Scoped Reset (`opendash-server`)
- Add `decode_base64_bounded` in `media/ingest.rs`, `routes/themes/binary_payload.rs` (`PutFileBody` deduplicated), `routes/api_v1/{themes_files.rs, themes_overrides.rs}`, `storage/theme/override_awareness.rs`, and `storage/overrides/theme_override_ops.rs`.
- Enable `class.binary` / `?encoding=base64` read (`size`, `encoding: "base64"`, `content_base64`) and XOR `content` / `content_base64` single + batch writes (`200` files / `16 MiB` in `batch_ops.rs`) across Admin HTTP, `/api/v1/themes`, and MCP (`tools_theme.rs` + `dispatch.rs` schemas), passing magic-byte + SVG sanitization inside `validate_put_candidate_with_extra_loader` (`assets/*`, `V2_MAX_THEME_BINARY_BYTES`), calling `*_with_extra_loader` consistently.
- Attach `DefaultBodyLimit::max(24 * 1024 * 1024)` to REST theme file & batch routes (`routes/api_v1/themes.rs`, `app.rs#L516`); keep `/mcp` at `4 MiB` with `2.5 MiB` decoded cap redirecting large binary files to REST.
- Annotate `list_files` with `active_studio_overrides` / `shadowed_by_studio_override` (honoring `Part` vs layout-region semantics), emit write warnings, expose `POST .../overrides/reset` + MCP `reset_theme_studio_overrides` (`AdmittedMutation`, `ApiScope::DesignWrite`, `record_bearer_audit`, `confirm || !target_keys.is_empty()`, `BEGIN IMMEDIATE` in `storage/overrides/`, `SiteCacheEpoch::bump()` + `BlockTemplateCache::clear()`), and update `openapi.rs`.
- **Tier 0 Check:** `python3 cms/scripts/run-tests.py --check`

### Slice `S04` — Secure Rich `od_query` + `od_query_page`, Integrated Tests & Skill Sync
- Implement `storage/template_queries/field_filters.rs` + `sqlx::QueryBuilder` refactor in `queries.rs`, `t.declaration_state = 'declared'`, fail-closed `EffectiveContentSchema` ACL gate (`ordered_public_field_defs_for_entry` predicate), bound `$."<key>"` JSON paths, `escape_like_pattern` reuse, `include_ids`/`exclude_ids`, `field:<key>` / `random` (bypassing `cached_or_query`), `limit`/`per_page` `.clamp(1, 200)`, and `od_query_page(...)` returning `{ items, total, page, per_page, total_pages, has_prev, has_next }`.
- Sync `.agents/skills/opendash-theme-authoring/{SKILL.md,references/*.md,scripts/*.py}`.
- Add comprehensive Rust unit & integration tests across `S01`–`S04`.
- **Tier 0 Check:** `python3 cms/scripts/run-tests.py --check`

---

### Verification Plan (Tier 1 Batch at Feature Completion)
Execute in worktree `../worktrees/orion-open-theme-dx-unblock` using isolated temp dirs after `S04`:
1. `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test` (`<= 600` LOC / ratchet compliance, SQL layer purity)
2. `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test && python3 .agents/scripts/check-agent-artifacts.py`
3. `cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check`
4. `python3 cms/scripts/run-tests.py --changed` + targeted test assertions covering:
   - **Track A:** theme custom block `{% include %}` + `BlockTemplateCache` owner/loader isolation + plugin `csec` boundary + transitive `OD_`/`</style`/`children_html` denial in `blocks/<slug>/*.html`.
   - **Track B:** `64`-char block IDs, `256` theme blocks (plugins stay `32`), `64 MiB` ZIP / `8 MiB` CSS / `16 MiB` binary / root `*.md` ignore + subdir rejection + case-collision check.
   - **Track C:** `front-page.html` / `home.html` / `category*` / `tag*` routing, `enqueued_for_route` priority, `FrontPage`/`Home` Studio override fence (zero `0064` `CHECK` panic), canonical duplicate error.
   - **Track D:** binary magic-byte & SVG XSS rejection, bounded base64 decode, `24 MiB` REST vs `2.5 MiB` MCP cap, `size` field compat, `shadowed_by_studio_override` warnings & fenced `/overrides/reset`.
   - **Track E:** `od_query` `t.declaration_state = 'declared'`, fail-closed `PublicExposure::Private`/`Secret`/admin-only ACL rejection, JSON path binding, `where` operators, `include_ids`/`exclude_ids`, `field:<key>`/`random` sort, `od_query_page`.
   - **Track F:** `schemas.rs` deserialization roundtrip into `BlockSchema` & `ThemeManifest`, OpenAPI paths, and `sync_contract_check.py`.
