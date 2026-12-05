# Goldfish Review Report — `open-theme-dx-unblock` (Round 1)

- **Spec:** [`../../open-theme-dx-unblock.md`](../../open-theme-dx-unblock.md)
- **Date:** 2026-12-05
- **Reviewers:** `egm-design` (Theme DX Goldfish Design Critic), `egm-codebase-details` (Theme DX Goldfish Codebase Auditor)
- **Outcome:** Round 1 completed & **all Blockers, Majors, and Minors resolved** (`0 remaining Blocker/Major`).

---

## Summary Counts

| Reviewer | Blocker | Major | Minor | Status |
| --- | --- | --- | --- | --- |
| `egm-design` | 3 | 4 | 2 | Resolved in revised spec |
| `egm-codebase-details` | 6 | 6 | 3 | Resolved in revised spec |

---

## Findings & Resolutions

### `egm-design` Findings

1. **[Blocker #1] `template_overrides` SQLite `CHECK` constraint vs `0` migrations for `FrontPage` & `Home` (`0064`):**
   - *Resolution:* Kept `Migrations: 0` (avoiding schema churn and conflict with `0078` in parallel branches). Adopted Option 1: explicitly fenced `TemplateCandidateKind::FrontPage` and `TemplateCandidateKind::Home` as **disk/theme-only read-only templates** across `list_studio_targets`, `template_document_in_tx`, `save_typed_override_outcome_fenced`, `template_overrides_put`, and `studio_preview`. `resolve_template_2axis_on_connection` reads `active.templates["front_page"]` / `["home"]` without touching `template_overrides` rows.
2. **[Blocker #2] `od_query` / `od_query_page` `where` & `sort: "field:<key>"` bypassing `FieldAcl`, `PublicExposure::Public`, `FieldType::Secret`, admin-only groups, and `t.declaration_state = 'declared'`:**
   - *Resolution:* Tightened `ENTRY_SELECT_FROM` (`t.declaration_state = 'declared'`); required `type_key: Some(...)` whenever `where`/`field_filters` or `sort: "field:<key>"` is used; load `EffectiveContentSchema` via `load_effective_content_schema_in_tx` and enforce the exact `ordered_public_field_defs_for_entry` predicate (active, non-UI-only, non-`Secret`, `PublicExposure::Public`, `min_view_role <= FieldRole::Editor`, at least one non-admin-only group); bind JSON paths safely (`$."<key>"`); validate operator vs `FieldType`; reuse existing `escape_like_pattern` + `ESCAPE '\'`; cap filter count (`<= 8` conditions, `<= 64` `in`/`not_in` items, `<= 200` IDs); bypass `TemplateQueryBridge::cached_or_query` on `sort: "random"`.
3. **[Blocker #3] Trusted theme block isolation gaps (`csec` vs trusted, `BlockTemplateCache` poisoning, unvalidated `blocks/<slug>/*.html`, omitted DB sync & render wiring, `32`-block cap leaking to plugins):**
   - *Resolution:* Strict owner isolation: `ResourceOwner::Plugin` blocks keep `validate_block_template_csec_with_policy` + loader-free `compile_block_template_base_env` (fixing `storage/page/read.rs#L21,251` and `storage/plugin/write.rs#L19` alongside `page/render.rs`). Key `BlockTemplateCache` on `(owner_is_theme, loader_digest)` (using `active_theme.revision_digest` / `loader_fingerprint_suffix`, not nonexistent `content_digest`), pass scoped `loader_templates` (`partials/`, `macros/`, `blocks/<slug>/*.html`, excluding root templates and `templates/plugins/`), wire `BuilderRenderContext` (`builder_loader_ext.rs`), `node_renderer.rs`, `loop_declarative.rs`, `dev_mode/types.rs`, and `sync_owner_blocks_with_policy_in_tx` (`activate_revision`, `editor_sync`, `storage/theme/write`). Keep `blocks/<slug>/` restricted to `block.json`, `render.html`, and helper `.html` templates validated for `OD_` markers, `</style` breakout, MiniJinja parse, and recursive `children_html`; static CSS/JS/SVG stay under `assets/`. Parameterize `collect_package_blocks[_detailed]` with `max_blocks` so plugins stay capped at `32`.
4. **[Major #4] Binary security (magic bytes, SVG script XSS, bounded base64), missing `/api/v1/themes` `DefaultBodyLimit` (`64 KiB`), `screenshot.*` mismatch, and plugin constant bleed:**
   - *Resolution:* Added magic-byte inspection on raster/font/media binaries + `<script>`/`on*`/`javascript:`/`<foreignObject>` sanitization on `assets/*.svg` (`MAX_ACTIVE_ASSET_BYTES = 512 KiB` preserved for `.svg`/`.webmanifest`), added `decode_base64_bounded` pre-checking input string length before allocation, aligned screenshot rules strictly to `assets/screenshot.*` (no root `screenshot.*`), separated theme constants (`V2_MAX_THEME_ZIP_BYTES = 64 MiB`, `V2_MAX_THEME_DECODED_BYTES = 128 MiB`, `V2_MAX_THEME_TEMPLATE_TEXT_BYTES = 2 MiB`, `V2_MAX_THEME_ASSET_CODE_BYTES = 8 MiB`, `V2_MAX_THEME_BINARY_BYTES = 16 MiB`) without mutating plugin/backup `V2_MAX_ZIP_BYTES` / `V2_MAX_TEXT_BYTES` / `V2_MAX_RASTER_BYTES` / `V2_MAX_THEME_ASSET_TEXT_BYTES`, attached explicit `DefaultBodyLimit::max(24 * 1024 * 1024)` to `/api/v1/themes/{slug}/files/{*path}`, `/files/batch`, and `/api/admin/themes/{theme_id}/files/{*path}`, and kept `/mcp` at `MAX_MCP_BODY_BYTES = 4 MiB` with a `2.5 MiB` decoded cap guiding large binaries to REST.
5. **[Major #5] `enqueued_for_route.rs` `.partition()` inversion, `FrontPage` `EntryContentRule` conflict, `category*`/`tag*` collision & empty slug guards, omitted `TemplateCandidateKind` match sites:**
   - *Resolution:* Fix `enqueued_for_route.rs` to keep `Home` ahead of `Archive("post")` and derive `EnqueueCondition` (`Home` when `front_page`/`home` resolved) + `PublicAdminBarContext.template_key` dynamically; set `FrontPage` `TemplateEditPolicy` to `OptionalMaxOne`; reject conflicting pairs (`category.html` + `taxonomy-category.html`, `tag.html` + `taxonomy-tag.html`) and empty slugs (`category-.html`/`tag-.html`); documented all omitted `TemplateCandidateKind` match sites in Section 4 & `S02`.
6. **[Major #6] `reset_theme_studio_overrides` `AdmittedMutation`, `ApiScope::DesignWrite`, scope confirmation guard, and cache invalidation:**
   - *Resolution:* Enforce `AdmittedMutation`, `ApiScope::DesignWrite`, `record_bearer_audit`, explicit `{ confirm?: bool, target_keys?: string[] }` (`confirm == true` or non-empty `target_keys` required), active `base_theme_scope` `BEGIN IMMEDIATE` deletion inside `storage/overrides/` (relying on `ON DELETE CASCADE`), and post-commit `SiteCacheEpoch::global().bump()` + `BlockTemplateCache::global().clear()`.
7. **[Major #7] `600`-LOC headroom pressure:**
   - *Resolution:* Added explicit module extractions (`icons` split `icons/tests.rs` or submodule, `builder_loader_ext.rs`, `theme/{package_limits.rs,asset_validation.rs,block_files.rs}`, `routes/themes/binary_payload.rs`, `routes/api_v1/{themes_files.rs,themes_overrides.rs}`, `storage/overrides/theme_override_ops.rs`, `storage/template_queries/field_filters.rs`, `opendash-core/src/{schemas_theme_block.rs,theme/wp_aliases.rs}`).
8. **[Minor #8 & #9] Root doc ignore scoping (`!norm.contains('/')`), OpenAPI/schemas/MCP parity:**
   - *Resolution:* Explicitly restricted wildcard `*.md` / `*.txt` ignore to root files (`!norm.contains('/')`), synced OpenAPI (`DesignWrite`), REST `24 MiB` vs MCP `2.5 MiB` binary caps, and `od_query` `type_key` + `PublicExposure::Public` constraints.

### `egm-codebase-details` Findings

1. **[Blocker #1] Nonexistent fields in Track F `"block"` & `"theme"` schemas (`#[serde(deny_unknown_fields)]`):**
   - *Resolution:* Replaced `description`/`inspector_fields`/`assets` with real `BlockSchema` fields (`schema_version`, `id`, `title`, `category`, `icon`, `render`, `supports_children`, `allowed_parents`, `allowed_children`, `allowed_contexts`, `default_children`, `presets`, `fields`) and replaced `tokens`/`l10n` with real `ThemeManifest` fields (`design_tokens`, `default_locale`, `text_domain`, `manifest_version`, `assets`, `options`, `menus`, `sample`, `field_groups`, `admin_extensions`, `author`, `homepage`, `license`, `tags`, `core_tailwind`, `tailwind`, etc.).
2. **[Blocker #2] Track D root `screenshot.*` & `validate_put_candidate` UTF-8/`editable` rejection:**
   - *Resolution:* Aligned screenshot uploads strictly to `assets/screenshot.*` and refactored `validate_put_candidate_with_extra_loader` (`file_editor_validation.rs#L204-235`) so `assets/*` binary extensions route to `validate_binary_asset_bytes` instead of `!class.editable` / `from_utf8` failure.
3. **[Blocker #3] `blocks/<slug>/` files vs `validate_theme_files_detailed_inner` & `collect_loader_templates` ordering:**
   - *Resolution:* Narrowed `blocks/<slug>/` additions cleanly to `.html` helper partial templates (plus `block.json`, `render.html`), added `live_bundle_builder.rs`, `editor_sync.rs`, `file_editor.rs::load_syncable_disk_pkg`, `theme/types.rs` (`declared` & loader-before-blocks ordering), and `file_editor_validation.rs` to `S02`.
4. **[Blocker #4] DB sync validation (`sync_owner_blocks_with_policy_in_tx`), `active_theme.revision_digest` (not `content_digest`), `BuilderRenderContext`/`node_renderer`/`loop_declarative`:**
   - *Resolution:* Added all verified callers (`storage/page/read.rs`, `activate_revision.rs`, `editor_sync.rs`, `storage/theme/write.rs`, `dev_mode/types.rs`, `page/{node_renderer.rs,loop_declarative.rs}`, `builder_loader_ext.rs`) to `S02` and fixed `active_theme.revision_digest` + `loader_fingerprint_suffix`.
5. **[Blocker #5] `enqueued_for_route.rs#L285` `.partition()` breaking `[Home, Archive("post"), ...]`:**
   - *Resolution:* Fixed explicitly in Track C & `S02`.
6. **[Blocker #6] `V2_MAX_RASTER_BYTES` rename impact & sibling `.svg`/`.webmanifest`/video asset caps:**
   - *Resolution:* Kept `V2_MAX_RASTER_BYTES` intact for plugins/backups, introduced `V2_MAX_THEME_BINARY_BYTES` (`16 MiB`) alongside it, and documented `MAX_ACTIVE_ASSET_BYTES = 512 KiB` (`.svg`/`.webmanifest`) cleanly.
7. **[Major #1–#6 & Minor #1–#3] Error message hardcoded cap strings, `64 KiB` `/api/v1` baseline (`app.rs#L854`), `cli_dev.rs` `MAX_THEME_PACK_BYTES`, `size` JSON field compatibility, `dispatch.rs` MCP schemas, removing non-applicable `mcp/tools.rs`, `PutFileBody` deduplication, `dev_mode/service.rs`, `storage/patterns.rs`, `escape_like_pattern` reuse, `.agents/skills/opendash-theme-authoring/references/*.md`, and exact line citations:**
   - *Resolution:* Corrected every line reference, error message update requirement, `size` field preservation (`size`, not `size_bytes`), `dispatch.rs` schema updates, removal of `mcp/tools.rs` and `storage/plugin_templates.rs`, addition of `cli_dev.rs`, `dev_mode/service.rs`, `storage/theme/write.rs`, `references/*.md` + `scripts/`, and Mode 2 DB override precision (`Part` always shadowed, root/`page_layout` shadowed only when `<!-- od:layout -->` / builder region).
