# Goldfish Review Report — `core-blocks-v3-and-studio-route` (Round 1)

- **Design Spec:** [core-blocks-v3-and-studio-route.md](../../core-blocks-v3-and-studio-route.md)
- **Baseline SHA:** `5aad10c9`
- **Reviewers Invoked (Round 1):**
  - `egm-design` (architecture, SQL/security boundaries, public routes, Tailwind/cache, edge cases)
  - `egm-implementation-readiness` (exact Rust/JSON/JS contracts, callers, LOC budget, l10n & build parity)
  - `egm-structural` (EGM template compliance, slice contract tags, link integrity, SITEMAP symmetry)
- **Final Post-Resolution Status:** `0` Blocker / `0` Major remaining (`4` Blockers, `12` Majors across design/readiness deduplicated and resolved cleanly in spec; `8` Minors addressed).

---

## Deduplicated Findings & Exact Resolutions Applied

### Blockers (`4 -> 0`)

1. **B1 (`egm-design` + `egm-implementation-readiness` B2) — `filter_all_url` with `FieldType::Url` + `max_chars: 200` violates `validate_single_spec.rs#L72-L75`:**
   - **Resolution:** Specified `filter_all_url` explicitly as `"type": "text"` with `"max_chars": 200` and `"default": ""` (accepting root-relative `/treatments` or `https://...`, validated at render time via `valid_safe_url`).
2. **B2 (`egm-implementation-readiness` B1) — `loop_engine.rs` (`595 LOC`) and `v2_blocks_test.rs` (`582 LOC`) breach `600 LOC` ceiling in `check-standards.py`:**
   - **Resolution:** Extracted filter rendering into `cms/crates/opendash-engine/src/page/blocks_archive_filters.rs` (`<= 160 LOC`, `mod blocks_archive_filters;` in `page/mod.rs`), leaving a single call in `loop_engine.rs` (`<= 598 LOC`); extracted Wave 3 unit tests into new `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs` (`mod v3_blocks_test;`), adding only the 2 new `TemplateRenderData` fields in `v2_blocks_test.rs` and updating Verification Plan to `m6_s05_tests`.
3. **B3 (`egm-implementation-readiness` B3) — Missing verbatim JSON `FieldSpec` schemas across `S01`–`S03`:**
   - **Resolution:** Embedded exact verbatim JSON `FieldSpec` definitions (`type`, `key`, `label`, `default`, `max_chars`/`rows`, `options`, `options_source`/`allow_null`, `instructions`, `conditions`) for all 15 new fields across `archive-loop`, `entry-field`, `countdown`, and `contact-form`.

### Majors (`12` raw / `6` deduplicated themes -> `0`)

1. **M1 (`egm-design` #2 + `egm-implementation-readiness` M1) — Sibling `<nav> + <div>` triggers `apply_single_root_wrapper` multi-root wrap:**
   - **Resolution:** Defined conditional single-root wrapper `<div class="od-archive-loop-wrap">{nav}{loop_or_empty}</div>` when filters render (keeping `.od-archive-loop` identical when disabled), plus exact WCAG pill HTML and Token-First Tailwind classes.
2. **M2 (`egm-design` #3 + `egm-implementation-readiness` M2) — Studio preview `K::Taxonomy` (0 terms), `K::Part` (`part_listing`/`part_taxonomy`), `K::Search`, static-home `"page"` collision, and non-public taxonomy preview URLs:**
   - **Resolution:** Passed `target.taxonomy` directly even when `resolved_term == None`; hydrated across `K::Archive | K::Taxonomy | K::Index | K::Search | K::Part` whenever `!archive_filter_requests.is_empty()` without altering `build_preview_template_data_in_tx` callers; normalized `route_kind == "home"` with `entry.is_some()` away from `"page"`; added `#preview-term-{slug}` URL fallback only when `is_preview == true`.
3. **M3 (`egm-design` #4 + `egm-implementation-readiness` M3) — Query-filtered archive `aria-current="page"`, `ReadingPageState::Missing` `/posts` 404 link, `hide_empty` CPT scoping, empty override, `LIMIT 50` active term drop, and `is_search_route` access:**
   - **Resolution:** Added `active_term_id: Option<i64>` via `PublicRouteContext` (from `enqueued_for_route.rs#L465` query filters) and `TemplateRenderData`; guarded live `"post"` archive path against `ReadingPageState::Missing`; honored empty `content_type_taxonomy_overrides` rows; scoped `hide_empty` by `e.content_type_key = ?` on CPT archives; ensured active term survives `LIMIT 50`; read `is_search_route` from `context.search`; specified exact `resolve_archive_taxonomy_filters_in_conn` Rust signature.
4. **M4 (`egm-design` #5 + `egm-implementation-readiness` M4) — `core/entry-field` `schema == None` branches, `FieldType::Link`/`Url`/`Email`/`EntryRef`/`TermRef`, `Secret`/UI-only/`Spacing` `fallback`, clamping order, and `Group`/`Repeater` signature leaks:**
   - **Resolution:** Documented `EntryFieldFormatOptions`, `render_spec_value`, `render_complex_spec_value`, and `schema == None` (`#L483-L516`); passed `&EntryFieldFormatOptions::default()` into `Group`/`Repeater`; resolved badge tones pre-clamp and split `badge_tone_map` on `:` first (fallback `=`, max 32 rules); set `suppress_fallback = true` on `entry.is_none()`, ACL denial, missing field, and `Secret`/`Spacing`/`is_ui_only`; kept container-level affixes outside `EntryRef`/`TermRef` and pill lists.
5. **M5 (`egm-design` #6) — Duplicate `msgid "All"` in `cms/l10n/{opendash.pot,vi.po}`:**
   - **Resolution:** Reused existing `msgid "All"` (`search_all_types` in `opendash.pot#L1021` / `vi.po#L1017`); only new msgids (`"Filter by taxonomy"` + `block.json` metadata) are added.
6. **M6 (`egm-design` #7) — Unreserving `"studio"` opens locale code registration (`valid_content_language_code`):**
   - **Resolution:** Explicitly added `"studio"` to `valid_content_language_code` (`id.rs#L104`), retained `"studio"` in `RESERVED_OPTIONS_PAGE_KEYS`, documented `try_dispatch_root_mutation` / historical migration `0045` behavior, and added canonical + sitemap verification in `public_routes.rs`.
7. **M7 (`egm-implementation-readiness` M5) — Non-existent `non_empty_prop` helper in `S03`:**
   - **Resolution:** Replaced with existing `super::blocks_layout::str_prop` (`blocks_layout.rs#L49-L60`).

### Minors Addressed (`8 -> 0` Open)
- Preserved leading/trailing spaces on `prefix`/`suffix` (no `trim()`, whereas `fallback` / labels / placeholders are trimmed).
- Kept `cms/crates/opendash-server/src/routes/public_content` on line 24 of `build-public-tailwind.mjs` when updating lines 22–23 to `opendash-engine`, confirmed `< 122,880` bytes target budget, and confirmed `.od-archive-filters` uses utility classes only (no `opendash-tailwind-runtime.js` rebuild).
- Made `File Ownership`, `Target Files to Create/Modify`, and `SITEMAP.md` `Components` 100% symmetric (removed unedited `schemas.rs`; added `enqueued_for_route.rs`, `render_entry_response_with_cache.rs`, `taxonomy_render.rs`, `index_home_render.rs`, `search_render.rs`, `blocks_archive_filters.rs`, `v3_blocks_test.rs`, `tests/builder/`).
