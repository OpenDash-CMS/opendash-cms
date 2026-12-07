# Goldfish Review Report — `patterns-inline-editor`

- **Reviewed Spec:** [patterns-inline-editor.md](../../patterns-inline-editor.md) & [SITEMAP.md](../../SITEMAP.md)
- **Worktree / Branch:** `nova-patterns-inline-editor` (`feat/patterns-inline-editor`)
- **Baseline SHA:** `3b4bf942`
- **Reviewer:** `@verifier` (Swarm Goldfish Reviewer)
- **Review Date:** 2026-12-07
- **Outcome:** `1` Round · `0` Blocker · `3` Major (resolved) · `2` Minor (resolved)

---

## Summary of Findings & Resolutions

| # | Severity | Finding | Resolution in Spec |
| :-: | :--- | :--- | :--- |
| **1** | **Major** | `StudioPreviewPane.tsx:105` passes `interactive={false}` on Studio Mode 1 panels (`identity`, `options`, `menus`, `reading`, `root`). Restricting `BuilderPreviewFrame` script injection (`opendash-tailwind-runtime.js`, `opendash-blocks.js`) to `interactive \|\| allowTrustedScripts` with `allowTrustedScripts = false` by default would disable runtime scripts in those Studio panels. | Added [StudioPreviewPane.tsx](../../../../cms/admin/src/studio/StudioPreviewPane.tsx#L102-L105) (`allowTrustedScripts={true}`) to Slice S02 / Target Files, and updated [BuilderPreviewFrame.tsx](../../../../cms/admin/src/builder/BuilderPreviewFrame.tsx#L310-L433) `useEffect` deps and `iframe` `key` to include `allowTrustedScripts`. |
| **2** | **Major** | [app.rs](../../../../cms/crates/opendash-server/src/app.rs) sits at `874` LOC vs `883` cap in [loc-baseline.json](../../../../cms/scripts/loc-baseline.json#L22), and Axum 0.8 requires a single `MethodRouter` per `.route()` path. | Extracted `/api/admin/patterns*` into `routes::patterns::router()` inside [routes/patterns.rs](../../../../cms/crates/opendash-server/src/routes/patterns.rs) using a single `MethodRouter` for `/api/admin/patterns`, mounted `.merge(crate::routes::patterns::router())` in `app.rs` (reducing `app.rs` well below `883`), added `'routes/patterns.rs'` to `router_files` in [check-standards.py](../../../../cms/scripts/check-standards.py#L807-L816), and explicitly noted the `app.rs <= 883` ratchet cap. |
| **3** | **Major** | [router.ts](../../../../cms/admin/src/shell/router.ts#L311) strips query params from `#/appearance/library`, whereas [App.tsx](../../../../cms/admin/src/App.tsx#L254-L330) executes redirects through `parsed.redirectHash`. | Moved `#/appearance/library?tab=patterns` -> `redirectHash: '#/patterns'` handling into [router.ts](../../../../cms/admin/src/shell/router.ts#L311) and added regression coverage in [test-admin-navigation.mjs](../../../../cms/admin/scripts/test-admin-navigation.mjs). |
| **4** | **Minor** | `pattern_create` handler signature (`State(state): State<AppState>`), `LEFT JOIN` `NULL` fallback in `duplicate_for_actor`, redundant `validate_media_refs_in_tx` alongside `replace_entry_builder_refs`, and `Some(&default_locale)` in `validate_document_block_refs_in_conn`. | Specified `State(state): State<AppState>` in `pattern_create`, `NULL -> BuilderDocument::empty()` in `duplicate_for_actor`, `Some(&default_locale)` in `validate_document_block_refs_in_conn`, and relied directly on `replace_entry_builder_refs` for media ref validation. |
| **5** | **Minor** | Strict Style A rules when lifting `'patterns'` and `'library'` from `BASELINE_FEATURE_DIRS` in [check_admin_style_a.py](../../../../cms/scripts/check_admin_style_a.py#L328-L359), plus `README.md` / `getAdminSubLabel` housekeeping. | Documented `<a href>` / `<AdminButton>` / flat-card strict Style A rules, added `cms/admin/src/features/README.md`, `cms/crates/opendash-server/src/routes/README.md`, optional `PatternPreviewPane.tsx` split, and `theme: __("Theme patterns")` in `getAdminSubLabel` ([AdminShellMenu.tsx](../../../../cms/admin/src/shell/AdminShellMenu.tsx#L376-L389)). |

---

## Verification Status (Draft Gate)

- `python cms/scripts/check-plans.py`: **PASS**
- `python cms/scripts/check-plans.py --self-test`: **PASS**
- `git diff --check`: **PASS**
