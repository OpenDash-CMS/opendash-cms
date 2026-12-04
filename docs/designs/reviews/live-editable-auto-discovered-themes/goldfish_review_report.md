# Goldfish Annotated Review Report — Spec A (`live-editable-auto-discovered-themes`)

- **Target:** [Live-Editable Folder Themes, Root Template Auto-Discovery, Complete Trusted Theme Engine & Admin Code Editor (Spec A)](../../live-editable-auto-discovered-themes.md)
- **Date:** 2026-12-04
- **Baseline:** `6126d3f9a`
- **Scope:** Pre-approval EGM Design Review (4-agent Round 1: `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`; followed by targeted Round 2 re-verification by the same 4 reviewers).
- **Status:** Round 1 & Round 2 resolved (0 Blocker / 0 Major remaining across `egm-design`, `egm-implementation-readiness`, `egm-structural`, and final `egm-codebase-details` path/test/override caller clarifications applied cleanly). Owner Step 4 approval (`Status: Approved`) remains separate.

---

## Round 1 Findings & Resolutions

Round 1 surfaced **0 Blocker / 2 Major** (`egm-structural`), **8 Blocker / 5 Major** (`egm-implementation-readiness`), **6 Blocker / 2 Major** (`egm-codebase-details`), and **4 Blocker / 3 Major** (`egm-design`). All overlapping items consolidated into the 14 concrete design and codebase fixes below, every one applied directly to the draft spec:

### Design & Security Fixes (`egm-design` / `egm-codebase-details`)
1. **Prevent Editor-prop XSS in Declarative Blocks (`egm-design` Blocker 1):** Switched `blocks/<slug>/render.html` to a dedicated `trusted_block_environment_core` (lenient undefined, `AutoEscape::Html`, read-only filters/loops/macros, **explicitly omitting `| safe`**) and preserved `is_valid_block_url_expr` + `forbids_dynamic_interpolation` on `on*` events and nonce/Studio attributes because `hydrated_props` can be authored by `Editor` users.
2. **Complete Trusted Theme Rendering & Strict Post-Render Separation (`egm-design` Blocker 2, `egm-codebase-details` Blocker 2, `egm-implementation-readiness` Blocker 5):** Updated `preview.rs#L194`, `css.rs#L249` / `#L551`, `theme_form_checks.rs#L197`, `theme_html_walker.rs#L145`, and `theme_stmt_walker.rs#L177` to honor `allow_trusted_theme_markup` and wire `trusted_environment_with_config` + `install_trusted_loader`. Created `template_sec/css_trust.rs` and `trusted_block_env.rs` so `css.rs` (`600` LOC) and `theme_html_walker.rs` (`495` LOC cap) never exceed LOC ceilings; shared `has_css_ie_behavior_property` across both `css.rs` and `url_and_css.rs`.
3. **`activity_logs` CHECK Constraint Compatibility (`egm-codebase-details` Blocker 1):** Changed Code Editor audit logging from unsupported `"theme_editor"` to valid `"studio"` category in `activity_logs`, preserving `Migrations: 0`.
4. **Symlink Check Ordering & Lock-Free Pre-Validation (`egm-design` Blocker 3 & Major 6):** Ordered `snapshot_exec.rs` to run `ensure_no_reparse_or_symlink` before skipping ignored directories (`node_modules/`, `.git/`), required Code Editor pre-save validation to run on an in-memory map *before* acquiring `package_fs::gate().write()`, expanded `dir_fingerprint` to `(len, mtime_nanos, ctime_nanos, dev+ino)` with explicit cache eviction, and required `SiteCoordinator::acquire(paths)` for offline `opendash theme reload`.

### Runtime Live-Editing, Auto-Discovery & Restore Fixes (`egm-implementation-readiness` / `egm-codebase-details` / `egm-design`)
5. **Eliminate Remaining SHA-256 / Stale DB Gates (`egm-design` Blocker 4, `egm-codebase-details` Blocker 5, `egm-implementation-readiness` Blocker 1 & Major 9):** Removed `file_digests` / `content_digest` / `410 GONE` checks on Format-2 themes in `package_assets.rs`, `CapturedTheme::part` (`write.rs#L295`), `PluginManager::ensure_active_theme_cache` (`lifecycle.rs#L150-L245`), and `capture_active_theme_in_conn` (`version_matches`); wrapped `override_if_match.rs` `folder-*` reads in `package_fs::gate().read()` + `read_unhashed_theme_asset`; matched `--dev-theme` by both `theme_id` and dirname; updated all direct SQLite `manifest_json` callers (`validate_filter_in_tx.rs`, `template_edit_policy.rs`, `items_and_slots.rs`, `public_media.rs`, `load_term_ref_hydration_map_in_conn.rs`, `list_studio_targets.rs`) to read live-resolved manifests.
6. **Format-1 Migration & Post-Restore DB Sync (`egm-design` Blocker 3):** Added `storage_migration/planning.rs#L94-L106` to allow live-edited folder themes during migration, and required `activate_recovery` to resync restored folder theme metadata (`1024` files / `64 MiB` limit) while retaining strict SHA-256 verification for all plugins.
7. **Split `ThemeManifest::validate_structural` vs `validate_resolved` (`egm-implementation-readiness` Blocker 2, `egm-codebase-details` Blocker 3):** Deferred `screenshot`, `part_formats`, `part_editor`, and `preview_target` cross-checks until after `resolve_effective_manifest` merges auto-discovered entries and `effective_assets` (fixing `schema.rs#L190`, `preview_theme.rs`, `source_validation.rs`, and `pattern.preview_asset`).
8. **`patterns/*.json` Metadata & `partials/**` MiniJinja Loader (`egm-implementation-readiness` Blockers 3–4, `egm-codebase-details` Blocker 4):** Added `ThemePatternFile` wrapper preserving `BuilderDocument` `deny_unknown_fields` elsewhere, wired `loader_templates` (`partials/**`/`layouts/**`/`macros/**`) into `ActiveTheme`, `DevThemeSnapshot`, `ThemeCompositionCache`, and `environment.rs` (running actual MiniJinja compile instead of early-returning unchecked).
9. **Filename & Edge-Case Rules (`egm-implementation-readiness` Major 10, `egm-codebase-details` Major 8):** Raised `valid_file_name` stem cap (`96 -> 160`), normalized `page-layouts/<kebab-or-snake>.html` with collision guard, disallowed silent duplicate `page-<slug>.html` vs `single-page--<slug>.html`, and routed `read_v2_zip_entries` (`package.rs#L202`) & `collect_pack_files` (`cli_dev.rs#L494`) through `is_ignored_theme_entry` (keeping `assets/README.md` rejected).

### Code Editor API, UI & Documentation Fixes
10. **Body Limit, `PrelocalizedErrorResponse` & `client.ts` `diagnostics[]` (`egm-implementation-readiness` Blocker 6, `egm-design` Major 5, `egm-codebase-details` Major 8):** Defined JSON `{ "content": string }` payload with `.layer(DefaultBodyLimit::max(V2_MAX_THEME_ASSET_TEXT_BYTES + 64 * 1024))` in `app.rs`, required `PrelocalizedErrorResponse` on `422` errors, and added `diagnostics[]` parsing to `cms/admin/src/api/client.ts`.
11. **Unpaired Block Creation, `functions.js` & Inactive Theme Isolation (`egm-implementation-readiness` Blockers 7–8, `egm-design` Major 5):** Allowed standalone single-file validation for `blocks/<slug>/{block.json,render.html}` (plus UI **New Block** preset) and `functions.js` editing; guarded `DELETE` against referenced manifest files and broken `od_part`/loader refs; gated active-theme DB syncs strictly on `theme_id == active_selection.theme_id`; standardized `423 Locked` for Safe Mode across `PUT`/`DELETE`/`POST reload`; fixed binary `415`, segment-wise `*path` encoding, and RFC-quoted ETag.
12. **LOC Ceiling Compliance (`egm-codebase-details` Major 7, `egm-implementation-readiness` Minor 14):** Moved **Edit Code** / **Reload** buttons to `ThemeRevisionActions.tsx` (`95` LOC) to protect `ThemesPanel.tsx` (`583/600` LOC) and specified helper extraction in `app.rs` (`877/883` LOC).
13. **Structural & Test-Scope Alignment (`egm-structural` Majors 1–2, `egm-codebase-details` Blocker 6):** Fixed `router.tsx` -> `router.ts`, `/_theme/...` -> `/theme/{revision_digest}/{*path}`, synced `Target Files`, `Slice S01..S05`, and `SITEMAP.md`, and explicitly documented which obsolete strict assertions in `package_install.rs`, `current_storage_tests.rs`, `suite_01.rs`, `suite_02.rs`, and `test-admin-navigation.mjs` are updated to reflect the new live/auto-discovery behavior.

---

## Round 2 Re-Verification

All 4 Round 1 reviewers re-checked the revised draft spec (`docs/designs/live-editable-auto-discovered-themes.md`) and `docs/designs/SITEMAP.md` on 2026-12-04:

- **`egm-implementation-readiness`:** **0 Blocker / 0 Major** remaining (noted 3 minor file-path nits: `policy/composition_cache.rs`, `template_sec/{mod,policy/mod}.rs`, `storage/theme/mod.rs` in S04, `theme_html_walker.rs` spelling).
- **`egm-structural`:** **0 Blocker / 0 Major** remaining (noted 1 minor alignment between `Target Files` Row 9 and S01/S02 test ownership).
- **`egm-design`:** **0 Blocker / 0 Major** remaining (noted 1 minor improvement for `css.rs#L555` empty `url('')` when `cover_url` is null/empty).
- **`egm-codebase-details`:** Confirmed all Round 1 items closed; surfaced 2 remaining Blockers + 1 Major + 3 Minor on the revised diff:
  1. `search_form_csec_tests.rs#L38-L67,#L97-L109` (`compile_theme` / `(true, true, true)`) contradicted keeping `search_form_csec_tests` unmodified when lifting `<form method="post">`/`<input type="email|date">` for `allow_trusted_theme_markup = true`.
  2. Non-existent `template_sec/composition/composition_cache.rs` (actual path `template_sec/policy/composition_cache.rs`).
  3. Missing override callers (`storage/overrides/{part_sources.rs, preview_document.rs, candidates/render_preview_part.rs}`) needed to pass `loader_templates` into `preview.rs`.
  4. Minor notes: `css.rs#L525-L533` & `#L555` / `composition_cache.rs#L359`, `theme_html_walker.rs` typo, and avoiding global `themes_root` test races across parallel `cargo test` runs.

### Final Closure Applied Post-Round 2
All 3 items from `egm-codebase-details` plus every Minor nit across all 4 Round 2 reviews were immediately applied directly in `docs/designs/live-editable-auto-discovered-themes.md`:
- Explicit separation in `search_form_csec_tests.rs` (preserving 100% strict rules for `allow_trusted_theme_markup = false` and aligning `compile_theme`/`(true, true, true)` assertions with ADR-0020 trusted form support).
- Corrected `template_sec/policy/composition_cache.rs`, added `template_sec/{mod,policy/mod}.rs` & `storage/theme/mod.rs`, fixed `theme_html_walker.rs` typo, and aligned S01/S02/S05 test ownership.
- Added `storage/overrides/{part_sources.rs, preview_document.rs, candidates/render_preview_part.rs}` to Target Files & S03 File Ownership with `render_preview_csec_fragment_with_loader_and_config`.
- Routed `css.rs#L555` (0 LOC increase) to `css_trust::validate_inline_style_attr_post_render` (supporting empty `url('')` on null `cover_url` while keeping strict block Editor-prop URL/CSS rules), aligned `composition_cache.rs#L359` & `preview.rs#L249` (`allow_search_form = false`), and scoped `live_cache` by canonical `themes_root` to avoid parallel test races.

## Documentation Checks

- `python3 cms/scripts/check-plans.py`, `python3 cms/scripts/check-plans.py --self-test`, and `git diff --check` verified after final spec edits.
- **Note:** `Status` intentionally remains `Draft` (Step 2/3 of OpenDash 7-step EGM process) awaiting Owner approval in Step 4; zero `cms/` production or test files have been modified yet.
