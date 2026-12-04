# Goldfish Review Report — `opendashcms-website-theme` (Round 1)

- **Design Document:** [`docs/designs/opendashcms-website-theme.md`](../../opendashcms-website-theme.md)
- **Stitch Analysis:** [`docs/research/2026-12-04-opendashcms-stitch-analysis.md`](../../../research/2026-12-04-opendashcms-stitch-analysis.md)
- **Review Baseline:** `origin/main@6126d3f9a` (worktree `feat/opendashcms-theme`)
- **Date:** 2026-12-04
- **Reviewers (Parallel Scoped Round 1):** `egm-codebase-details`, `egm-implementation-readiness`
- **Outcome:** All **4 Blockers**, **6 Majors**, **7 Minors**, and **4 Nits** (merged across both reviewers) resolved in [`opendashcms-website-theme.md`](../../opendashcms-website-theme.md) and [`2026-12-04-opendashcms-stitch-analysis.md`](../../../research/2026-12-04-opendashcms-stitch-analysis.md). **`0` remaining Blocker/Major.**

---

## Summary of Findings & Resolutions

### Blockers (4 Resolved)
1. **Reading Settings key (`front_page_id` vs `homepage_page_id`):**
   - *Evidence:* `storage/settings/reading.rs:34-49` (`ReadingSettingsInput` `#[serde(deny_unknown_fields)]`), `routes/settings.rs:459-472` (`PUT /api/admin/settings/reading` + `If-Match`).
   - *Resolution:* Replaced `front_page_id` with `homepage_page_id` in both the spec and Stitch analysis, and spelled out the exact `PUT /api/admin/settings/reading` payload and `If-Match` header.
2. **Invalid `declarations.field_groups` & `FieldSpec` / `LinkValue` properties:**
   - *Evidence:* `ManifestFieldGroupInput` (`opendash-core/src/content/definitions.rs:70-90`), `FieldSpec` (`field_schema/spec/field_spec.rs:1-95`), `LinkValue` (`field_schema/spec/types.rs:355-365`).
   - *Resolution:* Added explicit `local_key`, `title`, and `default_region: "sidebar"` (replacing invalid `region`), added `label` to every field, replaced `max` with `max_chars` / `max_items`, and ensured `link` defaults either supply `{url, label}` or omit `default` until seeded.
3. **Invalid `menu_icon: "layout"` on `showcase_item` CPT:**
   - *Evidence:* `ContentTypeSettings::validate_and_normalize` (`editor_projection/types.rs:294-302`) requires `CORE_ICONS` membership (`icons.rs:4-167`), which omits `"layout"`.
   - *Resolution:* Changed `showcase_item` `menu_icon` to `"sparkles"` (`icons.rs:116`).
4. **`<main>` / `<!-- od:layout {"key":"main"} -->` structural boundary on `archive-post.html`, `single-post.html`, and `404.html`:**
   - *Evidence:* `theme/layout_regions.rs:153-169,329-342` forbids wrapper `<div>` inside `<main>` and `{{ od_part() }}` inside `od:layout`.
   - *Resolution:* Modeled 2-column layouts in `archive-post.html` and `single-post.html` via `core/section -> core/row (columns: 2) -> core/column` + `core/template-part` inside `od:layout` (matching `opendash-starter-theme/single-post.html`), and specified full HTML document shell + strict block tree for `404.html`.

### Majors (6 Resolved)
1. **`core/column` wrappers in `header.html`/`footer.html` + 4-column Stitch footer mapping:** Added explicit `core/column` wrappers inside `core/row`, explicit `source_mode: "slot"` on `core/menu`, and split footer menus into `footer_product`, `footer_developers`, `footer_community` alongside `footer-brand` + bottom bar (`core/text` + `core/language-switcher`).
2. **Mandatory `core/entry-content` counts (`validate_region_slots` at `layout_regions.rs:361-373`):** Documented exact `core/entry-content` count (`1` on `Page`/`PageLayout`/`Single`, `0` on `Index`/`Archive`/`Taxonomy`/`Search`/`NotFound`).
3. **Blog single-post URL (`/post/<slug>` vs `/%postname%`):** Aligned CUJ 5 & S03 to resolve published post URLs dynamically from `entry.public_url` (`/<slug>` under default `post_structure`).
4. **S03 Seed API contracts (`page_layout_key`, two-step Builder save, `/api/themes/{id}/options`, `menus`, `POST`/`GET /api/admin/themes`):** Documented the exact `CompositeEntrySaveInput` → `PUT .../builder` → `POST .../publication` flow after theme activation, `GET`/`PUT /api/themes/opendashcms-theme/options`, and `POST /api/admin/menus` + `PUT /api/admin/menus/{id}`.
5. **SSR `core/entry-nav` order (`adjacent_entries.rs:48-59`):** Required S03 to create and publish `doc` entries sequentially in canonical `docs_sidebar` leaf order so SSR `core/entry-nav` aligns with `[data-odc-pager]`.
6. **Missing `part_editor` metadata & `"html"` part field constraint (`without_cpt_entry_fields`):** Added explicit `part_editor` mappings for all 13 parts (`part_editor.rs:5-38`) and confirmed custom CPT fields render via `core/entry-field` in root templates only.

### Minors & Nits (Resolved)
- Clarified `core/accordion` renders pure zero-JS `<details>` while only `core/tabs` (`>= 2` tabs) triggers conditional `/assets/opendash-blocks.js`.
- Extended mirrored `<key>_source` + field declarations to all option-backed CTA blocks (`header-actions`, `footer-brand`, `hero-terminal-studio`, `os-download-grid`, `cta-banner`).
- Specified empty states (`empty_message`, `hide_if_empty: true`, explicit null guards), `index.html` dual `core/list` blocks, and `core/search-form` `submit_label: "Search"`.
- Clarified `UndefinedBehavior::Lenient`, `PartBlockContext` (no `locale.code` inside `blocks/*/render.html`), `@font-face` bindings (`OpenDash Display`/`Sans`/`Mono`), `run-tests.py` path mappings (`cms/examples/themes/opendashcms-theme/` → `{"theme", "ops"}`, `cms/fixtures/opendashcms-site/` → `{"theme"}`), `S04` `tempfile.TemporaryDirectory` + `free_port()` isolation, Tier 0 no-build rule across `S01`–`S03`, removal of unnecessary `npm --prefix cms/admin run build` from Verification Plan, LOC verification via unit tests, and exact line-range citations.
