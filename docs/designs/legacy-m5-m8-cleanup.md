# Legacy M5–M8 Retirement (Level 3): M5 Sample Import, Dead Untrusted AST Walkers, M6 Plugin v1 & AS SDK, Legacy CLI Flags, and Offline Format-1 Storage Removal

* **Author:** Orion / Elephant
* **Status:** Approved
* **Date:** 2026-12-10
* **Approved By:** Owner
* **Approval Evidence:** Owner direct approval in chat ("duyệt") · 2026-12-10
* **Goldfish Review:** Round 1 (4 lenses: `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) · 2026-12-10 — all Blockers, Majors, and Minors resolved in spec prior to Owner Step 4 gate
* **Scope Tag:** Level 3 Full Retirement (extends [Phase 2 Legacy Retirement](phase2-legacy-builder-theme-v3-cleanup.md))

---

## Overview

[Phase 2 Legacy Retirement](phase2-legacy-builder-theme-v3-cleanup.md) already removed the M1–M4 standalone Builder shell (`#/builder`, `BuilderWorkspace.tsx`), `/registry`/`/page`/`/preview`/`/save` routes, Theme ZIP v2 parsers, and runtime reads/ACL pins touching `home_page`/`builder_homepage*`/`theme_blocks`.

This specification executes **Level 3** full retirement of the remaining obsolete M5–M8 layers that have been superseded by OpenDash Studio V1, Trusted Template Engine ([`ADR-0020`](../decisions/ADR-0020-open-by-default-trusted-extensions.md)), Blueprint/Seed V2, Unified JS Runtime (`Boa =0.22.0`) + Rust WASM SDK (`manifest_schema: 3..=4`), unified `opendash check <kind>` CLI, and Storage Format 2 (`0069`):

1. **S01 — Example Package, Contract Archival & Living Docs Sync:** Retire `cms/examples/themes/sample-theme/`, move superseded M5–M8 G2 baseline contracts (`docs/contracts/M{5,6,7,8}_*.md`) and `docs/operations/storage-layout-migration.md` into `docs/archive/`, repair all internal/outbound Markdown links (`check-plans.py` clean), update `codegraph-index-docs.mjs`, and align `docs/product/PRODUCT_REQUIREMENTS.md` §2–§5 *(pending Owner Step 4 sign-off per ADR-0010)*.
2. **S02 — Retire M5 Selective Sample Import:** Remove `theme.json.sample`, `storage/import/`, `routes/import.rs` (`/api/themes/{theme_id}/import/{dry-run,execute}`), `ThemeImportDryRunPreview.tsx`, and M5 import controls in `ThemeSampleImportTab.tsx`, keeping **Blueprint Import** (`ThemeBlueprintImportSection.tsx`, `opendash blueprint apply`, `opendash seed`) as the sole seeding mechanism.
3. **S03 — Retire Dead M5 Untrusted Theme/Block AST Walkers:** Switch `render_content_with_config` and `render_default_content_with_config` (`DEFAULT_ARCHIVE`, `DEFAULT_SINGLE`) onto `Trusted` MiniJinja helpers, close `ResourceOwner::User` custom block paths fail-closed, relocate still-used `TemplateQueryExecutor` (`query_hooks.rs`) / form-CSS helpers / trusted block AST helpers, and delete the 7 dead untrusted theme/block AST validator & walker modules while **preserving** `validate_untrusted_extension_html_fragment` for plugins opting into `render_trusted_html: false`.
4. **S04 — Retire M6 v1 Plugin Runner, Enforce `manifest_schema: 3..=4`, and Consolidate `permissions.http`:** Remove `POST /api/admin/plugins/{id}/run`, `PluginDeveloperConsole.tsx` (and `plugins-dev-tools-toggle`), `dispatch_plugin_run`, and `"plugin/manual_run"` UI/skill scaffolding; enforce `manifest_schema` `3..=4` (rejecting omitted schema, `1`, and `2`); restrict `permissions.http` to `manifest_schema: 4` wildcards (`"*"`, `"https://*"`) while preserving the `27`-key ABI table (`sync_contract_check.py`); fail-closed on stored unvalidated v1/v2 DB manifests; and migrate surviving HTTP integration tests off `/run` and flat explicit HTTP URLs onto `actions` and `permissions.network`.
5. **S05 — Retire AssemblyScript SDK & Legacy `sample-plugin`:** Remove `cms/sdk/as/`, `cms/packages/opendash-sdk/as/`, `cms/examples/plugins/sample-plugin/`, and `opendash new plugin --lang as`; migrate `suite_01.rs` and `extensibility_e2e.rs` test fixtures to inline `plugin.js` (`manifest_schema: 3`) + a minimal static valid WASM byte fixture.
6. **S06 — Retire Legacy CLI Validation Flags:** Remove `--check-theme`, `--check-plugin`, and `--check-config` top-level flags (retaining `opendash check <theme|plugin|config|migration|db-compat>` and `--l10n-extract`/`--l10n-compile`), migrating all server tests, deploy systemd/install scripts, GitHub release workflows, E2E harnesses, and docs cleanly.
7. **S07 — Retire Offline Storage Format-1 Conversion & Legacy `/theme/{revision_digest}/...` Asset Route:** Relocate active Format-2 helpers (`ThemeAssetResolution`, `resolve_theme_package_asset` minus unsafe `alias`/`std::fs::read`, `initialize_new_layout*`, `layout_status`, `verify_integrity`, `detach_restored_run`) out of legacy modules before deleting `storage_migration/`, `storage_layout_migration.rs`, `storage_layout_audit.rs`, `storage/theme/legacy_assets.rs`, `storage_layout_test_support.rs`, and `cli_storage.rs`; enforce Format-2 fail-closed startup & pre-extract restore checks while ensuring brand-new DBs (fast-template, release, and `fast_test_template.rs`) start in Format 2 without corrupting existing pre-`0069` `baseline_0001.sqlite` tests; and migrate all active Format-2 asset URL emitters (`fallback:opendash-starter`, `--dev-theme`, `list.rs`, `enqueue.rs`) to `/themes/{slug}/assets/...` and `/theme/package/{key}/{*path}?v={64-hex}`, removing `/theme/{revision_digest}/{*path}`.

---

## The Problem

1. **Duplicate Seeding Systems (M5 Sample vs Blueprint V2):** Both `theme.json.sample` (`storage/import/`, `routes/import.rs`, `ThemeSampleImportTab.tsx`) and Blueprint Import (`ThemeBlueprintImportSection.tsx`) live side by side under `#/appearance/themes?tab=import`, even though active themes (`opendash-starter` `v2.0.0`, `opendash-starter-theme`, `opendash-storefront-theme`) use Blueprints exclusively.
2. **Dead M5 Untrusted AST Validators:** After [`ADR-0020`](../decisions/ADR-0020-open-by-default-trusted-extensions.md) and declarative block unification (`PR #744`), themes and plugin blocks execute on `TemplateTrustMode::Trusted`. Seven strict M5 AST validator/walker files (`theme_stmt_walker.rs`, `theme_html_walker.rs`, `theme_form_checks.rs`, `theme_url_scopes.rs`, `block_stmt_walker.rs`, `block_url_scopes.rs`, `block_filter_checks.rs`) exist solely for fallback `render_untrusted_template*` helpers (`content_render/l10n.rs` -> `theme/resolver.rs`) and a `ResourceOwner::User` custom block cache arm that has no user authoring flow.
3. **M6 v1 Surface Bloat (`sample-plugin`, `cms/sdk/as/`, `/run`, `manifest_schema: 1..=2`):** Maintaining AssemblyScript (`=0.27.34`) alongside zero-build JS (`Boa =0.22.0`) and Rust WASM (`opendash-plugin-sdk`), supporting manual JSON transformer execution (`POST /api/admin/plugins/{id}/run`, `PluginDeveloperConsole.tsx`), and validating `manifest_schema: 1..=2` + flat non-wildcard `permissions.http` URLs adds heavy legacy compatibility branches across Core, Engine, Admin, Skills, and tests.
4. **Stale Example Packages, Docs & Dual CLI Flags:** `cms/examples/themes/sample-theme/` is an obsolete M5 `single.html`-only snippet unused by runtime tests; `--check-theme`, `--check-plugin`, and `--check-config` duplicate `opendash check <kind>`; local gitignored `themes/opendash-starter` (`v1.2.1`) diverges from built-in `v2.0.0`; and `docs/contracts/M5..M8` preserve superseded G2 specs beneath stacked banners.
5. **Heavy Offline Format-1 Migration Code:** `cms/crates/opendash-engine/src/storage_migration/`, `storage_layout_migration.rs`, `storage_layout_audit.rs`, `cli_storage.rs`, and `resolve_legacy_theme_asset` (`storage-aliases.json` + `/theme/{revision_digest}/{*path}`) add thousands of lines strictly to migrate pre-`0069` Format-1 roots and alias legacy asset paths.

---

## Goals & Non-Goals

### Goals
- Remove all dead/obsolete code, Admin UI controls, CLI flags/subcommands, example packages, and outdated documentation across `S01`–`S07`.
- Preserve 100% of active Format-2 runtime features: built-in starter fallback (`fallback:opendash-starter`), `--dev-theme` / `--dev-plugin` live overlays, official updates, Cloud Library, OpenDash Commerce Core, Blueprint seeding, and `render_trusted_html: false` HTML fragment sanitization.
- Keep `check-tier1-fast.py`, `sync_contract_check.py --report-core-drift`, `check-i18n.mjs --strict`, `compiled_schema_budget`, `npm --prefix cms/admin run build`, and all surviving Rust + Admin + E2E suites passing cleanly.
- Add **zero** SQL migrations (`0001`–`0084` remain untouched) and **zero** new Cargo or npm dependencies.

### Non-Goals (Explicitly Preserved)
- **Migrations & Schema Budget:** Never modify or drop existing SQLite migrations `0001`–`0084` or DDL tables/views (`import_runs`, `theme_revisions`, `plugin_revisions`, `site_storage_layout`, `runtime_*`). Pre-Format-2 (`baseline_0001.sqlite`) SQL migration upgrade tests (`field_groups.rs`, `unified_field_content_cutover.rs`, `storage/search/tests/migration_and_restore.rs`) remain intact.
- **Rust WASM SDK & Active Examples:** Preserve `opendash-plugin-sdk`, `cms/examples/plugins/rust-seo-plugin`, `cms/examples/plugins/plugin-js-example`, `cms/examples/plugins/vietqr-webhook-plugin`, `cms/examples/themes/opendash-starter-theme`, `cms/examples/themes/theme-js-starter`, and `cms/examples/themes/opendash-storefront-theme`.
- **Extension Fragment Security:** Preserve `validate_untrusted_extension_html_fragment` in `opendash-template-sec` for plugins setting `render_trusted_html: false` in `hooks/render_filters.rs` and `routes/extensions/handlers.rs`.
- **v4 Wildcard HTTP & `27`-Key Permission Schema:** Preserve `PluginPermissions.http` for `manifest_schema: 4` wildcards (`"*"`, `"https://*"`) and `sync_contract_check.py` `27`-key parity.
- **Shared Query & Theme Block Capabilities:** Preserve `TemplateQueryExecutor` (`query_hooks.rs`) and trusted Studio/block expression analysis used by `trusted_loader.rs`, `trusted_block_env.rs`, `block_query_helpers.rs`, `composition_cache.rs`, `preview.rs`, `block_render.rs`, and `image_nonces.rs`.
- **Lightweight Compatibility Shims:** Preserve `legacy_props` / `canonical_legacy_block_id` (`core/product-grid` -> `core/product-list`), `DeclarativePluginUi`, `GET /builder` -> `/admin/#/studio` redirect, `/content/{type_key}/...` permalink migration redirects, and `--l10n-extract` / `--l10n-compile`.
- **Local Gitignored Runtime Folders:** Deleting stale local `themes/opendash-starter` `v1.2.1` is handled operationally by the Owner outside Git rather than via repo scripts.

---

## Alternatives Considered

1. **Level 1 Only (Docs + Example Cleanup) or Level 2 (Keep Format-1 & M6 v1 Shims):** Leaves dual seeding (`theme.json.sample` + Blueprint), dual CLI flags (`--check-*` + `check`), AssemblyScript toolchain overhead, `/run` console, untrusted AST walkers, and ~4K LOC of offline Format-1 migration code in the codebase indefinitely. Rejected per Owner direction requesting **Level 3** full cleanup.
2. **Dropping `PluginPermissions.http` Struct Field Completely:** Would break `manifest_schema: 4` wildcards (`"*"`, `"https://*"` tested by `plugin_egress_ssrf.rs` and used by HTTP gateway plugins) and violate `sync_contract_check.py` `27`-key parity. Rejected in favor of keeping `permissions.http` strictly for `"*"` and `"https://*"` while disallowing flat explicit URLs (moving explicit hosts to `permissions.network`).
3. **Silently Setting `site_storage_layout.format = 2` on All Existing Databases in `init_db`:** Would mislabel pre-`0069` populated sites or `baseline_0001.sqlite` upgrade tests and mask un-migrated Format-1 assets. Rejected in favor of initializing `format = 2` inside `init_db_with_options` **only** when creating a brand-new database (`!db_existed && !prepared_from_template`) and updating cached debug template creation (`fast_test_template.rs`), while failing closed on any pre-existing `format != 2` database or backup.

---

## Non-Functional Requirements

### Security & Durability Invariants
- **Trusted Extension Fallback Sanitization:** Removing `theme_form_checks.rs` and untrusted theme/block AST walkers MUST NOT weaken `validate_untrusted_extension_html_fragment` (`css.rs` / `composition/fragment_validation.rs`) or SVG CSP / nosniff headers (`package_assets.rs`).
- **Symlink & Path Safety in Asset Serving:** Eliminating `storage/theme/legacy_assets.rs` removes its unsafe `std::fs::read` legacy alias arm; 100% of disk theme asset reads in `resolve_theme_package_asset` and `readable_asset` must go through `read_unhashed_theme_asset` (`package_fs/asset_read.rs` `O_NOFOLLOW` / reparse guards).
- **Restore & Fail-Closed Guarantees:** `restore_to_new_root` (`restore.rs`) preserves `SiteCoordinator`, mandatory `recovery_safe_mode = true`, `validate_and_rebase_copy`, and schema object budget checks, while validating `manifest.format_version == 2` and `schema_version >= 69` pre-extract and calling `detach_restored_run` after DB validation. Existing v0.3.x Format-2 `.odbackup.age` archives that still contain `BackupFileKind::StorageMetadata` entries remain safely restorable (entry skipped without writing `storage-aliases.json`).
- **Schema Budget:** Zero SQL migrations (`0001`–`0084` untouched) ensures `compiled_schema_budget` stays strictly unchanged (`<= MAX_SCHEMA_OBJECTS`).

### Risks & Breaking Changes (Owner Trade-offs)
1. **Storage Format 1 Upgrade Cut-off (`S07`):** Any site still on Storage Format 1 (`site_storage_layout.format != 2` or schema `< 69` on startup/restore) is rejected fail-closed (`ApiError`) instead of auto-converting via `opendash storage migrate` or `convert_restored_root`. Operators must upgrade Format-1 sites via the prior `v0.3.x` release before upgrading.
2. **Plugin `manifest_schema: 1..=2`, Manual `/run`, Flat `permissions.http`, and AssemblyScript Removal (`S04`–`S05`):** Plugins with omitted `manifest_schema`, schema `1..=2`, non-wildcard explicit URLs in `permissions.http`, `POST /api/admin/plugins/{id}/run` callers, or AssemblyScript builds are rejected (`400 Bad Request` on install / `404` on `/run`). Pre-installed DB v1/v2 plugin rows fail closed cleanly instead of running unvalidated. Note that Admin `New Plugin` now scaffolds `od.on("content/after_save", ...)` instead of `plugin/manual_run`.
3. **Theme `theme.json.sample` & `/theme/{revision_digest}/...` Removal (`S02`, `S07`):** Themes declaring top-level `sample` in `theme.json` fail validation, `/api/themes/{theme_id}/import/*` returns `404`, interrupted pre-upgrade M5 `import_runs` files in `uploads/` are no longer auto-quarantined on startup, and direct `/theme/<digest>/...` requests return `404` (only `/themes/{slug}/assets/...` and `/theme/package/{key}/{*path}` remain).
4. **Legacy CLI Validation Flags & PRD Sync (`S01`, `S06`):** `opendash --check-theme`, `--check-plugin`, `--check-config`, `opendash new plugin --lang as`, and `opendash storage ...` are removed (use `opendash check <kind>`, `opendash seed`, `opendash blueprint apply`). S01/S06 also synchronize [`docs/product/PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md) §2–§5 *(requires Owner approval under ADR-0010)*.

---

## Critical User Journeys (CUJs)

1. **CUJ 1 — Operator Imports Demo Data via Blueprints Only (`S02`):** Admin opens `#/appearance/themes?tab=import`, sees clean Blueprint Import controls (`ThemeBlueprintImportSection.tsx`) without any M5 Selective Sample Import box, uploads a `blueprint.json` or `.zip`, runs dry-run + execute, and verifies `POST /api/themes/opendash-starter/import/dry-run` returns `404`.
2. **CUJ 2 — Fallback Starter & `--dev-theme` Serve Assets Without `/theme/{revision_digest}/...` (`S07`):**
   - When no folder theme overrides built-in `opendash-starter`, SSR emits `/theme/package/<id_key>/assets/...?v=<64-hex>` and `GET /theme/package/<id_key>/assets/style.css?v=<64-hex>` returns `200` (with `ETag` + `304`, or `200`/valid cache headers matching package semantics) directly from `builtin_starter_theme_files()`, while `/theme/<digest>/assets/style.css` returns `404`.
   - When `--dev-theme /tmp/My_Dev_Theme` (even with uppercase/underscores in basename) runs, `load_active_theme` falls back to `snap.manifest.theme_id`, SSR emits `/themes/<theme_id>/assets/style.css`, and `package_assets::readable_asset` serves live bytes with `Cache-Control: no-store`.
3. **CUJ 3 — Plugin Enforces `manifest_schema: 3..=4`, Network Grants & Scaffold (`S04`–`S05`):** Installing a plugin omitting `manifest_schema`, declaring schema `1..=2`, or putting `"https://api.example.com"` in `permissions.http` returns `400 Bad Request`; installing a `manifest_schema: 4` plugin with `"http": ["https://*"]` or structured `permissions.network` succeeds (`200`), and `opendash new plugin my-addon --lang js|rust` passes `opendash check plugin`.
4. **CUJ 4 — Format-2 Startup, Fresh Non-Template Init, and Backup Restore (`S07`):** A brand-new site created via CLI or `storage::init_db` starts with `site_storage_layout.format = 2`; restarting against an old `format = 1` DB or restoring a Format-1 `.odbackup.age` archive fails closed before mutating state; restoring a v0.3.x Format-2 archive (with `format = 2`, even if `run_id` was set or `StorageMetadata` is listed) succeeds with `recovery_safe_mode = true`.
5. **CUJ 5 — Untrusted HTML Extension Rendering Remains Guarded (`S03`):** A plugin with `render_trusted_html: false` returning `<script>alert(1)</script>` or unsafe `<form action="http://evil.test">` in `filter:render/footer` or an HTML custom route is still rejected/sanitized by `validate_untrusted_extension_html_fragment`, while core `DEFAULT_SINGLE` / `DEFAULT_ARCHIVE` fallback pages render cleanly with `AutoEscape::Html` and `od_image()` nonces.

---

## Technical Plan (Architecture)

### Plugin Manifest, Permissions & Engine Test Boundaries (`S04`–`S05`)
* `PluginManifest::manifest_schema` uses `default_manifest_schema() -> 0`; both `PluginManifest::from_json_with_package_assets` (`routes_actions.rs`) and `validate_plugin_manifest_rules` (`permissions_validate.rs`) enforce `matches!(manifest.manifest_schema, 3 | 4)` cleanly (`400 Bad Request` on install, error strings registered in `cms/l10n/error_codes.json`). Plain `manifest_schema: 3` without v3 features continues to allow optional `min_host_version`.
* `validate_permissions` restricts `PluginPermissions.http` strictly to wildcards `"*"` and `"https://*"`, and `is_http_allowed_with_method` (`routes_actions.rs`) removes its flat non-wildcard URL fallback parser (`#L475-L483`). `ThemeFunctionsSpec::validate()` enforces `permissions.http.is_empty()` for themes (themes have no `manifest_schema: 4` and use `functions.permissions.network`). `ThemeManifest::to_runtime_manifest()` sets `manifest_schema: 4` whenever `permissions.http` wildcards or other v4 fields are present.
* Stored DB plugin paths (`owner_action/actions.rs#L165`, `custom_hooks.rs#L161`, `install_confirm.rs#L132`, `registration.rs#L600`) validate via `PluginManifest::from_json_str` instead of raw `serde_json::from_str` so pre-existing v1/v2 DB manifests fail closed cleanly.
* `POST /api/admin/plugins/{id}/run`, `HookDispatcher::dispatch_plugin_run`, `PluginDeveloperConsole` + `plugins-dev-tools-toggle` (`App.tsx`, `PluginsPanel.tsx`, `useAdminPlugins.ts`), and `plugin/manual_run` scaffolding (`editor_ops/mutations.rs` -> switches to `od.on("content/after_save", ...)`) are removed. `PluginManager::run_plugin` / `PluginRuntime::run_plugin` / `HookEvent::PluginManualRun` remain strictly `#[cfg(test)]` solely for internal WASM VM harness tests (`suite_01.rs`, `review_regressions/`) until migrated, while ALL HTTP integration tests migrate to `POST /api/admin/plugins/{id}/actions/{action}`.
* In `suite_01.rs` (`S05`), KV/uppercase/JSON tests migrate from `sample-plugin.zip` to inline `plugin.js` (`manifest_schema: 3`, `min_host_version: "0.1.0"`, `actions: ["run"]`), and `test_package_validation_sample_zip` tests WASM packaging using a static embedded valid `.wasm` constant (`(module (func (export "opendash_run") (result i32) i32.const 0) (memory (export "memory") 1))`, zero new crate dependencies).

### Template Trust Boundary & Fallback Rendering (`S03`)
* `policy/trusted_env.rs` exposes `render_trusted_template_with_config` and `render_trusted_template_with_images_and_config` using `trusted_environment_with_config` + `install_trusted_loader` + `od_date` / `od_image` nonces + `AutoEscape::Html` + `MAX_TEMPLATE_FUEL`.
* `theme/resolver.rs` updates BOTH `render_content_with_config` AND `render_default_content_with_config` (`content_render/l10n.rs`) onto those two Trusted helpers (removing the `untrusted` render entrypoints).
* `page/render.rs` closes BOTH `ResourceOwner::User` (`#L109`) AND `render_untrusted_block*` (`#L255-L325`) fail-closed (`"User-authored custom template blocks are disabled."`).
* Before deleting the 7 dead untrusted modules (`theme_form_checks.rs`, `theme_html_walker.rs`, `theme_url_scopes.rs`, `theme_stmt_walker.rs`, `block_filter_checks.rs`, `block_url_scopes.rs`, `block_stmt_walker.rs`), move all actively reused symbols into their living homes:
  - Keep `query_hooks.rs` (`TemplateQueryExecutor`) untouched.
  - Move `is_search_form_tag`, `is_non_void_search_form_tag`, `validate_safe_form_action`, `advance_depths*`, and `HtmlDepths` from `theme_form_checks.rs` into `composition/html_attributes.rs` / `css.rs` (`validate_untrusted_extension_html_fragment` and `theme_validator.rs` stay unchanged).
  - Move `UrlScopeStack`, `resolve_expr_field_node`, `resolve_field_node_and_tail`, `classify_block_sensitive_expr`, `walk_block_ast_sequence`, `validate_block_query_call`, `check_block_expr_restrictions`, `check_block_call_arg_restrictions`, and `block_expr_touches_sensitive` needed by `trusted_block_env.rs`, `block_query_helpers.rs`, and `image_nonces.rs` into `policy/trusted_block_scopes.rs` (`<= 350` LOC) / `block_query_helpers.rs`.

### Format-2 Asset Routing, Startup & Restore Cutover (`S07`)
* **Relocate Format-2 Functions Before Deletion:**
  - Move `ThemeAssetResolution` and `resolve_theme_package_asset` into a new `cms/crates/opendash-engine/src/storage/theme/read/package_assets.rs` (`<= 200` LOC): drop `alias` and its raw `std::fs::read` branch, use `read_unhashed_theme_asset` exclusively for installed folder themes, and handle `id == STARTER_THEME_ID` when no `folder_slug` exists (or row absent/`availability != "ready"`) by reading from `builtin_starter_theme_files()`, validating optional `?v=<64-hex>` digest matches canonical starter digest (`GoneCacheExpired` -> `410` on mismatch, `public, max-age=31536000, immutable` on match, `public, no-cache` + `ETag` when unversioned) and requiring `path.starts_with("assets/") || manifest.assets.contains(path)`.
  - Move `initialize_new_layout`, `initialize_new_layout_with_bootstrap`, `layout_status`, `verify_integrity`, and `detach_restored_run` from `storage_layout_migration.rs` into `storage/storage_layout.rs`, plus `check_format2_startup(paths: &SitePaths) -> ApiResult<bool>` (replacing `storage_migration::check_startup`, returning `fresh_site = !paths.db_path().exists()` or checking `is_calendar(&read) == true` fail-closed without checking `runtime/storage-migration/`).
* **Unified Asset URL Emission & Safe Dev-Theme Fallback:**
  - `storage/theme/fallback.rs`: store bare 64-hex `digest` (not `"fallback-{digest}"`) in `ActiveTheme.revision_digest` so `package_storage::valid_current_theme_asset_url` and `enqueue.rs` 64-hex checks pass cleanly.
  - `storage/theme/load_active_theme.rs#L81-L90`: when `--dev-theme` dir basename fails `valid_folder_slug`, fall back `registered_folder_slug` to `Some(snap.manifest.theme_id.clone())` (matching `package_assets::readable_asset#L123`, which checks `dev.dev_theme_id() == Some(slug)`).
  - `storage/theme/read/activate_revision.rs#L435-L453`: `ActiveTheme::asset_url(asset)` emits `/themes/{slug}/{asset}` (`readable_theme_asset_url`, note `asset` already carries `assets/...` -> `/themes/{slug}/assets/...`) when `registered_folder_slug` is `Some`, and otherwise always emits `/theme/package/{id_key(&self.manifest.theme_id)}/{asset}?v={self.revision_digest}` (removing `/theme/{digest}/...`). Also delete unused `theme/resolver.rs::theme_asset_url`.
  - `opendash-core/src/theme/enqueue.rs::resolve_enqueued_assets`: default closure emits `/theme/package/{id_key(&manifest.theme_id)}/{asset}?v={hex_part}` (supporting `dev-<64-hex>` / `<64-hex>`), while `ActiveTheme::enqueued_assets` continues calling `resolve_enqueued_assets_with_url` via `self.asset_url`.
  - `storage/theme/read/list.rs::theme_presentation`: accept `folder_slug: Option<&str>`; emit `readable_theme_asset_url(slug, path)` when `Some(slug)` and `/theme/package/{id_key(id)}/{path}?v={digest}` when `None`, and update `package_assets::readable_asset` so installed **or scanned unregistered** folder theme screenshots (`valid_theme_asset_path`) resolve cleanly under `/themes/{slug}/assets/...`.
  - `opendash-template-sec`: remove `/theme/{digest}/...` + `fallback-` URL parser arms in `composition/html_attributes.rs#L198-L210`, `url_and_css.rs#L43`, and `css.rs#L410`, preserving `/themes/...` and `/theme/package/...`.
* **Fresh Init vs Pre-0069 DBs & Restore Cutover:**
  - `storage/mod.rs::init_db_with_options`: capture `let db_existed = db_path.exists();`; after `migrator().run(&db)` + `ensure_embedded_core_blocks`, call `storage_layout::initialize_new_layout(&db)` **only** when `!db_existed && !prepared_from_template`. Update `fast_test_template.rs` template creation to also call `storage_layout::initialize_new_layout`. Existing pre-`0069` test DBs (`baseline_0001.sqlite` in `storage/search/tests/migration_and_restore.rs`, `field_groups.rs`) stay untouched.
  - `restore.rs` & `snapshot_exec.rs`: reject `manifest.format_version != 2` or pre-`0069` schema **before** extraction (`409 Conflict` fail-closed); run `validate_and_rebase_copy` -> verify `is_calendar == true` -> run `detach_restored_run`; stop emitting `BackupFileKind::StorageMetadata` in `snapshot_exec.rs` while ignoring existing `StorageMetadata` records during `restore_to_new_root` (never writing `runtime/storage-aliases.json`); remove pre-Format-2 theme/plugin revision checks in `storage/restore.rs#L491-L573`; migrate `tests/ops/restore_failpoints.rs` to initialize a Format-2 DB via `storage::init_db`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **New Internal Modules (LOC `<= 600`):**
  - `cms/crates/opendash-template-sec/src/template_sec/policy/trusted_block_scopes.rs` *(extracted AST helpers still required by `trusted_block_env.rs`, `block_query_helpers.rs`, `image_nonces.rs`)*
  - `cms/crates/opendash-engine/src/storage/theme/read/package_assets.rs` *(relocated Format-2 + built-in starter `ThemeAssetResolution` / `resolve_theme_package_asset`)*
- **Moved to `docs/archive/` (`S01`):**
  - `docs/contracts/{M5_THEME_TEMPLATES, M6_PLUGIN_EXTENSIONS, M7_SITE_FEATURES, M8_OPERATIONS_RELEASE}.md` -> `docs/archive/contracts/`
  - `docs/operations/storage-layout-migration.md` -> `docs/archive/operations/`
- **Deleted Modules, Packages & Tests:**
  - `cms/examples/{themes/sample-theme/, plugins/sample-plugin/}`, `cms/sdk/as/`, `cms/packages/opendash-sdk/as/`
  - `cms/crates/opendash-engine/src/storage/import/`, `cms/crates/opendash-server/src/routes/import.rs`, `cms/crates/opendash-server/tests/theme/{sample_import_dry_run, sample_import_execute}.rs`, `cms/admin/src/features/themes/ThemeImportDryRunPreview.tsx`
  - `cms/crates/opendash-template-sec/src/template_sec/policy/{theme_form_checks, theme_html_walker, theme_url_scopes, theme_stmt_walker, block_filter_checks, block_url_scopes, block_stmt_walker}.rs`, `cms/crates/opendash-server/tests/theme/template_roles_security.rs`
  - `cms/admin/src/features/plugins/PluginDeveloperConsole.tsx`
  - `cms/crates/opendash-engine/src/storage_migration/`, `cms/crates/opendash-engine/src/storage/{storage_layout_migration, storage_layout_audit, storage_layout_test_support, theme/legacy_assets}.rs`, `cms/crates/opendash-server/src/cli_storage.rs`
- **Modified Core, Engine, Server, Admin, Skills, CI & Docs:** Listed per-slice in `S01`–`S07` below.

---

### Slice S01: Example Theme, Contract Archival & Living Docs Sync
* **Dependencies:** None.
* **File Ownership:**
  - Delete: `cms/examples/themes/sample-theme/`
  - Archive moves: `docs/contracts/{M5_THEME_TEMPLATES, M6_PLUGIN_EXTENSIONS, M7_SITE_FEATURES, M8_OPERATIONS_RELEASE}.md` -> `docs/archive/contracts/`; `docs/operations/storage-layout-migration.md` -> `docs/archive/operations/` *(updating all internal `../` links inside those 5 moved files)*
  - Docs & skills links: `docs/{README.md, archive/README.md, architecture/CMS_ARCHITECTURE.md, product/PRODUCT_REQUIREMENTS.md, contracts/{CORE_FOUNDATION, PLUGIN_ABI, M8_WRITER_INVENTORY, ADMIN_NAVIGATION_AND_SINGLE_EDIT}.md, operations/self-hosting.md, verification/{2026-11-24-spec3-dual-sdk-closure, 2026-11-30-direct-storage}.md, designs/{SITEMAP, acf-content-structure, ai-agent-blueprint-mcp-and-tokens, direct-package-and-calendar-media-storage, easy-packaging-and-release, entry-lifecycle-bulk-quick-edit, manual-redirects-and-404-log, multilingual-content-and-theme-l10n, official-update-center, open-theme-engine-and-p0-dx}.md, decisions/ADR-00{12,13,14,15,20}*.md}`
  - Repo/crate docs & scripts: `README.md`, `cms/README.md`, `cms/deploy/README.md`, `cms/examples/plugins/rust-seo-plugin/README.md`, `cms/crates/opendash-engine/src/plugin/README.md`, `cms/crates/opendash-plugin-sdk/README.md`, `cms/scripts/{codegraph-index-docs.mjs, check-i18n-inventory.json}`
* **Acceptance Criteria:**
  1. `cms/examples/themes/sample-theme/` and its `check-i18n-inventory.json` entry are removed; all references to archived contracts/migration docs (including inside the 5 moved files and `FIXED_CORE_DOCS` in `codegraph-index-docs.mjs`) point to `docs/archive/...`.
  2. `docs/product/PRODUCT_REQUIREMENTS.md` §2–§5 drops obsolete sample import / `--check-*` / AssemblyScript / `manifest_schema: 1..=2` language.
  3. `python3 cms/scripts/check-plans.py` and `check-i18n.mjs --strict` pass with zero broken links.
* **Rollback:** `git checkout` the moved/deleted/updated files prior to next slice commit.

### Slice S02: Retire M5 Selective Sample Import
* **Dependencies:** S01.
* **File Ownership:**
  - `cms/crates/opendash-core/src/{theme/{declarations.rs, tests/*}, schemas.rs}`
  - `cms/crates/opendash-engine/src/{theme/types.rs, storage_migration/recovery_bundle.rs, storage/{mod.rs, README.md, import/ (delete), storage_layout.rs, media_refs.rs, seo/sitemap_privacy_ingress_tests.rs}}`
  - `cms/crates/opendash-server/src/{app.rs, cli_main.rs, routes/{mod.rs, README.md, import.rs (delete)}}`
  - `cms/crates/opendash-server/tests/{theme.rs, ops/writer_barrier.rs, theme/{sample_import_dry_run.rs (delete), sample_import_execute.rs (delete), starter_theme.rs, theme_delivery_e2e.rs, theme_switch_preservation.rs}}`
  - `cms/admin/src/{api/{themes.ts, README.md}, features/themes/{ThemesPanel.tsx, ThemeSampleImportTab.tsx, ThemeImportDryRunPreview.tsx (delete)}}`, `cms/admin/scripts/test-themes-plugins-ops-users.mjs`
  - `.agents/skills/opendash-theme-authoring/{references/theme-contract.md, scripts/check_theme_quality.py}`, `cms/l10n/{opendash.pot, vi.po, error_codes.json}`, `cms/scripts/{run-tests.py, themes_plugins_safety_and_utilities_e2e.py}`, `docs/contracts/M8_WRITER_INVENTORY.md`
* **Acceptance Criteria:**
  1. `ThemeManifest` rejects `"sample"` (`schemas.rs` updated, `theme_props.len()` `33 -> 32`); `sync_contract_check.py --report-core-drift` passes with `0` drift.
  2. `routes/import.rs` (`/api/themes/{theme_id}/import/{dry-run,execute}`) and `storage/import/` (`ThemeSampleManifest`, `import_runs` media pin check, `recover_orphaned_import_runs`) are removed without modifying migrations `0001`–`0084`.
  3. `#/appearance/themes?tab=import` renders **Blueprint Import** directly (`ThemesPanel.tsx` tab label `"Blueprint import"`), `test-themes-plugins-ops-users.mjs` / `themes_plugins_safety_and_utilities_e2e.py` / `starter_theme.rs` / `theme_delivery_e2e.rs` / `theme_switch_preservation.rs` / `writer_barrier.rs` are updated cleanly, and `check-i18n.mjs --strict` passes.
* **Rollback:** Revert `S02` commit cleanly on feature branch (`0` SQL migration changes).

### Slice S03: Retire Dead M5 Untrusted Theme/Block AST Walkers
* **Dependencies:** S02.
* **File Ownership:**
  - `cms/crates/opendash-template-sec/src/template_sec/{block_validator.rs, css.rs, composition/html_attributes.rs, image_nonces.rs, policy/{mod.rs, environment.rs, trusted_env.rs, trusted_block_env.rs, block_query_helpers.rs, trusted_block_scopes.rs (new), part_block_scopes.rs, theme_form_checks.rs (delete), theme_html_walker.rs (delete), theme_url_scopes.rs (delete), theme_stmt_walker.rs (delete), block_filter_checks.rs (delete), block_url_scopes.rs (delete), block_stmt_walker.rs (delete)}, tests/*}`
  - `cms/crates/opendash-engine/src/{theme/{resolver.rs, tests/tests/suite_01.rs}, content_render/l10n.rs, page/{render.rs, tests/m6_s05_tests/{suite_01.rs, suite_03.rs, suite_04.rs}}, storage/{page/tests/s02_block_registry_tests.rs, settings/tests/general_and_options_tests.rs}}`
  - `cms/crates/opendash-server/tests/{builder/field_sets_integration.rs, theme/template_roles_security.rs (delete)}`
* **Acceptance Criteria:**
  1. `policy/trusted_env.rs` provides `render_trusted_template_with_config` & `render_trusted_template_with_images_and_config`, and `theme::resolver::{render_content_with_config, render_default_content_with_config}` delegate to them while preserving `AutoEscape::Html`, fuel budget, `od_image()` / `od_date()`, and `RichTextNonceTable`.
  2. `page::render` fails closed on `ResourceOwner::User` and removes `render_untrusted_block*`; shared helpers from `theme_form_checks.rs` & block AST scopes are relocated cleanly into `css.rs`/`html_attributes.rs` and `trusted_block_scopes.rs` so `query_hooks.rs` (`TemplateQueryExecutor`), `trusted_block_env.rs`, `block_query_helpers.rs`, `image_nonces.rs`, and `validate_untrusted_extension_html_fragment` compile and pass with `0` warnings.
  3. All 7 dead untrusted AST modules are deleted and `template_roles_security.rs` non-untrusted checks (if any) live alongside `trusted_theme_tests`.
* **Rollback:** Revert `S03` commit on feature branch.

### Slice S04: Retire M6 v1 Plugin Runner, Enforce `manifest_schema: 3..=4`, and Consolidate `permissions.http`
* **Dependencies:** S03.
* **File Ownership:**
  - `cms/crates/opendash-core/src/{plugin/{permissions.rs, permissions_validate.rs, routes_actions.rs, field_access.rs, tests/hook_tests.rs, tests/tests.rs}, theme/{manifest.rs, declarations.rs}, hooks.rs, hooks_tests.rs, schemas.rs}`
  - `cms/crates/opendash-engine/src/{hooks/types/dispatch_core.rs, plugin/{package_tests.rs, js_runtime/bootstrap_js.rs, host_ops/tests/egress_quota_tests.rs, manager/{runtime_exec.rs, owner_action/actions.rs, custom_hooks.rs, install_confirm.rs, subscriptions/registration.rs}, runtime/store_limits/runtime_exec.rs, review_regressions/*, tests/suite_01.rs}, storage/plugin/{editor_ops/mutations.rs, tests/s03_revision_tests.rs}}`
  - `cms/crates/opendash-plugin-sdk/src/lib.rs`, `cms/sdk/js/opendash.d.ts`, `cms/packages/opendash-sdk/index.d.ts`
  - `cms/crates/opendash-server/src/{app.rs, cli_dev.rs, routes/{README.md, plugin/packages_and_lifecycle.rs}}`
  - `cms/crates/opendash-server/tests/{ops/{restored_startup.rs, writer_barrier.rs}, builder/{cpt_builder_capabilities.rs, studio_builder.rs}, content/{editor_panel_layout.rs, field_exposure_grants.rs, provider_taxonomy_and_routes.rs}, site_media_seo/wordpress_permalinks.rs, plugin_egress_ssrf.rs, plugin/{admin_ui_and_metabox.rs, content_hooks.rs, content_type_bridge.rs, custom_routes.rs, declarative_ui.rs, entry_lifecycle_host_ops.rs, extensibility_e2e.rs, host_actions.rs, isolation_security.rs, plugin_e2e.rs, render_hooks_cache.rs, revisions.rs, taxonomy_bridge.rs, unified_js_runtime.rs}}`
  - `cms/admin/src/{App.tsx, api/{index.ts, plugins.ts, README.md}, features/plugins/{PluginsPanel.tsx, PluginDeveloperConsole.tsx (delete), useAdminPlugins.ts}}`
  - `.agents/skills/{opendash-elephant/SKILL.md, opendash-theme-authoring/references/assets-js-and-functions.md, opendash-plugin-authoring/{SKILL.md, references/{plugin-manifest-and-packaging.md, js-runtime-db-and-jobs.md}, scripts/check_plugin_quality.py}}`
  - `cms/l10n/{opendash.pot, vi.po, error_codes.json}`, `cms/scripts/{check-i18n-inventory.json, themes_plugins_safety_and_utilities_e2e.py}`, `cms/crates/opendash-engine/src/plugin/README.md`, `docs/contracts/M8_WRITER_INVENTORY.md`
* **Acceptance Criteria:**
  1. `POST /api/admin/plugins/{id}/run`, `PluginDeveloperConsole` + `plugins-dev-tools-toggle`, `runPlugin`, `dispatch_plugin_run`, `writer_barrier` `"plugin_run"` assertion, and `"plugin/manual_run"` UI/skill scaffolding (`editor_ops/mutations.rs` switches to `content/after_save`) are removed (`PluginManager::run_plugin` guarded `#[cfg(test)]` only).
  2. `PluginManifest` requires `manifest_schema: 3 | 4` (`default_manifest_schema() -> 0`, `from_json_with_package_assets` `.unwrap_or(0)`, `schemas.rs` `"required"` + `"minimum": 3`, `cli_dev.rs` `new plugin --lang rust` adds `"manifest_schema": 3`); stored DB plugin manifests go through `PluginManifest::from_json_str` fail-closed.
  3. `permissions.http` accepts ONLY `"*"` / `"https://*"` (`manifest_schema: 4` & `to_runtime_manifest` sync), `ThemeFunctionsSpec` requires `permissions.http.is_empty()`, `routes_actions.rs` drops flat URL runtime parsing, `sync_contract_check.py` passes with `0` drift, and all ~22 affected Rust test suites + `sample-plugin` references in `suite_01.rs` compile (Note: `S04` migrates or leaves only `S05` test fixture replacements clean in commit order — update `suite_01.rs` sample-plugin calls together or ensure `S04` keeps `S05` compilable under `#[cfg(test)]` `PluginManager::run_plugin` with valid `manifest_schema: 3` temp fixture if checked mid-slice).
* **Rollback:** Revert `S04` commit on feature branch.

### Slice S05: Retire AssemblyScript SDK & Legacy `sample-plugin`
* **Dependencies:** S04.
* **File Ownership:**
  - Delete: `cms/sdk/as/`, `cms/packages/opendash-sdk/as/`, `cms/examples/plugins/sample-plugin/`
  - Update: `cms/packages/opendash-sdk/{package.json, README.md, test.mjs}`, `cms/sdk/README.md`, `cms/README.md`, `cms/crates/opendash-server/src/cli_dev.rs`, `cms/scripts/check-i18n-inventory.json`
  - Test fixtures: `cms/crates/opendash-core/src/{id.rs, plugin/tests/scaffold_validation_tests.rs}`, `cms/crates/opendash-engine/src/{plugin/package_tests.rs, plugin/tests/suite_01.rs, storage/plugin/tests/s03_revision_tests.rs, theme/tests/s03_package_block_tests.rs}`, `cms/crates/opendash-server/tests/{ops/hub_publisher.rs, plugin/extensibility_e2e.rs}`
  - Docs & skills: `docs/{contracts/PLUGIN_ABI.md, architecture/{CMS_ARCHITECTURE, TECH_STACK}.md, designs/SITEMAP.md}`, `.agents/skills/opendash-plugin-authoring/{SKILL.md, references/plugin-manifest-and-packaging.md, scripts/check_plugin_quality.py}`
* **Acceptance Criteria:**
  1. `cms/sdk/as/`, `cms/packages/opendash-sdk/as/`, `cms/examples/plugins/sample-plugin/`, `--lang as`, and dead `sample-plugin.zip` checks in `check_plugin_quality.py` are deleted (`opendash new plugin` accepts `js|rust` only).
  2. `node cms/packages/opendash-sdk/test.mjs` passes with JS (`index.d.ts` parity) + mock harness tests.
  3. `suite_01.rs` KV/uppercase/JSON tests pass via inline `plugin.js` (`manifest_schema: 3`), `test_package_validation_sample_zip` validates a static minimal valid `.wasm` byte constant (`opendash_run` export), and `extensibility_e2e.rs` inspects a temp `plugin.js` (`manifest_schema: 3`) ZIP.
* **Rollback:** Revert `S05` commit on feature branch.

### Slice S06: Retire Legacy CLI Validation Flags
* **Dependencies:** S05.
* **File Ownership:**
  - `cms/crates/opendash-server/src/{cli_main.rs, cli_dev.rs, cli_setup/mod.rs, README.md}`
  - `cms/crates/opendash-engine/src/theme/{mod.rs, diagnostics.rs}`
  - `cms/crates/opendash-core/src/schemas.rs`, `cms/l10n/error_codes.json`
  - Tests & deploy/CI scripts: `cms/crates/opendash-server/tests/{ops/{cli_setup_test.rs, restored_startup.rs, runtime_config_and_proxy.rs}, plugin/{custom_routes.rs, extensibility_e2e.rs, render_hooks_cache.rs, unified_js_runtime.rs}, theme/{chrome_cache_icons.rs, starter_blog.rs, theme_ergonomics.rs, theme_functions_dev_e2e.rs, trusted_js_svg_enqueue.rs}}`
  - `cms/deploy/{install-linux.sh, opendash.service, opendash@.service}`, `.github/workflows/{release.yml, release-validation.yml}`, `cms/scripts/{verify-release-artifact.py, open_theme_freedom_e2e.py, README.md}`
  - Docs & skills: `README.md`, `cms/examples/{themes/{opendash-starter-theme, theme-js-starter}/README.md, plugins/rust-seo-plugin/README.md}`, `docs/{contracts/PLUGIN_ABI.md, operations/self-hosting.md}`, `.agents/skills/opendash-{plugin,theme}-authoring/**`
* **Acceptance Criteria:**
  1. `--check-theme`, `--check-plugin`, and `--check-config` top-level flags are removed (`--l10n-extract` & `--l10n-compile` retained under explicit L10n CLI flags section).
  2. All tests, deploy scripts, CI workflows (`release.yml`, `release-validation.yml`), E2E scripts, and docs invoke `opendash check theme|plugin|config`; `opendash check plugin` rejects unexpected trailing args cleanly, and `extensibility_e2e.rs` assertions align with `opendash check` JSON structure (`{"ok": true, "summary": ...}`).
* **Rollback:** Revert `S06` commit on feature branch.

### Slice S07: Retire Offline Storage Format-1 Conversion & Legacy `/theme/{revision_digest}/...` Asset Route
* **Dependencies:** S06.
* **File Ownership:**
  - Delete: `cms/crates/opendash-engine/src/storage_migration/`, `cms/crates/opendash-engine/src/storage/{storage_layout_migration.rs, storage_layout_audit.rs, storage_layout_test_support.rs, theme/legacy_assets.rs}`, `cms/crates/opendash-server/src/cli_storage.rs`
  - Create & migrate helpers: `cms/crates/opendash-engine/src/storage/theme/read/package_assets.rs` (new), `cms/crates/opendash-engine/src/storage/storage_layout.rs` (absorb `initialize_new_layout*`, `layout_status`, `verify_integrity`, `detach_restored_run`, `check_format2_startup`), `cms/crates/opendash-engine/src/storage/{mod.rs, fast_test_template.rs, restore.rs, theme/{mod.rs, write.rs, fallback.rs, load_active_theme.rs, read/activate_revision.rs, read/list.rs}}`
  - Core & template security: `cms/crates/opendash-core/src/{theme/{enqueue.rs, tests/tests/suite_01.rs}, backup.rs, backup_manifest_v2.rs}`, `cms/crates/opendash-template-sec/src/template_sec/{css.rs, composition/{html_attributes.rs, url_and_css.rs}}`
  - Engine & server: `cms/crates/opendash-engine/src/{lib.rs, restore.rs, theme/resolver.rs, backup_worker/service/snapshot_exec.rs}`, `cms/crates/opendash-server/src/{lib.rs, app.rs, cli.rs, cli/auth.rs, cli_dev.rs, cli_main.rs, routes/{README.md, themes/{mod.rs, package_assets.rs, packages_and_overrides/override_if_match.rs, types.rs}}}`
  - Tests, scripts, skills & L10n: `cms/crates/opendash-server/tests/{ops.rs, ops/{legacy_theme_assets.rs, restore_failpoints.rs, backup_restore_e2e.rs}, theme/trusted_js_svg_enqueue.rs, support/current_packages.rs}`, `cms/scripts/{run-tests.py, check-i18n-inventory.json, studio_ux_polish_e2e.py, direct_storage_e2e.py}`, `cms/l10n/{opendash.pot, vi.po, error_codes.json}`, `.agents/skills/{opendash-theme-authoring/references/templates-and-helpers.md, opendash-theme-qa/scripts/visual_qa_runner.py}`, `cms/crates/opendash-engine/src/storage/README.md`
* **Acceptance Criteria:**
  1. `opendash storage`, `storage_migration/`, `storage_layout_migration.rs`, `storage_layout_audit.rs`, `storage_layout_test_support.rs`, and `legacy_assets.rs` (`storage-aliases.json`) are removed; live helpers (`ThemeAssetResolution`, `resolve_theme_package_asset` without unsafe `std::fs::read`, `initialize_new_layout*`, `detach_restored_run`, `check_format2_startup`) live in `storage/theme/read/package_assets.rs` and `storage_layout.rs`.
  2. Fresh DBs (`!db_existed && !prepared_from_template` in `init_db_with_options`, plus `fast_test_template.rs`) start in Format 2 while pre-existing `baseline_0001.sqlite` tests (`field_groups.rs`, `unified_field_content_cutover.rs`, `migration_and_restore.rs`) pass unchanged; non-Format-2 startup and pre-Format-2 restores fail closed pre-extract (`restore_failpoints.rs` upgraded to Format 2; `snapshot_exec.rs` stops writing `StorageMetadata` while `restore.rs` ignores `StorageMetadata` on existing `v0.3.x` backups and runs `detach_restored_run`).
  3. `/theme/{revision_digest}/{*path}` returns `404`; `fallback:opendash-starter` (`revision_digest` 64-hex), `--dev-theme` (including non-kebab folder fallback to `theme_id`), `ThemeList` screenshots, and `resolve_enqueued_assets` emit `/themes/{slug}/assets/...` or `/theme/package/{id_key}/{asset}?v={64-hex}` with `ETag`, SVG CSP, and symlink checks (`legacy_theme_assets.rs` repurposed for these assertions; `trusted_js_svg_enqueue.rs`, `direct_storage_e2e.py`, and `studio_ux_polish_e2e.py` updated).
  4. `run-tests.py`, `check-standards.py`, and `check-i18n.mjs --strict` pass with zero broken filters or stale inventory entries.
* **Rollback:** Revert `S07` commit on feature branch.

---

### Verification Plan

Following the 3-tier verification standard ([AGENTS.md](../../AGENTS.md)):
1. **Tier 0 (between intermediate slices `S01`–`S06`):**
   - `python3 cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck` *(for slices touching `cms/admin/`)*
   - `python3 cms/scripts/check-plans.py` *(for slices touching `docs/`, `.agents/`, or `cms/**/README.md`)*
2. **Tier 1 (single unified run after `S07` and single `origin/main` merge before reporting to Owner):**
   - `python3 cms/scripts/check-tier1-fast.py`
   - `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift`
   - `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test`
   - `python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test`
   - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:studio-ux && npm --prefix cms/admin run test:studio-components`
   - `node --test cms/admin/scripts/test-themes-plugins-ops-users.mjs`
   - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - `python3 cms/scripts/run-tests.py --changed`
   - Chrome Playwright E2E regression on affected surfaces (`themes_plugins_safety_and_utilities_e2e.py`, `studio_tailwind_and_blueprint_import_e2e.py`, `direct_storage_e2e.py`) + `/egm-drift-report` on `feat/legacy-m5-m8-cleanup`.
3. **Tier 2:** Deferred to batch release schedule (`run-tests.py --group all --release`), unless explicitly requested by Owner.
