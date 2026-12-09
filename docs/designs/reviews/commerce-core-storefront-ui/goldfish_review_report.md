# Goldfish Review Report — Core-First Storefront UI (`commerce-core-storefront-ui.md`)

- **Spec Reviewed:** [commerce-core-storefront-ui.md](../../commerce-core-storefront-ui.md)
- **Review Swarm:** `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`
- **Status:** Round 1 & Round 2 complete (post-Round 2 readiness fixes applied to spec; `0` unresolved findings)

---

## Round 1 Consolidated Findings & Resolutions (`2026-12-09`)

### Blockers Resolved

1. **Legacy `core/product-grid` → `core/product-list` Compatibility (`egm-design`, `egm-implementation-readiness`, `egm-codebase-details`):**
   - *Finding:* Removing `core/product-grid` from `EMBEDDED_CORE_BLOCK_SOURCES` without validation/lookup aliasing causes `ValidationWalk::validate_for_save`, `node_renderer.rs`, `ThemePattern` validation, `SiteBlueprintV1`, and `BuilderInspector.tsx` to reject or blank legacy `core/product-grid` nodes.
   - *Resolution:* Added `canonical_legacy_block_id("core/product-grid") -> "core/product-list"` in `opendash-core::builder` applied at `ValidationWalk`, `node_renderer.rs`, `storefront_hydration.rs`, and `BuilderInspector.tsx`, plus kept `"core/product-grid"` as a recognized deprecated alias in `check_theme_quality.py` (warning only) while keeping the Studio inserter clean at `68` blocks.

2. **Styling Support for `"tailwind": "runtime"` and `"tailwind": "none"` Themes & Contrast (`egm-design`, `egm-implementation-readiness`):**
   - *Finding:* `opendash-storefront-theme` (`"tailwind": "runtime"`) and custom `"tailwind": "none"` themes do not load `/assets/opendash-tailwind.css`, and `opendash-tailwind.css` (`102,746` bytes) had tight headroom below `122,880` bytes; `text-white` on `bg-od-primary` risked low contrast on light-primary themes.
   - *Resolution:* Isolated Commerce styles into dedicated `/assets/opendash-commerce.css` (`PUBLIC_COMMERCE_CSS`, injected only when `commerce_enabled == true`), fixed 3 `--od-token-{font-heading,font-body,radius-button}` fallbacks in `tailwind-public.css`, replaced `text-white` with `text-od-primary-text`, and mandated rebuilding & gating both `build:public-tailwind` (`< 120 KiB`) and `build:public-tailwind-runtime` (`< 350 KiB` gzip).

3. **Crate Boundary Violation, Un-gated `needs_commerce_js`, Missing Routes & Admin Frame Exclusion (`egm-design`, `egm-implementation-readiness`, `egm-codebase-details`):**
   - *Finding:* `opendash-engine` cannot import `storefront_labels.rs` from `opendash-server`; `finalize_document_blocks_js` had an un-gated `data-od-*` heuristic; `html_sitemap_chrome.rs`, `extensions/handlers.rs` (`opts.admin_frame.is_none()`), `themes_preview.rs`, `tools_theme_lifecycle.rs`, and `cms/admin/vite.config.ts` proxy regex were missing.
   - *Resolution:* Placed `commerce_shell_labels_json` in `opendash-core::commerce::labels`; removed `needs_commerce_js` from `finalize_document_blocks_js`; added `commerce_enabled` + `default_locale` to all 3 `PublicRenderServices` constructors; wired `finalize_document_commerce_shell` across all public HTML routes while excluding Admin plugin iframes and Studio `about:srcdoc`; updated `vite.config.ts`.

4. **Rate Limiter API, `related.rs` & Hardcoded `66`-Block Tests (`egm-codebase-details`, `egm-implementation-readiness`):**
   - *Finding:* Spec cited non-existent `check_limit` instead of `check_and_record` + `peer_ip_key` (and lacked registered `error_codes.json` error messages and isolated limiter bucket); `related.rs` constructs `ProductSummaryView`; 3 additional tests (`s02_block_registry_tests.rs`, `metadata_benchmark_tests.rs`, `block_digest.rs`) hardcode `66`.
   - *Resolution:* Added dedicated `PublicCatalogRateLimiter` via `check_and_record` + `peer_ip_key` with registered `error_codes.json` messages; added `related.rs` (including `enrich_product_summaries_in_conn`) to `S01`; added all `5` test files + `storage/page/types.rs` to `S02`/`S06`.

5. **Pre-Deletion Markdown Links in Spec (`egm-structural`):**
   - *Finding:* Spec contained Markdown links to files deleted/split in `S02` and `S05` (`blocks_commerce.rs`, `product-grid/block.json`, `opendash-storefront-theme/templates/commerce/shop.html`), which would break `check-plans.py` after implementation.
   - *Resolution:* Converted those 5 references to inline backticks and aligned `Target Files`, `Slices S01`–`S06`, `docs/product/PRODUCT_REQUIREMENTS.md`, `cms/l10n/`, and `SITEMAP.md`.

### Majors & Minors Resolved

- **Cache & `localStorage` Self-Healing:** Marked `cart_used = true` in `storefront_context.rs` & `storefront_taxonomy.rs` when `cart_token_hash.is_some()` to close `Vary: Cookie` cache leaks; cleared `od_cart_active` on empty cart, checkout, and receipt pages with multi-tab `storage` listener.
- **E2E & Selector Contracts:** Separated Sticky Mobile Buy Bar hooks (`[data-od-sticky-add]`, `[data-od-sticky-buy-now]`) from `[data-od-add-to-cart]`; mandated `.sr-only` `<select name="rating">` + `reset` sync; preserved interactable `<input type="radio">` in `.od-choice-card`; fixed variant missing-match stale SKU bug; clarified Floating Pill visibility rules; specified exact AJAX Cart DOM markers and `#od-commerce-config` keys.
- **Public Catalog, Lookup & Locale URLs:** Specified `PublicCatalogQueryParams`, `DOMParser` (`image/svg+xml`) + `isSafeUrl`, `enrich_order_json_labels` in `lookup_public_order_handler`, privacy note on phone-only `/orders/lookup`, `locale_prefix` in `BuilderRenderContext`, `batch_canonical_term_paths_for_locale_in_tx`, `run-tests.py` prefix mapping (`page/blocks_commerce/`), valid `CORE_ICONS` (`list`/`tag`/`search`), `"boolean"` field types, and synced all Skills/Theme Kit files (`check_theme_quality.py` `#L1181`, `studio-blocks-catalog.md`, `theme-contract.md`, `opendash-stitch-to-theme/SKILL.md`, `opendash-theme-kit`).

---

## Round 2 Targeted Verification & Post-Round 2 Resolutions

- **Reviewers Re-invoked:** `egm-codebase-details`, `egm-design`, `egm-implementation-readiness` (scoped strictly to the updated spec diff and resolved contracts).
- **Raw Round 2 Verdicts Returned:**
  - `egm-codebase-details`: **0 Blocker / 0 Major** remaining.
  - `egm-design`: **0 Blocker / 0 Major** remaining (`+ 2` Non-Blocking Implementation Nits).
  - `egm-implementation-readiness`: **0 Blocker / 2 Major / 4 Minor** readiness gaps surfaced against existing source files.
- **Post-Round 2 Resolutions Applied Directly to [commerce-core-storefront-ui.md](../../commerce-core-storefront-ui.md) (`S01`–`S05`):**
  1. **[Major #1 — Legacy `core/product-grid` Alias Coverage Across Studio & Engine]:** Centralized `'core/product-grid' => 'core/product-list'` inside `findCatalogItem` / `findActiveCatalogItem` in `cms/admin/src/builder/document/types_and_tree.ts#L184-L198` (fixing `isLockedNode`, `BuilderInspector.tsx#L88-L89`, `mutations.ts`, and editor checks uniformly), plus added `canonical_legacy_block_id` to `ensure_all_nodes_registered` (`opendash-core/src/builder_blocks/strict.rs#L76-L89`), `active_child_nodes` (`blocks_interactive.rs#L23-L36`), `node_renderer.rs#L261` commerce-disabled suppression, `strip_node_defaults` (`mutations_and_save.rs#L142-L155`), and `storage/page/read.rs#L198-L210` (`core/product-list`).
  2. **[Major #2 — `PUBLIC_COMMERCE_CSS` Crate Re-exports & Cache Headers]:** Added `opendash-embedded-assets/src/lib.rs#L11-L16`, `opendash-engine/src/builtin_themes.rs#L5-L30` (`public_commerce_css_version_hash()` via `prefix12_sha256`), and exact `builder_assets.rs#L77-L96` response headers to Target Files and `S03` File Ownership.
  3. **[Minor #3 — `BuilderRenderContext.locale_prefix` Population Site]:** Specified populating `locale_prefix` inside `read_render_context_for_locale_tx` (`builderrendercontext.rs#L343-L392` via `settings::get_default_locale_code_in_conn`).
  4. **[Minor #4 — `render_extension_html_document` `!use_theme_layout` & `admin_frame` Gate]:** Specified passing `allow_commerce_shell: bool` (`opts.admin_frame.is_none()`) from `extensions/handlers.rs#L203-L211` and loading `commerce_enabled` + `default_locale` once before `!use_theme_layout` in `extensions/theme_layout.rs#L10-L51`.
  5. **[Minor #5 & `egm-design` Nit #2 — `public_catalog.rs` Query Validation]:** Specified `#[serde(default)]` without `deny_unknown_fields` on `PublicCatalogQueryParams` and returning `400` `ApiError::bad_request("Giá trị query không hợp lệ.")` (`cms/l10n/error_codes.json#L10069-L10072`) for `q > 120` chars or non-allowlisted `sort`.
  6. **[Minor #6 — `check_theme_quality.py` Deprecation Warning Branch]:** Clarified moving `"core/product-grid"` from `BUILTIN_CORE_BLOCKS` into `LEGACY_CORE_BLOCK_ALIASES` (`#L206`, `#L570`, `#L648`) so legacy themes emit warnings (`0` errors) instead of silent pass or hard failure.
  7. **[`egm-design` Nit #1 — `OrderLookupInput` Locale Field]:** Added `#[serde(default)] pub locale: Option<String>` to `OrderLookupInput` (`public_checkout.rs#L42-L50`, which uses `#[serde(deny_unknown_fields)]`) and matching `locale: cfg.locale` payload in `opendash-commerce.js`.
- **Validation Commands (`docs/`):** Re-run after post-Round 2 edits (`check-plans.py`, `check-plans.py --self-test`, `git diff --check`).
