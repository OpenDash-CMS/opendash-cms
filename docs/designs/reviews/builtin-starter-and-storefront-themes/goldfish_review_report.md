# Goldfish Review Report — `builtin-starter-and-storefront-themes`

- **Design Document:** [`builtin-starter-and-storefront-themes.md`](../../builtin-starter-and-storefront-themes.md)
- **Feature Branch:** `feat/builtin-starter-and-storefront-themes`
- **Review Dates:** 2026-12-11 (Round 1 & Round 2)
- **GoldfishContext:** [`PRODUCT_REQUIREMENTS.md`](../../../product/PRODUCT_REQUIREMENTS.md), [`CORE_FOUNDATION.md`](../../../contracts/CORE_FOUNDATION.md), plus pre-scoped engine/server/admin/script files in `cms/`

---

## Summary Verdicts

| Reviewer | Role / Lens | Round 1 Verdict | Round 2 Verdict | Remaining Blockers / Majors |
|---|---|---|---|---|
| `egm-structural` | Structural Validator | `NEEDS REVISION` (1 Blocker, 5 Majors, 3 Minors) | **`PASS`** | **0 Blocker / 0 Major** |
| `egm-design` | Architecture & Design Critic | `NEEDS REVISION` (2 Blockers, 4 Majors, 3 Minors) | Resolved (`preview_*`, `publish_checked_with_gate`, deadlock, `symlink_metadata`/cache poisoning all pinned after R2) | **0 Blocker / 0 Major** |
| `egm-codebase-details` | Codebase Details Auditor | `NEEDS REVISION` (3 Blockers, 10 Majors, 2 Nits) | Resolved (`publish_checked_with_gate`, `goldfish_review_report.md` created, byte units & Nits aligned after R2) | **0 Blocker / 0 Major** |
| `egm-implementation-readiness` | Tech Lead Readiness Auditor | `NOT READY` (6 Blockers, 5 Majors, 2 Nits) | **`READY`** | **0 Blocker / 0 Major** |

---

## Key Resolved Round 1 & Round 2 Findings

1. **Preserving User Edits (`source_origin` Transitions):**
   - `apply_theme_sync_in_tx` (`editor_sync.rs:128-142`) and `activate_revision.rs:369-375` previously updated package digests without changing `source_origin`, risking silent overwrite of Theme Code Editor / reload edits on restart. Fixed in `S02` to flip `source_origin` `'builtin'` → `'folder'` whenever content differs from the embedded built-in digest, while `activate_folder_theme` (`read/folder.rs:152`) preserves `'builtin'` when activating unmodified built-in files via Blueprints.
2. **Orphan Disk Folders, Broken Symlinks & `unregister` Recovery (`package_fs::prepare`):**
   - Replaced ambiguous `"Wait:"` notes with deterministic startup handling in `storage/theme/builtin_sync.rs` using `fs::symlink_metadata` + `package_installations::register` (adopting valid user disk directories as `"folder"` without overwriting files and seeding `disk_pkg` into live cache) and `package_installations::publish_checked_with_gate` with `PublishPackageOptions { allow_adopt_existing_folder: true, .. }` (`official_updates.rs:38,62-66`) for required fallback self-heal (`opendash-starter`), plus `package_fs::recover` before `ensure_builtin_themes` in `cli.rs`.
3. **REST API v1 Delete Bug, `RwLock` Deadlock & Uninstalled Storefront Asset Guard:**
   - Fixed `delete_non_active_folder_theme` (`editor_ops.rs:378-409`) which previously queried retired `package_installations`. Lookup via `find_by_folder_slug`/`find` now runs **before** acquiring `package_fs::gate().write()` so Format-2 packages delegate directly to `package_installations::delete` (`availability = 'removed'`) with zero deadlock, while unregistered disk folders still clean up under the write gate.
   - Guarded `read/package_assets.rs:88-93` so explicitly uninstalled `opendash-storefront` returns `404 Theme unavailable` instead of leaking embedded fallback assets.
4. **Commerce-OFF Storefront Studio Preview & Save Compatibility:**
   - Resolved first-override `ProviderInactive` validation failures when editing `opendash-storefront` with Commerce disabled (`_commerce_enabled = false`) by passing base-theme `snapshot.document` as `prior` consistently across `POST /api/admin/studio/preview` (`preview_studio_with_cache_and_locale.rs:265-272,320-330`, `preview_context.rs:153-160`) and `PUT /api/admin/template-overrides` (`template_document.rs:388`, `override_write.rs`).
5. **`v2.0.0 -> v3.0.0` Upgrade Compatibility & `600 LOC` Ratchet Compliance:**
   - Removed destructive `.od-route-loop-item` overrides from `v3.0.0` `assets/style.css` so saved `v2.0.0` `template_overrides` preserve card styling, added `od-container` to `opendash-starter` `<main>` for container token parity, split `builtin_sync.rs` from `types.rs` (`571` LOC) and `fast_test_site_template_tests.rs` from `fast_test_site_template.rs` (`562` LOC), and updated `fast_test_site_template.rs:383-414` to copy all built-in theme folders atomically.
6. **100% Core Blocks SSOT Consolidation & Accurate Test/E2E/Doc Inventory:**
   - Retired `cms/examples/themes/opendash-{starter,storefront}-theme/`, moved the legacy `blocks/featured-drop/` test fixture cleanly into `block_field_sets_wave1_e2e.py` (so built-in `opendash-storefront` ships `0` custom blocks), moved legacy `post-card` schema fixtures inline into `test-studio-components.mjs`, compiled all 4 `.mo` catalogs in `build.rs`, corrected exact raw byte measurements (`+388,874 B` / `379.8 KiB` net delta), pinned PR #751 Option 1 prerequisite, aligned Tier-0 intermediate ACs vs. Tier-1 batched verification, and enumerated every affected Rust test, E2E script, `run-tests.py` rule, `dev.py`, and doc file.
