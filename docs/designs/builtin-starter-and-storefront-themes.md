# Design Spec: Built-in Pre-Installed `opendash-starter` (Default Active) & `opendash-storefront` (`builtin-starter-and-storefront-themes`)

* **Status:** Verified (Tier-2 `--release` [2026-12-12](../verification/2026-12-12-v0-4-0-release-verified.md))
* **Approved By:** Owner
* **Approval Evidence:** Owner chat approval ("duyệt") on 2026-12-11 (Option 1: merge PR #751 first, then implement S01–S05)
* **Date:** 2026-12-11
* **Author:** Orion / Elephant
* **Feature Branch:** `feat/builtin-starter-and-storefront-themes`
* **Reserved Migrations:** None (`0` SQL migrations; schema remains at `0084`, `468/1,024` `sqlite_schema` objects = `45.7%`)
* **New Dependencies:** None (`0` new Cargo crates or npm packages)
* **Related Contracts:** [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md)
* **Goldfish Review:** [Goldfish Round 1–2](reviews/builtin-starter-and-storefront-themes/goldfish_review_report.md) (`egm-structural`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`; all Blockers & Majors resolved)

---

## Overview

Embed and pre-install **two official 100%-core-block themes** directly inside the single `opendash` executable via `opendash-embedded-assets`:

1. **`opendash-starter` (`v3.0.0`, Default Active, Required Fallback):** Upgrade the minimal `v2.0.0` built-in starter (`cms/crates/opendash-server/src/builtin_themes/opendash-starter/`) to the full-featured editorial blog theme (100% native `core/*` blocks, self-hosted `.woff2` typography, 4-column footer with 3 footer menu slots, 23 Studio-editable block parts with complete `part_formats` + `part_editor` metadata, 5 patterns, 10 options, and light-only CSS/JS with legacy OS dark-mode detection removed). Pre-installed and activated by default (`theme_active_selection.theme_id = "opendash-starter"`) on fresh sites.
2. **`opendash-storefront` (`v1.1.0`, Pre-Installed, Optional, Inactive by Default):** Embed the official multi-category E-Commerce storefront theme (`cms/crates/opendash-server/src/builtin_themes/opendash-storefront/`) alongside `opendash-starter` using 100% native `core/*` blocks (`0` custom blocks). Pre-installed automatically on boot so merchants can activate it immediately in Admin → Themes (`#/appearance/themes`), **never auto-activated**, and respecting explicit user uninstalls or local edits.

Simultaneously eliminate repository duplication by consolidating the standalone theme copies at `cms/examples/themes/opendash-starter-theme/` and `cms/examples/themes/opendash-storefront-theme/` into `cms/crates/opendash-server/src/builtin_themes/{opendash-starter,opendash-storefront}/` as the single source of truth (SSOT), while strictly enforcing zero automatic demo data seeding.

---

## The Problem

1. **Minimal built-in starter vs. duplicate polished example:** Today, the single `opendash` binary embeds a barebones `v2.0.0` `opendash-starter` (`80,200 B`, 0 options, 0 patterns, 2 parts), while the polished editorial starter theme (`424,077 B`, 10 options, 5 patterns, 23 parts) lives separately under `cms/examples/themes/opendash-starter-theme/`.
2. **Storefront theme not bundled inside the CMS binary:** Merchants enabling OpenDash Commerce Core expect `opendash-storefront` to already be installed in Admin → Themes (`#/appearance/themes`), instead of locating `cms/examples/themes/opendash-storefront-theme/`, packaging a `.zip`, and uploading it manually.
3. **Maintenance drift across duplicated theme trees & subtle lifecycle gaps:** Keeping parallel directories (`builtin_themes/` vs. `examples/themes/`) causes l10n, Tailwind, container CSS, and test drift. In addition, the current built-in sync path has real latent bugs when editing or removing built-in themes (`apply_theme_sync_in_tx` never flips `source_origin = 'builtin'`, `delete_non_active_folder_theme` queries the retired `package_installations` table, and `fast_test_site_template.rs` copies only `STARTER_THEME_ID`).

---

## Goals

1. **Dual Built-in Pre-Installation (`opendash-starter` Active + `opendash-storefront` Ready):**
   - On fresh site startup (`opendash serve`, `opendash seed`, `opendash blueprint apply`, or `fast_test_site_template`), both `opendash-starter` (`source_origin = "builtin"`, `availability = "ready"`) and `opendash-storefront` (`source_origin = "builtin"`, `availability = "ready"`) are installed under `<site_root>/themes/`.
   - Fresh sites activate `opendash-starter` exclusively when `theme_active_selection` has no active theme (`selection.theme_id.is_none() || selection.revision_id.is_none()`). `opendash-storefront` stays inactive until explicitly activated by Admin or a blueprint.
2. **Upgrade `opendash-starter` `v2.0.0` → `v3.0.0` Safely:**
   - Replace `v2.0.0` files in `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` with the polished light-only `core/*`-block editorial theme (`theme_id: "opendash-starter"`, `text_domain: "opendash-starter"`), removing destructive `.od-route-loop-item` CSS overrides so older `v2.0.0` `template_overrides` retain borders/padding.
   - Upgrading existing sites refreshes unedited (`source_origin == "builtin"`) packages when embedded digests change, seeds `opendash-storefront` if absent, and never changes `theme_active_selection`.
3. **Zero Demo Data Auto-Seeding Invariant:**
   - Pre-installing built-in themes writes **only** theme files and package metadata (`installed_packages`, `theme_packages`, `theme_active_selection`, owner block/declaration sync when active). It **never** seeds posts, pages, products, categories, tags, menus, media, or commerce settings.
4. **Preserve User Edits, Support Clean Uninstall & Keep Runtime Fallback Safe:**
   - Any Theme Code Editor write, delete, batch save, reload, ZIP upload, or activation of modified disk files flips `source_origin` from `'builtin'` to `'folder'`/`'zip'`, protecting user customizations permanently across upgrades.
   - `opendash-starter` (`required_fallback = true`): cannot be deleted via Admin/REST API (`409 Conflict`); auto-heals DB registration on boot if marked `availability == "removed"` (`unregister`) while keeping live disk folders untouched when tests/operators remove individual disk files (runtime `/theme/package/*` fallback and in-memory `fallback_theme()` serve emergency requests without clobbering disk folders).
   - `opendash-storefront` (`required_fallback = false`): deletable when inactive via Admin UI (`DELETE /api/admin/themes/package/{id_key}`) and REST API v1 (`DELETE /api/v1/themes/{slug}`, fixed to call `package_installations::delete` instead of querying retired `package_installations` SQL); explicit uninstall (`availability == "removed"`) is respected across restarts and no longer exposes `/theme/package/*` embedded fallback assets after removal.
5. **Single Source of Truth Consolidation (100% Core Blocks):**
   - Retire `cms/examples/themes/opendash-starter-theme/` and `cms/examples/themes/opendash-storefront-theme/` cleanly (preserving `cms/examples/themes/theme-js-starter/`), remove the unused fixture `blocks/featured-drop/` from built-in `opendash-storefront` (moving that test fixture into `cms/scripts/block_field_sets_wave1_e2e.py`), and update all Tailwind, l10n, fixture, skill, script, and Rust test references.

---

## Non-Goals

- **No database schema changes / SQL migrations:** Schema remains at `0084` (`468/1,024` objects).
- **No automatic theme switching when toggling Commerce (`_commerce_enabled`):** Enabling Commerce never switches away from the site's active theme.
- **No automatic demo content seeding:** Empty sites remain empty until content is created or an explicit blueprint (`cms/fixtures/storefront-demo/`) is applied.
- **No removal of runtime legacy block-expansion helpers:** `cms/admin/src/builder/document/component_expansion.ts` remains intact so historical databases with older `opendash-starter-theme/*` block IDs keep upgrading safely.
- **No external CDN calls or committed `.mo` binaries:** Self-hosted `.woff2` fonts stay embedded; GNU `.mo` catalogs are compiled into Cargo `OUT_DIR` by `build.rs`.

---

## Non-Functional Requirements

- **Measured Binary Size Impact (Raw Bytes):**
  - Previous `builtin_themes/opendash-starter` (`v2.0.0`, 19 files): `80,200 B` (`78.3 KiB`).
  - Upgraded `builtin_themes/opendash-starter` (`v3.0.0`, excluding `.mo`/`README.md`): `405,402 B` (`395.9 KiB`), including 3 self-hosted `.woff2` fonts (`inter`: `129,176 B`, `jetbrains-mono`: `46,572 B`, `space-grotesk`: `35,784 B`; `211,532 B` = `206.6 KiB` total) and `assets/screenshot.webp` (`38,728 B`).
  - Built-in `builtin_themes/opendash-storefront` (`v1.1.0`, excluding `.mo`/`README.md`/`blocks/featured-drop/`): `47,004 B` (`45.9 KiB`; including `assets/screenshot.png` `4,318 B`, `"tailwind": "runtime"` already bundled).
  - Compiled `.mo` catalogs generated into `OUT_DIR` by `build.rs`: `opendash-starter-vi.mo` + `opendash-storefront-{vi,en}.mo` = `16,668 B` (`16.3 KiB`).
  - **Net uncompressed embedded delta:** **`+388,874 B`** (`+379.8 KiB` / `~0.37 MiB`) across the single binary — well under `< 1 MiB` and `100%` offline.
- **Validation & Security Limits:** Every asset complies with `V2_MAX_*` limits in `cms/crates/opendash-engine/src/theme/package_limits.rs` (`<= 8 MiB` code, `<= 16 MiB` fonts/images, `<= 32` locale files, `<= 16` dir depth, symlink rejection via `package_fs`). Static Tailwind CSS (`opendash-tailwind.css`) stays strictly `< 120 KiB`.
- **Module Size Compliance:** All new/modified unexempted `.rs`, `.ts`, `.tsx` files remain `<= 600` LOC (`check-standards.py`).

---

## Alternatives Considered

1. **Sequential Landing with PR #751 (Selected):** Merge PR #751 (`feat/english-core-block-demos`) into `main` first, then merge `origin/main` into `feat/builtin-starter-and-storefront-themes` before starting `S01`. Keeps PR diffs cleanly decoupled (demo content + `loop_engine.rs` card padding fix in PR #751 vs. binary embedding + lifecycle + SSOT consolidation in this spec).
2. **Combined Branch Superseding PR #751 (Rejected unless Owner requests):** Cherry-pick PR #751's polished theme trees, `loop_engine.rs` fix, and Commerce CSS fixes into `S01` and close PR #751. Rejected as default because mixing demo data/bugfixes with binary embedding inflates review scope; noted cleanly for Owner at Step 3/4.
3. **Keep Both `cms/examples/themes/opendash-*-theme` Copies + Symlinks/Duplication (Rejected):** Violates single source of truth, causes guaranteed `.po`/CSS/block drift across edits, and breaks Windows builds if symlinks are used.

---

## Critical User Journeys (CUJs)

1. **CUJ-1 — Brand-New Site Cold Boot:**
   - **Given** a fresh `<site_root>` booted with `./opendash serve --site <dir>` (`0` posts/pages/menus, Commerce disabled),
   - **When** Admin completes `/auth/setup`,
   - **Then** `GET /` and `/?s=missing` render `200 OK` (`/assets/opendash-tailwind.css`, light background `rgb(247, 249, 251)` even when `color_scheme: dark`, zero strict-undefined/JS errors), `GET /missing-page` renders `404` cleanly, `GET /api/admin/themes` returns `2` ready packages (`opendash-starter` `v3.0.0` active, `opendash-storefront` `v1.1.0` inactive), and `0` demo entries exist.
2. **CUJ-2 — One-Click Activation of Pre-Installed `opendash-storefront` (Commerce OFF & ON):**
   - **Given** an Admin on `#/appearance/themes`,
   - **When** clicking Activate on pre-installed `opendash-storefront`:
     - With `_commerce_enabled = false`: `GET /` returns `200 OK` without `data-od-cart-badge`, `/shop` returns `404`, and editing non-commerce parts or untouched Studio overrides (`part:footer`, Hero padding in `index`) saves without failing on untouched inactive Commerce blocks (`template_document.rs:388` passing prior AST).
     - With `_commerce_enabled = true`: `GET /` renders native `core/product-categories` & `core/product-list`, and `/shop`, `/cart`, `/checkout`, `/account`, `/orders/lookup` work out of the box with zero theme upload.
3. **CUJ-3 — User Edits Preservation, Explicit Uninstall & Upgrade Safety:**
   - **Given** an Admin edits a built-in theme via Theme Code Editor (flipping `source_origin` from `"builtin"` to `"folder"`), OR deletes inactive `opendash-storefront` via UI or `/api/v1/themes/opendash-storefront` (`availability = "removed"`), OR activates a third custom theme,
   - **When** restarting or upgrading the binary with updated embedded digests,
   - **Then** customized `"folder"` themes are untouched, deleted `opendash-storefront` remains uninstalled, custom active theme selection stays unchanged, and unedited `"builtin"` ready packages update cleanly to the new embedded digest.
4. **CUJ-4 — Forking & Collision Protection:**
   - **Given** a theme author forks either built-in theme,
   - **When** calling `POST /api/v1/themes/opendash-starter/fork` or `POST /api/v1/themes/opendash-storefront/fork`,
   - **Then** both fork cleanly even if an installed folder was moved/absent via embedded fallback, while `create_folder_theme` / `fork` rejects overwriting `opendash-starter` or `opendash-storefront` as a destination slug (`400 Bad Request`).

---

## Technical Plan (Architecture)

### 1. Canonical Package Layout & Normalization

#### 1.1. `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` (`v3.0.0`)
Normalized copy of the polished PR #751 `opendash-starter-theme` (`086c04e3`, OS dark-mode JS/CSS/option already removed):
- **`theme.json`:** `"theme_id": "opendash-starter"`, `"name": "OpenDash Starter"`, `"version": "3.0.0"`, `"text_domain": "opendash-starter"`, `"description": "An editorial blog theme built 100% with OpenDash Core blocks."`, `"core_tailwind": true`, `"recent_posts_limit": 6`, `"screenshot": "assets/screenshot.webp"`, 4 menus (`primary`, `footer`, `footer_topics`, `footer_resources`), 10 options (`hero_primary`, `hero_secondary` with default label `"About OpenDash Starter"`, `posts_link`, `contact_cta`, `featured_post`, `intro_page`, `editorial_avatar`, `color_primary`, `color_surface`, `color_accent`), 5 patterns, 3 page layouts (`default`, `full_width`, `canvas` with `chrome: "none"`), 9 templates, 23 parts with complete `part_formats: "blocks"` and `part_editor` metadata, `design_tokens` (`container_boxed: "1140px"`, `container_gutter: "2rem"`), 9 assets (CSS, 3 `.mjs`, `.webp`, `FONT-LICENSES.txt`, 3 `.woff2`).
- **Templates, parts, patterns & scripts:**
  - Normalize `__(..., "opendash-starter-theme")` → `__(..., "opendash-starter")` in all 9 root templates.
  - Add `od-container` alongside `ods-container` on `<main id="main-content" class="ods-main ods-container od-container" data-ods-root>` across root templates so `section_container_tokens_e2e.py:89` matches `main#main-content.od-container` without regressing `.ods-container` layout.
  - Rename `BOOKMARK_KEY` in `assets/preferences.mjs` to `'opendash-starter:bookmarks:v1'`.
  - Remove `.od-route-loop-item{background:transparent;border:0;border-radius:0;box-shadow:none;padding:0}` and `.ods-main .od-route-loop-item{display:contents}` from `assets/style.css` (`L171,L182`) so saved `v2.0.0` `template_overrides` preserve card chrome.
  - Normalize visible brand copy `"Opendash Starter"` / `"OpenDash Starter Theme"` → `"OpenDash Starter"` across `theme.json`, `patterns/blog-hero.json`, `template-part/editorial-profile.html`, `template-part/footer.html`.
  - Exclude `README.md`, `.DS_Store`, and committed `*.mo` from embedded/versioned `languages/` (`opendash-starter.pot` + `opendash-starter-vi.po` re-extracted cleanly via `opendash --l10n-extract` & verified with `--l10n-compile`).

#### 1.2. `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/` (`v1.1.0`)
Normalized copy of PR #751 `opendash-storefront-theme`:
- Keep `theme.json` (`theme_id: "opendash-storefront"`, `text_domain: "opendash-storefront"`, `version: "1.1.0"`, `"tailwind": "runtime"`, `menus: ["primary", "footer"]`, `parts` + `part_formats` + `part_editor` for `header`/`footer`, `8` templates, `3` page layouts, `3` patterns using `core/product-list` + `core/product-categories` — **100% Core Blocks**).
- Remove `blocks/featured-drop/` so the built-in binary carries zero custom/fixture blocks (moved cleanly into `cms/scripts/block_field_sets_wave1_e2e.py` as an isolated test fixture ZIP).
- Keep `languages/opendash-storefront.{pot,-vi.po,-en.po}` (pruning the 6 retired `featured-drop` `block.json` msgids from `.pot` and `.po`s), omitting `README.md`, `.DS_Store`, and committed `*.mo` binaries from `builtin_themes/opendash-storefront/`.

---

### 2. Single-Binary Embedding (`opendash-embedded-assets` & `opendash-engine::builtin_themes`)

#### 2.1. `cms/crates/opendash-embedded-assets/build.rs`
Compile all 4 `.po` files into `OUT_DIR` via `compile_po_file(...)`:
- `cms/l10n/vi.po` → `vi.mo`
- `builtin_themes/opendash-starter/languages/opendash-starter-vi.po` → `opendash-starter-vi.mo`
- `builtin_themes/opendash-storefront/languages/opendash-storefront-vi.po` → `opendash-storefront-vi.mo`
- `builtin_themes/opendash-storefront/languages/opendash-storefront-en.po` → `opendash-storefront-en.mo`

#### 2.2. `cms/crates/opendash-embedded-assets/src/builtin_themes.rs` & `lib.rs`
Expose metadata and explicit file maps for both built-in themes:

```rust
pub const STARTER_THEME_ID: &str = "opendash-starter";
pub const STARTER_THEME_NAME: &str = "OpenDash Starter";
pub const STARTER_THEME_VERSION: &str = "3.0.0";

pub const STOREFRONT_THEME_ID: &str = "opendash-storefront";
pub const STOREFRONT_THEME_NAME: &str = "OpenDash Storefront";
pub const STOREFRONT_THEME_VERSION: &str = "1.1.0";

#[derive(Debug, Clone, Copy)]
pub struct BuiltinThemeSpec {
    pub theme_id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub default_active: bool,
    pub required_fallback: bool,
    pub files: fn() -> BTreeMap<String, Vec<u8>>,
}
```

- `BUILTIN_THEMES: &[BuiltinThemeSpec]` registers `opendash-starter` (`default_active: true, required_fallback: true`) and `opendash-storefront` (`default_active: false, required_fallback: false`).
- `builtin_starter_theme_files()` includes explicitly: the `9` root `.html` files, `3` `page-layouts/*.html`, `23` `template-part/*.html`, `5` `patterns/*.json`, `assets/{style.css,starter.mjs,reader-tools.mjs,preferences.mjs,screenshot.webp}`, `assets/fonts/{FONT-LICENSES.txt,inter-latin-vietnamese.woff2,jetbrains-mono-latin-vietnamese.woff2,space-grotesk-latin-vietnamese.woff2}`, `languages/{opendash-starter.pot,opendash-starter-vi.po}`, `"theme.json"` (`STARTER_THEME_JSON`), and `"languages/opendash-starter-vi.mo"` (`STARTER_VI_MO` from `OUT_DIR`). Never includes `README.md`.
- `builtin_storefront_theme_files()` includes explicitly: `8` root `.html` files, `3` `page-layouts/*.html`, `2` `template-part/*.html`, `3` `patterns/*.json`, `assets/{style.css,screenshot.png}`, `languages/{opendash-storefront.pot,opendash-storefront-vi.po,opendash-storefront-en.po}`, `"theme.json"` (`STOREFRONT_THEME_JSON`), `"languages/opendash-storefront-vi.mo"` (`STOREFRONT_VI_MO` from `OUT_DIR`), and `"languages/opendash-storefront-en.mo"` (`STOREFRONT_EN_MO` from `OUT_DIR`).
- Add `pub fn builtin_theme_files(theme_id: &str) -> Option<BTreeMap<String, Vec<u8>>>` and `pub fn is_builtin_theme_id(theme_id: &str) -> bool`, re-exported from both `opendash_embedded_assets` and `opendash_engine::builtin_themes`.

---

### 3. Engine Lifecycle, `source_origin`, Delete/Asset Guards & Fast Test Cache

#### 3.1. `storage/theme/builtin_sync.rs` (Split out of `types.rs` to stay `<= 600` LOC)
Create `cms/crates/opendash-engine/src/storage/theme/builtin_sync.rs` implementing `pub async fn ensure_builtin_themes(db: &SqlitePool, themes_root: &Path) -> ApiResult<ThemeRevisionRecord>`, with `storage::theme::types::ensure_default_starter_theme` delegating to it so existing callers (`metadata_middleware_benchmark_tests.rs`, `tests`, etc.) continue compiling unchanged, while `cli_main.rs:179`, `cli.rs:346`, and `fast_test_site_template.rs:198` call `ensure_builtin_themes` directly (and `cli.rs:344` runs `package_fs::recover(&db, &paths.themes_dir()).await?` beforehand to match `cli_main.rs`).

For each `spec` in `BUILTIN_THEMES` on Format 2 (`is_calendar(db)` — Format 1 compatibility code `types.rs:224-334` stays for legacy unit coverage of starter only):

1. **Existing DB row (`existing = Some(cur)`):**
   - `cur.availability == "ready" && (cur.source_origin != "builtin" || cur.content_digest.as_deref() == Some(digest.as_str()))` → fast path (`note_themes_root_in_conn`), no disk writes. When caching, load and seed `disk_pkg` from disk if `cur.source_origin != "builtin"` (falling back to embedded `pkg` only when `source_origin == "builtin"` or unreadable) so customized `"folder"` themes never get embedded `pkg` poisoned into live cache.
   - `cur.availability == "ready" && cur.source_origin == "builtin" && cur.content_digest.as_deref() != Some(digest.as_str())` → CMS upgrade path: `publish(db, themes_root, &draft, &files, Some(cur.install_generation))` updates files & digests cleanly (`source_origin = "builtin"`).
   - `cur.availability == "removed" && !spec.required_fallback` (`opendash-storefront`) → respect user deletion; skip without reinstalling.
   - `cur.availability == "removed" && spec.required_fallback` (`opendash-starter`) → reinstall safely under `package_fs::gate().write()` via `publish_checked_with_gate(..., PublishPackageOptions { allow_adopt_existing_folder: true, ..Default::default() }, &gate)` so a leftover folder from `POST .../unregister` uses `operation = "update"` instead of `409 Conflict` (`official_updates.rs:38,62-66`).
2. **Missing DB row (`existing = None`):**
   - Check `std::fs::symlink_metadata(&folder_path)`:
     - If `Ok(meta)`: reject symlinks (`meta.file_type().is_symlink()`) immediately without following them; otherwise attempt to load and validate disk files (`read_folder_theme_files` + `validate_theme_files`).
     - If **valid** (not a symlink) and `disk_pkg.manifest.theme_id == spec.theme_id`: compute `disk_digest`; set `origin = if disk_digest == embedded_digest { "builtin" } else { "folder" }`; register metadata in `installed_packages` via `package_installations::register(db, &theme_draft(&disk_pkg, spec.theme_id, origin)?, None, &generate_random_token())` under `package_fs::gate().write()` without touching user files on disk, and seed `live_cache` with `disk_pkg` (not embedded `pkg`).
     - If **invalid/unreadable**, symlink, or `disk_pkg.manifest.theme_id != spec.theme_id` and `spec.required_fallback`: overwrite/adopt safely via `publish_checked_with_gate(..., PublishPackageOptions { allow_adopt_existing_folder: true, ..Default::default() }, &gate)` with embedded `files`.
     - If **invalid/unreadable**, symlink, or mismatched `theme_id` and `!spec.required_fallback`: log structured warning on stderr and skip so server boot never aborts.
   - If `Err(e)` where `e.kind() == ErrorKind::NotFound` (clean disk path): `package_installations::publish(db, themes_root, &draft, &files, None)` (`source_origin = "builtin"`); any other `symlink_metadata` I/O error propagates cleanly as `ApiError`.
3. **Default activation & cache seeding:**
   - Call `super::live_cache::seed_live_folder_theme_cache(themes_root, spec.theme_id, effective_pkg)` whenever the theme is ready (`disk_pkg` when preserving/adopting `"folder"`, embedded `pkg` when `"builtin"`).
   - Only when `spec.default_active` (`opendash-starter`), read `selection = get_active_selection(db)`: if `selection.theme_id.is_none() || selection.revision_id.is_none()`, activate `current:{STARTER_THEME_ID}:{install_generation}` cleanly using `Some(selection.version)`. Because `runtime_theme_selection` (`0069`) returns `revision_id = Some("current:opendash-starter:<gen>")` on subsequent boots, this never re-activates on restart.

*(Disk-repair contract: `ensure_builtin_themes` operates on package state and does not clobber individual modified/deleted files on disk during restart; `fallback_theme()` and `/theme/package/*` asset fallback remain authoritative when disk files are damaged, preserving `starter_theme.rs:386-443`.)*

#### 3.2. Fixing `source_origin`, Delete Paths, Asset Fallback, Overrides, Updates & Fast Test Cache

1. **Preserve user edits (`editor_sync.rs:128-142`, `activate_revision.rs:369-375`, `folder.rs:152`):**
   - In `apply_theme_sync_in_tx` (`editor_sync.rs:128-142`) and `activate_revision.rs:369-375`, compute `matches_builtin = crate::builtin_themes::builtin_theme_files(&package_id).is_some_and(|f| compute_canonical_file_map_digest(&f).0 == digest)`, and update `source_origin = CASE WHEN ? THEN source_origin WHEN source_origin = 'builtin' THEN 'folder' ELSE source_origin END`.
   - In `activate_folder_theme` (`read/folder.rs:152`), fetch `previous` BEFORE `theme_draft(...)` and pass `"builtin"` as origin only when `previous.as_ref().is_some_and(|p| p.source_origin == "builtin") && matches_builtin` (else `"folder"`).
2. **Fix REST API v1 delete (`editor_ops.rs:378-409`):**
   - Keep `delete_with_preconditions` (`lifecycle.rs:395`) and `read/delete.rs` protecting only `STARTER_THEME_ID` (`required_fallback`).
   - Update `editor_ops.rs` target slug checks in `create_folder_theme` (`L125`) and `fork_theme_to_folder` (`L253`) to `crate::builtin_themes::is_builtin_theme_id(slug)` (blocking collision against both built-in IDs), and generalize `fork_theme_to_folder` (`L269`) source fallback to `crate::builtin_themes::builtin_theme_files(source_slug)`.
   - Fix `delete_non_active_folder_theme` (`editor_ops.rs:384-408`) to protect `STARTER_THEME_ID` (`is_builtin_fallback`) and on Format 2 (`is_calendar(db)`), resolve `package_installations::find_by_folder_slug(db, "theme", slug).await?` and validate active/fallback preconditions **before** delegating to `package_installations::delete(db, themes_root, "theme", slug, p.install_generation, true)` (no outer `package_fs::gate()` lock held, preventing non-reentrant `RwLock` deadlock) instead of running broken SQL against the retired `package_installations` table name — transitioning `installed_packages.availability` to `'removed'`.
3. **Prevent `/theme/package/*` asset leak after uninstall (`read/package_assets.rs:88-93`):**
   - Guard fallback to `(active_pkg.is_none() || disk_missing) && path.starts_with("assets/") && (id == crate::builtin_themes::STARTER_THEME_ID || pkg.as_ref().is_some_and(|p| p.availability != "removed"))`, using `crate::builtin_themes::builtin_theme_files(id)`.
4. **Commerce-OFF Storefront Studio preview & override saves (`template_document.rs:388`, `override_write.rs`, `preview_studio_with_cache_and_locale.rs:265-272,320-330`, `preview_context.rs:153-160`):**
   - Pass `snapshot.document.as_ref()` (when `existing.is_none()`) as `prior` both into a helper `save_typed_override_with_prior_in_tx` in `override_write.rs` (for `PUT /api/admin/template-overrides`) and into Studio live preview validation (`preview_studio_with_cache_and_locale.rs:265-272,320-330` and `preview_context.rs:153-160`, keeping both files `<= 600` LOC from `586`/`579` LOC) so opening, previewing, and saving Hero padding or `part:header` in Studio with Commerce OFF preserves untouched base-theme `ProviderInactive` Commerce blocks while still rejecting newly inserted inactive blocks.
5. **Updates Center & Admin UI (`updates/{status.rs,apply_stage.rs}`, `ThemeRevisionActions.tsx`):**
   - Update `updates/status.rs:143` and `updates/apply_stage.rs:61` to `crate::builtin_themes::is_builtin_theme_id(package_id)` (updating the conflict message in `apply_stage.rs:65` to `"Built-in themes are managed by OpenDash Core releases."`).
   - In `cms/admin/src/features/themes/ThemeRevisionActions.tsx:102`, hide `PackageUpdateNoticePill` for both `'opendash-starter'` and `'opendash-storefront'`; keep `Delete` disabled/hidden only for `'opendash-starter'` (`L43,L104`) and keep `PackageUpdateButton` enabled for manual ZIP upgrades (`cms_i18n_package_checks.py:29`).
6. **Fast Test Site Template Cache (`storage/fast_test_site_template.rs` + new `fast_test_site_template_tests.rs`):**
   - Extract `#[cfg(test)]` tests to `fast_test_site_template_tests.rs` to keep `fast_test_site_template.rs <= 600` LOC (`562 -> ~490` LOC).
   - Hash **all** `BUILTIN_THEMES` entries in `compute_site_template_digest()`, verify every built-in theme exists (`theme.json` + `installed_packages` `ready = 1`) and `STARTER_THEME_ID` is active in `verify_site_template()`, call `ensure_builtin_themes` in `build_site_template_contents()`, and update `try_bootstrap_fresh_calendar_site_at` (`L383-L414`) to stage and move **every** built-in theme directory atomically (rolling back all copied theme dirs on failure).

---

### 4. Tailwind Scanner, `check-i18n --strict`, CI Mapping & Complete Impact Inventory

1. **Tailwind (`cms/admin/scripts/build-public-tailwind.mjs:16-21` & `opendash-tailwind.css`):**
   - Remove `'cms/examples/themes/opendash-starter-theme'` from `scanRoots` (leaving `'cms/crates/opendash-server/src/builtin_themes/opendash-starter'`) and rebuild `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` (`< 120 KiB`).
2. **`check-i18n` (`cms/scripts/check-i18n-inventory.json`):**
   - Remove the `opendash-starter-theme` catalog (`L20-23`), keep `opendash-starter` (`L10-13`), and point `opendash-storefront` (`L40-43`) to `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/languages/opendash-storefront{.pot,-vi.po}`.
3. **CI Test Router (`cms/scripts/run-tests.py`):**
   - Retire `cms/examples/themes/opendash-{starter,storefront}-theme/` rules (`L282-286`), add `sub.startswith("builtin_themes/opendash-storefront/") -> {"commerce", "theme", "ops"}` and `sub.startswith("builtin_themes/opendash-starter/") -> {"theme", "ops"}` before the generic `builtin_themes/` rule (`L468`), and update `test_standalone_starter_theme_is_mapped` (`L1377-1388`) to test the canonical paths.
4. **Tests Requiring Concrete Updates (`S04`):**
   - `cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs`: `STARTER_THEME_VERSION == "3.0.0"`, `specs.len() == 10`, add `STOREFRONT_THEME_ID` package & `BUILTIN_THEMES` validation coverage.
   - `cms/crates/opendash-engine/src/plugin/manager/current_storage_tests.rs:108,118`: update `fallback_theme()` assertions to `version == "3.0.0"` and `options.len() == 10`.
   - `cms/crates/opendash-engine/src/l10n/metadata_benchmark_tests.rs:69`: update `PackageSource` `version` fixture to `"3.0.0"`.
   - `cms/crates/opendash-server/tests/theme/starter_theme.rs`: update to `v3.0.0`, `options == 10`, `patterns == 5`, `parts == 23`, `primary == "#091426"`, `themes["revisions"].len() == 2` (`opendash-starter` + `opendash-storefront`), replace `assert!(patterns["items"].as_array().unwrap().is_empty());` (`L221`) with `len == 5`, and verify `blocks_chrome_menu.rs:234-236` (`!html.contains("/assets/opendash-blocks.js")` remains **true** on blank sites because unassigned `core/menu` returns early before setting `needs_blocks_js`).
   - `cms/crates/opendash-server/tests/theme/starter_typed_urls.rs`: `revisions.len() == 2` (`L270`), starter `version == "3.0.0"` (`L271`), `starter_options["fields"].len() == 10` (`L277`), verify `/news` backlink (`core/breadcrumbs` at `L545` or keep explicit check aligned), and roundtrip `upgrades["revisions"].len() == 3` (`L645`).
   - `cms/crates/opendash-server/tests/theme/revision_discovery.rs`: `initial["items"].len() == 2` (`L153`), then `3` after upload (`L274`, `L378`).
   - `cms/crates/opendash-server/tests/theme/public_site_search_theme.rs`: assert `<form` absent on home (`header.html` uses `<a href="/?s=">`, keeping `form-action 'none'` at `L185-187`) and `opts_json["fields"].len() == 10` (`L267`).
   - `cms/crates/opendash-server/tests/theme/theme_ergonomics.rs:1285-1286`: `version == "3.0.0"`, `options_count == 10`.
   - `cms/crates/opendash-server/tests/theme/starter_blog.rs`: point `package()` to `../../src/builtin_themes/opendash-starter` (`theme_id == "opendash-starter"`), ensure folder-vs-ZIP parity omits `README.md`/`.mo`.
   - `cms/crates/opendash-server/tests/i18n/theme_l10n.rs`: look up starter revision by `theme_id == "opendash-starter"` (`version == "3.0.0"`, `L168`) and update `404` assertion (`L358`) from `"This page does not exist or has been moved."` to `"This page is unavailable. Try searching or return home."`.
   - `cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs:350-354`: remove manual `copy_dir_recursive` from retired `examples/` to prove `opendash-storefront` is natively pre-installed on cold boot before blueprint apply, plus add dedicated lifecycle tests covering CUJ-1..CUJ-4 (edit preservation across restart, Storefront uninstall + restart non-reinstall, Storefront Commerce-OFF Studio override save, orphan disk folder adoption).
5. **Scripts & Documentation Requiring Concrete Updates (`S03`):**
   - `cms/admin/scripts/test-studio-components.mjs`: embed inline minimal JSON schemas for legacy `opendash-starter-theme/{post-card,post-card-layout}` at `L13-52` (no `examples/` disk read) and remove the duplicate `L44-64` loop to test only canonical `builtin_themes/opendash-starter/`.
   - `cms/scripts/test_starter_theme_browser.mjs`: update import paths (`../crates/opendash-server/src/builtin_themes/opendash-starter/assets/...`) and remove the obsolete `colorPreference` import/assertion (`L4, L20`).
   - `cms/scripts/block_field_sets_wave1_e2e.py`: construct a dedicated dynamic test ZIP with `theme_id: "wave1-storefront-e2e"` + the `featured-drop` fixture block inside the script (eliminating `409` on upload and avoiding dead test blocks in production binary).
   - `cms/scripts/block_field_sets_wave3_e2e.py`: point `STARTER_THEME_DIR` to `builtin_themes/opendash-starter` (`v3.0.0`), rewrite `theme_id` in `build_wave3_theme_zip()` to `"wave3-starter-e2e"`, update `single-post.html` / `article-related.html` / `archive-post.html` / `index.html` / `taxonomy.html` patch targets accurately, and activate `"wave3-starter-e2e"`.
   - `cms/scripts/cms_i18n_package_checks.py`: assert `len(api("GET", a_endpoint)["fields"]) == 10` (`L52, L126`) and update `L120` comment for `v3.0.0`.
   - `cms/scripts/commerce_phase3_e2e_steps.py:124-129`: remove manual `shutil.copytree` from `examples/` and activate pre-installed `opendash-storefront`.
   - `cms/scripts/section_container_tokens_e2e.py:25,215`: update `THEME_DIR` to `builtin_themes/opendash-storefront` and remove the redundant `shutil.copytree` pre-seed in `verify_storefront_and_override` (testing genuine pre-installed Storefront directly).
   - `cms/scripts/studio_editable_parts_e2e.py`: consolidate `THEMES` to `'opendash-starter'`, apply option seeding (`L177-179`), `title_count = 0` (`L259`), `related_counts` check (`L485`), and remove dead `enable_color_mode` toggles (`L395-397, L421-423`).
   - `cms/scripts/studio_template_components_e2e.py`: package `THEME_A = 'studio-fixture-a'` dynamically from `builtin_themes/opendash-starter` paired with `THEME_B = 'opendash-starter'`.
   - `cms/scripts/studio_ux_polish_e2e.py:82`: align expected starter description string with `theme.json`.
   - Documentation & tooling links: `README.md:37`, `dev.py:40`, `cms/README.md`, `cms/fixtures/README.md`, `cms/fixtures/storefront-demo/README.md`, `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`, `cms/examples/plugins/rust-seo-plugin/README.md`, `cms/crates/opendash-embedded-assets/README.md`, `cms/crates/opendash-engine/src/storage/README.md`, `docs/README.md`, `docs/architecture/CMS_ARCHITECTURE.md`, and `.agents/skills/opendash-{theme-authoring,stitch-to-theme}/`.

---

## Open Questions

None. Every behavioral invariant, edge case, PR sequencing rule, and test impact is resolved in the architecture and slice contracts above.

---

## Detailed Implementation Plan

### Target Files to Create / Modify / Retire

| Action | Path / Component | Purpose |
|---|---|---|
| Replace / Upgrade | `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` | Canonical `v3.0.0` light-only 100%-core-block editorial Starter (`0` `.mo`/`README.md` committed) |
| Create | `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/` | Canonical `v1.1.0` 100%-core-block Storefront (`0` custom blocks, `0` `.mo`/`README.md` committed) |
| Modify | `cms/crates/opendash-embedded-assets/{build.rs, src/builtin_themes.rs, src/lib.rs}` | Compile 4 `.po` -> `.mo` in `OUT_DIR`; export `BUILTIN_THEMES`, `STOREFRONT_THEME_*`, helpers |
| Modify | `cms/crates/opendash-engine/src/builtin_themes.rs` | Re-export Storefront constants & `BUILTIN_THEMES` |
| Create | `cms/crates/opendash-engine/src/storage/theme/builtin_sync.rs` | Dual built-in seed/upgrade/self-heal/adoption loop (`ensure_builtin_themes`, `<= 600` LOC) |
| Modify | `cms/crates/opendash-engine/src/storage/theme/{mod.rs, types.rs, editor_ops.rs, editor_sync.rs, read/{package_assets.rs, activate_revision.rs, folder.rs}}` | Export `ensure_builtin_themes`, flip `source_origin` on edit, fix v1 delete, guard Storefront fallback, preserve `builtin` on unchanged blueprint activation |
| Modify / Split | `cms/crates/opendash-engine/src/storage/fast_test_site_template.rs` + `fast_test_site_template_tests.rs` | Digest/copy/verify both built-in themes atomically (`<= 600` LOC) |
| Modify | `cms/crates/opendash-engine/src/storage/overrides/{override_write.rs, template_document.rs, preview_context.rs, candidates/preview_studio_with_cache_and_locale.rs}` | Pass prior base AST on Studio preview & first override save so untouched inactive Commerce blocks work with Commerce OFF |
| Modify | `cms/crates/opendash-engine/src/updates/{status.rs, apply_stage.rs}`, `cms/crates/opendash-server/src/{cli.rs, cli_main.rs}` | Mark both built-in themes `managed_by_core`, call `package_fs::recover` + `ensure_builtin_themes` on boot/CLI |
| Modify | `cms/admin/src/features/themes/ThemeRevisionActions.tsx`, `cms/admin/scripts/{build-public-tailwind.mjs, test-studio-components.mjs}`, `builtin_themes/opendash-tailwind.css` | Hide update pill on both built-in themes; update Tailwind scan + rebuilt bundle; mock legacy card in unit test |
| Retire | `cms/examples/themes/opendash-starter-theme/`, `cms/examples/themes/opendash-storefront-theme/` | Remove duplicated example directories after copying into `builtin_themes/` |
| Modify | `cms/scripts/*`, `cms/crates/*/tests/*`, `dev.py`, `README.md`, `cms/packages/opendash-theme-kit/*`, `cms/fixtures/storefront-demo/README.md`, `.agents/skills/*`, `docs/` | Repoint every reference, CI mapping, l10n catalog, E2E script, and Rust test; add lifecycle coverage |

### Slice S01: Canonical Embedded Theme Packages & `opendash-embedded-assets`
- **Dependencies:** Prerequisite: PR #751 (`feat/english-core-block-demos`) merged into `main` (and `origin/main` merged into `feat/builtin-starter-and-storefront-themes`).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` (copy from `cms/examples/themes/opendash-starter-theme/`, normalize to `theme_id: "opendash-starter"`, `version: "3.0.0"`, `text_domain: "opendash-starter"`, `od-container`, remove `.od-route-loop-item` override rules, update `.pot`/`-vi.po`, exclude `README.md`/`.mo`/`.DS_Store`)
  - `cms/crates/opendash-server/src/builtin_themes/opendash-storefront/` (copy from `cms/examples/themes/opendash-storefront-theme/`, drop `blocks/featured-drop/` and `.mo`/`README.md`/`.DS_Store`, prune retired msgids from `.pot`/`-vi.po`/`-en.po`)
  - `cms/crates/opendash-embedded-assets/{build.rs, src/builtin_themes.rs, src/lib.rs}`
  - `cms/admin/scripts/build-public-tailwind.mjs`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`
  - `cms/scripts/check-i18n-inventory.json`
- **Acceptance Criteria:**
  - `build.rs` compiles `cms/l10n/vi.po`, `opendash-starter-vi.po`, `opendash-storefront-vi.po`, and `opendash-storefront-en.po` into `OUT_DIR`.
  - `builtin_themes.rs` embeds `STARTER_VI_MO`, `STOREFRONT_VI_MO`, `STOREFRONT_EN_MO` and exposes `BUILTIN_THEMES`, `STOREFRONT_THEME_*`, `builtin_theme_files()`, and `is_builtin_theme_id()`.
  - Tailwind scan roots in `build-public-tailwind.mjs` use `builtin_themes/opendash-starter` only and regenerate `opendash-tailwind.css` (`< 120 KiB`); `check-i18n-inventory.json` updates catalogs cleanly.
  - Tier 0 compile gate passes (`python3 cms/scripts/run-tests.py --check` & `npm --prefix cms/admin run typecheck`).
- **Rollback:** Revert S01 commit restoring previous `builtin_themes/opendash-starter/` `v2.0.0` and `opendash-embedded-assets`.

### Slice S02: Engine Lifecycle, `source_origin`, Delete/Asset Guards, Updates & Fast Test Cache
- **Dependencies:** S01
- **File Ownership:**
  - `cms/crates/opendash-engine/src/builtin_themes.rs`
  - `cms/crates/opendash-engine/src/storage/theme/{mod.rs, types.rs, builtin_sync.rs, editor_ops.rs, editor_sync.rs, read/package_assets.rs, read/activate_revision.rs, read/folder.rs}`
  - `cms/crates/opendash-engine/src/storage/fast_test_site_template.rs`
  - `cms/crates/opendash-engine/src/storage/fast_test_site_template_tests.rs`
  - `cms/crates/opendash-engine/src/storage/overrides/{override_write.rs, template_document.rs, preview_context.rs, candidates/preview_studio_with_cache_and_locale.rs}`
  - `cms/crates/opendash-engine/src/updates/{status.rs, apply_stage.rs}`
  - `cms/crates/opendash-server/src/{cli.rs, cli_main.rs}`
  - `cms/admin/src/features/themes/ThemeRevisionActions.tsx`
- **Acceptance Criteria:**
  - `ensure_builtin_themes` handles cold install, unedited `"builtin"` upgrade, `"folder"` edit preservation (seeding `disk_pkg` into live cache), `"removed"` self-heal (`opendash-starter` via `publish_checked_with_gate` + `allow_adopt_existing_folder: true`) vs. uninstall respect (`opendash-storefront`), and symlink-safe pre-existing disk folder adoption without demo content seeding.
  - `editor_sync.rs` & `activate_revision.rs` flip `source_origin` from `'builtin'` to `'folder'` on edits; `activate_folder_theme` preserves `'builtin'` only when digest matches embedded files.
  - `delete_non_active_folder_theme` resolves `find_by_folder_slug` before `package_installations::delete` (no `RwLock` deadlock); `package_assets.rs` blocks fallback for explicitly removed Storefront; `is_builtin_theme_id` protects slug collisions & Updates Center; `fast_test_site_template.rs` digests, copies, and verifies both themes; `template_document.rs`, `preview_context.rs`, and `preview_studio_with_cache_and_locale.rs` pass `snapshot.document.as_ref()` as `prior` for Commerce-OFF Studio preview & edits.
  - All new/modified Rust/TS files are `<= 600` LOC; Tier 0 passes (`python3 cms/scripts/run-tests.py --check` & `npm --prefix cms/admin run typecheck`).
- **Rollback:** Revert S02 commit cleanly.

### Slice S03: Example Theme Retirement & Tooling/Scripts/Docs Sync
- **Dependencies:** S01, S02
- **File Ownership:**
  - Retire `cms/examples/themes/opendash-starter-theme/` and `cms/examples/themes/opendash-storefront-theme/`
  - `cms/admin/scripts/test-studio-components.mjs`
  - `cms/scripts/{run-tests.py, test_starter_theme_browser.mjs, cms_i18n_package_checks.py, block_field_sets_wave1_e2e.py, block_field_sets_wave3_e2e.py, commerce_phase3_e2e_steps.py, section_container_tokens_e2e.py, studio_editable_parts_e2e.py, studio_template_components_e2e.py, studio_ux_polish_e2e.py}`
  - `README.md`, `dev.py`, `cms/README.md`, `cms/fixtures/README.md`, `cms/fixtures/storefront-demo/README.md`, `cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}`, `cms/examples/plugins/rust-seo-plugin/README.md`, `cms/crates/opendash-embedded-assets/README.md`, `cms/crates/opendash-engine/src/storage/README.md`, `docs/README.md`, `docs/architecture/CMS_ARCHITECTURE.md`, `.agents/skills/opendash-theme-authoring/`, `.agents/skills/opendash-stitch-to-theme/`
- **Acceptance Criteria:**
  - Retired `examples/themes/opendash-{starter,storefront}-theme/` directories deleted from repo; zero stale path references across `cms/`, `docs/`, `README.md`, `dev.py`, and `.agents/`.
  - `block_field_sets_wave1_e2e.py` builds its own dynamic `wave1-storefront-e2e` ZIP containing `featured-drop`; `block_field_sets_wave3_e2e.py` and `studio_template_components_e2e.py` use distinct test theme IDs (`wave3-starter-e2e`, `studio-fixture-a`) avoiding `409 Conflict`.
  - Tier 0 passes (`python3 cms/scripts/run-tests.py --check` & `npm --prefix cms/admin run typecheck`).
- **Rollback:** Revert S03 commit restoring example trees and script paths.

### Slice S04: Rust Unit & Integration Tests + Lifecycle Coverage
- **Dependencies:** S02, S03
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/theme_tests/suite_02.rs`
  - `cms/crates/opendash-engine/src/plugin/manager/current_storage_tests.rs`
  - `cms/crates/opendash-engine/src/l10n/metadata_benchmark_tests.rs`
  - `cms/crates/opendash-server/tests/theme/{starter_theme.rs, starter_typed_urls.rs, revision_discovery.rs, public_site_search_theme.rs, starter_blog.rs, theme_ergonomics.rs}`
  - `cms/crates/opendash-server/tests/i18n/theme_l10n.rs`
  - `cms/crates/opendash-server/tests/commerce/phase3_storefront_and_upgrade.rs`
- **Acceptance Criteria:**
  - Existing test expectations aligned accurately for `opendash-starter` `v3.0.0` (10 options, 5 patterns, 23 parts, 0 custom blocks) and 2 initial pre-installed themes (`opendash-starter` active + `opendash-storefront` ready).
  - Dedicated tests added covering CUJ-1..CUJ-4: cold boot (zero demo content, `opendash-starter` active, `opendash-storefront` ready), valid & invalid/mismatched/symlink orphan folder adoption on boot, Theme Code Editor `source_origin = "folder"` preservation across restart/upgrade (including `disk_pkg` live cache), explicit uninstall of `opendash-storefront` (`availability = "removed"`) staying removed on restart + returning `404` on fallback assets, and Commerce-OFF Studio preview + override save + Storefront rendering.
  - Tier 0 passes (`python3 cms/scripts/run-tests.py --check` & `npm --prefix cms/admin run typecheck`).
- **Rollback:** Revert S04 commit cleanly.

### Slice S05: Tier 1 Verification, E2E Suite & Drift Check
- **Dependencies:** S04
- **File Ownership:**
  - Verification fixes/report adjustments only (no build artifacts committed)
- **Acceptance Criteria:**
  - All checks in `### Verification Plan` run once against the final merged commit (`origin/main` synced) and pass 100%, including `check-tier1-fast.py`, Admin build, JS unit tests, `check_theme_quality.py` on both built-in themes, `run-tests.py --changed`, Chrome Playwright cold-boot + Commerce/Container E2Es, and `/egm-drift-report`.
- **Rollback:** Revert feature commits or close unmerged PR.

---

### Verification Plan

Follow the 3-tier verification standard in [`AGENTS.md`](../../AGENTS.md):

1. **Tier 0 (Between intermediate slices `S01`–`S04` — compile/typecheck only, no test execution):**
   ```bash
   python3 cms/scripts/run-tests.py --check
   npm --prefix cms/admin run typecheck
   ```
2. **Tier 1 (Single batched run after `S01`–`S05` finish and `origin/main` is synced cleanly):**
   ```bash
   python3 cms/scripts/check-tier1-fast.py
   npm --prefix cms/admin run build
   cargo build --manifest-path cms/Cargo.toml -p opendash-server --bin opendash
   npm --prefix cms/admin run test:studio-components
   node --test cms/scripts/test_starter_theme_browser.mjs
   python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/crates/opendash-server/src/builtin_themes/opendash-starter
   python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/crates/opendash-server/src/builtin_themes/opendash-storefront
   python3 cms/scripts/run-tests.py --changed
   git diff --check
   ```
   (Plus running `cms/target/.../debug/opendash check theme` against both built-in directories, running `cms/scripts/section_container_tokens_e2e.py`, `cms/scripts/block_field_sets_wave1_e2e.py`, `cms/scripts/block_field_sets_wave3_e2e.py`, `cms/scripts/commerce_core_e2e.py`, and a fresh cold-boot Playwright probe verifying dark OS emulation immunity + one-click activation of pre-installed `opendash-storefront` in Admin `#/appearance/themes`, plus `/egm-drift-report`.)
3. **Tier 2 (Batched release cycle only):**
   Deferred to Owner release qualification (`python3 cms/scripts/run-tests.py --group all --release`).
